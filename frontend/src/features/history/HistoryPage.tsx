import { useState } from 'react';
import { Trash2 } from 'lucide-react';
import { Favicon } from '../../components/Favicon';
import { UiButton, UiEmptyState, UiPageHeader, UiSearchInput } from '../../components/ui';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

export function HistoryPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const [filter, setFilter] = useState('');

  if (!snapshot) return null;
  const low = filter.trim().toLowerCase();
  const rows = snapshot.history.filter(
    (h) =>
      !low ||
      h.title.toLowerCase().includes(low) ||
      h.url.toLowerCase().includes(low),
  );

  return (
    <div className="internal-page">
      <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <UiPageHeader
          title="History"
          count={rows.length}
          actions={
            <>
              <UiSearchInput
                width={240}
                placeholder="Search history…"
                value={filter}
                onChange={setFilter}
                onClear={() => setFilter('')}
              />
              <UiButton
                variant="danger"
                onClick={() => postToHost({ type: 'history_clear' })}
                icon={<Trash2 size={13} strokeWidth={1.6} />}
              >
                Clear history
              </UiButton>
            </>
          }
        />

        <div className="card-section">
          {rows.length === 0 ? (
            <UiEmptyState title="No history entries" description="Visited sites appear here as you browse." />
          ) : (
            rows.map((h) => (
              <div key={h.url} className="setting-row">
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    gap: 10,
                    minWidth: 0,
                    flex: 1,
                    cursor: 'pointer',
                  }}
                  onClick={() => postToHost({ type: 'navigate', input: h.url })}
                >
                  <Favicon url={h.url} fallbackTitle={h.title} size={15} />
                  <div style={{ minWidth: 0 }}>
                    <div style={{ fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                      {h.title || h.url}
                    </div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)', whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                      {h.url} · {h.count} visit{h.count === 1 ? '' : 's'}
                    </div>
                  </div>
                </div>
                <button
                  className="icon-btn"
                  title="Remove from history"
                  onClick={() => postToHost({ type: 'history_delete', url: h.url })}
                >
                  <Trash2 size={13} />
                </button>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
