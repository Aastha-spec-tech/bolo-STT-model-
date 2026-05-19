import type { Config, Replacement } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function ReplacementsSection({ cfg, onChange }: Props) {
  const set = (next: Replacement[]) => onChange({ ...cfg, replacements: next });
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Custom replacements</h2>
      <table className="text-sm w-full">
        <thead><tr className="text-left"><th>Find</th><th>Replace</th><th></th></tr></thead>
        <tbody>
          {cfg.replacements.map((r, i) => (
            <tr key={i}>
              <td><input className="border rounded px-1 py-0.5 w-40" value={r.find} onChange={e => set(cfg.replacements.map((x, j) => j === i ? { ...x, find: e.target.value } : x))} /></td>
              <td><input className="border rounded px-1 py-0.5 w-40" value={r.replace} onChange={e => set(cfg.replacements.map((x, j) => j === i ? { ...x, replace: e.target.value } : x))} /></td>
              <td><button className="text-xs text-red-600" onClick={() => set(cfg.replacements.filter((_, j) => j !== i))}>Remove</button></td>
            </tr>
          ))}
        </tbody>
      </table>
      <button className="text-sm border rounded px-2 py-1" onClick={() => set([...cfg.replacements, { find: '', replace: '' }])}>+ Add row</button>
    </section>
  );
}
