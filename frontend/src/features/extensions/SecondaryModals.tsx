import { useState } from 'react';
import {
  ExternalLink,
  FolderOpen,
  KeyRound,
  Laptop,
  Lock,
  Monitor,
  Pause,
  Play,
  Plus,
  RefreshCw,
  Shield,
  Smartphone,
  Trash2,
  X,
} from 'lucide-react';
import { ArcProgressBar } from '../../components/ArcProgressBar';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import {
  downloadStateLabel,
  formatBytes,
  HOME_THEME_PRESETS,
  hostOf,
  isDownloadInFlight,
  isDownloadPaused,
} from '../../utils/browser';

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
  const [showIdCard, setShowIdCard] = useState(false);
  const [showProfiles, setShowProfiles] = useState(false);
  const [loginEmail, setLoginEmail] = useState('');
  const [loginPassword, setLoginPassword] = useState('');
  const [forgotMode, setForgotMode] = useState(false);
  const [forgotOtp, setForgotOtp] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [qa1, setQa1] = useState('');
  const [qa2, setQa2] = useState('');
  if (!snapshot) return null;

  const s = snapshot.settings;
  const cs = snapshot.cloudSync;
  const activeSpace =
    snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) ?? snapshot.spaces[0];
  const activeProfile =
    snapshot.profiles.find((p) => p.id === snapshot.activeProfileId) ?? snapshot.profiles[0];
  const displayName = (s.memberFirstName || activeProfile?.name || 'Member').trim();
  const initial = (displayName.charAt(0) || 'B').toUpperCase();

  const deviceIcon = (platform: string) => {
    const p = platform.toLowerCase();
    if (p.includes('android') || p.includes('ios')) return <Smartphone size={14} />;
    if (p.includes('linux')) return <Monitor size={14} />;
    return <Laptop size={14} />;
  };

  return (
    <div className="overlay-backdrop profile-backdrop-top" onClick={closeAllModals}>
      <div className="profile-popover-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head" style={{ gap: 10 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0 }}>
            <div
              style={{
                width: 34,
                height: 34,
                borderRadius: 10,
                background: 'var(--accent)',
                color: '#fff',
                fontWeight: 650,
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                flexShrink: 0,
              }}
            >
              {initial}
            </div>
            <div style={{ minWidth: 0 }}>
              <div style={{ fontWeight: 600, fontSize: 13.5, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {displayName} · {activeProfile?.name || 'Personal'}
              </div>
              <div style={{ fontSize: 11, color: 'var(--text-muted)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                {cs?.email || 'Local Profile'} · Member #{s.memberIdNumber || '020037'}
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', gap: 6, flexShrink: 0 }}>
            <span
              className="setup-role-chip"
              style={{
                fontSize: 11,
                borderColor: cs?.unlocked ? 'rgba(34,197,94,0.4)' : undefined,
                color: cs?.unlocked ? '#4ade80' : undefined,
              }}
            >
              {cs?.syncing
                ? 'Syncing…'
                : cs?.unlocked
                  ? 'Synced'
                  : cs?.signedIn
                    ? 'Locked'
                    : 'Local'}
            </span>
            <button className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>

        <div className="modal-body" style={{ gap: 12 }}>
          {cs?.signedIn ? (
            <>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span className="profile-sync-section-label">Connected Devices (Live Sync)</span>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => postToHost({ type: 'cloud_refresh_devices' })}
                >
                  <RefreshCw size={11} /> Refresh
                </button>
              </div>

              {(cs.connectedDevices?.length ?? 0) > 0 ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                  {cs.connectedDevices!.map((dev) => {
                    const isSelf = dev.deviceId === cs.deviceId;
                    return (
                      <div key={dev.deviceId} className="sync-device-card">
                        <div style={{ display: 'flex', alignItems: 'center', gap: 9, minWidth: 0 }}>
                          {deviceIcon(dev.platform)}
                          <div style={{ minWidth: 0 }}>
                            <div style={{ fontSize: 12.5, fontWeight: 600 }}>
                              {dev.deviceName}{' '}
                              {isSelf && (
                                <span style={{ color: 'var(--accent)', fontWeight: 500 }}>
                                  (This Device)
                                </span>
                              )}
                            </div>
                            <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                              {dev.platform} · {dev.engine}
                            </div>
                          </div>
                        </div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                          <span className="sync-ok-tag">Online</span>
                          {!isSelf && (
                            <button
                              type="button"
                              className="icon-btn"
                              title="Revoke device"
                              onClick={() =>
                                postToHost({ type: 'cloud_revoke_device', deviceId: dev.deviceId })
                              }
                            >
                              <Trash2 size={12} />
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              ) : (
                <div className="sync-device-card">
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    {deviceIcon('windows')}
                    <div style={{ fontSize: 12 }}>
                      <div style={{ fontWeight: 600 }}>{cs.deviceName || 'This Device'}</div>
                      <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                        Auto-sync {cs.unlocked ? 'active every 15s' : 'awaiting unlock'}
                      </div>
                    </div>
                  </div>
                  <span className="sync-ok-tag">{cs.unlocked ? 'Online' : 'Locked'}</span>
                </div>
              )}

              <div className="profile-sync-section-label">Syncing Across All Devices</div>
              <div className="sync-toggle-grid">
                {(
                  [
                    ['cloudSyncHistoryRules', 'History & Open Tabs', s.cloudSyncHistoryRules ?? true],
                    ['cloudSyncPasswords', 'Passwords & AI Keys', s.cloudSyncPasswords ?? true],
                    ['cloudSyncSpacesBookmarks', 'Spaces & Bookmarks', s.cloudSyncSpacesBookmarks ?? true],
                    ['cloudSyncProfile', 'Member ID & Settings', s.cloudSyncProfile ?? true],
                  ] as const
                ).map(([key, label, on]) => (
                  <button
                    key={key}
                    type="button"
                    className="sync-mini-toggle"
                    onClick={() => postToHost({ type: 'update_settings', patch: { [key]: !on } })}
                  >
                    <span>{label}</span>
                    <span className={`sync-mini-dot ${on ? 'is-on' : ''}`} />
                  </button>
                ))}
              </div>

              <div className="sync-device-card">
                <div style={{ fontSize: 12 }}>
                  Security: <strong>Email OTP + 2 Security Questions</strong>
                </div>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  style={{ color: cs.hasSecurityQuestions ? '#4ade80' : 'var(--accent)' }}
                  onClick={() => {
                    closeAllModals();
                    postToHost({ type: 'navigate', input: 'search://settings' });
                  }}
                >
                  {cs.hasSecurityQuestions ? 'Recovery Ready ✓' : 'Configure Qs →'}
                </button>
              </div>
            </>
          ) : (
            <div className="setup-panel" style={{ padding: 12, gap: 8 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontWeight: 600, fontSize: 12.5 }}>
                  {forgotMode ? 'Recover via Email OTP + Security Questions' : 'Sign In to Cloud Profile'}
                </span>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => openModal('welcome')}
                >
                  Setup Wizard
                </button>
              </div>

              {!forgotMode ? (
                <>
                  <input
                    className="field-input"
                    type="email"
                    placeholder="Email address"
                    value={loginEmail}
                    onChange={(e) => setLoginEmail(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Account password"
                    value={loginPassword}
                    onChange={(e) => setLoginPassword(e.target.value)}
                  />
                  <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      onClick={() => setForgotMode(true)}
                    >
                      <KeyRound size={11} /> Forgot password?
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() =>
                        postToHost({
                          type: 'cloud_sign_in',
                          email: loginEmail.trim(),
                          password: loginPassword,
                        })
                      }
                    >
                      Sign In &amp; Sync
                    </button>
                  </div>
                </>
              ) : (
                <>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <input
                      className="field-input"
                      type="email"
                      placeholder="Account email"
                      value={loginEmail}
                      onChange={(e) => setLoginEmail(e.target.value)}
                    />
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        postToHost({ type: 'cloud_forgot_password', email: loginEmail.trim() })
                      }
                    >
                      Send OTP
                    </button>
                  </div>
                  <input
                    className="field-input"
                    placeholder="6-digit Email OTP"
                    value={forgotOtp}
                    onChange={(e) => setForgotOtp(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="New Password (12+ chars)"
                    value={newPassword}
                    onChange={(e) => setNewPassword(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Security Answer 1"
                    value={qa1}
                    onChange={(e) => setQa1(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Security Answer 2"
                    value={qa2}
                    onChange={(e) => setQa2(e.target.value)}
                  />
                  <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                    <button
                      type="button"
                      className="btn btn-sm btn-ghost"
                      onClick={() => setForgotMode(false)}
                    >
                      Back
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() =>
                        postToHost({
                          type: 'cloud_recover_secqa',
                          email: loginEmail.trim(),
                          otpCode: forgotOtp.trim(),
                          newPassword,
                          answers: [qa1.trim(), qa2.trim()],
                        })
                      }
                    >
                      Recover &amp; Sync
                    </button>
                  </div>
                </>
              )}
            </div>
          )}

          {showIdCard && (
            <div style={{ display: 'flex', justifyContent: 'center', padding: '2px 0' }}>
              <BrexMemberIdCard
                firstName={s.memberFirstName || 'Member'}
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

          {showProfiles && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6, borderTop: '1px solid var(--border-subtle)', paddingTop: 10 }}>
              {snapshot.profiles.map((p) => (
                <div key={p.id} className="setting-row">
                  <span style={{ fontWeight: p.id === snapshot.activeProfileId ? 650 : 500, fontSize: 12.5 }}>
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
                <button type="submit" className="btn btn-sm btn-primary">
                  <Plus size={12} /> Add
                </button>
              </form>
            </div>
          )}

          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8, paddingTop: 4 }}>
            <div style={{ display: 'flex', gap: 6 }}>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => setShowProfiles((p) => !p)}
              >
                {showProfiles ? 'Hide Profiles' : 'Switch Profile / Add'}
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => setShowIdCard((p) => !p)}
              >
                {showIdCard ? 'Hide ID' : 'Member ID'}
              </button>
            </div>

            <div style={{ display: 'flex', gap: 6 }}>
              {cs?.unlocked && (
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  disabled={cs.syncing}
                  onClick={() => postToHost({ type: 'cloud_sync_now' })}
                >
                  <RefreshCw size={12} /> {cs.syncing ? 'Syncing…' : 'Sync Now'}
                </button>
              )}
              {cs?.signedIn && (
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => postToHost({ type: 'cloud_sign_out' })}
                >
                  Sign Out
                </button>
              )}
            </div>
          </div>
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
  const openModal = useBrowserStore((s) => s.openModal);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  if (!snapshot) return null;

  const activeTab = snapshot.tabs.find((t) => t.id === snapshot.activeTabId);
  const host = hostOf(activeTab?.url);
  const shieldGlobal = snapshot.settings.shieldEnabled !== false;
  const shieldPaused = snapshot.settings.shieldDisabledHosts.includes(host);
  const duskPaused = snapshot.settings.duskDisabledHosts.includes(host);
  const blockedOnTab = activeTab ? snapshot.blockedCounts?.[activeTab.id] ?? 0 : 0;
  const detectedMediaCount = snapshot.detectedMedia?.length ?? 0;

  return (
    <div className="overlay-backdrop" onClick={closeAllModals}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: 'inline-flex', alignItems: 'center', gap: 7, fontWeight: 600 }}>
            <Shield size={16} strokeWidth={1.6} style={{ color: 'var(--accent)' }} /> Shield & Site Controls · {host || 'Page'}
          </span>
          <button type="button" className="icon-btn" onClick={closeAllModals}>
            <X size={15} />
          </button>
        </div>
        <div className="modal-body" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          <div className="shield-summary-row">
            <div>
              <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>Ads & trackers blocked on this tab</div>
              <div style={{ fontSize: 20, fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>
                {blockedOnTab}
              </div>
            </div>
            <div style={{ textAlign: 'right' }}>
              <div style={{ fontSize: 12, color: 'var(--text-muted)' }}>YouTube & cosmetic filter</div>
              <div style={{ fontSize: 12.5, fontWeight: 500, color: shieldGlobal && !shieldPaused ? 'var(--success)' : 'var(--text-muted)' }}>
                {shieldGlobal && !shieldPaused ? 'Active' : 'Paused'}
              </div>
            </div>
          </div>
          <div className="setting-row">
            <span>Global Ad & Tracker Shield</span>
            <button
              type="button"
              className={`btn btn-sm ${shieldGlobal ? 'btn-primary' : ''}`}
              onClick={() => postToHost({ type: 'update_settings', patch: { shieldEnabled: !shieldGlobal } })}
            >
              {shieldGlobal ? 'Enabled' : 'Disabled'}
            </button>
          </div>
          {host && (
            <div className="setting-row">
              <span>Shield on {host}</span>
              <button
                type="button"
                className={`btn btn-sm ${!shieldPaused ? 'btn-primary' : ''}`}
                onClick={() => postToHost({ type: 'toggle_shield_host', host })}
              >
                {shieldPaused ? 'Paused on Site' : 'Active'}
              </button>
            </div>
          )}
          <div className="setting-row">
            <span>Dusk Darkening Override</span>
            <button
              type="button"
              className={`btn btn-sm ${!duskPaused ? 'btn-primary' : ''}`}
              onClick={() => postToHost({ type: 'toggle_dusk_host', host })}
            >
              {duskPaused ? 'Disabled on Site' : 'Active'}
            </button>
          </div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button
              type="button"
              className="btn"
              onClick={() => {
                postToHost({ type: 'trigger_command', commandId: 'view.reader' });
                closeAllModals();
              }}
            >
              Reader Mode
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => openModal('capture')}
            >
              Screenshot Studio
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => openModal('media')}
            >
              Media ({detectedMediaCount})
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                postToHost({ type: 'translate_page' });
                closeAllModals();
              }}
            >
              Translate Page
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                postToHost({ type: 'trigger_command', commandId: 'file.exportPDF' });
                closeAllModals();
              }}
            >
              Export PDF
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                postToHost({ type: 'toggle_curtain' });
                closeAllModals();
              }}
            >
              Hide Elements (Site Veil)
            </button>
            <button
              type="button"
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
            {snapshot.downloads.length > 0 && (
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => postToHost({ type: 'download_clear' })}
              >
                Clear finished
              </button>
            )}
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                postToHost({ type: 'navigate', input: 'search://downloads' });
                closeAllModals();
              }}
            >
              View All
            </button>
            <button type="button" className="icon-btn" onClick={closeAllModals}>
              <X size={15} />
            </button>
          </div>
        </div>
        <div className="modal-body">
          {snapshot.downloads.length === 0 ? (
            <div style={{ fontSize: 12.5, color: 'var(--text-muted)', padding: '14px 4px', textAlign: 'center' }}>
              No recent downloads yet.
            </div>
          ) : (
            snapshot.downloads.slice(0, 8).map((d) => {
              const inFlight = isDownloadInFlight(d.state);
              const paused = isDownloadPaused(d.state);
              return (
                <div key={d.id} className="setting-row" style={{ alignItems: 'center', gap: 10 }}>
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <div style={{ fontWeight: 600, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {d.fileName}
                    </div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      {downloadStateLabel(d.state)} · {formatBytes(d.completedBytes)}
                      {d.totalBytes > 0 ? ` / ${formatBytes(d.totalBytes)}` : ''}
                    </div>
                    <ArcProgressBar
                      completedBytes={d.completedBytes}
                      totalBytes={d.totalBytes}
                      state={d.state}
                    />
                  </div>
                  <div style={{ display: 'flex', gap: 4, flexShrink: 0 }}>
                    {inFlight ? (
                      <>
                        <button
                          type="button"
                          className="btn btn-sm"
                          title={paused ? 'Resume download' : 'Pause download'}
                          onClick={() =>
                            postToHost({
                              type: paused ? 'download_resume' : 'download_pause',
                              id: d.id,
                            })
                          }
                        >
                          {paused ? <Play size={12} /> : <Pause size={12} />}
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-danger"
                          title="Cancel download"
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
                              className="icon-btn"
                              style={{ width: 28, height: 28 }}
                              title="Show in folder"
                              onClick={() => postToHost({ type: 'download_reveal', id: d.id })}
                            >
                              <FolderOpen size={13} />
                            </button>
                          </>
                        )}
                        <button
                          type="button"
                          className="icon-btn"
                          style={{ width: 28, height: 28 }}
                          title="Remove from list"
                          onClick={() => postToHost({ type: 'download_remove', id: d.id })}
                        >
                          <Trash2 size={13} />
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
