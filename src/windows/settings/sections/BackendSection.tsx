import type { Config, Backend } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function BackendSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Default backend</h2>
      <select
        className="border rounded px-2 py-1"
        value={cfg.default_backend}
        onChange={e => onChange({ ...cfg, default_backend: e.target.value as Backend })}
      >
        <option value="groq">Groq cloud (fast, requires API key)</option>
        <option value="local">Local whisper.cpp</option>
      </select>
    </section>
  );
}
