import { useEffect, useState } from 'react';
import { ChevronDown, ChevronUp, Code2, Paintbrush, Sparkles, X } from 'lucide-react';
import { postToHost } from '../services/ipc';
import { useBrowserStore } from '../stores/browserStore';
import { hostOf, isLiveWebUrl } from '../utils/browser';

export function FindBar() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const findCount = useBrowserStore((s) => s.findCount);
  const findIndex = useBrowserStore((s) => s.findIndex);
  const [query, setQuery] = useState(snapshot?.findQuery || '');

  useEffect(() => {
    setQuery(snapshot?.findQuery || '');
  }, [snapshot?.findQuery]);

  if (!snapshot?.findBarOpen) return null;

  return (
    <div className="find-bar" data-win-cutout="true">
      <input
        className="find-input"
        autoFocus
        placeholder="Find in page…"
        value={query}
        onChange={(e) => {
          const val = e.target.value;
          setQuery(val);
          postToHost({ type: 'find_in_page', query: val, forward: true, reset: true });
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter') {
            postToHost({
              type: 'find_in_page',
              query,
              forward: !e.shiftKey,
              reset: false,
            });
          } else if (e.key === 'Escape') {
            postToHost({ type: 'close_find_bar' });
          }
        }}
      />
      <span style={{ fontSize: 11.5, color: 'var(--text-muted)', minWidth: 44, textAlign: 'center' }}>
        {findCount > 0 ? `${findIndex}/${findCount}` : '0/0'}
      </span>
      <button
        className="icon-btn"
        title="Previous Match"
        onClick={() => postToHost({ type: 'find_in_page', query, forward: false, reset: false })}
      >
        <ChevronUp size={14} />
      </button>
      <button
        className="icon-btn"
        title="Next Match"
        onClick={() => postToHost({ type: 'find_in_page', query, forward: true, reset: false })}
      >
        <ChevronDown size={14} />
      </button>
      <button
        className="icon-btn"
        title="Close Find"
        onClick={() => postToHost({ type: 'close_find_bar' })}
      >
        <X size={14} />
      </button>
    </div>
  );
}

export function DevAndStyleBar() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const activeTab = snapshot?.tabs?.find((t) => t.id === snapshot.activeTabId);
  const activeHost = hostOf(activeTab?.url);
  const existingStyle = snapshot?.siteStyles?.find((st) => st.host === activeHost);
  const [cssDraft, setCssDraft] = useState(existingStyle?.css || '');

  useEffect(() => {
    setCssDraft(existingStyle?.css || '');
  }, [activeHost, existingStyle?.css]);

  if (!snapshot || (!snapshot.devBarOpen && !snapshot.styleEditorOpen)) return null;

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {snapshot.devBarOpen && (
        <div className="update-banner" style={{ justifyContent: 'space-between' }}>
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
            <Code2 size={14} /> Developer Mode active · {activeHost || 'Local Page'}
          </span>
          <div style={{ display: 'flex', gap: 6 }}>
            <button
              className="btn btn-sm"
              onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.reloadOrigin' })}
            >
              Hard Reload
            </button>
            <button
              className="btn btn-sm"
              onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.style' })}
            >
              Toggle Style Editor
            </button>
            <button
              className="btn btn-sm"
              onClick={() => postToHost({ type: 'toggle_curtain' })}
            >
              {snapshot.curtainActive ? 'Finish Veil' : 'Site Veil'}
            </button>
            <button
              className="btn btn-sm"
              onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.inspector' })}
            >
              DevTools (F12)
            </button>
          </div>
        </div>
      )}

      {snapshot.styleEditorOpen && (
        <div className="card-section" style={{ padding: '10px 12px', gap: 8 }}>
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, fontWeight: 600 }}>
              <Paintbrush size={14} /> Site Style CSS · {activeHost || 'Global'}
            </span>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                className="btn btn-sm btn-primary"
                disabled={!activeHost}
                onClick={() =>
                  postToHost({
                    type: 'save_site_style',
                    host: activeHost,
                    css: cssDraft,
                    enabled: true,
                  })
                }
              >
                Apply CSS
              </button>
              <button
                className="btn btn-sm"
                onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.style' })}
              >
                Close
              </button>
            </div>
          </div>
          <textarea
            className="field-textarea"
            rows={3}
            placeholder="/* e.g. body { max-width: 900px !important; margin: 0 auto !important; } */"
            value={cssDraft}
            onChange={(e) => setCssDraft(e.target.value)}
            style={{ fontFamily: 'Consolas, monospace', fontSize: 12 }}
          />
        </div>
      )}
    </div>
  );
}

export function ToastAndHoveredBubble() {
  const snapshot = useBrowserStore((s) => s.snapshot);

  useEffect(() => {
    if (!snapshot?.transientToast) return;
    const t = setTimeout(() => postToHost({ type: 'clear_toast' }), 3400);
    return () => clearTimeout(t);
  }, [snapshot?.transientToast]);

  const activeTab = snapshot?.tabs?.find((t) => t.id === snapshot.activeTabId);
  const activeHost = hostOf(activeTab?.url);

  return (
    <>
      {snapshot?.isFullscreen && (
        <div className="fullscreen-exit-pill" data-win-cutout="true">
          <span>{activeHost || 'Brexzen Search'} — To exit full screen, press</span>
          <kbd className="kbd-pill">Esc</kbd>
        </div>
      )}
      {snapshot?.transientToast && (
        <div className="toast-banner" data-win-cutout="true" onClick={() => postToHost({ type: 'clear_toast' })}>
          {snapshot.transientToast}
        </div>
      )}
      {snapshot?.settings?.showHoveredLinkBubble &&
        snapshot?.hoveredLink &&
        !isLiveWebUrl(activeTab?.url) && (
          <div className="hovered-link-bubble" data-win-cutout="true">
            {snapshot.hoveredLink}
          </div>
        )}
    </>
  );
}

export function UpdateReadyBanner() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  if (!snapshot?.latestRelease || snapshot.updateStatus === 'up_to_date') return null;

  return (
    <div className="update-banner">
      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
        <Sparkles size={13} />
        Brexzen Search {snapshot.latestRelease.version} ({snapshot.updateStatus})
      </span>
      <div style={{ display: 'flex', gap: 6 }}>
        {snapshot.updateReadyToInstall || snapshot.updateStatus === 'available' ? (
          <button
            className="btn btn-sm btn-primary"
            onClick={() => postToHost({ type: 'install_update' })}
          >
            Update Now
          </button>
        ) : null}
        <button
          className="btn btn-sm"
          onClick={() => postToHost({ type: 'dismiss_update_banner' })}
        >
          Dismiss
        </button>
      </div>
    </div>
  );
}
