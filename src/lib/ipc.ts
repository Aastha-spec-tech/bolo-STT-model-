import { invoke } from '@tauri-apps/api/core';
import type { Config } from './types';

export const ipc = {
  getConfig: () => invoke<Config>('get_config'),
  saveConfig: (cfg: Config) => invoke<void>('save_config', { cfg }),
  listMics: () => invoke<string[]>('list_mics'),
  setGroqKey: (key: string) => invoke<void>('set_groq_key', { key }),
  groqKeyStatus: () => invoke<boolean>('groq_key_status'),
  downloadModel: (modelPath: string) => invoke<string>('download_model', { modelPath }),
  modelExists: (modelPath: string) => invoke<boolean>('model_exists', { modelPath }),
  setAutostart: (enable: boolean) => invoke<void>('set_autostart', { enable }),
  cancelRecording: () => invoke<void>('cancel_recording'),
};
