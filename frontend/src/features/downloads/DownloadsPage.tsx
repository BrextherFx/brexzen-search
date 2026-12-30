import { ExternalLink, FolderOpen, Pause, Play, RotateCw, Trash2, X } from 'lucide-react';
import { ArcProgressBar } from '../../components/ArcProgressBar';
import { UiButton, UiEmptyState, UiPageHeader } from '../../components/ui';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import {
  downloadStateLabel,
  formatBytes,
  isDownloadInFlight,
  isDownloadPaused,
  isLiveWebUrl,
} from '../../utils/browser';

export function DownloadsPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  if (!snapshot) return null;

  return (
    <div className="internal-page">
      <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <UiPageHeader
          title="Downloads"
          count={snapshot.downloads.length}
          actions={
            <UiButton
              variant="danger"
              onClick={() => postToHost({ type: 'download_clear' })}
              icon={<Trash2 size={13} strokeWidth={1.6} />}
            >
              Clear finished
            </UiButton>
          }
        />

        <div className="card-section">
          {snapshot.downloads.length === 0 ? (
            <UiEmptyState title="No downloads yet" description="Files downloaded in Brexzen Search appear here." />
          ) : (
            snapshot.downloads.map((d) => {
              const inFlight = isDownloadInFlight(d.state);
              const paused = isDownloadPaused(d.state);
              const pct =
                d.totalBytes > 0 ? `${Math.min(100, Math.round((d.completedBytes / d.totalBytes) * 100))}%` : null;
              return (
                <div key={d.id} className="setting-row" style={{ alignItems: 'center', gap: 12 }}>
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ fontWeight: 600 }}>{d.fileName}</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      {downloadStateLabel(d.state)}
                      {pct ? ` (${pct})` : ''} · {formatBytes(d.completedBytes)}
                      {d.totalBytes > 0 ? ` / ${formatBytes(d.totalBytes)}` : ''}
                      {d.destinationPath ? ` · ${d.destinationPath}` : ''}
                    </div>
                    <ArcProgressBar
                      completedBytes={d.completedBytes}
                      totalBytes={d.totalBytes}
                      state={d.state}
                    />
                  </div>
                  <div style={{ display: 'flex', gap: 6, flexShrink: 0 }}>
                    {inFlight ? (
                      <>
                        <button
                          type="button"
                          className="btn btn-sm"
                          onClick={() =>
                            postToHost({
                              type: paused ? 'download_resume' : 'download_pause',
                              id: d.id,
                            })
                          }
                        >
                          {paused ? <Play size={12} /> : <Pause size={12} />}
                          {paused ? 'Resume' : 'Pause'}
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-danger"
                          onClick={() => postToHost({ type: 'download_cancel', id: d.id })}
                        >
                          <X size={12} /> Cancel
                        </button>
                      </>
                    ) : (
                      <>
                        {d.state === 'completed' && (
                          <>
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() => postToHost({ type: 'download_open', id: d.id })}
                            >
                              <ExternalLink size={12} /> Open
                            </button>
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() => postToHost({ type: 'download_reveal', id: d.id })}
                            >
                              <FolderOpen size={12} /> Reveal
                            </button>
                          </>
                        )}
                        {(d.state === 'cancelled' || d.state === 'failed') &&
                          isLiveWebUrl(d.sourceUrl) && (
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() => postToHost({ type: 'navigate', input: d.sourceUrl })}
                            >
                              <RotateCw size={12} /> Retry
                            </button>
                          )}
                        <button
                          type="button"
                          className="btn btn-sm"
                          title="Remove from list"
                          onClick={() => postToHost({ type: 'download_remove', id: d.id })}
                        >
                          <Trash2 size={12} /> Remove
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
