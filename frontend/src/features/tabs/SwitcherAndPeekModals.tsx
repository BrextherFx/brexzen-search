import { ExternalLink, X } from 'lucide-react';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { tabDisplayTitle } from '../../utils/browser';

export function SwitcherModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  if (!snapshot) return null;

  const order = snapshot.recentTabOrder?.length
    ? snapshot.recentTabOrder
    : snapshot.tabs.map((t) => t.id);
  const orderedTabs = order
    .map((id) => snapshot.tabs.find((t) => t.id === id))
    .filter((t): t is NonNullable<typeof t> => Boolean(t));

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>Tab Switcher</span>
          <button className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="switcher-grid">
            {orderedTabs.map((t) => (
              <div
                key={t.id}
                className={`switcher-tile ${t.id === snapshot.activeTabId ? 'is-active' : ''}`}
                onClick={() => {
                  postToHost({ type: 'select_tab', tabId: t.id, focusContent: true });
                  closeAllModals();
                }}
              >
                <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
                    <Favicon url={t.url} fallbackTitle={t.title} size={15} />
                    <span style={{ fontWeight: 600, fontSize: 12.5, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {tabDisplayTitle(t)}
                    </span>
                  </div>
                  <button
                    className="tab-close-mini"
                    onClick={(e) => {
                      e.stopPropagation();
                      postToHost({ type: 'close_tab', tabId: t.id });
                    }}
                  >
                    <X size={12} />
                  </button>
                </div>
                <div style={{ fontSize: 11, color: 'var(--text-muted)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {t.url || 'New Tab'}
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}

export function PeekModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  if (!snapshot?.peekUrl) return null;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8, minWidth: 0 }}>
            <Favicon url={snapshot.peekUrl} fallbackTitle={snapshot.peekTitle} size={15} />
            <span style={{ fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
              {snapshot.peekTitle || snapshot.peekUrl}
            </span>
          </div>
          <div style={{ display: 'flex', gap: 6 }}>
            <button
              className="btn btn-sm btn-primary"
              onClick={() => {
                postToHost({ type: 'promote_peek' });
                closeAllModals();
              }}
            >
              <ExternalLink size={12} /> Expand to Full Tab
            </button>
            <button className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body" style={{ padding: 0, height: '65vh' }}>
          {snapshot.mcpRuntime?.remoteDebugEngine ? (
            <div
              style={{
                width: '100%',
                height: '100%',
                display: 'grid',
                placeItems: 'center',
                color: 'var(--text-muted)',
                fontSize: 13,
              }}
            >
              Native Link Peek active…
            </div>
          ) : (
            <iframe
              src={snapshot.peekUrl}
              title={snapshot.peekTitle || 'Link Peek'}
              style={{ width: '100%', height: '100%', border: 'none', background: '#fff' }}
              sandbox="allow-scripts allow-same-origin allow-forms allow-popups"
            />
          )}
        </div>
      </div>
    </div>
  );
}
