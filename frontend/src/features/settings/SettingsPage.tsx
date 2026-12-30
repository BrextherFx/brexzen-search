import { useEffect, useRef, useState } from 'react';
import {
  Bot,
  Check,
  Cloud,
  Compass,
  Copy,
  FolderSync,
  Globe,
  Info,
  Keyboard,
  KeyRound,
  Palette,
  Puzzle,
  RefreshCw,
  Search,
  Settings,
  Shield,
  Sliders,
  Terminal,
} from 'lucide-react';
import { UiButton, UiSearchInput } from '../../components/ui';
import { postToHost } from '../../services/ipc';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { CloudSyncPanel } from './CloudSyncPanel';
import { useBrowserStore } from '../../stores/browserStore';
import { HOME_THEME_PRESETS } from '../../utils/browser';

const AI_PROVIDER_LABELS: Record<string, string> = {
  local: 'Offline Analyzer (Built-in)',
  gemini: 'Google Gemini',
  openAi: 'OpenAI',
  anthropic: 'Anthropic Claude',
  openRouter: 'OpenRouter',
  ollama: 'Ollama',
  lmStudio: 'LM Studio',
};

const SECTIONS = [
  { id: 'general', label: 'General', icon: Settings, keywords: 'default browser updates downloads sync wizard import member id pass role name' },
  { id: 'appearance', label: 'Appearance', icon: Palette, keywords: 'theme dark light accent backdrop colors window tabs top left right icons glass sidebar home' },
  { id: 'tabs', label: 'Tabs', icon: Sliders, keywords: 'sleep archive audio pip tab strip reopen' },
  { id: 'browsing', label: 'Browsing', icon: Compass, keywords: 'links new tab url copy split view pip live feed media controls' },
  { id: 'spaces', label: 'Spaces & Pins', icon: Globe, keywords: 'workspace spaces pins favorite tiles' },
  { id: 'sync', label: 'Cloud Sync', icon: Cloud, keywords: 'aws sync cloud backup recovery save code passphrase e2ee' },
  { id: 'security', label: 'Passwords', icon: KeyRound, keywords: 'vault password autofill biometric lock agents' },
  { id: 'privacy', label: 'Privacy', icon: Shield, keywords: 'adblock tracker shield telemetry proxy https cache cookies' },
  { id: 'extensions', label: 'Extensions', icon: Puzzle, keywords: 'extensions crx site veil reader boost inspect devtools' },
  { id: 'shortcuts', label: 'Keyboard & Mouse', icon: Keyboard, keywords: 'shortcuts hotkeys omnibox keybindings' },
  { id: 'search', label: 'Search & Autotype', icon: Search, keywords: 'search engine google bing duckduckgo suggestions autotype inline keywords' },
  { id: 'ai', label: 'AI Assistant', icon: Bot, keywords: 'ai assistant gemini openai local ollama api key summarize' },
  { id: 'developer', label: 'Developer & MCP', icon: Terminal, keywords: 'mcp server remote debugging cdp devtools webkit inspector claude cursor agent stdio http' },
  { id: 'about', label: 'About', icon: Info, keywords: 'version chromium cef engine rust build credits update' },
];

function engineDisplayName(engine?: string): string {
  switch (engine) {
    case 'webview2':
      return 'WebView2';
    case 'webkitgtk':
      return 'WebKitGTK';
    default:
      return 'Chromium CEF';
  }
}

function SettingToggle({
  label,
  hint,
  value,
  settingKey,
}: {
  label: string;
  hint?: string;
  value: boolean;
  settingKey: string;
}) {
  return (
    <div className="setting-row">
      <div style={{ minWidth: 0 }}>
        <div style={{ fontWeight: 500, fontSize: 13 }}>{label}</div>
        {hint && <div style={{ fontSize: 11.5, color: 'var(--text-muted)', marginTop: 1 }}>{hint}</div>}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={value}
        aria-label={label}
        className={`switch-btn ${value ? 'is-on' : ''}`}
        onClick={() => postToHost({ type: 'update_settings', patch: { [settingKey]: !value } })}
      >
        <span className="switch-thumb" />
      </button>
    </div>
  );
}

function SettingSelect({
  label,
  hint,
  value,
  settingKey,
  options,
}: {
  label: string;
  hint?: string;
  value: string;
  settingKey: string;
  options: Array<{ value: string; label: string }>;
}) {
  return (
    <div className="setting-row">
      <div style={{ minWidth: 0 }}>
        <div style={{ fontWeight: 500, fontSize: 13 }}>{label}</div>
        {hint && <div style={{ fontSize: 11.5, color: 'var(--text-muted)', marginTop: 1 }}>{hint}</div>}
      </div>
      <select
        className="field-select"
        style={{ width: 196 }}
        value={value}
        onChange={(e) =>
          postToHost({ type: 'update_settings', patch: { [settingKey]: e.target.value } })
        }
      >
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </div>
  );
}

function SettingRange({
  label,
  value,
  min,
  max,
  step,
  settingKey,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  settingKey: string;
}) {
  return (
    <div className="setting-row">
      <div>
        <div style={{ fontWeight: 500, fontSize: 13 }}>{label}</div>
        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>{value.toFixed(2)}</div>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        style={{ width: 184 }}
        onChange={(e) =>
          postToHost({
            type: 'update_settings',
            patch: { [settingKey]: parseFloat(e.target.value) },
          })
        }
      />
    </div>
  );
}

function TabsLayoutThumb({
  mode,
  label,
  active,
  onSelect,
}: {
  mode: 'top' | 'left' | 'right' | 'icons';
  label: string;
  active: boolean;
  onSelect: () => void;
}) {
  const barStyle = {
    background: 'rgba(255,255,255,0.16)',
    borderRadius: 3,
  };
  const canvasStyle = {
    flex: 1,
    background: 'rgba(255,255,255,0.06)',
    borderRadius: 4,
    padding: 5,
    display: 'flex',
    flexDirection: 'column' as const,
    gap: 3,
  };
  const lines = (
    <>
      <div style={{ width: '48%', height: 3, borderRadius: 2, background: 'rgba(255,255,255,0.22)' }} />
      <div style={{ width: '80%', height: 2, borderRadius: 2, background: 'rgba(255,255,255,0.12)' }} />
      <div style={{ width: '65%', height: 2, borderRadius: 2, background: 'rgba(255,255,255,0.1)' }} />
    </>
  );

  return (
    <button
      type="button"
      className={`layout-thumb-btn ${active ? 'is-active' : ''}`}
      onClick={onSelect}
    >
      <div
        className="layout-thumb-frame"
        style={{
          flexDirection: mode === 'top' ? 'column' : mode === 'right' ? 'row-reverse' : 'row',
        }}
      >
        {mode === 'top' ? (
          <div style={{ ...barStyle, height: 8, width: '100%' }} />
        ) : (
          <div
            style={{
              ...barStyle,
              width: mode === 'icons' ? 9 : 18,
              height: '100%',
              display: 'flex',
              flexDirection: 'column',
              gap: 3,
              padding: 3,
            }}
          >
            <div style={{ width: '100%', height: 3, borderRadius: 2, background: 'rgba(255,255,255,0.28)' }} />
            <div style={{ width: '75%', height: 3, borderRadius: 2, background: 'rgba(255,255,255,0.16)' }} />
          </div>
        )}
        <div style={canvasStyle}>{lines}</div>
      </div>
      <span>{label}</span>
    </button>
  );
}

export function SettingsPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const section = useBrowserStore((s) => s.settingsSection);
  const setSection = useBrowserStore((s) => s.setSettingsSection);
  const openModal = useBrowserStore((s) => s.openModal);

  const [kw, setKw] = useState('');
  const [kwTpl, setKwTpl] = useState('');
  const [feedName, setFeedName] = useState('');
  const [feedUrl, setFeedUrl] = useState('');
  const [aiKeyDraft, setAiKeyDraft] = useState('');
  const [extUrl, setExtUrl] = useState('');
  const [filterQ, setFilterQ] = useState('');
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [mcpPortDraft, setMcpPortDraft] = useState('');
  const [debugPortDraft, setDebugPortDraft] = useState('');
  const searchInputRef = useRef<HTMLInputElement>(null);

  const copySnippet = (id: string, text: string) => {
    void navigator.clipboard?.writeText(text);
    setCopiedId(id);
    setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1600);
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault();
        e.stopPropagation();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
      }
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, []);

  if (!snapshot) return null;
  const s = snapshot.settings;
  const activeSpace = snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) ?? snapshot.spaces[0];
  const activeSec = section === 'themes' ? 'appearance' : section;
  const qNorm = filterQ.trim().toLowerCase();
  const visibleSections = qNorm
    ? SECTIONS.filter(
        (sec) =>
          sec.label.toLowerCase().includes(qNorm) || sec.keywords.includes(qNorm),
      )
    : SECTIONS;
  const currentMeta = SECTIONS.find((x) => x.id === activeSec) || SECTIONS[0];

  return (
    <div className="internal-page settings-page-root">
      <div className="settings-shell">
        {/* Clean Left Navigation Rail */}
        <nav className="settings-nav">
          <div className="settings-sidebar-title">Settings</div>
          <UiSearchInput
            className="settings-search-wrap"
            inputClassName="settings-search-input"
            inputRef={searchInputRef}
            placeholder="Find a setting"
            kbd="Ctrl+F"
            value={filterQ}
            onChange={setFilterQ}
            onClear={() => setFilterQ('')}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                if (filterQ) setFilterQ('');
                else searchInputRef.current?.blur();
              } else if (e.key === 'Enter' && visibleSections.length > 0) {
                setSection(visibleSections[0].id);
              }
            }}
          />
          {visibleSections.map((sec) => {
            const Icon = sec.icon;
            return (
              <button
                key={sec.id}
                className={`settings-nav-btn ${activeSec === sec.id ? 'is-active' : ''}`}
                onClick={() => setSection(sec.id)}
              >
                <Icon size={15} />
                <span>{sec.label}</span>
              </button>
            );
          })}
        </nav>

        {/* Main Content Canvas */}
        <div className="settings-content">
          <div className="settings-content-inner">
            <h1 className="settings-page-heading">{currentMeta.label}</h1>

            {activeSec === 'general' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Application &amp; Updates</div>
                  <div className="card-section">
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500 }}>Default Browser Status</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          {snapshot.isDefaultBrowser
                            ? 'Brexzen Search is your default HTTPS browser.'
                            : 'Set Brexzen Search as default in Windows Settings.'}
                        </div>
                      </div>
                      <button
                        className="btn btn-sm btn-primary"
                        onClick={() => postToHost({ type: 'set_default_browser' })}
                      >
                        {snapshot.isDefaultBrowser ? 'Default Active' : 'Make Default'}
                      </button>
                    </div>

                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500 }}>
                          Brexzen Search {snapshot.version} ({engineDisplayName(snapshot.mcpRuntime?.remoteDebugEngine)})
                        </div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Status: {snapshot.updateStatus}
                          {snapshot.updateLastChecked ? ` · Last checked ${snapshot.updateLastChecked}` : ''}
                        </div>
                      </div>
                      <div style={{ display: 'flex', gap: 6 }}>
                        <button
                          className="btn btn-sm"
                          onClick={() => postToHost({ type: 'check_updates' })}
                        >
                          <RefreshCw size={12} /> Check for Updates
                        </button>
                        {snapshot.latestRelease && (
                          <button
                            className="btn btn-sm btn-primary"
                            onClick={() => postToHost({ type: 'install_update' })}
                          >
                            Install Update
                          </button>
                        )}
                      </div>
                    </div>

                    <SettingToggle
                      label="Auto-download updates in background"
                      hint="Silently fetch new releases and prompt to restart"
                      value={s.updatesAutoInstall}
                      settingKey="updatesAutoInstall"
                    />
                    <SettingToggle
                      label="Confirm before quitting"
                      hint="Show confirmation prompt when closing with active tabs"
                      value={s.confirmBeforeQuitting}
                      settingKey="confirmBeforeQuitting"
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Member Pass &amp; Setup</div>
                  <div className="card-section">
                    <div
                      className="setting-row"
                      style={{ flexWrap: 'wrap', gap: 16, alignItems: 'center' }}
                    >
                      <div style={{ flex: '1 1 220px', display: 'flex', flexDirection: 'column', gap: 8 }}>
                        <div style={{ fontWeight: 600 }}>
                          {s.memberFirstName
                            ? `${s.memberFirstName} · ${s.memberRole || 'Browser Member'}`
                            : 'No Brexzen Search Member ID minted yet'}
                        </div>
                        <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                          {s.memberFirstName
                            ? `Pass #${s.memberIdNumber || '020037'}${s.memberAge ? ` · Age ${s.memberAge}` : ''}`
                            : 'Run Setup Wizard to create your interactive 3D Member ID Card.'}
                        </div>
                        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginTop: 4 }}>
                          <UiButton variant="primary" onClick={() => openModal('welcome')}>
                            {s.memberFirstName ? 'Edit Member ID' : 'Open Setup Wizard'}
                          </UiButton>
                          <UiButton onClick={() => openModal('profiles')}>
                            Profiles &amp; ID Pass
                          </UiButton>
                        </div>
                      </div>
                      {s.memberFirstName && (
                        <div style={{ flex: '0 0 min(224px, 100%)', maxWidth: '100%' }}>
                          <BrexMemberIdCard
                            firstName={s.memberFirstName}
                            age={s.memberAge || ''}
                            role={s.memberRole || 'Browser Member'}
                            spaceName={activeSpace?.name || 'Personal'}
                            spaceHex={activeSpace?.colourHex || '#6366f1'}
                            memberIdNumber={s.memberIdNumber || '020037'}
                            compact
                            shieldEnabled={s.shieldEnabled}
                            aiEnabled={s.aiEnabled}
                          />
                        </div>
                      )}
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Setup &amp; Workspace Presets</div>
                  <div className="card-section">
                    <div className="setting-row">
                      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                        <button className="btn btn-sm btn-primary" onClick={() => openModal('welcome')}>
                          Open Setup Wizard
                        </button>
                        <button
                          className="btn btn-sm"
                          onClick={() => postToHost({ type: 'apply_arc_preset' })}
                        >
                          Apply Sidebar Preset
                        </button>
                        {snapshot.arcPresetActive && (
                          <button
                            className="btn btn-sm"
                            onClick={() => postToHost({ type: 'undo_arc_preset' })}
                          >
                            Undo Preset
                          </button>
                        )}
                        <button
                          className="btn btn-sm"
                          onClick={() => postToHost({ type: 'navigate', input: 'search://importing' })}
                        >
                          Import From Browser…
                        </button>
                      </div>
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Downloads &amp; Folder Sync</div>
                  <div className="card-section">
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500 }}>Downloads Folder</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>{s.downloadsFolder}</div>
                      </div>
                      <button
                        className="btn btn-sm"
                        onClick={() => postToHost({ type: 'choose_downloads_folder' })}
                      >
                        Choose…
                      </button>
                    </div>
                    <SettingToggle
                      label="Ask where to save each file"
                      value={s.askWhereToSave}
                      settingKey="askWhereToSave"
                    />
                    <SettingToggle
                      label="Enable Folder Sync across devices"
                      value={s.folderSyncEnabled}
                      settingKey="folderSyncEnabled"
                    />
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500 }}>Sync Folder Path</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          {s.folderSyncPath || 'Not configured'}
                        </div>
                      </div>
                      <div style={{ display: 'flex', gap: 6 }}>
                        <button
                          className="btn btn-sm"
                          onClick={() => postToHost({ type: 'choose_sync_folder' })}
                        >
                          <FolderSync size={12} /> Choose…
                        </button>
                        <button className="btn btn-sm" onClick={() => postToHost({ type: 'sync_now' })}>
                          Sync Now
                        </button>
                      </div>
                    </div>
                  </div>
                </div>
              </>
            )}

            {activeSec === 'appearance' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Window</div>
                  <div className="card-section">
                    <div className="setting-row" style={{ flexDirection: 'column', alignItems: 'stretch' }}>
                      <div>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>Tabs</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Across the top of the window, down a side as a column, or as icons only
                        </div>
                      </div>
                      <div className="layout-thumb-grid">
                        <TabsLayoutThumb
                          mode="top"
                          label="Top"
                          active={s.tabsLayout === 'top'}
                          onSelect={() => postToHost({ type: 'update_settings', patch: { tabsLayout: 'top' } })}
                        />
                        <TabsLayoutThumb
                          mode="left"
                          label="Left"
                          active={s.tabsLayout === 'left'}
                          onSelect={() => postToHost({ type: 'update_settings', patch: { tabsLayout: 'left' } })}
                        />
                        <TabsLayoutThumb
                          mode="right"
                          label="Right"
                          active={s.tabsLayout === 'right'}
                          onSelect={() => postToHost({ type: 'update_settings', patch: { tabsLayout: 'right' } })}
                        />
                        <TabsLayoutThumb
                          mode="icons"
                          label="Icons only"
                          active={s.tabsLayout === 'icons'}
                          onSelect={() => postToHost({ type: 'update_settings', patch: { tabsLayout: 'icons' } })}
                        />
                      </div>
                    </div>

                    <SettingSelect
                      label="Theme Look"
                      hint="Follow Windows light/dark appearance or force one mode"
                      value={s.look}
                      settingKey="look"
                      options={[
                        { value: 'system', label: 'Follow Windows' },
                        { value: 'dark', label: 'Dark' },
                        { value: 'light', label: 'Light' },
                      ]}
                    />
                    <SettingToggle
                      label="Always show the address bar"
                      hint="The page's full address, ready to type in"
                      value={s.alwaysShowAddressBar}
                      settingKey="alwaysShowAddressBar"
                    />
                    <SettingToggle
                      label="Glass"
                      hint="What is behind the window shows through the tabs and the frame, blurred"
                      value={s.glassEnabled}
                      settingKey="glassEnabled"
                    />
                    <SettingSelect
                      label="Glass Surface Style"
                      value={s.glassStyle}
                      settingKey="glassStyle"
                      options={[
                        { value: 'frosted', label: 'Frosted Acrylic' },
                        { value: 'liquid', label: 'Liquid Glass' },
                      ]}
                    />
                    <SettingRange
                      label="Glass Clarity"
                      value={s.glassClear}
                      min={0}
                      max={0.9}
                      step={0.05}
                      settingKey="glassClear"
                    />
                    <SettingRange
                      label="Glass Grain"
                      value={s.glassGrain}
                      min={0}
                      max={0.25}
                      step={0.01}
                      settingKey="glassGrain"
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Frame &amp; Wallpapers</div>
                  <div className="card-section">
                    <SettingToggle
                      label="Show page inside rounded card frame"
                      hint="Inset the active web canvas with a subtle rounded bezel"
                      value={s.pageAsCard}
                      settingKey="pageAsCard"
                    />
                    <SettingToggle
                      label="Liquid glass active tab highlight"
                      value={s.liquidGlassTab}
                      settingKey="liquidGlassTab"
                    />
                    <SettingToggle
                      label="Show bookmarks bar"
                      value={s.showBookmarksBar}
                      settingKey="showBookmarksBar"
                    />
                    <SettingToggle
                      label="Show sidebar media player pill"
                      value={s.showSidebarPlayer}
                      settingKey="showSidebarPlayer"
                    />
                    <SettingToggle
                      label="Reduce animations"
                      value={s.reduceAnimations}
                      settingKey="reduceAnimations"
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">New Tab &amp; Horizon Themes</div>
                  <div className="card-section" style={{ padding: 14, gap: 12 }}>
                    <div
                      style={{
                        display: 'grid',
                        gridTemplateColumns: 'repeat(auto-fill, minmax(140px, 1fr))',
                        gap: 8,
                      }}
                    >
                      {HOME_THEME_PRESETS.map((th) => {
                        const isLightSwatch = th.id === 'orbitalZenith' || th.id === 'orbitalTerracotta';
                        return (
                        <button
                          key={th.id}
                          className="btn"
                          style={{
                            height: 64,
                            background: th.preview,
                            color: isLightSwatch ? '#0f172a' : '#fff',
                            borderColor:
                              s.homeTheme === th.id
                                ? 'var(--accent)'
                                : isLightSwatch
                                  ? 'rgba(15,23,42,0.18)'
                                  : 'rgba(255,255,255,0.14)',
                            borderWidth: s.homeTheme === th.id ? 2 : 1,
                          }}
                          onClick={() =>
                            postToHost({ type: 'update_settings', patch: { homeTheme: th.id } })
                          }
                        >
                          {th.label}
                        </button>
                        );
                      })}
                    </div>
                    <SettingToggle
                      label="Show quick site pills on New Tab"
                      value={s.showHomeSiteTiles}
                      settingKey="showHomeSiteTiles"
                    />
                    <SettingToggle
                      label="Show bookmarks strip on New Tab"
                      value={s.showHomeBookmarksGrid}
                      settingKey="showHomeBookmarksGrid"
                    />
                  </div>
                </div>
              </>
            )}

            {activeSec === 'tabs' && (
              <div className="settings-group">
                <div className="settings-group-label">Tab Behavior &amp; Memory Saver</div>
                <div className="card-section">
                  <SettingToggle
                    label="New tab opens floating search omnibox"
                    hint="Keep the active webpage visible behind the floating popup"
                    value={s.newTabOpensOmnibox}
                    settingKey="newTabOpensOmnibox"
                  />
                  <SettingToggle
                    label="Floating search leaves live background visible"
                    value={!s.fieldHidesPage}
                    settingKey="fieldHidesPage"
                  />
                  <SettingToggle
                    label="Split view opens live search in new pane"
                    value={s.splitOpensSearch}
                    settingKey="splitOpensSearch"
                  />
                  <SettingToggle
                    label="Sleep idle background tabs automatically"
                    value={s.sleepIdleTabs}
                    settingKey="sleepIdleTabs"
                  />
                  <SettingSelect
                    label="Performance & Memory Mode"
                    value={String(s.performanceProfile || 'balanced')}
                    settingKey="performanceProfile"
                    options={[
                      { value: 'lowMemory', label: 'Memory Saver (Max 5 live tabs, 32 MB cache)' },
                      { value: 'balanced', label: 'Balanced (Max 10 live tabs, auto-suspend)' },
                      { value: 'maxSpeed', label: 'Maximum Speed (Max 20 live tabs, 128 MB cache)' },
                    ]}
                  />
                  <SettingSelect
                    label="Tab Sleep Delay"
                    value={s.sleepPace}
                    settingKey="sleepPace"
                    options={[
                      { value: 'never', label: 'Never' },
                      { value: 'sooner', label: 'Sooner (10m)' },
                      { value: 'normal', label: 'Normal (30m / 15m battery)' },
                      { value: 'later', label: 'Later (2h)' },
                    ]}
                  />
                  <SettingSelect
                    label="Auto-archive inactive tabs after"
                    value={s.autoCloseTabsAfter}
                    settingKey="autoCloseTabsAfter"
                    options={[
                      { value: 'never', label: 'Never' },
                      { value: 'halfDay', label: '12 Hours' },
                      { value: 'day', label: '24 Hours' },
                      { value: 'week', label: '7 Days' },
                    ]}
                  />
                  <SettingToggle
                    label="Show Ctrl+1..8 shortcut numbers on tabs"
                    value={s.showTabShortcutNumbers}
                    settingKey="showTabShortcutNumbers"
                  />
                  <SettingToggle
                    label="Show reading progress indicator"
                    value={s.showReadingProgress}
                    settingKey="showReadingProgress"
                  />
                </div>
              </div>
            )}

            {activeSec === 'browsing' && (
              <div className="settings-group">
                <div className="settings-group-label">Web Experience, Video &amp; Dusk</div>
                <div className="card-section">
                  <SettingToggle
                    label="Enable Dusk darkening on bright websites"
                    value={s.darkenLightPages}
                    settingKey="darkenLightPages"
                  />
                  <SettingToggle
                    label="Space & Arrow keys control active web videos"
                    value={s.spaceAndArrowsControlVideos}
                    settingKey="spaceAndArrowsControlVideos"
                  />
                  <SettingToggle
                    label="Automatic Picture-in-Picture during meetings"
                    value={s.meetPictureInPicture}
                    settingKey="meetPictureInPicture"
                  />
                  <SettingToggle
                    label="Enable Link Peek (Shift+Click previews page in modal)"
                    value={s.peekLinks}
                    settingKey="peekLinks"
                  />
                  <SettingToggle
                    label="Show hovered URL bubble in bottom corner"
                    value={s.showHoveredLinkBubble}
                    settingKey="showHoveredLinkBubble"
                  />
                  <SettingToggle
                    label="Enable custom Site Styles CSS"
                    value={s.enableSiteStyles}
                    settingKey="enableSiteStyles"
                  />
                  <SettingSelect
                    label="Preferred Translate Language"
                    value={s.translateTargetLanguage}
                    settingKey="translateTargetLanguage"
                    options={[
                      { value: 'en', label: 'English' },
                      { value: 'es', label: 'Spanish' },
                      { value: 'fr', label: 'French' },
                      { value: 'de', label: 'German' },
                      { value: 'ja', label: 'Japanese' },
                      { value: 'hi', label: 'Hindi' },
                    ]}
                  />
                </div>
              </div>
            )}

            {activeSec === 'spaces' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Spaces &amp; Link Routing</div>
                  <div className="card-section">
                    <SettingToggle
                      label="Ctrl+1..8 switches active Spaces"
                      value={s.commandNumbersSwitchSpaces}
                      settingKey="commandNumbersSwitchSpaces"
                    />
                    <SettingToggle
                      label="Enable automatic URL routing rules across Spaces"
                      value={s.sendLinksToSpaceEnabled}
                      settingKey="sendLinksToSpaceEnabled"
                    />
                    <div className="setting-row">
                      <div style={{ display: 'flex', gap: 8 }}>
                        <button className="btn btn-sm btn-primary" onClick={() => openModal('spaces')}>
                          Open OKLab Theme Dial
                        </button>
                        <button className="btn btn-sm" onClick={() => openModal('linkrules')}>
                          Configure Link Rules
                        </button>
                      </div>
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Live RSS Pin Folders</div>
                  <div className="card-section" style={{ padding: 14, gap: 10 }}>
                    <div style={{ display: 'grid', gridTemplateColumns: '1fr 2fr auto', gap: 8 }}>
                      <input
                        className="field-input"
                        placeholder="Folder title (e.g. Tech News)"
                        value={feedName}
                        onChange={(e) => setFeedName(e.target.value)}
                      />
                      <input
                        className="field-input"
                        placeholder="https://example.com/feed.xml"
                        value={feedUrl}
                        onChange={(e) => setFeedUrl(e.target.value)}
                      />
                      <button
                        className="btn btn-sm btn-primary"
                        onClick={() => {
                          if (feedUrl.trim()) {
                            postToHost({
                              type: 'add_live_folder',
                              name: feedName.trim() || 'Live Folder',
                              feedUrl: feedUrl.trim(),
                            });
                            setFeedName('');
                            setFeedUrl('');
                          }
                        }}
                      >
                        Add Feed
                      </button>
                    </div>
                  </div>
                </div>
              </>
            )}

            {activeSec === 'sync' && <CloudSyncPanel />}

            {activeSec === 'privacy' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Shield &amp; Network Proxy</div>
                  <div className="card-section">
                    <SettingToggle
                      label="Brexzen Shield (block ad/tracker domains)"
                      value={s.shieldEnabled}
                      settingKey="shieldEnabled"
                    />
                    <SettingToggle
                      label="Strip click trackers (fbclid, gclid, msclkid)"
                      value={s.removeClickTrackers}
                      settingKey="removeClickTrackers"
                    />
                    <SettingToggle
                      label="Send Global Privacy Control (Sec-GPC: 1)"
                      value={s.sendGlobalPrivacyControl}
                      settingKey="sendGlobalPrivacyControl"
                    />
                    <SettingToggle
                      label="Upgrade HTTP URLs to HTTPS-First"
                      value={s.tryHttpsFirst}
                      settingKey="tryHttpsFirst"
                    />
                    <SettingToggle
                      label="Block insecure mixed HTTP content on HTTPS pages"
                      value={s.blockMixedContent ?? true}
                      settingKey="blockMixedContent"
                    />
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>Clipboard auto-clear timeout</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Clears copied passwords automatically after delay
                        </div>
                      </div>
                      <select
                        className="field-select"
                        style={{ width: 145 }}
                        value={String(s.clipboardAutoClearSecs ?? 30)}
                        onChange={(e) =>
                          postToHost({
                            type: 'update_settings',
                            patch: { clipboardAutoClearSecs: parseInt(e.target.value, 10) },
                          })
                        }
                      >
                        <option value="15">15 seconds</option>
                        <option value="30">30 seconds</option>
                        <option value="60">60 seconds</option>
                        <option value="0">Never</option>
                      </select>
                    </div>
                    <SettingSelect
                      label="Proxy Mode"
                      value={s.proxy?.mode || 'system'}
                      settingKey="proxy"
                      options={[
                        { value: 'system', label: 'Use Windows System Proxy' },
                        { value: 'none', label: 'Direct Connection (No Proxy)' },
                      ]}
                    />
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Site Permissions</div>
                  <div className="card-section">
                    {snapshot.sitePermissions.length === 0 ? (
                      <div className="setting-row" style={{ color: 'var(--text-muted)' }}>
                        No custom site permissions recorded yet.
                      </div>
                    ) : (
                      snapshot.sitePermissions.map((perm) => (
                        <div key={perm.origin} className="setting-row">
                          <span>{perm.origin}</span>
                          <select
                            className="field-select"
                            style={{ width: 130 }}
                            value={perm.notifications}
                            onChange={(e) =>
                              postToHost({
                                type: 'update_permission',
                                origin: perm.origin,
                                permission: 'notifications',
                                choice: e.target.value,
                              })
                            }
                          >
                            <option value="ask">Ask</option>
                            <option value="allow">Allow</option>
                            <option value="block">Block</option>
                          </select>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </>
            )}

            {activeSec === 'security' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Passwords &amp; Windows Hello</div>
                  <div className="card-section">
                    <SettingToggle
                      label="Offer to save passwords into DPAPI vault"
                      value={s.offerToSavePasswords}
                      settingKey="offerToSavePasswords"
                    />
                    <SettingToggle
                      label="Require Windows Hello before revealing passwords"
                      value={s.askWindowsHelloBeforeFilling}
                      settingKey="askWindowsHelloBeforeFilling"
                    />
                    <SettingToggle
                      label="Enable Passkeys / WebAuthn"
                      value={s.passkeysEnabled}
                      settingKey="passkeysEnabled"
                    />
                    <SettingToggle
                      label="Allow signed coding agents via local Named Pipe"
                      value={s.codingAgentsEnabled}
                      settingKey="codingAgentsEnabled"
                    />
                    <div className="setting-row">
                      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                        <button
                          className="btn btn-sm btn-primary"
                          onClick={() => postToHost({ type: 'navigate', input: 'search://passwords' })}
                        >
                          Open Passwords Vault
                        </button>
                        <button
                          className="btn btn-sm"
                          onClick={() => setSection('sync')}
                        >
                          Configure AWS Cloud Sync &amp; Save Code
                        </button>
                      </div>
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Trusted Agents</div>
                  <div className="card-section">
                    {snapshot.trustedAgents.length === 0 ? (
                      <div className="setting-row" style={{ color: 'var(--text-muted)' }}>
                        No external coding agents have paired yet.
                      </div>
                    ) : (
                      snapshot.trustedAgents.map((ag) => (
                        <div key={ag.executablePath} className="setting-row">
                          <div>
                            <div style={{ fontWeight: 500 }}>{ag.clientName}</div>
                            <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                              {ag.executablePath}
                            </div>
                          </div>
                          <button
                            className="btn btn-sm btn-danger"
                            onClick={() =>
                              postToHost({ type: 'revoke_agent', executablePath: ag.executablePath })
                            }
                          >
                            Revoke
                          </button>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </>
            )}

            {activeSec === 'ai' && (
              <div className="settings-group">
                <div className="settings-group-label">AI Provider, Model &amp; Encrypted Vault</div>
                <div className="card-section">
                  <SettingToggle
                    label="Enable Brexzen AI Assistant"
                    hint="Show AI Assistant toggle in Sidebar and Top Bar to chat with any webpage"
                    value={s.aiEnabled}
                    settingKey="aiEnabled"
                  />
                  <SettingSelect
                    label="Active AI Provider"
                    value={s.aiProvider}
                    settingKey="aiProvider"
                    options={[
                      { value: 'local', label: 'Offline Analyzer (Built-in)' },
                      { value: 'gemini', label: 'Google Gemini' },
                      { value: 'openAi', label: 'OpenAI' },
                      { value: 'anthropic', label: 'Anthropic Claude' },
                      { value: 'openRouter', label: 'OpenRouter' },
                      { value: 'ollama', label: 'Ollama' },
                      { value: 'lmStudio', label: 'LM Studio' },
                    ]}
                  />
                  <div className="setting-row" style={{ gap: 12, flexWrap: 'wrap' }}>
                    <div style={{ minWidth: 160, flex: '0 0 auto' }}>
                      <div style={{ fontWeight: 500 }}>Model Override</div>
                      <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                        Leave blank for default model
                      </div>
                    </div>
                    <input
                      className="field-input"
                      style={{ flex: '1 1 260px', minWidth: 220 }}
                      placeholder="gemini-2.5-flash, gpt-4o-mini"
                      value={
                        s.aiSelectedModels?.[s.aiProvider] ||
                        s.aiSelectedModels?.[s.aiProvider.charAt(0).toUpperCase() + s.aiProvider.slice(1)] ||
                        ''
                      }
                      onChange={(e) =>
                        postToHost({
                          type: 'set_ai_model',
                          provider: s.aiProvider,
                          model: e.target.value,
                        })
                      }
                    />
                  </div>
                  {(s.aiProvider === 'local' || s.aiProvider === 'ollama' || s.aiProvider === 'lmStudio') && (
                    <div className="setting-row" style={{ gap: 8 }}>
                      <div style={{ minWidth: 130 }}>
                        <div style={{ fontWeight: 500 }}>Local Server URL</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Used by Local AI server
                        </div>
                      </div>
                      <input
                        className="field-input"
                        placeholder="http://127.0.0.1:8090/v1/"
                        value={s.localAiServerUrl || ''}
                        onChange={(e) =>
                          postToHost({
                            type: 'update_settings',
                            patch: { localAiServerUrl: e.target.value },
                          })
                        }
                      />
                    </div>
                  )}
                  <div className="setting-row" style={{ flexDirection: 'column', alignItems: 'stretch', gap: 8 }}>
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                      <div>
                        <div style={{ fontWeight: 500 }}>
                          API Key ({AI_PROVIDER_LABELS[s.aiProvider] || s.aiProvider})
                        </div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Stored encrypted in Windows DPAPI vault (never sent to shell telemetry)
                        </div>
                      </div>
                      <span
                        style={{
                          fontSize: 11.5,
                          fontWeight: 600,
                          whiteSpace: 'nowrap',
                          color: snapshot.aiKeysConfigured?.[s.aiProvider]
                            ? 'var(--success)'
                            : 'var(--text-muted)',
                        }}
                      >
                        {snapshot.aiKeysConfigured?.[s.aiProvider]
                          ? 'Saved in Vault ✓'
                          : s.aiProvider === 'local' || s.aiProvider === 'ollama' || s.aiProvider === 'lmStudio'
                            ? 'Optional for Local'
                            : 'No key saved'}
                      </span>
                    </div>
                    <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                      <input
                        type="password"
                        className="field-input"
                        placeholder={
                          snapshot.aiKeysConfigured?.[s.aiProvider]
                            ? '•••••••••••• (Paste new key to replace)'
                            : `Paste API key for ${s.aiProvider}…`
                        }
                        value={aiKeyDraft}
                        onChange={(e) => setAiKeyDraft(e.target.value)}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter' && aiKeyDraft.trim()) {
                            e.preventDefault();
                            postToHost({
                              type: 'save_ai_key',
                              provider: s.aiProvider,
                              apiKey: aiKeyDraft.trim(),
                            });
                            setAiKeyDraft('');
                          }
                        }}
                      />
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        disabled={!aiKeyDraft.trim()}
                        onClick={() => {
                          if (aiKeyDraft.trim()) {
                            postToHost({
                              type: 'save_ai_key',
                              provider: s.aiProvider,
                              apiKey: aiKeyDraft.trim(),
                            });
                            setAiKeyDraft('');
                          }
                        }}
                      >
                        Save Key
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() =>
                          postToHost({ type: 'test_ai_connection', provider: s.aiProvider })
                        }
                      >
                        Test
                      </button>
                      {snapshot.aiKeysConfigured?.[s.aiProvider] && (
                        <button
                          type="button"
                          className="btn btn-sm btn-danger"
                          onClick={() =>
                            postToHost({ type: 'remove_ai_key', provider: s.aiProvider })
                          }
                        >
                          Clear
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="setting-row">
                    <div>
                      <div style={{ fontWeight: 500 }}>Open AI Side Panel</div>
                      <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                        Chat about your active tab or summarize articles
                      </div>
                    </div>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        postToHost({ type: 'open_side_panel', url: 'ai://assistant' })
                      }
                    >
                      Open Assistant
                    </button>
                  </div>
                </div>
              </div>
            )}

            {activeSec === 'extensions' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">Extensions</div>
                  <div className="card-section" style={{ padding: 14, gap: 10 }}>
                    <div style={{ display: 'flex', gap: 8 }}>
                      <input
                        className="field-input"
                        placeholder="Chrome Web Store URL or Extension ID…"
                        value={extUrl}
                        onChange={(e) => setExtUrl(e.target.value)}
                      />
                      <button
                        className="btn btn-sm btn-primary"
                        onClick={() => {
                          if (extUrl.trim()) {
                            postToHost({ type: 'install_extension_store', urlOrId: extUrl.trim() });
                            setExtUrl('');
                          }
                        }}
                      >
                        Install
                      </button>
                      <button
                        className="btn btn-sm"
                        onClick={() => postToHost({ type: 'load_unpacked_extension' })}
                      >
                        Load Unpacked…
                      </button>
                    </div>

                    {snapshot.extensions.length === 0 ? (
                      <div style={{ color: 'var(--text-muted)', padding: '6px 0' }}>
                        No extensions installed yet.
                      </div>
                    ) : (
                      snapshot.extensions.map((ext) => (
                        <div key={ext.id} className="setting-row">
                          <div>
                            <div style={{ fontWeight: 500 }}>
                              {ext.name} <span style={{ color: 'var(--text-muted)' }}>v{ext.version}</span>
                            </div>
                            <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                              {ext.description}
                            </div>
                          </div>
                          <div style={{ display: 'flex', gap: 6 }}>
                            <button
                              className="btn btn-sm"
                              onClick={() => postToHost({ type: 'toggle_extension', id: ext.id })}
                            >
                              {ext.enabled ? 'Disable' : 'Enable'}
                            </button>
                            <button
                              className="btn btn-sm btn-danger"
                              onClick={() => postToHost({ type: 'remove_extension', id: ext.id })}
                            >
                              Remove
                            </button>
                          </div>
                        </div>
                      ))
                    )}
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Site Veil Rules</div>
                  <div className="card-section">
                    {snapshot.veilRules.length === 0 ? (
                      <div className="setting-row" style={{ color: 'var(--text-muted)' }}>
                        No element veil rules created yet.
                      </div>
                    ) : (
                      snapshot.veilRules.map((vr) => (
                        <div key={vr.id} className="setting-row">
                          <span>
                            <b>{vr.host}</b> — <code>{vr.selector}</code>
                          </span>
                          <button
                            className="btn btn-sm btn-danger"
                            onClick={() => postToHost({ type: 'remove_veil_rule', id: vr.id })}
                          >
                            Remove
                          </button>
                        </div>
                      ))
                    )}
                  </div>
                </div>
              </>
            )}

            {activeSec === 'search' && (
              <div className="settings-group">
                <div className="settings-group-label">Search Engine, Autotype &amp; Keywords</div>
                <div className="card-section" style={{ paddingBottom: 12 }}>
                  <SettingSelect
                    label="Default Search Engine"
                    value={s.searchEngine}
                    settingKey="searchEngine"
                    options={[
                      { value: 'google', label: 'Google' },
                      { value: 'duckDuckGo', label: 'DuckDuckGo' },
                      { value: 'bing', label: 'Bing' },
                      { value: 'brave', label: 'Brave Search' },
                      { value: 'ecosia', label: 'Ecosia' },
                      { value: 'kagi', label: 'Kagi' },
                      { value: 'custom', label: 'Custom Template' },
                    ]}
                  />
                  <SettingToggle
                    label="Live autotype & search suggestions"
                    hint="Show real-time inline Tab completion and live engine suggestions while typing"
                    value={s.engineSuggests}
                    settingKey="engineSuggests"
                  />
                  <div className="setting-row" style={{ gap: 8 }}>
                    <input
                      className="field-input"
                      style={{ width: 120 }}
                      placeholder="Keyword (gh)"
                      value={kw}
                      onChange={(e) => setKw(e.target.value)}
                    />
                    <input
                      className="field-input"
                      style={{ flex: 1 }}
                      placeholder="https://github.com/search?q=%s"
                      value={kwTpl}
                      onChange={(e) => setKwTpl(e.target.value)}
                    />
                    <button
                      className="btn btn-sm btn-primary"
                      onClick={() => {
                        if (kw.trim() && kwTpl.trim()) {
                          postToHost({
                            type: 'add_keyword',
                            keyword: kw.trim(),
                            template: kwTpl.trim(),
                          });
                          setKw('');
                          setKwTpl('');
                        }
                      }}
                    >
                      Add
                    </button>
                  </div>
                  {snapshot.keywords.map((k) => (
                    <div key={k.id} className="setting-row">
                      <span>
                        <code>{k.keyword}</code> → {k.template}
                      </span>
                      <button
                        className="btn btn-sm btn-danger"
                        onClick={() => postToHost({ type: 'remove_keyword', id: k.id })}
                      >
                        Remove
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {activeSec === 'shortcuts' && (
              <div className="settings-group">
                <div className="settings-group-label">Keyboard Shortcuts</div>
                <div className="card-section">
                  {snapshot.commands.map((cmd) => (
                    <div key={cmd.id} className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500 }}>{cmd.title}</div>
                        <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                          {cmd.section} · {cmd.id}
                        </div>
                      </div>
                      <input
                        className="field-input"
                        style={{ width: 150, textAlign: 'center' }}
                        defaultValue={cmd.effectiveShortcut}
                        onBlur={(e) =>
                          postToHost({
                            type: 'set_shortcut',
                            commandId: cmd.id,
                            shortcut: e.target.value.trim(),
                          })
                        }
                      />
                    </div>
                  ))}
                </div>
              </div>
            )}

            {activeSec === 'developer' && (
              <>
                <div className="settings-group">
                  <div className="settings-group-label">System MCP Server (Model Context Protocol)</div>
                  <div className="card-section" style={{ paddingBottom: 14 }}>
                    <SettingToggle
                      label="Enable System MCP Server"
                      hint="Expose open tabs, live JS execution, DOM automation, Shield telemetry, documents & system info to AI tools over localhost HTTP/SSE"
                      value={Boolean(s.mcpServerEnabled)}
                      settingKey="mcpServerEnabled"
                    />
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>Server Status &amp; Loopback Port</div>
                        <div style={{ fontSize: 11.5, color: snapshot.mcpRuntime?.error ? '#ef4444' : 'var(--text-muted)' }}>
                          {snapshot.mcpRuntime?.error
                            ? snapshot.mcpRuntime.error
                            : snapshot.mcpRuntime?.listeningPort
                              ? `Listening on http://127.0.0.1:${snapshot.mcpRuntime.listeningPort}/mcp · ${snapshot.mcpRuntime.requestCount ?? 0} requests`
                              : 'Stopped · binds strictly to 127.0.0.1'}
                        </div>
                      </div>
                      <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                        <input
                          type="number"
                          min={1024}
                          max={65535}
                          className="field-input"
                          style={{ width: 92, textAlign: 'center' }}
                          value={mcpPortDraft || String(s.mcpPort ?? 9229)}
                          onChange={(e) => setMcpPortDraft(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              const n = Number(mcpPortDraft || s.mcpPort || 9229);
                              if (n >= 1024 && n <= 65535) {
                                postToHost({ type: 'update_settings', patch: { mcpPort: Math.round(n) } });
                              }
                              setMcpPortDraft('');
                              (e.currentTarget as HTMLInputElement).blur();
                            }
                          }}
                          onBlur={() => {
                            const n = Number(mcpPortDraft || s.mcpPort || 9229);
                            if (Number.isFinite(n) && n >= 1024 && n <= 65535) {
                              postToHost({ type: 'update_settings', patch: { mcpPort: Math.round(n) } });
                            }
                            setMcpPortDraft('');
                          }}
                        />
                        <UiButton size="sm" onClick={() => postToHost({ type: 'test_mcp_server' })}>
                          Test Health
                        </UiButton>
                      </div>
                    </div>
                    <SettingToggle
                      label="Require Bearer Authentication Token"
                      hint="Protect local HTTP/SSE MCP requests with Authorization: Bearer token"
                      value={Boolean(s.mcpRequireAuth)}
                      settingKey="mcpRequireAuth"
                    />
                    <div className="setting-row">
                      <div style={{ minWidth: 0 }}>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>MCP Bearer Token</div>
                        <code style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          {s.mcpAuthToken ? `${String(s.mcpAuthToken).slice(0, 8)}••••••••••••` : 'Generated automatically when enabled'}
                        </code>
                      </div>
                      <div style={{ display: 'flex', gap: 6 }}>
                        {s.mcpAuthToken && (
                          <UiButton
                            size="sm"
                            onClick={() => copySnippet('tok', String(s.mcpAuthToken))}
                          >
                            {copiedId === 'tok' ? <Check size={13} /> : <Copy size={13} />}
                            <span>{copiedId === 'tok' ? 'Copied' : 'Copy Token'}</span>
                          </UiButton>
                        )}
                        <UiButton
                          size="sm"
                          onClick={() => postToHost({ type: 'regenerate_mcp_token' })}
                        >
                          <RefreshCw size={13} />
                          <span>Rotate Token</span>
                        </UiButton>
                      </div>
                    </div>
                    <div className="setting-row" style={{ flexDirection: 'column', alignItems: 'stretch', gap: 8 }}>
                      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>Connect External AI Clients (Claude Desktop, Cursor, Antigravity, VS Code)</div>
                        <div style={{ display: 'flex', gap: 6 }}>
                          <UiButton
                            size="sm"
                            onClick={() => {
                              const port = snapshot.mcpRuntime?.listeningPort ?? s.mcpPort ?? 9229;
                              const cfg = {
                                mcpServers: {
                                  'brexzen-search': {
                                    url: `http://127.0.0.1:${port}/mcp`,
                                    ...(s.mcpRequireAuth && s.mcpAuthToken
                                      ? { headers: { Authorization: `Bearer ${s.mcpAuthToken}` } }
                                      : {}),
                                  },
                                },
                              };
                              copySnippet('http', JSON.stringify(cfg, null, 2));
                            }}
                          >
                            {copiedId === 'http' ? <Check size={13} /> : <Copy size={13} />}
                            <span>{copiedId === 'http' ? 'Copied' : 'Copy HTTP Config'}</span>
                          </UiButton>
                          <UiButton
                            size="sm"
                            variant="primary"
                            onClick={() => {
                              const exe = snapshot.mcpRuntime?.executablePath || 'BrexzenSearch';
                              const cfg = {
                                mcpServers: {
                                  'brexzen-search': {
                                    command: exe,
                                    args: ['--mcp-stdio'],
                                  },
                                },
                              };
                              copySnippet('stdio', JSON.stringify(cfg, null, 2));
                            }}
                          >
                            {copiedId === 'stdio' ? <Check size={13} /> : <Copy size={13} />}
                            <span>{copiedId === 'stdio' ? 'Copied' : 'Copy Stdio Config'}</span>
                          </UiButton>
                        </div>
                      </div>
                      <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                        Streamable HTTP endpoint: <code>http://127.0.0.1:{snapshot.mcpRuntime?.listeningPort ?? s.mcpPort ?? 9229}/mcp</code> · Stdio bridge: <code>--mcp-stdio</code> (16 tools + 3 resources)
                      </div>
                    </div>
                  </div>
                </div>

                <div className="settings-group">
                  <div className="settings-group-label">Remote Debugging Protocol (CDP / WebKit Inspector)</div>
                  <div className="card-section" style={{ paddingBottom: 12 }}>
                    <SettingToggle
                      label="Enable Remote Debugging Server"
                      hint="Expose Chrome DevTools Protocol (Windows CEF/WebView2) or WebKit Remote Inspector (Linux) on localhost"
                      value={Boolean(s.remoteDebuggingEnabled)}
                      settingKey="remoteDebuggingEnabled"
                    />
                    <div className="setting-row">
                      <div>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>
                          Remote Debugging Port ({snapshot.mcpRuntime?.remoteDebugEngine || 'browser'})
                        </div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          {snapshot.mcpRuntime?.remoteDebugActivePort
                            ? `Live DevTools active on 127.0.0.1:${snapshot.mcpRuntime.remoteDebugActivePort}`
                            : s.remoteDebuggingEnabled
                              ? `Restart Brexzen Search (or launch with --remote-debugging-port=${s.remoteDebuggingPort ?? 9222}) to bind`
                              : 'Disabled · only opens localhost debugging when explicitly enabled'}
                        </div>
                      </div>
                      <div style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                        <input
                          type="number"
                          min={1024}
                          max={65535}
                          className="field-input"
                          style={{ width: 92, textAlign: 'center' }}
                          value={debugPortDraft || String(s.remoteDebuggingPort ?? 9222)}
                          onChange={(e) => setDebugPortDraft(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === 'Enter') {
                              e.preventDefault();
                              const n = Number(debugPortDraft || s.remoteDebuggingPort || 9222);
                              if (n >= 1024 && n <= 65535) {
                                postToHost({
                                  type: 'update_settings',
                                  patch: { remoteDebuggingPort: Math.round(n) },
                                });
                              }
                              setDebugPortDraft('');
                              (e.currentTarget as HTMLInputElement).blur();
                            }
                          }}
                          onBlur={() => {
                            const n = Number(debugPortDraft || s.remoteDebuggingPort || 9222);
                            if (Number.isFinite(n) && n >= 1024 && n <= 65535) {
                              postToHost({
                                type: 'update_settings',
                                patch: { remoteDebuggingPort: Math.round(n) },
                              });
                            }
                            setDebugPortDraft('');
                          }}
                        />
                        {snapshot.mcpRuntime?.remoteDebugActivePort && (
                          <UiButton
                            size="sm"
                            onClick={() => {
                              const p = snapshot.mcpRuntime?.remoteDebugActivePort;
                              const path =
                                snapshot.mcpRuntime?.remoteDebugEngine === 'webkitgtk'
                                  ? `http://127.0.0.1:${p}`
                                  : `http://127.0.0.1:${p}/json/list`;
                              postToHost({ type: 'navigate', input: path, newTab: true });
                            }}
                          >
                            Inspect Targets
                          </UiButton>
                        )}
                      </div>
                    </div>
                    <SettingToggle
                      label="Allow signed coding agents via local IPC"
                      value={s.codingAgentsEnabled}
                      settingKey="codingAgentsEnabled"
                    />
                    <SettingToggle
                      label="Developer mode for local sites"
                      hint="Keep dev localhost origins and inspector helpers ready"
                      value={Boolean(s.developerModeLocalSites)}
                      settingKey="developerModeLocalSites"
                    />
                    <SettingToggle
                      label="Dock Developer Tools inside browser window"
                      hint="Pin DevTools alongside the webpage like Dia & Chromium instead of popping a separate window"
                      value={s.devtoolsDocked !== false}
                      settingKey="devtoolsDocked"
                    />
                    <div className="setting-row" style={{ gap: 10 }}>
                      <div style={{ flex: 1 }}>
                        <div style={{ fontWeight: 500, fontSize: 13 }}>Custom Cloud Sync Server Override (HTTPS)</div>
                        <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                          Optional self-hosted AWS Sync API URL. Leave blank to use built-in Brexzen Cloud Sync.
                        </div>
                      </div>
                      <input
                        className="field-input"
                        style={{ width: 250 }}
                        placeholder="https://api-id.execute-api.../prod"
                        defaultValue={s.cloudSyncEndpoint || ''}
                        onBlur={(e) =>
                          postToHost({
                            type: 'update_settings',
                            patch: { cloudSyncEndpoint: e.target.value.trim() },
                          })
                        }
                      />
                    </div>
                  </div>
                </div>
              </>
            )}

            {activeSec === 'about' && (
              <div className="settings-group">
                <div className="settings-group-label">About Brexzen Search</div>
                <div className="card-section">
                  <div className="setting-row">
                    <div>
                      <div style={{ fontWeight: 600 }}>Brexzen Search {snapshot.version}</div>
                      <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>
                        Standalone {engineDisplayName(snapshot.mcpRuntime?.remoteDebugEngine)} + Rust + React Shell
                      </div>
                    </div>
                    <button
                      className="btn btn-sm btn-primary"
                      onClick={() => postToHost({ type: 'navigate', input: 'search://whatsnew' })}
                    >
                      What&apos;s New
                    </button>
                  </div>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
