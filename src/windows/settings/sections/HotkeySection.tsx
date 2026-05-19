import { useState } from 'react';
import type { Config } from '../../../lib/types';

interface Props { cfg: Config; onChange: (next: Config) => void }

export default function HotkeySection({ cfg, onChange }: Props) {
  const [value, setValue] = useState(cfg.hotkey);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Hotkey</h2>
      <p className="text-sm text-gray-600">Hold this key to record. Try F8, F13, or Ctrl+Space.</p>
      <input
        className="border rounded px-2 py-1 w-48"
        value={value}
        onChange={e => setValue(e.target.value)}
        onBlur={() => onChange({ ...cfg, hotkey: value })}
      />
      <p className="text-xs text-gray-500">App must restart to apply hotkey changes (for v1).</p>
    </section>
  );
}
