import { useEffect, useState } from 'react';
import { ipc } from '../../../lib/ipc';
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function MicSection({ cfg, onChange }: Props) {
  const [mics, setMics] = useState<string[]>([]);
  useEffect(() => { ipc.listMics().then(setMics); }, []);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Microphone</h2>
      <select
        className="border rounded px-2 py-1 w-80"
        value={cfg.mic_device_name ?? ''}
        onChange={e => onChange({ ...cfg, mic_device_name: e.target.value || null })}
      >
        <option value="">System default</option>
        {mics.map(m => <option key={m} value={m}>{m}</option>)}
      </select>
    </section>
  );
}
