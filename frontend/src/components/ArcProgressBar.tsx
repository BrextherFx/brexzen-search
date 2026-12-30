import type { DownloadState } from '../types/browser';

interface ArcProgressBarProps {
  completedBytes: number;
  totalBytes: number;
  state: DownloadState;
}

export function ArcProgressBar({ completedBytes, totalBytes, state }: ArcProgressBarProps) {
  const done = state === 'completed';
  const paused = state === 'paused' || state === 'pausing';
  const active = state === 'downloading' || state === 'resuming' || state === 'stalled';
  if (!done && !active && !paused) return null;

  const pct = done
    ? 100
    : totalBytes > 0
      ? Math.max(4, Math.min(100, Math.round((completedBytes / totalBytes) * 100)))
      : 35;

  return (
    <div className="arc-progress-track">
      <div
        className="arc-progress-fill"
        style={{
          width: `${pct}%`,
          background: done ? 'var(--success)' : paused ? 'var(--warn)' : 'var(--accent)',
        }}
      />
    </div>
  );
}
