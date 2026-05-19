import type { Config } from '../../../lib/types';
interface Props { cfg: Config }
export default function UsageSection({ cfg }: Props) {
  const u = cfg.usage;
  return (
    <section className="space-y-1">
      <h2 className="text-lg font-medium">Usage</h2>
      <div className="text-sm">Today: {u.calls_today} calls · {u.audio_seconds_today}s</div>
      <div className="text-sm">All-time: {u.calls_total} calls · {u.audio_seconds_total}s</div>
    </section>
  );
}
