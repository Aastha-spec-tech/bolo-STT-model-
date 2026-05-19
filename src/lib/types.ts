export type Backend = 'groq' | 'local';

export interface Replacement { find: string; replace: string }

export interface LlmPolish {
  enabled: boolean;
  model: string;
  system_prompt: string;
}

export interface Usage {
  calls_today: number;
  audio_seconds_today: number;
  calls_total: number;
  audio_seconds_total: number;
  day_anchor: string | null;
}

export interface Config {
  hotkey: string;
  mic_device_name: string | null;
  default_backend: Backend;
  local_model_path: string;
  language: string;
  autostart: boolean;
  play_beeps: boolean;
  preserve_clipboard: boolean;
  clipboard_restore_delay_ms: number;
  llm_polish: LlmPolish;
  replacements: Replacement[];
  min_record_ms: number;
  max_record_ms: number;
  usage: Usage;
}
