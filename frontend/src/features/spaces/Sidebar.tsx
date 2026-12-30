import { useRef, useState } from 'react';
import {
  Bookmark,
  BookmarkPlus,
  ChevronDown,
  ChevronRight,
  Contrast,
  Download,
  EyeOff,
  Folder,
  FolderPlus,
  Glasses,
  Home,
  Link2,
  MoreHorizontal,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Rss,
  Search,
  Settings,
  SkipBack,
  SkipForward,
  Sparkles,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { ArcProgressBar } from '../../components/ArcProgressBar';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { appAssetUrl, hostOf, isDownloadInFlight, isDownloadPaused, isLiveWebUrl, tabDisplayTitle } from '../../utils/browser';
import { TabRow } from '../tabs/TabRow';

export function Sidebar() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const openModal = useBrowserStore((s) => s.openModal);
  const dragTabId = useBrowserStore((s) => s.dragTabId);
  const setDragTabId = useBrowserStore((s) => s.setDragTabId);
  const setContextMenu = useBrowserStore((s) => s.setContextMenu);
  const resizerActive = useRef(false);
  const [addingFav, setAddingFav] = useState(false);
  const [favUrl, setFavUrl] = useState('');
  const [favTitle, setFavTitle] = useState('');
  const [addingFolder, setAddingFolder] = useState(false);
  const [folderNameDraft, setFolderNameDraft] = useState('');
  const [renamingGroupId, setRenamingGroupId] = useState<string | null>(null);
  const [groupNameDraft, setGroupNameDraft] = useState('');
  const [dragOverGroupId, setDragOverGroupId] = useState<string | null>(null);

  if (!snapshot) return null;

  const { settings } = snapshot;
  const activeSpace =
    snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) || snapshot.spaces[0];
  const spaceTabs = snapshot.tabs.filter((t) => t.spaceId === snapshot.activeSpaceId);
  const favTabs = spaceTabs.filter((t) => t.isPinned && !t.isPinRow && !t.pinFolderId);
  const pinRowTabs = spaceTabs.filter((t) => t.isPinned && t.isPinRow && !t.pinFolderId && !t.groupId);
  const openTabs = spaceTabs.filter((t) => !t.isPinned && !t.groupId);
  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);

  const folders = snapshot.pinFolders.filter(
    (f) => f.spaceId === snapshot.activeSpaceId && !f.parentId,
  );
  const topGroups = snapshot.tabGroups.filter(
    (g) => (!g.spaceId || g.spaceId === snapshot.activeSpaceId) && !g.parentId,
  );

  const folded = snapshot.sidebarFolded && !snapshot.sidebarRevealed;
  const iconsOnly = settings.tabsLayout === 'icons' || (snapshot.sidebarFolded && settings.foldToIconsOnly);
  const activeDl = snapshot.downloads.find((d) => isDownloadInFlight(d.state));

  const activeHost = hostOf(activeTab?.url);
  const duskDisabledForHost = activeHost
    ? (settings.duskDisabledHosts || []).some((h) => h.toLowerCase() === activeHost.toLowerCase())
    : false;
  const duskActiveHere = Boolean(settings.darkenLightPages && !snapshot.duskPaused && !duskDisabledForHost);

  const splitMap = new Map(
    (snapshot.splits || []).filter((sp) => sp.tabIds.length > 1).map((sp) => [sp.id, sp]),
  );
  const tabById = new Map(snapshot.tabs.map((t) => [t.id, t]));

  const beginSidebarResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    resizerActive.current = true;
    document.documentElement.classList.add('is-resizing');
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Best-effort capture
    }
  };

  const moveSidebarResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!resizerActive.current) return;
    const isRight = settings.tabsLayout === 'right';
    const raw = isRight ? window.innerWidth - e.clientX : e.clientX;
    const w = Math.round(Math.max(176, Math.min(440, raw)));
    document.documentElement.style.setProperty('--sidebar-w', `${w}px`);
    window.dispatchEvent(new Event('brex:layout-dirty'));
  };

  const endSidebarResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!resizerActive.current) return;
    resizerActive.current = false;
    document.documentElement.classList.remove('is-resizing');
    try {
      if (e.currentTarget.hasPointerCapture?.(e.pointerId)) {
        e.currentTarget.releasePointerCapture(e.pointerId);
      }
    } catch {
      // Ignore if detached
    }
    const isRight = settings.tabsLayout === 'right';
    const raw = isRight ? window.innerWidth - e.clientX : e.clientX;
    const w = Math.round(Math.max(176, Math.min(440, raw)));
    document.documentElement.style.setProperty('--sidebar-w', `${w}px`);
    window.dispatchEvent(new Event('brex:layout-dirty'));
    postToHost({ type: 'update_settings', patch: { sidebarWidth: w } });
  };

  if (iconsOnly) {
    return (
      <aside className="sidebar" style={{ padding: '10px 6px', alignItems: 'center' }}>
        <img src={appAssetUrl('/icon.png')} alt="Brexzen Search" style={{ width: 24, height: 24, borderRadius: 7 }} />
        <button
          className="icon-btn"
          title="Search / New Tab (Ctrl+L)"
          onClick={() => openModal('omnibox', { newTab: true })}
        >
          <Search size={15} />
        </button>
        <div className="sidebar-scroll" style={{ alignItems: 'center', width: '100%' }}>
          {spaceTabs.map((t) => (
            <button
              key={t.id}
              className={`icon-btn ${t.id === snapshot.activeTabId ? 'is-active' : ''}`}
              title={tabDisplayTitle(t)}
              onClick={() => postToHost({ type: 'select_tab', tabId: t.id, focusContent: true })}
            >
              <Favicon url={t.url} fallbackTitle={t.title} size={16} />
            </button>
          ))}
        </div>
        <button
          className="icon-btn"
          title="New Tab (Ctrl+T)"
          onClick={() => postToHost({ type: 'new_tab' })}
        >
          <Plus size={15} />
        </button>
        <button
          className="icon-btn"
          title="Profiles & Theme Dial"
          onClick={() => openModal('spaces')}
        >
          <span className="space-dot is-active" style={{ background: activeSpace?.colourHex }} />
        </button>
      </aside>
    );
  }

  const renderedSplits = new Set<string>();

  return (
    <aside
      className={`sidebar ${folded ? 'folded' : ''}`}
      onMouseLeave={() => {
        if (snapshot.sidebarFolded && snapshot.sidebarRevealed) {
          postToHost({ type: 'set_sidebar_revealed', revealed: false });
        }
      }}
      onWheel={(e) => {
        if (Math.abs(e.deltaX) > 36 && Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
          postToHost({ type: 'swipe_space', direction: e.deltaX > 0 ? 1 : -1 });
        }
      }}
    >
      {/* Top Profile / Space Switcher Pill + Link Rules + Main Menu */}
      <div
        className="sidebar-top-bar"
        onMouseDown={(e) => {
          if (e.button === 0 && (e.target as HTMLElement).closest('button') == null) {
            postToHost({ type: 'window_cmd', action: 'drag' });
          }
        }}
      >
        <button
          type="button"
          className="sb-space-pill"
          title="Switch or Customize Profile/Space"
          onClick={(e) => {
            (e.currentTarget as HTMLElement).blur();
            openModal('spaces');
          }}
        >
          <span
            style={{
              width: 10,
              height: 10,
              borderRadius: '50%',
              background: activeSpace?.colourHex || '#3b82f6',
              border: '1px solid rgba(255,255,255,0.35)',
              flexShrink: 0,
            }}
          />
          <span className="sb-space-name">{activeSpace?.name || 'Personal'}</span>
          <span className="sb-space-chev">
            <ChevronDown size={12} />
          </span>
        </button>

        <div className="sb-space-actions">
          {activeTab && isLiveWebUrl(activeTab.url) && (
            <button
              type="button"
              className="sb-space-rules-btn"
              title="Save active tab to Read Later"
              onClick={() => postToHost({ type: 'save_to_read_later' })}
            >
              <BookmarkPlus size={13} />
            </button>
          )}
          <button
            type="button"
            className="sb-space-rules-btn"
            title="New Sidebar Folder"
            onClick={() => setAddingFolder((v) => !v)}
          >
            <FolderPlus size={13} />
          </button>
          <button
            type="button"
            className="sb-space-rules-btn"
            title="Link Rules (Air Traffic Control)"
            onClick={() => openModal('linkrules')}
          >
            <Link2 size={13} />
          </button>
          <button
            type="button"
            className="sb-space-rules-btn"
            title="Menu"
            onClick={() => openModal('mainmenu')}
          >
            <MoreHorizontal size={14} />
          </button>
        </div>
      </div>

      {/* Scrollable Favorites, Folders, Groups, Open Tabs & + New Tab */}
      <div
        className="sidebar-scroll"
        onDoubleClick={(e) => {
          if (!(e.target as HTMLElement).closest('.tab-row, .folder-head, .group-head, button, input')) {
            postToHost({ type: 'new_tab' });
          }
        }}
      >
        {/* Pinned Favorite Tiles Grid or Empty Add Favorite Drop Slot */}
        <div
          onDragOver={(e) => e.preventDefault()}
          onDrop={() => {
            if (dragTabId) postToHost({ type: 'reorder_tab', tabId: dragTabId, targetSection: 'fav' });
          }}
        >
          {favTabs.length > 0 ? (
            <div className="pin-grid">
              {favTabs.map((t) => {
                const isActive = t.id === snapshot.activeTabId;
                const isAwake = !t.isSleeping && isLiveWebUrl(t.url);
                const title = tabDisplayTitle(t);
                return (
                  <div
                    key={t.id}
                    role="button"
                    tabIndex={0}
                    draggable
                    className={`pin-square ${isActive ? 'is-active' : ''} ${isAwake ? 'is-awake' : ''}`}
                    title={`${title}${isAwake ? ' · Active (Ctrl+W to close tab)' : ''} · Right-click for options`}
                    onDragStart={(e) => {
                      setDragTabId(t.id);
                      e.dataTransfer.setData('text/plain', t.id);
                    }}
                    onDragEnd={() => setDragTabId(null)}
                    onClick={() => postToHost({ type: 'select_tab', tabId: t.id, focusContent: true })}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        postToHost({ type: 'select_tab', tabId: t.id, focusContent: true });
                      }
                    }}
                    onAuxClick={(e) => {
                      if (e.button === 1) {
                        e.preventDefault();
                        e.stopPropagation();
                        postToHost({ type: 'unload_pinned_tab', tabId: t.id });
                      }
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      e.stopPropagation();
                      setContextMenu({ tabId: t.id, x: e.clientX, y: e.clientY });
                    }}
                  >
                    <Favicon url={t.url} fallbackTitle={t.title} size={17} />
                    {isAwake && <span className="pin-square-live-dot" title="Active in memory" />}
                    <button
                      type="button"
                      className="pin-square-remove"
                      title={`Remove ${title} from Favorites`}
                      aria-label={`Remove ${title} from Favorites`}
                      onClick={(e) => {
                        e.stopPropagation();
                        postToHost({ type: 'close_tab', tabId: t.id });
                      }}
                    >
                      <X size={10} />
                    </button>
                  </div>
                );
              })}
              {favTabs.length < 12 && (
                <button
                  type="button"
                  className="pin-add-tile"
                  title="Add Favorite Box"
                  onClick={() => {
                    const live = activeTab && isLiveWebUrl(activeTab.url) ? activeTab.url : '';
                    setFavUrl(live);
                    setFavTitle(live ? tabDisplayTitle(activeTab!) : '');
                    setAddingFav((v) => !v);
                  }}
                >
                  <Plus size={14} />
                </button>
              )}
            </div>
          ) : (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
              <button
                type="button"
                className="empty-fav-zone"
                title="Add Favorite Box or drag any tab here"
                onClick={() => {
                  const live = activeTab && isLiveWebUrl(activeTab.url) ? activeTab.url : '';
                  setFavUrl(live);
                  setFavTitle(live ? tabDisplayTitle(activeTab!) : '');
                  setAddingFav((v) => !v);
                }}
              >
                <Plus size={13} />
                <span>Add Favorite</span>
              </button>
              {folders.length === 0 && pinRowTabs.length === 0 && (
                <button
                  type="button"
                  className="empty-fav-zone"
                  style={{ height: 26, fontSize: 11, opacity: 0.85 }}
                  title="Populate Demo Favorites, Read Later & Folder Groups"
                  onClick={() => postToHost({ type: 'load_demo_workspace' })}
                >
                  <Sparkles size={11.5} />
                  <span>Load Demo Workspace</span>
                </button>
              )}
            </div>
          )}

          {addingFolder && (
            <form
              style={{
                display: 'flex',
                gap: 5,
                padding: 6,
                marginBottom: 6,
                borderRadius: 10,
                background: 'var(--surface-elevated)',
                border: '1px solid var(--border-subtle)',
              }}
              onSubmit={(e) => {
                e.preventDefault();
                const name = folderNameDraft.trim() || 'Read Later';
                postToHost({ type: 'create_pin_folder', name });
                setFolderNameDraft('');
                setAddingFolder(false);
              }}
            >
              <input
                className="field-input"
                autoFocus
                placeholder="Folder name (e.g. Read Later)…"
                value={folderNameDraft}
                onChange={(e) => setFolderNameDraft(e.target.value)}
              />
              <button type="submit" className="btn btn-sm btn-primary">
                Add
              </button>
            </form>
          )}

          {addingFav && (
            <form
              style={{
                display: 'flex',
                flexDirection: 'column',
                gap: 5,
                padding: 8,
                marginBottom: 6,
                borderRadius: 10,
                background: 'var(--surface-elevated)',
                border: '1px solid var(--border-subtle)',
              }}
              onSubmit={(e) => {
                e.preventDefault();
                if (favUrl.trim()) {
                  postToHost({
                    type: 'add_favorite_tile',
                    url: favUrl.trim(),
                    title: favTitle.trim(),
                  });
                  setAddingFav(false);
                  setFavUrl('');
                  setFavTitle('');
                }
              }}
            >
              <input
                className="field-input"
                autoFocus
                placeholder="https://mail.google.com"
                value={favUrl}
                onChange={(e) => setFavUrl(e.target.value)}
              />
              <input
                className="field-input"
                placeholder="Label (optional)"
                value={favTitle}
                onChange={(e) => setFavTitle(e.target.value)}
              />
              <div style={{ display: 'flex', gap: 5, justifyContent: 'flex-end' }}>
                <button type="button" className="btn btn-sm" onClick={() => setAddingFav(false)}>
                  Cancel
                </button>
                <button type="submit" className="btn btn-sm btn-primary">
                  Add
                </button>
              </div>
            </form>
          )}
        </div>

        {/* Pin Folders & RSS Feeds */}
        {folders.map((folder) => {
          const folderTabs = spaceTabs.filter((t) => t.pinFolderId === folder.id);
          return (
            <div key={folder.id}>
              <div
                className="folder-head"
                onClick={() => postToHost({ type: 'toggle_pin_folder', folderId: folder.id })}
              >
                {folder.collapsed ? <ChevronRight size={13} /> : <ChevronDown size={13} />}
                {folder.feedUrl ? <Rss size={13} /> : <Folder size={13} />}
                <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                  {folder.name}
                </span>
                <span style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>
                  {folderTabs.length + folder.items.length}
                </span>
                {folder.feedUrl && (
                  <button
                    className="tab-close-mini"
                    title="Refresh Live RSS Feed"
                    onClick={(e) => {
                      e.stopPropagation();
                      postToHost({ type: 'refresh_live_folder', folderId: folder.id });
                    }}
                  >
                    <RefreshCw size={11} />
                  </button>
                )}
                <button
                  type="button"
                  className="tab-close-mini"
                  title="Remove Folder"
                  onClick={(e) => {
                    e.stopPropagation();
                    postToHost({ type: 'delete_pin_folder', folderId: folder.id });
                  }}
                >
                  <X size={11} />
                </button>
              </div>
              {!folder.collapsed && (
                <div className="folder-children">
                  {folderTabs.map((t) => (
                    <TabRow
                      key={t.id}
                      tab={t}
                      isActive={t.id === snapshot.activeTabId}
                      roomy={settings.roomyTabs}
                      showProgress={settings.showReadingProgress}
                    />
                  ))}
                  {folder.items.map((item) => (
                    <div
                      key={item.id}
                      className="tab-row"
                      onClick={() => postToHost({ type: 'navigate', input: item.link, newTab: true })}
                    >
                      <Rss size={12} style={{ color: 'var(--accent)', flexShrink: 0 }} />
                      <span className="tab-row-title">{item.title}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          );
        })}

        {/* Pinned Row Cards */}
        {pinRowTabs.length > 0 && (
          <div
            onDragOver={(e) => e.preventDefault()}
            onDrop={() => {
              if (dragTabId) postToHost({ type: 'reorder_tab', tabId: dragTabId, targetSection: 'pin' });
            }}
          >
            {pinRowTabs.map((t) => (
              <TabRow
                key={t.id}
                tab={t}
                isActive={t.id === snapshot.activeTabId}
                roomy={settings.roomyTabs}
                showProgress={settings.showReadingProgress}
                doubleClickRename
              />
            ))}
          </div>
        )}

        {(favTabs.length > 0 || pinRowTabs.length > 0 || folders.length > 0 || topGroups.length > 0) && (
          <div className="sidebar-divider" />
        )}

        {/* Smart Link Rule Suggestion */}
        {snapshot.suggestedLinkRule && (
          <div className="sugg-rule-bar">
            <span>
              Always open <b>{snapshot.suggestedLinkRule.site ?? snapshot.suggestedLinkRule.host}</b> in{' '}
              <b>{snapshot.suggestedLinkRule.spaceName}</b>?
            </span>
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                className="btn btn-sm btn-primary"
                onClick={() => postToHost({ type: 'accept_rule_suggestion' })}
              >
                Route
              </button>
              <button
                className="tab-close-mini"
                onClick={() => postToHost({ type: 'dismiss_rule_suggestion' })}
              >
                <X size={11} />
              </button>
            </div>
          </div>
        )}

        {/* Clean Minimal Tab Groups */}
        {topGroups.map((grp) => {
          const groupTabs = spaceTabs.filter((t) => t.groupId === grp.id);
          const childGroups = snapshot.tabGroups.filter((cg) => cg.parentId === grp.id);
          const isRenaming = renamingGroupId === grp.id;
          return (
            <div
              key={grp.id}
              className={`group-card ${dragOverGroupId === grp.id ? 'is-drag-over' : ''}`}
              data-group-id={grp.id}
              onDragOver={(e) => {
                e.preventDefault();
                if (dragOverGroupId !== grp.id) setDragOverGroupId(grp.id);
              }}
              onDragLeave={() => {
                if (dragOverGroupId === grp.id) setDragOverGroupId(null);
              }}
              onDrop={() => {
                setDragOverGroupId(null);
                if (dragTabId) {
                  postToHost({ type: 'move_tab_to_group', tabId: dragTabId, groupId: grp.id });
                }
              }}
            >
              <div
                className="group-head"
                onClick={() => {
                  if (!isRenaming) postToHost({ type: 'toggle_group', groupId: grp.id });
                }}
              >
                {isRenaming ? (
                  <input
                    className="group-rename-input"
                    autoFocus
                    value={groupNameDraft}
                    onClick={(e) => e.stopPropagation()}
                    onChange={(e) => setGroupNameDraft(e.target.value)}
                    onBlur={() => {
                      const trimmed = groupNameDraft.trim();
                      if (trimmed && trimmed !== grp.name) {
                        postToHost({ type: 'rename_group', groupId: grp.id, name: trimmed });
                      }
                      setRenamingGroupId(null);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter') {
                        const trimmed = groupNameDraft.trim();
                        if (trimmed && trimmed !== grp.name) {
                          postToHost({ type: 'rename_group', groupId: grp.id, name: trimmed });
                        }
                        setRenamingGroupId(null);
                      } else if (e.key === 'Escape') {
                        setRenamingGroupId(null);
                      }
                    }}
                  />
                ) : (
                  <span
                    className="group-title"
                    title="Double-click to rename group"
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      setGroupNameDraft(grp.name);
                      setRenamingGroupId(grp.id);
                    }}
                  >
                    {grp.name}
                  </span>
                )}
                <span className="group-chevron">
                  {grp.collapsed ? <ChevronRight size={13} /> : <ChevronDown size={13} />}
                </span>
                <div className="group-hover-actions">
                  <button
                    type="button"
                    className="tab-close-mini"
                    title="New tab in group"
                    onClick={(e) => {
                      e.stopPropagation();
                      postToHost({ type: 'new_tab_in_group', groupId: grp.id });
                    }}
                  >
                    <Plus size={11} />
                  </button>
                  <button
                    type="button"
                    className="tab-close-mini"
                    title="Ungroup / Remove Group"
                    onClick={(e) => {
                      e.stopPropagation();
                      postToHost({ type: 'delete_group', groupId: grp.id });
                    }}
                  >
                    <X size={11} />
                  </button>
                </div>
              </div>
              {!grp.collapsed && (
                <div className="group-body">
                  {groupTabs.map((t) => (
                    <TabRow
                      key={t.id}
                      tab={t}
                      isActive={t.id === snapshot.activeTabId}
                      roomy={settings.roomyTabs}
                      showProgress={settings.showReadingProgress}
                      doubleClickRename
                    />
                  ))}
                  {childGroups.map((cg) => {
                    const cgTabs = spaceTabs.filter((t) => t.groupId === cg.id);
                    return (
                      <div key={cg.id} className="group-subcard">
                        <div
                          className="group-head"
                          onClick={() => postToHost({ type: 'toggle_group', groupId: cg.id })}
                        >
                          <span className="group-title">{cg.name}</span>
                          <span className="group-chevron">
                            {cg.collapsed ? <ChevronRight size={12} /> : <ChevronDown size={12} />}
                          </span>
                        </div>
                        {!cg.collapsed && (
                          <div className="group-body">
                            {cgTabs.map((t) => (
                              <TabRow
                                key={t.id}
                                tab={t}
                                isActive={t.id === snapshot.activeTabId}
                                roomy={settings.roomyTabs}
                              />
                            ))}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}

        {/* Open (Ungrouped) Tabs + Combined Split Tab Pills */}
        <div
          onDragOver={(e) => e.preventDefault()}
          onDrop={() => {
            if (dragTabId) postToHost({ type: 'reorder_tab', tabId: dragTabId, targetSection: 'open' });
          }}
        >
          {openTabs.map((t, idx) => {
            const sp = t.splitId ? splitMap.get(t.splitId) : undefined;
            if (sp) {
              if (renderedSplits.has(sp.id)) return null;
              renderedSplits.add(sp.id);
              const halves = sp.tabIds
                .map((pid) => tabById.get(pid))
                .filter((x): x is NonNullable<typeof x> => Boolean(x));
              if (halves.length > 1) {
                return (
                  <div key={sp.id} className="split-tab-pill">
                    {halves.map((pt) => (
                      <div
                        key={pt.id}
                        className={`split-tab-half ${pt.id === snapshot.activeTabId ? 'is-active' : ''}`}
                        title={pt.url || tabDisplayTitle(pt)}
                        onClick={() => postToHost({ type: 'select_tab', tabId: pt.id, focusContent: true })}
                      >
                        <Favicon url={pt.url} fallbackTitle={pt.title} size={13} />
                        <span className="tab-row-title">{tabDisplayTitle(pt)}</span>
                        <button
                          className="tab-close-mini"
                          title="Close Split Pane"
                          onClick={(e) => {
                            e.stopPropagation();
                            postToHost({ type: 'close_split_pane', tabId: pt.id });
                          }}
                        >
                          <X size={11} />
                        </button>
                      </div>
                    ))}
                  </div>
                );
              }
            }
            return (
              <TabRow
                key={t.id}
                tab={t}
                isActive={t.id === snapshot.activeTabId}
                roomy={settings.roomyTabs}
                showProgress={settings.showReadingProgress}
                shortcutNumber={settings.showTabShortcutNumbers ? idx + 1 : null}
                doubleClickRename
              />
            );
          })}
        </div>

        {/* + New Tab & Auto-Organize Tabs */}
        <div className="new-tab-row-wrap">
          <button
            type="button"
            className="new-tab-row"
            onClick={(e) => {
              (e.currentTarget as HTMLElement).blur();
              postToHost({ type: 'new_tab' });
            }}
          >
            <Plus size={14} />
            <span>New Tab</span>
          </button>
          <button
            type="button"
            className="icon-btn"
            style={{ width: 26, height: 26 }}
            title="Auto-Organize Tabs"
            onClick={() => postToHost({ type: 'auto_organize_tabs' })}
          >
            <Sparkles size={13} />
          </button>
        </div>
      </div>

      {/* Centered Mini Media Control Pill above Sidebar Footer */}
      {settings.showSidebarPlayer && snapshot.mediaPlayer && (
        <div
          className="sidebar-media-pill"
          onContextMenu={(e) => {
            e.preventDefault();
            postToHost({
              type: 'media_control',
              tabId: snapshot.mediaPlayer!.tabId,
              action: 'dismiss',
            });
          }}
        >
          <button
            type="button"
            className="media-pill-btn media-pill-fav"
            title={`Switch to ${snapshot.mediaPlayer.title || snapshot.mediaPlayer.url}`}
            onClick={() =>
              postToHost({
                type: 'media_control',
                tabId: snapshot.mediaPlayer!.tabId,
                action: 'focus',
              })
            }
          >
            <Favicon url={snapshot.mediaPlayer.url} fallbackTitle={snapshot.mediaPlayer.title} size={16} />
          </button>
          <button
            type="button"
            className="media-pill-btn media-pill-sec"
            title="Rewind 10s / Previous"
            onClick={() =>
              postToHost({
                type: 'media_control',
                tabId: snapshot.mediaPlayer!.tabId,
                action: 'prev',
              })
            }
          >
            <SkipBack size={13} />
          </button>
          <button
            type="button"
            className="media-pill-btn"
            title={snapshot.mediaPlayer.isPlaying ? 'Pause' : 'Play'}
            onClick={(e) => {
              (e.currentTarget as HTMLElement).blur();
              postToHost({
                type: 'media_control',
                tabId: snapshot.mediaPlayer!.tabId,
                action: 'toggle',
              });
            }}
          >
            {snapshot.mediaPlayer.isPlaying ? <Pause size={14} /> : <Play size={14} />}
          </button>
          <button
            type="button"
            className="media-pill-btn media-pill-sec"
            title="Forward 10s / Next"
            onClick={() =>
              postToHost({
                type: 'media_control',
                tabId: snapshot.mediaPlayer!.tabId,
                action: 'next',
              })
            }
          >
            <SkipForward size={13} />
          </button>
          <button
            type="button"
            className="media-pill-btn"
            title={snapshot.mediaPlayer.isMuted ? 'Unmute' : 'Mute'}
            onClick={() =>
              postToHost({
                type: 'media_control',
                tabId: snapshot.mediaPlayer!.tabId,
                action: 'mute',
              })
            }
          >
            {snapshot.mediaPlayer.isMuted ? <VolumeX size={13} /> : <Volume2 size={13} />}
          </button>
        </div>
      )}

      {/* Download progress mini track */}
      {activeDl && (
        <div
          className="sidebar-dl-track"
          style={{ padding: '5px 10px', cursor: 'pointer' }}
          onClick={() => openModal('downloads')}
        >
          <div style={{ fontSize: 11, color: 'var(--text-secondary)', display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, marginBottom: 4 }}>
            <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', flex: 1, minWidth: 0 }}>
              {activeDl.fileName}
            </span>
            <div style={{ display: 'inline-flex', alignItems: 'center', gap: 2, flexShrink: 0 }}>
              <button
                type="button"
                className="icon-btn"
                style={{ width: 20, height: 20 }}
                title={isDownloadPaused(activeDl.state) ? 'Resume download' : 'Pause download'}
                aria-label={isDownloadPaused(activeDl.state) ? 'Resume download' : 'Pause download'}
                onClick={(e) => {
                  e.stopPropagation();
                  postToHost({
                    type: isDownloadPaused(activeDl.state) ? 'download_resume' : 'download_pause',
                    id: activeDl.id,
                  });
                }}
              >
                {isDownloadPaused(activeDl.state) ? <Play size={11} /> : <Pause size={11} />}
              </button>
              <button
                type="button"
                className="icon-btn"
                style={{ width: 20, height: 20 }}
                title="Cancel download"
                aria-label="Cancel download"
                onClick={(e) => {
                  e.stopPropagation();
                  postToHost({ type: 'download_cancel', id: activeDl.id });
                }}
              >
                <X size={11} />
              </button>
            </div>
          </div>
          <ArcProgressBar
            completedBytes={activeDl.completedBytes}
            totalBytes={activeDl.totalBytes}
            state={activeDl.state}
          />
        </div>
      )}

      {/* Sidebar Footer: Quick Nav + Glowing Space Dots + Tools */}
      <div className="sidebar-footer">
        {settings.sidebarFooterHomeBookmarks && (
          <div className="footer-quick-nav">
            <button
              type="button"
              className={`icon-btn ${activeTab && !activeTab.url ? 'active' : ''}`}
              title="Home"
              onClick={() =>
                postToHost({ type: 'navigate', input: '', newTab: false, targetTabId: activeTab?.id })
              }
            >
              <Home size={13.5} />
            </button>
            <button
              type="button"
              className={`icon-btn ${activeTab?.url === 'search://bookmarks' ? 'active' : ''}`}
              title="Bookmarks"
              onClick={() => postToHost({ type: 'navigate', input: 'search://bookmarks', newTab: false })}
            >
              <Bookmark size={13.5} />
            </button>
          </div>
        )}

        <div className="space-dots">
          <div className="space-dots-scroll">
            {snapshot.spaces.map((sp) => (
              <button
                key={sp.id}
                className={`space-dot ${sp.id === snapshot.activeSpaceId ? 'is-active' : ''}`}
                style={{ background: sp.colourHex }}
                title={`${sp.name} (Right-click to edit)`}
                onClick={() => postToHost({ type: 'select_space', spaceId: sp.id })}
                onContextMenu={(e) => {
                  e.preventDefault();
                  openModal('spaces');
                }}
                onDragOver={(e) => e.preventDefault()}
                onDrop={() => {
                  if (dragTabId) postToHost({ type: 'move_tab_to_space', tabId: dragTabId, spaceId: sp.id });
                }}
              />
            ))}
          </div>
          <button
            type="button"
            className="icon-btn"
            style={{ width: 20, height: 20 }}
            title="Space Options / New Space"
            onClick={() => openModal('spaces')}
          >
            <Plus size={12.5} />
          </button>
        </div>

        <div className="footer-tools">
          {(settings.alwaysShowDownloadsButton || snapshot.downloads.length > 0) && (
            <button
              type="button"
              className={`icon-btn ${activeDl ? 'active' : ''}`}
              title="Downloads"
              onClick={() => {
                if (settings.downloadsOpening === 'tab') {
                  postToHost({ type: 'navigate', input: 'search://downloads', newTab: true });
                } else {
                  openModal('downloads');
                }
              }}
            >
              <Download size={13.5} />
            </button>
          )}
          <button
            type="button"
            className={`icon-btn ${activeTab?.isReaderMode ? 'is-active' : ''}`}
            title="Toggle Reader Mode (Ctrl+Shift+E)"
            onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.reader' })}
          >
            <Glasses size={14} />
          </button>
          <button
            type="button"
            className={`icon-btn ${duskActiveHere ? 'active' : ''}`}
            title="Toggle Dusk Darkening (Ctrl+Shift+D)"
            onClick={() => postToHost({ type: 'trigger_command', commandId: 'view.dusk' })}
          >
            <Contrast size={13.5} />
          </button>
          {settings.aiEnabled && (
            <button
              type="button"
              className={`icon-btn ${settings.showSidePanel ? 'active' : ''}`}
              title="AI Assistant (Ctrl+Shift+A)"
              onClick={() =>
                postToHost({
                  type: settings.showSidePanel ? 'close_side_panel' : 'open_side_panel',
                  url: 'ai://assistant',
                })
              }
            >
              <Sparkles size={13.5} />
            </button>
          )}
          <button
            type="button"
            className="icon-btn"
            title="New Private Tab (Ctrl+Shift+N)"
            onClick={() => postToHost({ type: 'new_tab', private: true })}
          >
            <EyeOff size={13.5} />
          </button>
          <button
            type="button"
            className="icon-btn"
            title="Settings (Ctrl+,)"
            onClick={() => postToHost({ type: 'trigger_command', commandId: 'app.settings' })}
          >
            <Settings size={13.5} />
          </button>
        </div>
      </div>

      <div
        className="sidebar-resizer"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize Sidebar"
        onPointerDown={beginSidebarResize}
        onPointerMove={moveSidebarResize}
        onPointerUp={endSidebarResize}
        onPointerCancel={endSidebarResize}
      />
    </aside>
  );
}
