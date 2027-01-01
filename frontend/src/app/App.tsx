import { lazy, Suspense, useEffect, useRef } from 'react';
import {
  DevAndStyleBar,
  FindBar,
  ToastAndHoveredBubble,
  UpdateReadyBanner,
} from '../components/FloatingOverlays';
import { ResizeHandles } from '../components/ResizeHandles';
import { AiSidePanel } from '../features/ai/AiSidePanel';
import { DevToolsDockPanel } from '../features/appearance/DevToolsDockPanel';
import { StageSurface } from '../features/appearance/StageSurface';
import { TopBar } from '../features/appearance/TopBar';
import { Sidebar } from '../features/spaces/Sidebar';
import { OmniboxModal } from '../features/tabs/OmniboxModal';
import { TabContextMenu } from '../features/tabs/TabContextMenu';
import { useLayoutGeometrySync } from '../hooks/useLayoutGeometrySync';
import { attachHostBridge, postToHost } from '../services/ipc';
import { useBrowserStore } from '../stores/browserStore';
import { isLauncherMode, isLiveWebUrl } from '../utils/browser';

const DecksStudioModal = lazy(() =>
  import('../features/decks/DecksStudioModal').then((m) => ({ default: m.DecksStudioModal })),
);
const MeetingsModal = lazy(() =>
  import('../features/meetings/MeetingsModal').then((m) => ({ default: m.MeetingsModal })),
);
const SpacesDialModal = lazy(() =>
  import('../features/spaces/SpacesDialModal').then((m) => ({ default: m.SpacesDialModal })),
);
const WelcomeModal = lazy(() =>
  import('../features/settings/WelcomeModal').then((m) => ({ default: m.WelcomeModal })),
);
const PeekModal = lazy(() =>
  import('../features/tabs/SwitcherAndPeekModals').then((m) => ({ default: m.PeekModal })),
);
const SwitcherModal = lazy(() =>
  import('../features/tabs/SwitcherAndPeekModals').then((m) => ({ default: m.SwitcherModal })),
);
const ConsentModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.ConsentModal })),
);
const DownloadsPopoverModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.DownloadsPopoverModal })),
);
const LinkRulesModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.LinkRulesModal })),
);
const MainMenuModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.MainMenuModal })),
);
const ProfilesModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.ProfilesModal })),
);
const QuitConfirmModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.QuitConfirmModal })),
);
const SiteControlModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.SiteControlModal })),
);
const ThemesModal = lazy(() =>
  import('../features/extensions/SecondaryModals').then((m) => ({ default: m.ThemesModal })),
);
const ScreenshotModal = lazy(() =>
  import('../features/tools/CaptureMediaModals').then((m) => ({ default: m.ScreenshotModal })),
);
const MediaDownloaderModal = lazy(() =>
  import('../features/tools/CaptureMediaModals').then((m) => ({ default: m.MediaDownloaderModal })),
);

export function App() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const modal = useBrowserStore((s) => s.modal);
  const applyHostMessage = useBrowserStore((s) => s.applyHostMessage);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const openModal = useBrowserStore((s) => s.openModal);

  const stageRef = useRef<HTMLDivElement | null>(null);
  const launcher = isLauncherMode();

  useEffect(() => {
    const detach = attachHostBridge(applyHostMessage);
    postToHost({ type: 'ui_ready' });
    return detach;
  }, [applyHostMessage]);

  // Apply native glass look & OKLab Space wash tokens to <html> only when visual tokens change
  const s = snapshot?.settings;
  const resolvedWash = snapshot?.resolvedWash;
  useEffect(() => {
    if (!s) return;
    const isDark =
      s.look === 'dark' ||
      (s.look === 'system' && window.matchMedia?.('(prefers-color-scheme: dark)').matches !== false);
    const docEl = document.documentElement;
    docEl.dataset.look = isDark ? 'dark' : 'light';
    docEl.classList.toggle('reduce-motion', Boolean(s.reduceAnimations));
    docEl.classList.toggle('perf-low-memory', s.performanceProfile === 'lowMemory');

    const wash = resolvedWash || { startHex: '#151b26', endHex: '#0d1118', opacity: 0.94 };
    const clearAmt = Math.max(0, Math.min(1, Number(s.glassClear ?? 0.35)));
    const effOp = s.glassEnabled ? Math.max(0.22, Number(wash.opacity) * (1 - clearAmt * 0.62)) : 1.0;

    const rs = docEl.style;
    rs.setProperty('--wash-a', wash.startHex);
    rs.setProperty('--wash-b', wash.endHex);
    rs.setProperty('--wash-op', String(effOp));
    rs.setProperty('--sidebar-w', `${Math.max(176, Math.min(440, s.sidebarWidth || 232))}px`);
    rs.setProperty('--devtools-w', `${Math.max(260, Math.min(880, s.devtoolsWidth || 460))}px`);
    rs.setProperty('--sidepanel-w', `${Math.max(260, Math.min(540, s.sidePanelWidth || 340))}px`);
  }, [
    s?.look,
    s?.reduceAnimations,
    s?.performanceProfile,
    s?.glassEnabled,
    s?.glassClear,
    s?.sidebarWidth,
    s?.devtoolsWidth,
    s?.sidePanelWidth,
    resolvedWash?.startHex,
    resolvedWash?.endHex,
    resolvedWash?.opacity,
  ]);

  // Global keyboard shortcuts inside chrome shell
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (modal) {
          e.preventDefault();
          closeAllModals();
        } else if (snapshot?.findBarOpen) {
          e.preventDefault();
          postToHost({ type: 'close_find_bar' });
        }
        return;
      }

      if (e.code === 'Space' && !modal) {
        const tag = (document.activeElement as HTMLElement | null)?.tagName;
        const isEditable =
          tag === 'INPUT' ||
          tag === 'TEXTAREA' ||
          tag === 'SELECT' ||
          (document.activeElement as HTMLElement | null)?.isContentEditable;
        if (!isEditable) {
          e.preventDefault();
          postToHost({ type: 'space_play_pause' });
        }
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [modal, snapshot?.findBarOpen, closeAllModals]);

  useEffect(() => {
    if (launcher && modal !== 'omnibox') {
      openModal('omnibox', { newTab: true });
    }
  }, [launcher, modal, openModal]);

  useLayoutGeometrySync(snapshot, modal, stageRef);

  const renderModal = () => {
    switch (modal) {
      case 'omnibox':
        return <OmniboxModal />;
      case 'switcher':
        return <SwitcherModal />;
      case 'spaces':
        return <SpacesDialModal />;
      case 'meetings':
        return <MeetingsModal />;
      case 'decks':
        return <DecksStudioModal />;
      case 'themes':
        return <ThemesModal />;
      case 'profiles':
        return <ProfilesModal />;
      case 'linkrules':
        return <LinkRulesModal />;
      case 'sitecontrol':
        return <SiteControlModal />;
      case 'downloads':
        return <DownloadsPopoverModal />;
      case 'peek':
        return <PeekModal />;
      case 'welcome':
        return <WelcomeModal />;
      case 'consent':
        return <ConsentModal />;
      case 'quit':
        return <QuitConfirmModal />;
      case 'mainmenu':
        return <MainMenuModal />;
      case 'capture':
        return <ScreenshotModal />;
      case 'media':
        return <MediaDownloaderModal />;
      default:
        return null;
    }
  };

  if (launcher) {
    return (
      <>
        <OmniboxModal />
      </>
    );
  }

  const sets = snapshot?.settings;
  const layoutClass =
    sets?.tabsLayout === 'right'
      ? 'layout-right'
      : sets?.tabsLayout === 'top'
        ? 'layout-top'
        : sets?.tabsLayout === 'icons'
          ? 'layout-icons'
          : 'layout-left';
  const cardMode = Boolean(sets?.pageAsCard && (!snapshot?.isFullscreen || sets?.keepCardInFullScreen));
  const folded = Boolean(snapshot?.sidebarFolded && !snapshot?.sidebarRevealed);
  const activeTab = snapshot?.tabs?.find((t) => t.id === snapshot.activeTabId);
  const showDockedDevTools = Boolean(
    activeTab &&
      !activeTab.isSleeping &&
      !activeTab.loadError &&
      isLiveWebUrl(activeTab.url) &&
      snapshot?.devtoolsTabs?.includes(activeTab.id),
  );

  return (
    <>
      <div id="space-wash" />
      <div
        className="glass-grain"
        style={{ opacity: sets?.glassEnabled ? Number(sets.glassGrain ?? 0.06) : 0 }}
      />
      <ResizeHandles />

      {folded && (
        <div
          className={`edge-reveal-zone ${sets?.tabsLayout === 'right' ? 'right' : ''}`}
          onMouseEnter={() => postToHost({ type: 'set_sidebar_revealed', revealed: true })}
        />
      )}

      <div
        className={[
          'app-shell',
          layoutClass,
          sets?.liquidGlassTab ? 'liquid-glass-tabs' : '',
          sets?.highContrastTabText ? 'high-contrast-tabs' : '',
        ]
          .filter(Boolean)
          .join(' ')}
      >
        <Sidebar />

        <div className={`workspace-col ${!cardMode ? 'edge-to-edge' : ''}`}>
          <TopBar />
          <UpdateReadyBanner />
          <DevAndStyleBar />
          <div className="main-body-row">
            <StageSurface stageRef={stageRef} />
            {showDockedDevTools && activeTab && (
              <DevToolsDockPanel tabId={activeTab.id} />
            )}
            <AiSidePanel />
          </div>
        </div>
      </div>

      <FindBar />
      <TabContextMenu />
      <ToastAndHoveredBubble />
      <Suspense fallback={null}>{renderModal()}</Suspense>
    </>
  );
}
