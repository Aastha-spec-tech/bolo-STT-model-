import { useEffect, useState } from 'react';
import { ipc } from '../../../lib/ipc';
export default function ApiKeySection() {
  const [hasKey, setHasKey] = useState(false);
  const [draft, setDraft] = useState('');
  useEffect(() => { ipc.groqKeyStatus().then(setHasKey); }, []);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Groq API key</h2>
      <p className="text-sm">Status: {hasKey ? <span className="text-green-700">set</span> : <span className="text-red-700">not set</span>}</p>
      <input
        className="border rounded px-2 py-1 w-96"
        placeholder="gsk_xxxxxxxxxxxx"
        type="password"
        value={draft}
        onChange={e => setDraft(e.target.value)}
      />
      <button
        className="border rounded px-3 py-1 text-sm ml-2"
        onClick={async () => { await ipc.setGroqKey(draft); setHasKey(true); setDraft(''); }}
        disabled={!draft}
      >Save</button>
    </section>
  );
}
