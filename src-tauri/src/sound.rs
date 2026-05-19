use anyhow::Result;
use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;

const BEEP_START: &[u8] = include_bytes!("../resources/beep-start.wav");
const BEEP_STOP: &[u8] = include_bytes!("../resources/beep-stop.wav");

pub fn play_start() -> Result<()> {
    play(BEEP_START)
}

pub fn play_stop() -> Result<()> {
    play(BEEP_STOP)
}

fn play(bytes: &'static [u8]) -> Result<()> {
    std::thread::spawn(move || {
        if let Ok((_stream, handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&handle) {
                if let Ok(decoder) = Decoder::new(Cursor::new(bytes)) {
                    sink.append(decoder);
                    sink.sleep_until_end();
                }
            }
        }
    });
    Ok(())
}
