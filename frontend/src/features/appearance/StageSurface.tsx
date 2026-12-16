import { Fragment, lazy, Suspense, useEffect, useRef, useState } from 'react';
import { ArrowLeft, ArrowRight, Moon, RotateCw, Search, X } from 'lucide-react';
import { AutotypeSuggestionList, getAutotypeHint } from '../../components/AutotypeSuggestions';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import {
  documentDisplayAddress,
  hostOf,
  isDocumentRoute,
  isLiveWebUrl,
  tabDisplayTitle,
} from '../../utils/browser';
import { HomeScreen } from './HomeScreen';
import type { OmniboxResult, TabItem, TabSplit } from '../../types/browser';

const BookmarksPage = lazy(() =>
  import('../bookmarks/BookmarksPage').then((m) => ({ default: m.BookmarksPage })),
);
const DownloadsPage = lazy(() =>
  import('../downloads/DownloadsPage').then((m) => ({ default: m.DownloadsPage })),
);
const ArchiveAndImportPage = lazy(() =>
  import('../extensions/ArchiveAndImportPage').then((m) => ({ default: m.ArchiveAndImportPage })),
);
const HistoryPage = lazy(() =>
  import('../history/HistoryPage').then((m) => ({ default: m.HistoryPage })),
);
const PasswordsPage = lazy(() =>
  import('../passwords/PasswordsPage').then((m) => ({ default: m.PasswordsPage })),
);
const SettingsPage = lazy(() =>
  import('../settings/SettingsPage').then((m) => ({ default: m.SettingsPage })),
);
const DocumentViewerPage = lazy(() =>
  import('../documents/DocumentViewerPage').then((m) => ({ default: m.DocumentViewerPage })),
);
const WhatsNewPage = lazy(() =>
  import('../settings/WhatsNewPage').then((m) => ({ default: m.WhatsNewPage })),
);

interface StageSurfaceProps {
  stageRef: React.RefObject<HTMLDivElement | null>;
}

function SplitPaneCard({
  tab,
  focused,
  sizePct,
  paneIndex,
  engineLabel,
}: {
  tab: TabItem;
  focused: boolean;
  sizePct: number;
  paneIndex: number;
  engineLabel: string;
}) {
  const results = useBrowserStore((s) => s.omniboxResults);
  const queryOmnibox = useBrowserStore((s) => s.queryOmnibox);
  const shortUrl = tab.url
    ? documentDisplayAddress(tab.url) ||
      (tab.url.startsWith('search://')
        ? tab.url.replace('search://', '')
        : (hostOf(tab.url) || tab.url).replace(/^www\./, ''))
    : '';
  const [editingUrl, setEditingUrl] = useState(false);
  const [urlDraft, setUrlDraft] = useState(shortUrl);
  const [emptyQuery, setEmptyQuery] = useState('');
  const [paneFocused, setPaneFocused] = useState(false);
  const [selIdx, setSelIdx] = useState(-1);
  const live = !tab.isSleeping && !tab.loadError && isLiveWebUrl(tab.url);

  useEffect(() => {
    if (!editingUrl) setUrlDraft(shortUrl);
  }, [shortUrl, editingUrl]);

  const showDrop = paneFocused && emptyQuery.trim().length > 0 && results.length > 0;
  const autotypeHint = emptyQuery.trim().length > 0 ? getAutotypeHint(emptyQuery, results) : null;

  const execSplitItem = (item: OmniboxResult) => {
    setPaneFocused(false);
    setSelIdx(-1);
    setEmptyQuery('');
    postToHost({
      type: 'navigate',
      input: item.target,
      targetTabId: tab.id,
    });
  };

  return (
    <div
      className={`split-pane-col ${focused ? 'is-focused' : ''}`}
      data-split-tab-id={tab.id}
      style={{ flex: `${sizePct} 1 0%` }}
      onClick={() => {
        if (!focused) postToHost({ type: 'select_tab', tabId: tab.id });
      }}
    >
      <div className="split-pane-header">
        <button
          className="icon-btn"
          style={{ width: 24, height: 24 }}
          title="Back"
          disabled={!tab.canGoBack}
          onClick={(e) => {
            e.stopPropagation();
            postToHost({ type: 'pane_nav', tabId: tab.id, action: 'back' });
          }}
        >
          <ArrowLeft size={13} />
        </button>
        <button
          className="icon-btn"
          style={{ width: 24, height: 24 }}
          title="Forward"
          disabled={!tab.canGoForward}
          onClick={(e) => {
            e.stopPropagation();
            postToHost({ type: 'pane_nav', tabId: tab.id, action: 'forward' });
          }}
        >
          <ArrowRight size={13} />
        </button>
        <button
          className="icon-btn"
          style={{ width: 24, height: 24 }}
          title={tab.isLoading ? 'Stop' : 'Reload'}
          onClick={(e) => {
            e.stopPropagation();
            postToHost({
              type: 'pane_nav',
              tabId: tab.id,
              action: tab.isLoading ? 'stop' : 'reload',
            });
          }}
        >
          {tab.isLoading ? <X size={13} /> : <RotateCw size={12} />}
        </button>

        <div className="split-pane-url-wrap">
          {tab.url ? (
            <Favicon url={tab.url} fallbackTitle={tab.title} size={13} />
          ) : (
            <Search size={12.5} style={{ color: 'var(--text-muted)', flexShrink: 0 }} />
          )}
          <input
            className="split-pane-url-input"
            placeholder="Search or enter URL…"
            value={urlDraft}
            onFocus={(e) => {
              setEditingUrl(true);
              setUrlDraft(tab.url || '');
              postToHost({ type: 'select_tab', tabId: tab.id });
              setTimeout(() => e.target.select(), 0);
            }}
            onBlur={() => {
              setEditingUrl(false);
              setUrlDraft(shortUrl);
            }}
            onChange={(e) => setUrlDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && urlDraft.trim()) {
                const target = urlDraft.trim();
                (e.target as HTMLInputElement).blur();
                postToHost({
                  type: 'navigate',
                  input: target,
                  targetTabId: tab.id,
                  shift: e.shiftKey,
                });
              } else if (e.key === 'Escape') {
                setUrlDraft(shortUrl);
                (e.target as HTMLInputElement).blur();
              }
            }}
          />
        </div>

        <button
          className="icon-btn close-btn"
          style={{ width: 24, height: 24 }}
          title="Close Split Pane"
          onClick={(e) => {
            e.stopPropagation();
            postToHost({ type: 'close_split_pane', tabId: tab.id });
          }}
        >
          <X size={13} />
        </button>
      </div>

      <div className="split-pane-viewport" data-split-pane={live ? tab.id : undefined}>
        {tab.loadError && (
          <div className="tab-error-banner">
            <h3>Could not load {hostOf(tab.url) || tab.url}</h3>
            <p style={{ color: 'var(--text-secondary)', maxWidth: 380 }}>{tab.loadError}</p>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', justifyContent: 'center' }}>
              <button
                className="btn btn-sm btn-primary"
                onClick={() => {
                  const q = (hostOf(tab.url) || tab.url || '').replace(/^www\./, '');
                  postToHost({ type: 'dismiss_tab_error', tabId: tab.id });
                  if (q) postToHost({ type: 'navigate', input: `? ${q}`, targetTabId: tab.id });
                }}
              >
                Search on Web
              </button>
              <button
                className="btn btn-sm"
                onClick={() => {
                  postToHost({ type: 'dismiss_tab_error', tabId: tab.id });
                  postToHost({ type: 'pane_nav', tabId: tab.id, action: 'reload' });
                }}
              >
                Try Again
              </button>
            </div>
          </div>
        )}
        {!isDocumentRoute(tab.url) && !live && !tab.isSleeping && !tab.loadError && (
          <div className="split-pane-empty-search">
            <div style={{ fontSize: 12, color: 'var(--text-muted)', fontWeight: 500, fontVariantNumeric: 'tabular-nums' }}>
              Split view · Pane {paneIndex + 1}
            </div>
            <div style={{ position: 'relative', zIndex: 30, width: 'min(440px, 92%)' }}>
              <form
                className="split-pane-search-card"
                style={{ width: '100%' }}
                onSubmit={(e) => {
                  e.preventDefault();
                  if (selIdx >= 0 && results[selIdx]) {
                    execSplitItem(results[selIdx]);
                    return;
                  }
                  if (emptyQuery.trim()) {
                    postToHost({
                      type: 'navigate',
                      input: emptyQuery.trim(),
                      targetTabId: tab.id,
                      shift: false,
                    });
                    setEmptyQuery('');
                    setPaneFocused(false);
                  }
                }}
              >
                <Search size={14} style={{ color: 'var(--text-muted)', flexShrink: 0 }} />
                <div className="autotype-input-stack" style={{ flex: 1 }}>
                  {autotypeHint && (
                    <div className="autotype-ghost-mirror split" aria-hidden="true">
                      <span style={{ color: 'transparent' }}>{emptyQuery}</span>
                      <span className="autotype-ghost-suffix">{autotypeHint.suffix}</span>
                      <span className="autotype-tab-pill">Tab</span>
                    </div>
                  )}
                  <input
                    className="home-search-input"
                    autoFocus={focused}
                    placeholder={`Search ${engineLabel}, enter URL, or >command…`}
                    value={emptyQuery}
                    onFocus={() => {
                      setPaneFocused(true);
                      if (emptyQuery.trim()) queryOmnibox(emptyQuery);
                    }}
                    onBlur={() => setTimeout(() => setPaneFocused(false), 120)}
                    onChange={(e) => {
                      setEmptyQuery(e.target.value);
                      setSelIdx(-1);
                      queryOmnibox(e.target.value);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Tab' && autotypeHint) {
                        e.preventDefault();
                        setEmptyQuery(autotypeHint.fullText);
                        queryOmnibox(autotypeHint.fullText);
                      } else if (e.key === 'ArrowDown' && showDrop) {
                        e.preventDefault();
                        setSelIdx((i) => Math.min(results.length - 1, i + 1));
                      } else if (e.key === 'ArrowUp' && showDrop) {
                        e.preventDefault();
                        setSelIdx((i) => Math.max(-1, i - 1));
                      }
                    }}
                  />
                </div>
                <span className="omnibox-row-badge">{engineLabel}</span>
              </form>
              {showDrop && (
                <div className="home-autotype-dropdown dark">
                  <AutotypeSuggestionList
                    results={results}
                    selectedIdx={selIdx}
                    onHover={setSelIdx}
                    onSelect={execSplitItem}
                    maxItems={5}
                  />
                </div>
              )}
            </div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', justifyContent: 'center' }}>
              {[
                { label: 'Google', url: 'https://www.google.com' },
                { label: 'GitHub', url: 'https://github.com' },
                { label: 'YouTube', url: 'https://www.youtube.com' },
                { label: 'Wikipedia', url: 'https://en.wikipedia.org' },
              ].map((q) => (
                <button
                  key={q.url}
                  className="home-tile-pill"
                  onClick={() =>
                    postToHost({ type: 'navigate', input: q.url, targetTabId: tab.id })
                  }
                >
                  {q.label}
                </button>
              ))}
            </div>
          </div>
        )}
        {tab.isSleeping && (
          <div className="tab-error-banner">
            <Moon size={26} />
            <h3>{tabDisplayTitle(tab)} is sleeping to save memory</h3>
            <button
              className="btn btn-primary"
              onClick={() =>
                postToHost({ type: tab.isSleeping ? 'wake_tab' : 'sleep_tab', tabId: tab.id })
              }
            >
              Wake Tab
            </button>
          </div>
        )}
        {isDocumentRoute(tab.url) && !tab.isSleeping && !tab.loadError && (
          <div style={{ position: 'absolute', inset: 0, overflow: 'hidden' }}>
            <Suspense fallback={null}>
              <DocumentViewerPage url={tab.url} tabId={tab.id} compact />
            </Suspense>
          </div>
        )}
      </div>
    </div>
  );
}

function normalizeSplitSizes(raw: number[] | undefined, count: number): number[] {
  if (count <= 0) return [];
  const equal = Array(count).fill(100 / count);
  if (!raw || raw.length !== count) {
    return equal;
  }
  const cleaned = raw.map((v) => (Number.isFinite(v) ? Math.max(0, v) : 0));
  const rawSum = cleaned.reduce((a, b) => a + b, 0);
  if (rawSum <= 0) {
    return equal;
  }
  const minPct = Math.min(18, Math.floor(80 / count));
  const clamped = cleaned.map((v) => Math.max(minPct, (v / rawSum) * 100));
  const clampedSum = clamped.reduce((a, b) => a + b, 0);
  return clamped.map((v) => (v / clampedSum) * 100);
}

function SplitViewContainer({
  split,
  tabs,
  engineLabel,
}: {
  split: TabSplit;
  tabs: TabItem[];
  engineLabel: string;
}) {
  const isVertical = split.axis === 'vertical';
  const paneTabs = split.tabIds
    .map((id) => tabs.find((t) => t.id === id))
    .filter((t): t is TabItem => Boolean(t));
  const [liveSizes, setLiveSizes] = useState<number[]>(() =>
    normalizeSplitSizes(split.sizes, paneTabs.length),
  );
  const [draggingIdx, setDraggingIdx] = useState<number | null>(null);
  const gridRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<{
    index: number;
    pointerId: number;
    startPos: number;
    totalSpan: number;
    startSizes: number[];
    lastSizes: number[];
  } | null>(null);

  const splitSizesKey = (split.sizes || []).join(',');

  useEffect(() => {
    if (!dragRef.current) {
      setLiveSizes(normalizeSplitSizes(split.sizes, paneTabs.length));
    }
  }, [split.id, splitSizesKey, paneTabs.length]);

  if (paneTabs.length === 0) return null;

  const sizes = normalizeSplitSizes(liveSizes, paneTabs.length);
  const notifyLayoutDirty = () => {
    window.dispatchEvent(new Event('brex:layout-dirty'));
  };

  const startDragDivider = (index: number, e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || !gridRef.current) return;
    e.preventDefault();
    e.stopPropagation();
    const rect = gridRef.current.getBoundingClientRect();
    const splitterSpace = Math.max(0, paneTabs.length - 1) * 8;
    const totalSpan = Math.max(160, (isVertical ? rect.height : rect.width) - splitterSpace);
    const startPos = isVertical ? e.clientY : e.clientX;
    const startSizes = [...sizes];
    dragRef.current = {
      index,
      pointerId: e.pointerId,
      startPos,
      totalSpan,
      startSizes,
      lastSizes: startSizes,
    };
    setDraggingIdx(index);
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // ignore if capture unavailable
    }
  };

  const handleDragMove = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = dragRef.current;
    if (!d || e.pointerId !== d.pointerId) return;
    const pos = isVertical ? e.clientY : e.clientX;
    const deltaPct = ((pos - d.startPos) / d.totalSpan) * 100;
    const minPct = Math.min(18, Math.floor(80 / paneTabs.length));
    const initA = d.startSizes[d.index];
    const initB = d.startSizes[d.index + 1];
    const combined = initA + initB;
    const nextA = Math.max(minPct, Math.min(combined - minPct, initA + deltaPct));
    const nextB = combined - nextA;
    const next = [...d.startSizes];
    next[d.index] = Number(nextA.toFixed(2));
    next[d.index + 1] = Number(nextB.toFixed(2));
    d.lastSizes = next;
    setLiveSizes(next);
    notifyLayoutDirty();
  };

  const handleDragEnd = (e: React.PointerEvent<HTMLDivElement>) => {
    const d = dragRef.current;
    if (!d || e.pointerId !== d.pointerId) return;
    try {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // ignore
    }
    const finalSizes = d.lastSizes;
    dragRef.current = null;
    setDraggingIdx(null);
    postToHost({
      type: 'resize_split',
      splitId: split.id,
      sizes: finalSizes.map((p) => Number((p / 100).toFixed(4))),
    });
    notifyLayoutDirty();
  };

  const resetSplitSizes = () => {
    const evenPct = Array(paneTabs.length).fill(100 / paneTabs.length);
    const evenRatios = Array(paneTabs.length).fill(Number((1 / paneTabs.length).toFixed(4)));
    setLiveSizes(evenPct);
    postToHost({ type: 'resize_split', splitId: split.id, sizes: evenRatios });
    notifyLayoutDirty();
  };

  return (
    <div ref={gridRef} className={`split-grid ${isVertical ? 'vertical' : ''}`}>
      {paneTabs.map((paneTab, idx) => (
        <Fragment key={paneTab.id}>
          <SplitPaneCard
            tab={paneTab}
            focused={(split.focusedTabId || paneTabs[0]?.id) === paneTab.id}
            sizePct={sizes[idx]}
            paneIndex={idx}
            engineLabel={engineLabel}
          />
          {idx < paneTabs.length - 1 && (
            <div
              className={`split-splitter ${draggingIdx === idx ? 'is-dragging' : ''}`}
              title="Drag to resize · Double-click to reset"
              onPointerDown={(ev) => startDragDivider(idx, ev)}
              onPointerMove={handleDragMove}
              onPointerUp={handleDragEnd}
              onPointerCancel={handleDragEnd}
              onDoubleClick={resetSplitSizes}
            />
          )}
        </Fragment>
      ))}
    </div>
  );
}

export function StageSurface({ stageRef }: StageSurfaceProps) {
  const snapshot = useBrowserStore((s) => s.snapshot);

  if (!snapshot) {
    return (
      <div className="stage" ref={stageRef}>
        <div className="home-screen home-horizon-clean">
          <div className="horizon-clean-mark">B</div>
        </div>
      </div>
    );
  }

  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const activeSplit = activeTab?.splitId
    ? snapshot.splits.find((sp) => sp.id === activeTab.splitId)
    : undefined;
  const engMap: Record<string, string> = {
    google: 'Google',
    duckDuckGo: 'DuckDuckGo',
    bing: 'Bing',
    brave: 'Brave',
    ecosia: 'Ecosia',
    kagi: 'Kagi',
    custom: 'Custom',
  };
  const engLabel = engMap[snapshot.settings.searchEngine] || 'Google';

  const renderContent = () => {
    if (!activeTab) return <HomeScreen />;

    const lowUrl = (activeTab.url || '').trim().toLowerCase();
    if (lowUrl === 'search://settings' || lowUrl.startsWith('search://settings/') || lowUrl === 'search://preferences') {
      return <SettingsPage />;
    }
    if (lowUrl === 'search://bookmarks') return <BookmarksPage />;
    if (lowUrl === 'search://history') return <HistoryPage />;
    if (lowUrl === 'search://downloads') return <DownloadsPage />;
    if (lowUrl === 'search://passwords') return <PasswordsPage />;
    if (lowUrl === 'search://archive') return <ArchiveAndImportPage mode="archive" />;
    if (lowUrl === 'search://importing' || lowUrl === 'search://import') {
      return <ArchiveAndImportPage mode="import" />;
    }
    if (lowUrl === 'search://whatsnew' || lowUrl === 'search://releasenotes') {
      return <WhatsNewPage />;
    }

    if (activeSplit && activeSplit.tabIds.length > 1) {
      return <SplitViewContainer split={activeSplit} tabs={snapshot.tabs} engineLabel={engLabel} />;
    }

    if (isDocumentRoute(activeTab.url)) {
      return <DocumentViewerPage url={activeTab.url} tabId={activeTab.id} />;
    }

    if (activeTab.isSleeping) {
      return (
        <div className="tab-error-banner">
          <Moon size={32} />
          <h3>{tabDisplayTitle(activeTab)} is sleeping</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Inactive tabs automatically suspend to free RAM.
          </p>
          <button
            className="btn btn-primary"
            onClick={() =>
              postToHost({
                type: activeTab.isSleeping ? 'wake_tab' : 'sleep_tab',
                tabId: activeTab.id,
              })
            }
          >
            Wake Tab
          </button>
        </div>
      );
    }

    if (activeTab.loadError) {
      const hostTerm = (hostOf(activeTab.url) || activeTab.url || '').replace(/^www\./, '');
      const httpFallback = activeTab.url?.startsWith('https://')
        ? activeTab.url.replace(/^https:\/\//i, 'http://')
        : null;
      return (
        <div className="tab-error-banner">
          <h3>Could not open {hostTerm || activeTab.url}</h3>
          <p style={{ color: 'var(--text-secondary)', maxWidth: 480 }}>{activeTab.loadError}</p>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', justifyContent: 'center' }}>
            {hostTerm && (
              <button
                className="btn btn-primary"
                onClick={() => {
                  postToHost({ type: 'dismiss_tab_error', tabId: activeTab.id });
                  postToHost({ type: 'navigate', input: `? ${hostTerm}` });
                }}
              >
                Search &ldquo;{hostTerm}&rdquo; on Web
              </button>
            )}
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'dismiss_tab_error', tabId: activeTab.id });
                postToHost({ type: 'trigger_command', commandId: 'view.reload' });
              }}
            >
              Try Again
            </button>
            {httpFallback && (
              <button
                className="btn"
                onClick={() => {
                  postToHost({ type: 'dismiss_tab_error', tabId: activeTab.id });
                  postToHost({ type: 'navigate', input: httpFallback });
                }}
              >
                Try HTTP
              </button>
            )}
            <button
              className="btn"
              onClick={() => postToHost({ type: 'dismiss_tab_error', tabId: activeTab.id })}
            >
              Dismiss
            </button>
          </div>
        </div>
      );
    }

    if (!isLiveWebUrl(activeTab.url)) {
      return <HomeScreen />;
    }

    return null;
  };

  return (
    <main className="stage" id="stage" ref={stageRef}>
      <Suspense fallback={null}>{renderContent()}</Suspense>
    </main>
  );
}
