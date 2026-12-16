import { useState } from 'react';
import { ExternalLink, Lock, Plus, Shield, Trash2, X } from 'lucide-react';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { formatBytes, HOME_THEME_PRESETS, hostOf } from '../../utils/browser';

export function ThemesModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  if (!snapshot) return null;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>New Tab Theme Gallery</span>
          <button className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(150px, 1fr))', gap: 10 }}>
            {HOME_THEME_PRESETS.map((th) => {
              const isLightSwatch = th.id === 'orbitalZenith' || th.id === 'orbitalTerracotta';
              return (
              <button
                key={th.id}
                className="btn"
                style={{
                  height: 76,
                  flexDirection: 'column',
                  background: th.preview,
                  color: isLightSwatch ? '#0f172a' : '#fff',
                  borderColor:
                    snapshot.settings.homeTheme === th.id ? 'var(--accent)' : 'var(--border-subtle)',
                  borderWidth: snapshot.settings.homeTheme === th.id ? 2 : 1,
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
        </div>
      </div>
    </div>
  );
}

export function ProfilesModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const openModal = useBrowserStore((s) => s.openModal);
  const [name, setName] = useState('');
  if (!snapshot) return null;

  const s = snapshot.settings;
  const activeSpace =
    snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) ?? snapshot.spaces[0];

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>Profiles &amp; Member ID</span>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
            <button className="btn btn-sm" onClick={() => openModal('welcome')}>
              Edit ID
            </button>
            <button className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          {s.memberFirstName && (
            <div style={{ display: 'flex', justifyContent: 'center', padding: '4px 0 6px', flexShrink: 0 }}>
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
          {snapshot.profiles.map((p) => (
            <div key={p.id} className="setting-row">
              <span style={{ fontWeight: p.id === snapshot.activeProfileId ? 700 : 500 }}>
                {p.name}
              </span>
              <div style={{ display: 'flex', gap: 6 }}>
                <button
                  className={`btn btn-sm ${p.id === snapshot.activeProfileId ? 'btn-primary' : ''}`}
                  onClick={() => {
                    postToHost({ type: 'switch_profile', profileId: p.id });
                    closeAllModals();
                  }}
                >
                  {p.id === snapshot.activeProfileId ? 'Active' : 'Switch'}
                </button>
                {snapshot.profiles.length > 1 && (
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={() => postToHost({ type: 'delete_profile', profileId: p.id })}
                  >
                    <Trash2 size={12} />
                  </button>
                )}
              </div>
            </div>
          ))}
          <form
            style={{ display: 'flex', gap: 8 }}
            onSubmit={(e) => {
              e.preventDefault();
              if (name.trim()) {
                postToHost({ type: 'create_profile', name: name.trim() });
                setName('');
              }
            }}
          >
            <input
              className="field-input"
              placeholder="New profile name…"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            <button type="submit" className="btn btn-primary">
              <Plus size={13} /> Add Profile
            </button>
          </form>
        </div>
      </div>
    </div>
  );
}

export function LinkRulesModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const [site, setSite] = useState('');
  const [spaceId, setSpaceId] = useState(snapshot?.activeSpaceId || '');
  if (!snapshot) return null;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>Smart Link Routing Rules</span>
          <button className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <form
            style={{ display: 'grid', gridTemplateColumns: '1fr 1fr auto', gap: 8 }}
            onSubmit={(e) => {
              e.preventDefault();
              if (site.trim() && spaceId) {
                postToHost({
                  type: 'add_space_route',
                  site: site.trim(),
                  spaceId,
                  matchMode: 'contains',
                });
                setSite('');
              }
            }}
          >
            <input
              className="field-input"
              placeholder="Domain or URL pattern…"
              value={site}
              onChange={(e) => setSite(e.target.value)}
            />
            <select
              className="field-select"
              value={spaceId}
              onChange={(e) => setSpaceId(e.target.value)}
            >
              {snapshot.spaces.map((sp) => (
                <option key={sp.id} value={sp.id}>
                  {sp.name}
                </option>
              ))}
            </select>
            <button type="submit" className="btn btn-primary">
              Add Rule
            </button>
          </form>

          {snapshot.settings.spaceLinkRoutes.map((r, i) => (
            <div key={`${r.site}-${i}`} className="setting-row">
              <span>
                <code>{r.site}</code> →{' '}
                {snapshot.spaces.find((sp) => sp.id === r.spaceId)?.name || r.spaceId}
              </span>
              <button
                className="btn btn-sm btn-danger"
                onClick={() =>
                  postToHost({ type: 'remove_space_route', site: r.site, index: i })
                }
              >
                <Trash2 size={12} />
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

export function SiteControlModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  if (!snapshot) return null;

  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const host = hostOf(activeTab?.url);
  const shieldPaused = snapshot.settings.shieldDisabledHosts.includes(host);
  const duskPaused = snapshot.settings.duskDisabledHosts.includes(host);

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
            <Shield size={16} strokeWidth={1.6} style={{ color: 'var(--accent)' }} /> Site Controls · {host}
          </span>
          <button className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="setting-row">
            <span>Brexzen Shield Tracker Blocker</span>
            <button
              className={`btn btn-sm ${!shieldPaused ? 'btn-primary' : ''}`}
              onClick={() => postToHost({ type: 'toggle_shield_host', host })}
            >
              {shieldPaused ? 'Paused on Site' : 'Active'}
            </button>
          </div>
          <div className="setting-row">
            <span>Dusk Darkening Override</span>
            <button
              className={`btn btn-sm ${!duskPaused ? 'btn-primary' : ''}`}
              onClick={() => postToHost({ type: 'toggle_dusk_host', host })}
            >
              {duskPaused ? 'Disabled on Site' : 'Active'}
            </button>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'trigger_command', commandId: 'view.reader' });
                closeAllModals();
              }}
            >
              Reader Mode
            </button>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'translate_page' });
                closeAllModals();
              }}
            >
              Translate Page
            </button>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'capture_screenshot' });
                closeAllModals();
              }}
            >
              Capture Screenshot
            </button>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'trigger_command', commandId: 'file.exportPDF' });
                closeAllModals();
              }}
            >
              Export PDF
            </button>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'toggle_curtain' });
                closeAllModals();
              }}
            >
              Hide Distractions (Site Veil)
            </button>
            <button
              className="btn"
              onClick={() => {
                postToHost({ type: 'trigger_command', commandId: 'view.inspector' });
                closeAllModals();
              }}
            >
              Open DevTools
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function DownloadsPopoverModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  if (!snapshot) return null;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>Recent Downloads</span>
          <div style={{ display: 'flex', gap: 6 }}>
            <button
              className="btn btn-sm"
              onClick={() => {
                postToHost({ type: 'navigate', input: 'search://downloads' });
                closeAllModals();
              }}
            >
              View All
            </button>
            <button className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          {snapshot.downloads.slice(0, 8).map((d) => (
            <div key={d.id} className="setting-row">
              <div style={{ minWidth: 0 }}>
                <div style={{ fontWeight: 600 }}>{d.fileName}</div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                  {d.state} · {formatBytes(d.completedBytes)}
                </div>
              </div>
              <button
                className="btn btn-sm"
                onClick={() => postToHost({ type: 'download_open', id: d.id })}
              >
                <ExternalLink size={12} /> Open
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

export function ConsentModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const q = snapshot?.consentQueue?.[0];
  if (!q) return null;

  return (
    <div className="overlay-backdrop">
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
            <Lock size={15} style={{ color: 'var(--warn)' }} /> Agent Connection Request
          </span>
        </div>
        <div className="modal-body">
          <p>
            <b>{q.clientName}</b> ({q.executablePath}) wants to:
          </p>
          <div className="card-section">
            {q.actionSummary ||
              `${q.verificationStatus || 'Unverified'}${
                q.signerName ? ` · Signed by ${q.signerName}` : ' · Unsigned binary'
              } — Open Tabs Access`}
          </div>
          <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
            <button
              className="btn btn-danger"
              onClick={() =>
                postToHost({
                  type: 'respond_agent_consent',
                  requestId: q.requestId,
                  decision: 'deny',
                  canSeeOpenTabs: false,
                })
              }
            >
              Deny
            </button>
            <button
              className="btn"
              onClick={() =>
                postToHost({
                  type: 'respond_agent_consent',
                  requestId: q.requestId,
                  decision: 'once',
                  canSeeOpenTabs: true,
                })
              }
            >
              Allow Once
            </button>
            <button
              className="btn btn-primary"
              onClick={() =>
                postToHost({
                  type: 'respond_agent_consent',
                  requestId: q.requestId,
                  decision: 'always',
                  canSeeOpenTabs: true,
                })
              }
            >
              Always Allow
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function QuitConfirmModal() {
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ fontWeight: 600 }}>Sure you want to quit Brexzen Search?</span>
        </div>
        <div className="modal-body">
          <p style={{ color: 'var(--text-secondary)' }}>
            Your open tabs, Spaces, and splits will be restored automatically on next launch.
          </p>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
            <button className="btn" onClick={closeAllModals}>
              Cancel
            </button>
            <button
              className="btn btn-danger"
              onClick={() => postToHost({ type: 'quit_confirmed' })}
            >
              Quit Brexzen Search
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export function MainMenuModal() {
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const openModal = useBrowserStore((s) => s.openModal);

  const navTo = (input: string) => {
    closeAllModals();
    postToHost({ type: 'navigate', input, newTab: true });
  };

  return (
    <div className="space-popover-layer" onClick={closeAllModals}>
      <div
        className="context-menu"
        data-win-cutout="true"
        style={{ top: 42, left: 172, width: 220 }}
        onClick={(e) => e.stopPropagation()}
      >
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'new_tab' });
          }}
        >
          <span>New Tab</span>
          <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>Ctrl+T</span>
        </button>
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'new_tab', private: true });
          }}
        >
          <span>New Private Tab</span>
          <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>Ctrl+Shift+N</span>
        </button>
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'create_split' });
          }}
        >
          <span>Split View</span>
          <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>Ctrl+Alt+N</span>
        </button>
        <div style={{ borderTop: '1px solid var(--grey-hairline)', margin: '3px 4px' }} />
        <button className="context-menu-item" onClick={() => openModal('decks')}>
          Decks Studio
        </button>
        <button className="context-menu-item" onClick={() => openModal('meetings')}>
          Meetings &amp; Splits
        </button>
        <button className="context-menu-item" onClick={() => openModal('spaces')}>
          Color &amp; Space Studio
        </button>
        <button className="context-menu-item" onClick={() => openModal('themes')}>
          Theme Gallery
        </button>
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'load_demo_workspace' });
          }}
        >
          Load Demo Sidebar
        </button>
        <button className="context-menu-item" onClick={() => openModal('profiles')}>
          Profiles &amp; Member ID
        </button>
        <div style={{ borderTop: '1px solid var(--grey-hairline)', margin: '3px 4px' }} />
        <button className="context-menu-item" onClick={() => navTo('search://bookmarks')}>
          Bookmarks
        </button>
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'open_document_dialog' });
          }}
        >
          <span>Open Document…</span>
          <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>Ctrl+O</span>
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://doc')}>
          Document Studio
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://history')}>
          History
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://downloads')}>
          Downloads
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://passwords')}>
          Passwords
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://import')}>
          Import &amp; Archive
        </button>
        <div style={{ borderTop: '1px solid var(--grey-hairline)', margin: '3px 4px' }} />
        <button
          className="context-menu-item"
          onClick={() => {
            closeAllModals();
            postToHost({ type: 'check_updates' });
          }}
        >
          Check for Updates
        </button>
        <button className="context-menu-item" onClick={() => openModal('welcome')}>
          Setup Guide
        </button>
        <button className="context-menu-item" onClick={() => navTo('search://settings')}>
          <span>Settings</span>
          <span style={{ color: 'var(--text-muted)', fontSize: 11 }}>Ctrl+,</span>
        </button>
      </div>
    </div>
  );
}
