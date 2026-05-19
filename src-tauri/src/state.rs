use crate::audio::Recorder;
use crate::config::Config;
use crate::paste::Paster;
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    Pasting,
}

pub struct AppState {
    pub config: Arc<Mutex<Config>>,
    pub recorder: Arc<Recorder>,
    pub paster: Arc<Paster>,
    pub phase: Arc<Mutex<Phase>>,
    pub groq_api_key: Arc<Mutex<Option<String>>>,
}

impl AppState {
    pub fn new(config: Config, groq_api_key: Option<String>) -> Self {
        Self {
            config: Arc::new(Mutex::new(config)),
            recorder: Arc::new(Recorder::new()),
            paster: Arc::new(Paster::new()),
            phase: Arc::new(Mutex::new(Phase::Idle)),
            groq_api_key: Arc::new(Mutex::new(groq_api_key)),
        }
    }
}
