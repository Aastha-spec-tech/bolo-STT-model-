import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function PolishSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">LLM polish (optional)</h2>
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={cfg.llm_polish.enabled}
          onChange={e => onChange({ ...cfg, llm_polish: { ...cfg.llm_polish, enabled: e.target.checked } })}
        />
        Enable polishing via Groq LLM (adds ~1-2s)
      </label>
      {cfg.llm_polish.enabled && (
        <textarea
          className="border rounded p-2 w-full text-sm"
          rows={4}
          value={cfg.llm_polish.system_prompt}
          onChange={e => onChange({ ...cfg, llm_polish: { ...cfg.llm_polish, system_prompt: e.target.value } })}
        />
      )}
    </section>
  );
}
