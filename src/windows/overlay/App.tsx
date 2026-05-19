import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { ipc } from '../../lib/ipc';

type Phase = 'recording' | 'transcribing' | 'pasted' | 'idle';

const BAR_COUNT = 16;

function Waveform() {
  return (
    <div className="flex items-center gap-[3px] h-7">
      {Array.from({ length: BAR_COUNT }).map((_, i) => (
        <span
          key={i}
          className="wave-bar"
          style={{
            animationDelay: `${(i * 70) % 700}ms`,
            animationDuration: `${550 + ((i * 47) % 350)}ms`,
            height: `${14 + (i % 3) * 6}px`,
          }}
        />
      ))}
    </div>
  );
}

export default function OverlayApp() {
  const [phase, setPhase] = useState<Phase>('idle');
  const [backend, setBackend] = useState<string>('groq');
  const [toast, setToast] = useState<string | null>(null);
  const [elapsed, setElapsed] = useState(0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') ipc.cancelRecording(); };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  useEffect(() => {
    const u1 = listen('state:change', (e) => {
      const p = e.payload as { phase: Phase; backend?: string };
      setPhase(p.phase);
      if (p.backend) setBackend(p.backend);
    });
    const u2 = listen('overlay:toast', (e) => {
      setToast(e.payload as string);
      setTimeout(() => setToast(null), 2000);
    });
    return () => { u1.then(f => f()); u2.then(f => f()); };
  }, []);

  useEffect(() => {
    if (phase !== 'recording') { setElapsed(0); return; }
    const t = setInterval(() => setElapsed(e => e + 0.1), 100);
    return () => clearInterval(t);
  }, [phase]);

  const isRecording = phase === 'recording' && !toast;

  return (
    <div className="w-full h-full flex flex-col items-center justify-center gap-2 bg-black/85 text-white rounded-2xl select-none px-4 py-3 shadow-lg">
      <div className="flex items-center gap-2 text-sm font-medium">
        {isRecording && <span className="rec-dot" />}
        <span>
          {toast
            ? toast
            : phase === 'recording' ? `Recording ${elapsed.toFixed(1)}s`
            : phase === 'transcribing' ? `Transcribing (${backend})`
            : phase === 'pasted' ? '✓ Pasted'
            : ''}
        </span>
      </div>
      {isRecording && <Waveform />}
    </div>
  );
}
