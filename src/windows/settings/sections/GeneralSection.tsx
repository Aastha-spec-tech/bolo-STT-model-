import { ipc } from '../../../lib/ipc';
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function GeneralSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">General</h2>
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={cfg.play_beeps} onChange={e => onChange({ ...cfg, play_beeps: e.target.checked })} />
        Play start/stop beeps
      </label>
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={cfg.preserve_clipboard} onChange={e => onChange({ ...cfg, preserve_clipboard: e.target.checked })} />
        Preserve clipboard contents across paste
      </label>
      <label className="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          checked={cfg.autostart}
          onChange={async e => {
            const enable = e.target.checked;
            try { await ipc.setAutostart(enable); } catch (err) { console.warn('autostart toggle failed', err); }
            onChange({ ...cfg, autostart: enable });
          }}
        />
        Launch at login
      </label>
    </section>
  );
}
