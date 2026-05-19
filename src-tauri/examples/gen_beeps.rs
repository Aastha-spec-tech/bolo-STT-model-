use hound::{WavSpec, WavWriter};
use std::f32::consts::TAU;
use std::path::Path;

fn write_tone(path: &Path, freq: f32, duration_ms: u32) -> Result<(), Box<dyn std::error::Error>> {
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = WavWriter::create(path, spec)?;
    let n = (16_000 * duration_ms / 1000) as usize;
    // Apply a short fade-in/out to avoid clicks.
    let fade = (n / 20).max(1);
    for i in 0..n {
        let t = i as f32 / 16_000.0;
        let env = if i < fade {
            i as f32 / fade as f32
        } else if i > n - fade {
            (n - i) as f32 / fade as f32
        } else {
            1.0
        };
        let s = (TAU * freq * t).sin() * 0.25 * env;
        w.write_sample((s * i16::MAX as f32) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let res = Path::new("resources");
    std::fs::create_dir_all(res)?;
    write_tone(&res.join("beep-start.wav"), 880.0, 150)?;
    write_tone(&res.join("beep-stop.wav"), 660.0, 150)?;
    println!("Wrote beep-start.wav and beep-stop.wav");
    Ok(())
}
