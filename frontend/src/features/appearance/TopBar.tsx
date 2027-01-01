import { useEffect, useState } from 'react';
import {
  AlignLeft,
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Bookmark,
  Camera,
  Code2,
  Columns2,
  Copy,
  Download,
  Layers,
  Lock,
  Minus,
  Palette,
  PanelLeft,
  Plus,
  RotateCw,
  Search,
  Shield,
  Sparkles,
  Square,
  X,
} from 'lucide-react';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import {
  documentDisplayAddress,
  hostOf,
  isLiveWebUrl,
  isPdfDocumentOrFileUrl,
  tabDisplayTitle,
} from '../../utils/browser';

export function TopBar() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const openModal = useBrowserStore((s) => s.openModal);
  const modal = useBrowserStore((s) => s.modal);
  const [addrMenu, setAddrMenu] = useState<{ x: number; y: number } | null>(null);

  useEffect(() => {
    if (!addrMenu) return;
    const dismiss = () => setAddrMenu(null);
    window.addEventListener('click', dismiss);
    window.addEventListener('blur', dismiss);
    return () => {
      window.removeEventListener('click', dismiss);
      window.removeEventListener('blur', dismiss);
    };
  }, [addrMenu]);

  if (!snapshot) return null;

  const { settings } = snapshot;
  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const activeSpace =
    snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) || snapshot.spaces[0];
  const spaceTabs = snapshot.tabs.filter((t) => t.spaceId === snapshot.activeSpaceId);
  const activeHost = hostOf(activeTab?.url);
  const blockedCount = activeTab ? snapshot.blockedCounts?.[activeTab.id] || 0 : 0;

  const isTopTabs = settings.tabsLayout === 'top';
  const showAddr =
    isTopTabs ||
    settings.alwaysShowAddressBar ||
    isLiveWebUrl(activeTab?.url) ||
    !activeTab?.url ||
    Boolean(activeTab?.url?.startsWith('search://'));

  const flatBookmarks: Array<{ id: string; title: string; url: string }> = [];
  const collectBm = (nodes: Array<NonNullable<typeof snapshot.bookmarks>>) => {
    for (const n of nodes) {
      if (n.url) flatBookmarks.push({ id: n.id, title: n.title, url: n.url });
      if (n.children?.length) collectBm(n.children);
    }
  };
  if (snapshot.bookmarks) collectBm([snapshot.bookmarks]);
  const showBookmarksBar =
    settings.showBookmarksBar &&
    (!settings.bookmarksNewTabOnly || !isLiveWebUrl(activeTab?.url)) &&
    flatBookmarks.length > 0;

  const nextMeeting = (snapshot.meetings || [])
    .filter((m) => m.spaceId === snapshot.activeSpaceId)
    .map((m) => ({
      ...m,
      minsLeft: Math.round((new Date(m.startUtc).getTime() - Date.now()) / 60000),
    }))
    .filter((m) => m.minsLeft >= -15 && m.minsLeft <= 120)
    .sort((a, b) => a.minsLeft - b.minsLeft)[0];

  const isSecure = activeTab?.url?.startsWith('https://');
  const docAddr = documentDisplayAddress(activeTab?.url);
  const displayAddr = activeTab?.url
    ? docAddr || (isLiveWebUrl(activeTab.url) ? activeHost || activeTab.url : activeTab.url)
    : 'Search or enter website…';
  const cleanPageTitle =
    activeTab?.url &&
    isLiveWebUrl(activeTab.url) &&
    activeTab.title &&
    activeTab.title.trim() &&
    activeTab.title.trim() !== 'New Tab' &&
    activeTab.title.trim() !== activeTab.url &&
    activeTab.title.trim() !== displayAddr
      ? activeTab.title.trim()
      : '';
  const devtoolsOpenOnActive = Boolean(
    activeTab?.id && snapshot.devtoolsTabs?.includes(activeTab.id),
  );

  return (
    <>
      <header
        className="topbar"
        onMouseDown={(e) => {
          if (
            e.button === 0 &&
            (e.target as HTMLElement).closest('button, input, .page-toolbar-pill, .top-tab-pill, .addr-ctx-menu') == null
          ) {
            postToHost({ type: 'window_cmd', action: 'drag' });
          }
        }}
        onDoubleClick={(e) => {
          if (
            (e.target as HTMLElement).closest('button, input, .page-toolbar-pill, .top-tab-pill, .addr-ctx-menu') == null
          ) {
            postToHost({ type: 'window_cmd', action: 'maximize' });
          }
        }}
      >
        <div className="topbar-left">
          {!settings.hideFoldButton && (
            <button
              className="icon-btn"
              title="Toggle Sidebar (Ctrl+S)"
              onClick={() => postToHost({ type: 'toggle_sidebar_fold' })}
            >
              <PanelLeft size={15} />
            </button>
          )}
          {!settings.hideBackButton && (
            <button
              className="icon-btn"
              title="Back (Alt+Left)"
              disabled={!activeTab?.canGoBack}
              onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.back' })}
            >
              <ArrowLeft size={15} />
            </button>
          )}
          {!settings.hideForwardButton && (
            <button
              className="icon-btn"
              title="Forward (Alt+Right)"
              disabled={!activeTab?.canGoForward}
              onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.forward' })}
            >
              <ArrowRight size={15} />
            </button>
          )}
          {!settings.hideReloadButton && (
            <button
              className="icon-btn"
              title={activeTab?.isLoading ? 'Stop Loading' : 'Reload (Ctrl+R)'}
              onClick={() => {
                if (activeTab?.isLoading) {
                  postToHost({ type: 'stop_loading', tabId: activeTab.id });
                } else {
                  postToHost({ type: 'trigger_command', commandId: 'view.reload' });
                }
              }}
            >
              {activeTab?.isLoading ? <X size={14} /> : <RotateCw size={14} />}
            </button>
          )}
        </div>

        <div className="topbar-center">
          {isTopTabs && (
            <div className="top-strip-tabs">
              {spaceTabs.map((t) => (
                <div
                  key={t.id}
                  className={`top-tab-pill ${t.id === snapshot.activeTabId ? 'is-active' : ''}`}
                  onClick={() => postToHost({ type: 'select_tab', tabId: t.id, focusContent: true })}
                >
                  <Favicon url={t.url} fallbackTitle={t.title} size={13} />
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>
                    {tabDisplayTitle(t)}
                  </span>
                  <button
                    type="button"
                    className="tab-close-mini"
                    title={t.isPinned ? 'Close Active Tab (Keep Favorite)' : 'Close Tab'}
                    onClick={(e) => {
                      e.stopPropagation();
                      postToHost({ type: t.isPinned ? 'unload_pinned_tab' : 'close_tab', tabId: t.id });
                    }}
                  >
                    <X size={11} />
                  </button>
                </div>
              ))}
              <button
                className="icon-btn"
                title="New Tab"
                onClick={() => postToHost({ type: 'new_tab' })}
              >
                <Plus size={14} />
              </button>
            </div>
          )}

          {showAddr && (
            <div
              className="page-toolbar-pill"
              title="Open Location (Ctrl+L · Right-click for Copy/Paste)"
              onClick={() =>
                openModal('omnibox', {
                  prefill: activeTab?.url || '',
                  newTab: false,
                })
              }
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                setAddrMenu({ x: e.clientX, y: Math.min(48, e.clientY) });
              }}
            >
              {isSecure ? (
                <Lock size={12.5} style={{ color: 'var(--success)', flexShrink: 0 }} />
              ) : isLiveWebUrl(activeTab?.url) ? (
                <Favicon url={activeTab?.url} fallbackTitle={activeTab?.title} size={13} />
              ) : (
                <Search size={13} style={{ color: 'var(--text-muted)', flexShrink: 0 }} />
              )}

              <span className="page-toolbar-text" style={{ color: activeTab?.url ? 'var(--text-primary)' : 'var(--text-muted)' }}>
                {cleanPageTitle ? (
                  <>
                    <span className="page-toolbar-host">{displayAddr}</span>
                    <span className="page-toolbar-sep">/</span>
                    <span className="page-toolbar-title">{cleanPageTitle}</span>
                  </>
                ) : (
                  displayAddr
                )}
              </span>
              {!activeTab?.url && <kbd className="topbar-kbd">Ctrl L</kbd>}

              {activeTab?.url && (
                <button
                  type="button"
                  className="icon-btn"
                  style={{ width: 'auto', height: 22, padding: '0 4px' }}
                  title="Site Controls, Shield & Permissions"
                  onClick={(e) => {
                    e.stopPropagation();
                    openModal('sitecontrol');
                  }}
                >
                  <Shield size={13} />
                  {blockedCount > 0 && <span className="shield-count-pill">{blockedCount}</span>}
                </button>
              )}

              {(isLiveWebUrl(activeTab?.url) || isPdfDocumentOrFileUrl(activeTab?.url)) && (
                <button
                  type="button"
                  className={`icon-btn topbar-reader-btn ${activeTab?.isReaderMode ? 'is-active' : ''}`}
                  style={{ width: 22, height: 22 }}
                  title="Reader Mode (Ctrl+Shift+E)"
                  onClick={(e) => {
                    e.stopPropagation();
                    postToHost({ type: 'trigger_command', commandId: 'view.reader' });
                  }}
                >
                  <BookOpen size={13} />
                </button>
              )}

              <button
                type="button"
                className="icon-btn"
                style={{ width: 22, height: 22 }}
                title="Split View (Ctrl+Alt+N)"
                onClick={(e) => {
                  e.stopPropagation();
                  postToHost({ type: 'create_split' });
                }}
              >
                <Columns2 size={13} />
              </button>

              {activeTab?.isPinned && (
                <button
                  type="button"
                  className="icon-btn topbar-close-pinned-btn"
                  title="Close active Favorite tab (keeps Favorite pinned · Ctrl+W)"
                  onClick={(e) => {
                    e.stopPropagation();
                    postToHost({ type: 'unload_pinned_tab', tabId: activeTab.id });
                  }}
                >
                  <X size={12} />
                  <span>Close Tab</span>
                </button>
              )}
            </div>
          )}
        </div>

        <div className="topbar-right">
          {nextMeeting && (
            <button
              className="btn btn-sm"
              style={{ borderRadius: 999, fontSize: 11 }}
              title={`Open ${nextMeeting.title} Split`}
              onClick={() => postToHost({ type: 'open_meeting_split', meetingId: nextMeeting.id })}
            >
              {nextMeeting.title} · {nextMeeting.minsLeft <= 0 ? 'Now' : `${nextMeeting.minsLeft}m`}
            </button>
          )}

          <button
            className="icon-btn"
            title="Meetings & Split Layouts"
            onClick={() => openModal('meetings')}
          >
            <Columns2 size={14} />
          </button>

          <button
            className="icon-btn"
            title="Decks Studio"
            onClick={() => openModal('decks')}
          >
            <AlignLeft size={14} />
          </button>

          <button
            className={`icon-btn ${modal === 'spaces' ? 'is-active' : ''}`}
            title="Space Color & Theme Controller"
            onClick={() => openModal('spaces')}
          >
            <Palette size={14} style={{ color: activeSpace?.colourHex }} />
          </button>

          {activeTab && isLiveWebUrl(activeTab.url) && (
            <button
              type="button"
              className={`icon-btn ${modal === 'media' ? 'is-active' : ''}`}
              style={{ position: 'relative' }}
              title="Media Downloader"
              onClick={() => openModal('media')}
            >
              <Download size={14} />
              {(snapshot.detectedMedia?.length ?? 0) > 0 && (
                <span className="topbar-mini-badge">{snapshot.detectedMedia!.length}</span>
              )}
            </button>
          )}

          <button
            type="button"
            className={`icon-btn ${modal === 'capture' ? 'is-active' : ''}`}
            title="Screenshot Studio (Ctrl+Shift+X)"
            onClick={() => openModal('capture')}
          >
            <Camera size={14} />
          </button>

          {activeTab && isLiveWebUrl(activeTab.url) && (
            <button
              className={`icon-btn topbar-devtools-btn ${devtoolsOpenOnActive ? 'is-active' : ''}`}
              title="Developer Tools (F12)"
              aria-label="Developer Tools"
              onClick={() =>
                postToHost({ type: 'trigger_command', commandId: 'view.inspector' })
              }
            >
              <Code2 size={14} />
            </button>
          )}

          {settings.aiEnabled && (
            <button
              className={`topbar-ai-btn ${settings.showSidePanel ? 'is-active' : ''}`}
              title="AI Assistant (Ctrl+Shift+A)"
              onClick={() =>
                postToHost({
                  type: settings.showSidePanel ? 'close_side_panel' : 'open_side_panel',
                  url: 'ai://assistant',
                })
              }
            >
              <Sparkles size={13.5} />
              <span className="topbar-ai-label">Chat</span>
            </button>
          )}

          {!settings.hideBookmarksButton && activeTab && (
            <button
              className="icon-btn"
              title="Bookmark this page"
              onClick={() =>
                postToHost({
                  type: 'bookmark_toggle',
                  url: activeTab.url,
                  title: tabDisplayTitle(activeTab),
                })
              }
            >
              <Bookmark size={14} />
            </button>
          )}

          <button
            className="icon-btn"
            title="Switch Tabs (Ctrl+K)"
            onClick={() => openModal('switcher')}
          >
            <Layers size={14} />
          </button>

          {!settings.hideProfileButton && (() => {
            const prof = snapshot.profiles.find((p) => p.id === snapshot.activeProfileId);
            const cs = snapshot.cloudSync;
            const displayName = (settings.memberFirstName || prof?.name || 'Profile').trim();
            const initial = (displayName.charAt(0) || 'B').toUpperCase();
            return (
              <button
                className={`profile-topbar-pill ${modal === 'profiles' ? 'is-active' : ''}`}
                title="Profiles, Cloud Sync & Member ID"
                onClick={() => openModal('profiles')}
              >
                <span className="profile-topbar-avatar">{initial}</span>
                {cs?.signedIn ? (
                  <>
                    <span className="profile-topbar-name">{displayName}</span>
                    <span className="profile-topbar-sep">·</span>
                    <span className="profile-topbar-status">
                      {cs.syncing ? 'Syncing' : cs.unlocked ? 'Synced' : 'Locked'}
                    </span>
                    <span
                      className={`profile-sync-dot ${
                        cs.syncing ? 'is-syncing' : cs.unlocked ? 'is-online' : 'is-locked'
                      }`}
                    />
                  </>
                ) : (
                  <span className="profile-topbar-name">{displayName}</span>
                )}
              </button>
            );
          })()}

          <div className="window-btns">
            <button
              className="win-btn"
              title="Minimize"
              onClick={() => postToHost({ type: 'window_cmd', action: 'minimize' })}
            >
              <Minus size={13} />
            </button>
            <button
              className="win-btn"
              title={snapshot.isMaximized ? 'Restore' : 'Maximize'}
              onClick={() => postToHost({ type: 'window_cmd', action: 'maximize' })}
            >
              {snapshot.isMaximized ? <Copy size={11} /> : <Square size={11} />}
            </button>
            <button
              className="win-btn close"
              title="Close Window"
              onClick={() => postToHost({ type: 'window_cmd', action: 'close' })}
            >
              <X size={13} />
            </button>
          </div>
        </div>
      </header>

      {showBookmarksBar && (
        <div className="bookmarks-bar">
          {flatBookmarks.slice(0, 14).map((b) => (
            <button
              key={b.id}
              className="bm-bar-item"
              onClick={() => postToHost({ type: 'navigate', input: b.url })}
            >
              <Favicon url={b.url} fallbackTitle={b.title} size={12} />
              {!settings.bookmarksIconsOnly && <span>{b.title}</span>}
            </button>
          ))}
        </div>
      )}

      {addrMenu && (
        <div
          className="addr-ctx-menu"
          style={{ left: Math.min(addrMenu.x, window.innerWidth - 190), top: addrMenu.y + 4 }}
          onClick={(e) => e.stopPropagation()}
        >
          {activeTab?.url && (
            <>
              <button
                type="button"
                className="addr-ctx-item"
                onClick={() => {
                  postToHost({ type: 'copy_address_text', text: activeTab.url, clean: false });
                  setAddrMenu(null);
                }}
              >
                Copy URL
              </button>
              <button
                type="button"
                className="addr-ctx-item"
                onClick={() => {
                  postToHost({ type: 'copy_address_text', text: activeTab.url, clean: true });
                  setAddrMenu(null);
                }}
              >
                Copy Clean Link
              </button>
            </>
          )}
          <button
            type="button"
            className="addr-ctx-item"
            onClick={() => {
              postToHost({ type: 'paste_and_go' });
              setAddrMenu(null);
            }}
          >
            Paste & Go
          </button>
          <button
            type="button"
            className="addr-ctx-item"
            onClick={() => {
              openModal('omnibox', { prefill: activeTab?.url || '', newTab: false });
              setAddrMenu(null);
            }}
          >
            Edit Address (Ctrl+L)
          </button>
        </div>
      )}
    </>
  );
}
