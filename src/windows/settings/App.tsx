import { useEffect, useState } from 'react';
import { ipc } from '../../lib/ipc';
import type { Config } from '../../lib/types';
import HotkeySection from './sections/HotkeySection';
import BackendSection from './sections/BackendSection';
import MicSection from './sections/MicSection';
import ModelSection from './sections/ModelSection';
import PolishSection from './sections/PolishSection';
import ReplacementsSection from './sections/ReplacementsSection';
import ApiKeySection from './sections/ApiKeySection';
import UsageSection from './sections/UsageSection';
import GeneralSection from './sections/GeneralSection';

export default function SettingsApp() {
  const [cfg, setCfg] = useState<Config | null>(null);
  const [savedAt, setSavedAt] = useState<number | null>(null);

  useEffect(() => { ipc.getConfig().then(setCfg); }, []);
  useEffect(() => {
    if (!cfg) return;
    const t = setTimeout(() => { ipc.saveConfig(cfg).then(() => setSavedAt(Date.now())); }, 500);
    return () => clearTimeout(t);
  }, [cfg]);

  if (!cfg) return <div className="p-6">Loading…</div>;
  return (
    <div className="p-6 space-y-6 max-w-2xl mx-auto">
      <header className="flex items-center justify-between">
        <h1 className="text-2xl font-semibold">Bolo</h1>
        {savedAt && <span className="text-xs text-gray-500">Saved</span>}
      </header>
      <HotkeySection cfg={cfg} onChange={setCfg} />
      <BackendSection cfg={cfg} onChange={setCfg} />
      <MicSection cfg={cfg} onChange={setCfg} />
      <ModelSection cfg={cfg} onChange={setCfg} />
      <ApiKeySection />
      <PolishSection cfg={cfg} onChange={setCfg} />
      <ReplacementsSection cfg={cfg} onChange={setCfg} />
      <GeneralSection cfg={cfg} onChange={setCfg} />
      <UsageSection cfg={cfg} />
    </div>
  );
}
