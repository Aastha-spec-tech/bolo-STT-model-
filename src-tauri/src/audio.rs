use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream};
use hound::{WavSpec, WavWriter};
use parking_lot::Mutex;
use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction};
use std::path::Path;
use std::sync::Arc;

pub struct Recorder {
    pub(crate) inner: Arc<Mutex<RecorderInner>>,
}

pub(crate) struct RecorderInner {
    pub(crate) stream: Option<Stream>,
    pub(crate) samples: Vec<f32>,
    pub(crate) input_sample_rate: u32,
    pub(crate) input_channels: u16,
}

// SAFETY: cpal::Stream on Windows carries a PhantomData<*mut ()> purely to
// prevent accidental cross-thread use of the raw WASAPI handle via the public
// API, but the underlying handle is reference-counted and safe to move between
// threads as long as we don't call any cpal methods concurrently — which we
// prevent with the Mutex.
unsafe impl Send for RecorderInner {}

impl Recorder {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecorderInner {
                stream: None,
                samples: Vec::new(),
                input_sample_rate: 0,
                input_channels: 0,
            })),
        }
    }

    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices()
            .map(|iter| iter.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    pub fn start(&self, device_name: Option<&str>) -> Result<()> {
        let host = cpal::default_host();
        let device: Device = match device_name {
            Some(name) => host
                .input_devices()?
                .find(|d| d.name().ok().as_deref() == Some(name))
                .with_context(|| format!("input device not found: {name}"))?,
            None => host.default_input_device().context("no default input device")?,
        };
        let cfg = device.default_input_config()?;
        let sample_rate = cfg.sample_rate().0;
        let channels = cfg.channels();
        let sample_format = cfg.sample_format();
        let stream_cfg = cfg.into();

        let inner = self.inner.clone();
        {
            let mut g = inner.lock();
            g.samples.clear();
            g.input_sample_rate = sample_rate;
            g.input_channels = channels;
        }

        let err_fn = |e| tracing::error!("cpal stream error: {e}");
        let inner_for_cb = inner.clone();
        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &stream_cfg,
                move |data: &[f32], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend_from_slice(data);
                },
                err_fn,
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                &stream_cfg,
                move |data: &[i16], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend(data.iter().map(|&s| s as f32 / 32768.0));
                },
                err_fn,
                None,
            )?,
            SampleFormat::U16 => device.build_input_stream(
                &stream_cfg,
                move |data: &[u16], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend(data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0));
                },
                err_fn,
                None,
            )?,
            f => anyhow::bail!("unsupported sample format: {f:?}"),
        };

        stream.play()?;
        inner.lock().stream = Some(stream);

        // Watchdog: auto-stop after 5 minutes to prevent runaway recordings.
        let inner_watch = self.inner.clone();
        std::thread::spawn(move || {
            use std::time::Duration;
            loop {
                std::thread::sleep(Duration::from_millis(200));
                let g = inner_watch.lock();
                if g.stream.is_none() { break; }
                let sample_rate = g.input_sample_rate.max(1) as f64;
                let channels = g.input_channels.max(1) as f64;
                let captured_secs = g.samples.len() as f64 / (sample_rate * channels);
                if captured_secs >= 300.0 {
                    drop(g);
                    tracing::warn!("max record duration reached; auto-stopping");
                    inner_watch.lock().stream = None;
                    break;
                }
            }
        });

        Ok(())
    }

    /// Stop, downmix to mono, resample to 16kHz, write WAV to `out_path`.
    /// Returns `(audio_seconds, num_samples_written)`.
    pub fn stop_and_write_wav(&self, out_path: &Path) -> Result<(f32, usize)> {
        let mut g = self.inner.lock();
        g.stream = None;
        let interleaved = std::mem::take(&mut g.samples);
        let in_rate = g.input_sample_rate;
        let channels = g.input_channels as usize;
        drop(g);

        if interleaved.is_empty() {
            anyhow::bail!("no audio captured");
        }

        // Downmix to mono.
        let mono: Vec<f32> = if channels == 1 {
            interleaved
        } else {
            interleaved
                .chunks_exact(channels)
                .map(|c| c.iter().sum::<f32>() / channels as f32)
                .collect()
        };

        // Resample to 16kHz.
        let target_rate = 16_000u32;
        let resampled: Vec<f32> = if in_rate == target_rate {
            mono
        } else {
            let params = SincInterpolationParameters {
                sinc_len: 128,
                f_cutoff: 0.95,
                interpolation: SincInterpolationType::Linear,
                oversampling_factor: 128,
                window: WindowFunction::BlackmanHarris2,
            };
            let mut resampler = SincFixedIn::<f32>::new(
                target_rate as f64 / in_rate as f64,
                2.0,
                params,
                mono.len(),
                1,
            )?;
            let out = resampler.process(&[mono], None)?;
            out.into_iter().next().unwrap_or_default()
        };

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let spec = WavSpec {
            channels: 1,
            sample_rate: target_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = WavWriter::create(out_path, spec)?;
        for &s in &resampled {
            let clamped = s.clamp(-1.0, 1.0);
            writer.write_sample((clamped * i16::MAX as f32) as i16)?;
        }
        writer.finalize()?;
        let secs = resampled.len() as f32 / target_rate as f32;
        Ok((secs, resampled.len()))
    }

    pub fn cancel(&self) {
        let mut g = self.inner.lock();
        g.stream = None;
        g.samples.clear();
    }
}

impl Default for Recorder {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hound::WavReader;
    use tempfile::tempdir;

    #[test]
    fn wav_writer_produces_16khz_mono_pcm() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.wav");
        let rec = Recorder::new();
        {
            let mut g = rec.inner.lock();
            g.input_sample_rate = 48_000;
            g.input_channels = 2;
            g.samples = vec![0.0f32; 48_000 * 2];
        }
        let (secs, n) = rec.stop_and_write_wav(&path).unwrap();
        assert!((secs - 1.0).abs() < 0.05);
        assert!(n > 0);
        let reader = WavReader::open(&path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, 16_000);
        assert_eq!(spec.channels, 1);
    }
}
