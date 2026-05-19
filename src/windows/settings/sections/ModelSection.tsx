import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { ipc } from '../../../lib/ipc';
import type { Config } from '../../../lib/types';

interface Props { cfg: Config; onChange: (next: Config) => void }
const MODELS = [
  { id: 'models/ggml-tiny.bin',   label: 'tiny (~75MB)' },
  { id: 'models/ggml-base.bin',   label: 'base (~142MB)' },
  { id: 'models/ggml-small.bin',  label: 'small (~466MB) — default' },
  { id: 'models/ggml-medium.bin', label: 'medium (~1.5GB)' },
];

export default function ModelSection({ cfg, onChange }: Props) {
  const [exists, setExists] = useState(false);
  const [pct, setPct] = useState<number | null>(null);

  useEffect(() => { ipc.modelExists(cfg.local_model_path).then(setExists); }, [cfg.local_model_path]);
  useEffect(() => {
    const u = listen<{ bytes: number; total: number }>('model:download:progress', e => {
      const { bytes, total } = e.payload;
      if (total > 0) setPct((bytes / total) * 100);
    });
    return () => { u.then(f => f()); };
  }, []);

  const download = async () => {
    setPct(0);
    try {
      await ipc.downloadModel(cfg.local_model_path);
      setExists(true);
    } finally {
      setPct(null);
    }
  };

  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Local model</h2>
      <select
        className="border rounded px-2 py-1"
        value={cfg.local_model_path}
        onChange={e => onChange({ ...cfg, local_model_path: e.target.value })}
      >
        {MODELS.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}
      </select>
      <div className="text-sm">
        {exists ? <span className="text-green-700">Installed</span> : <span className="text-red-700">Not downloaded</span>}
        {!exists && pct === null && (
          <button className="ml-3 border rounded px-2 py-0.5 text-xs" onClick={download}>Download</button>
        )}
        {pct !== null && <span className="ml-3">Downloading… {pct.toFixed(0)}%</span>}
      </div>
    </section>
  );
}
