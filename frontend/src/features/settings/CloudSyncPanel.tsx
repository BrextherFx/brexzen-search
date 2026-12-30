import { useState } from 'react';
import {
  Check,
  Cloud,
  Copy,
  Download,
  KeyRound,
  Laptop,
  Lock,
  Monitor,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Trash2,
  Unlock,
  Upload,
} from 'lucide-react';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

const SECQA_PRESETS = [
  'What city did you grow up in?',
  "What was your first pet's name?",
  'What was the name of your first school?',
  'What is your favorite book or movie?',
  'What street did you live on as a child?',
];

export function CloudSyncPanel() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const s = snapshot?.settings;
  const cs = snapshot?.cloudSync;
  const saveCodeReveal = snapshot?.cloudSaveCodeReveal;

  const [authMode, setAuthMode] = useState<'register' | 'signin' | 'forgot'>('signin');
  const [email, setEmail] = useState(cs?.email || '');
  const [accountPassword, setAccountPassword] = useState('');
  const [confirmCode, setConfirmCode] = useState('');
  const [masterPassphrase, setMasterPassphrase] = useState('');
  const [confirmPassphrase, setConfirmPassphrase] = useState('');
  const [rememberOnDevice, setRememberOnDevice] = useState(true);
  const [unlockMode, setUnlockMode] = useState<'passphrase' | 'savecode'>('passphrase');
  const [saveCodeInput, setSaveCodeInput] = useState('');
  const [newMasterPass, setNewMasterPass] = useState('');
  const [secQ1, setSecQ1] = useState(() => cs?.securityQuestions?.[0] || SECQA_PRESETS[0]);
  const [secQ2, setSecQ2] = useState(() => cs?.securityQuestions?.[1] || SECQA_PRESETS[1]);
  const [secA1, setSecA1] = useState('');
  const [secA2, setSecA2] = useState('');
  const [showEmergencyCode, setShowEmergencyCode] = useState(false);
  const [offlineSecret, setOfflineSecret] = useState('');
  const [offlineUseCode, setOfflineUseCode] = useState(false);
  const [copiedCode, setCopiedCode] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  if (!snapshot || !s) return null;

  const downloadRecoveryText = (code: string) => {
    const body = [
      'BREXZEN SEARCH — ZERO-KNOWLEDGE USER SAVE CODE',
      '================================================',
      `User Save Code : ${code}`,
      `Account Email  : ${cs?.email || email || '(offline backup)'}`,
      `Created        : ${new Date().toISOString()}`,
      '',
      'Keep this code private and offline (print or password manager).',
      'Your AWS server never receives this code or your Master Passphrase.',
    ].join('\n');
    const blob = new Blob([body], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'brexzen-user-save-code.txt';
    a.click();
    URL.revokeObjectURL(url);
  };

  const deviceIcon = (platform: string) => {
    const p = platform.toLowerCase();
    if (p.includes('android') || p.includes('ios')) return <Smartphone size={14} />;
    if (p.includes('linux')) return <Monitor size={14} />;
    return <Laptop size={14} />;
  };

  return (
    <>
      <div className="settings-group">
        <div className="settings-group-label">Cloud Profile &amp; Real-Time Multi-Device Sync</div>
        <div className="card-section" style={{ padding: 14, gap: 12 }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 12, flexWrap: 'wrap' }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <ShieldCheck size={18} style={{ color: cs?.unlocked ? 'var(--success)' : 'var(--accent)' }} />
              <div>
                <div style={{ fontWeight: 600, fontSize: 13.5 }}>
                  {cs?.unlocked
                    ? `Live Sync Active (${cs.email || 'Unlocked'})`
                    : cs?.signedIn
                      ? `Signed in (${cs.email}) · Vault Locked`
                      : cs?.pendingConfirmation
                        ? `Confirm Email OTP (${cs.email})`
                        : 'Sign in once to sync History, Tabs, Passwords & Member ID'}
                </div>
                <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                  End-to-end encrypted with Argon2id + AES-256-GCM · Revision #{cs?.revision ?? 0}
                  {cs?.lastSynced ? ` · Synced ${new Date(cs.lastSynced).toLocaleString()}` : ''}
                </div>
              </div>
            </div>
            <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
              {cs?.unlocked && (
                <>
                  <button
                    className="btn btn-sm btn-primary"
                    disabled={cs.syncing}
                    onClick={() => postToHost({ type: 'cloud_sync_now' })}
                  >
                    <RefreshCw size={12} /> {cs.syncing ? 'Syncing…' : 'Sync Now'}
                  </button>
                  <button
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'cloud_lock_vault' })}
                  >
                    <Lock size={12} /> Lock Vault
                  </button>
                </>
              )}
              {(cs?.signedIn || cs?.pendingConfirmation) && (
                <button
                  className="btn btn-sm"
                  onClick={() => postToHost({ type: 'cloud_sign_out' })}
                >
                  Sign Out
                </button>
              )}
            </div>
          </div>

          {cs?.lastError && (
            <div
              style={{
                padding: '8px 10px',
                borderRadius: 8,
                background: 'rgba(239, 68, 68, 0.14)',
                border: '1px solid rgba(239, 68, 68, 0.35)',
                color: '#fca5a5',
                fontSize: 12,
              }}
            >
              {cs.lastError}
            </div>
          )}

          {saveCodeReveal && (
            <div
              style={{
                padding: 14,
                borderRadius: 10,
                background: 'rgba(16, 185, 129, 0.12)',
                border: '1px solid rgba(16, 185, 129, 0.4)',
                display: 'flex',
                flexDirection: 'column',
                gap: 8,
              }}
            >
              <div style={{ fontWeight: 700, fontSize: 13.5, display: 'flex', alignItems: 'center', gap: 6 }}>
                <KeyRound size={15} /> Emergency User Save Code Backup
              </div>
              <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                Keep this offline alongside your Email OTP + Security Questions to guarantee vault recovery.
              </div>
              <code
                style={{
                  fontSize: 13,
                  fontWeight: 700,
                  letterSpacing: '0.04em',
                  padding: '8px 10px',
                  borderRadius: 8,
                  background: 'rgba(0,0,0,0.35)',
                  userSelect: 'text',
                  wordBreak: 'break-all',
                }}
              >
                {saveCodeReveal}
              </code>
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <button
                  className="btn btn-sm btn-primary"
                  onClick={() => {
                    void navigator.clipboard?.writeText(saveCodeReveal);
                    setCopiedCode(true);
                  }}
                >
                  {copiedCode ? <Check size={12} /> : <Copy size={12} />} {copiedCode ? 'Copied' : 'Copy Code'}
                </button>
                <button className="btn btn-sm" onClick={() => downloadRecoveryText(saveCodeReveal)}>
                  <Download size={12} /> Download .txt Kit
                </button>
                <button
                  className="btn btn-sm"
                  onClick={() => postToHost({ type: 'cloud_ack_save_code' })}
                >
                  Dismiss
                </button>
              </div>
            </div>
          )}
        </div>
      </div>

      {!cs?.signedIn && !cs?.pendingConfirmation && (
        <div className="settings-group">
          <div className="settings-group-label">Profile Sign In, Creation &amp; OTP Recovery</div>
          <div className="card-section" style={{ padding: 14, gap: 10 }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
              <button
                className={`btn btn-sm ${authMode === 'signin' ? 'btn-primary' : ''}`}
                onClick={() => setAuthMode('signin')}
              >
                Sign In Existing
              </button>
              <button
                className={`btn btn-sm ${authMode === 'register' ? 'btn-primary' : ''}`}
                onClick={() => setAuthMode('register')}
              >
                Create Profile
              </button>
              <button
                className={`btn btn-sm ${authMode === 'forgot' ? 'btn-primary' : ''}`}
                onClick={() => setAuthMode('forgot')}
              >
                Forgot Password (OTP + Questions)
              </button>
            </div>

            {authMode !== 'forgot' ? (
              <>
                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                  <input
                    className="field-input"
                    type="email"
                    placeholder="you@example.com"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Account Password (12+ chars)"
                    value={accountPassword}
                    onChange={(e) => setAccountPassword(e.target.value)}
                  />
                </div>
                <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                  <button
                    className="btn btn-sm btn-primary"
                    disabled={cs?.syncing}
                    onClick={() =>
                      postToHost({
                        type: authMode === 'register' ? 'cloud_register' : 'cloud_sign_in',
                        email,
                        password: accountPassword,
                      })
                    }
                  >
                    <Cloud size={13} /> {authMode === 'register' ? 'Create Account & Send OTP' : 'Sign In & Auto-Restore'}
                  </button>
                  <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                    Uses built-in Brexzen Cloud Sync automatically.
                  </span>
                </div>
              </>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <div style={{ display: 'flex', gap: 8 }}>
                  <input
                    className="field-input"
                    type="email"
                    placeholder="Account email"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                  />
                  <button
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'cloud_forgot_password', email })}
                  >
                    Send Reset OTP
                  </button>
                </div>
                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                  <input
                    className="field-input"
                    placeholder="6-digit Email OTP"
                    value={confirmCode}
                    onChange={(e) => setConfirmCode(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="New Password (12+ chars)"
                    value={newMasterPass}
                    onChange={(e) => setNewMasterPass(e.target.value)}
                  />
                </div>
                <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Security Question 1 Answer"
                    value={secA1}
                    onChange={(e) => setSecA1(e.target.value)}
                  />
                  <input
                    className="field-input"
                    type="password"
                    placeholder="Security Question 2 Answer"
                    value={secA2}
                    onChange={(e) => setSecA2(e.target.value)}
                  />
                </div>
                <div>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={() =>
                      postToHost({
                        type: 'cloud_recover_secqa',
                        email,
                        otpCode: confirmCode,
                        newPassword: newMasterPass,
                        answers: [secA1.trim(), secA2.trim()],
                      })
                    }
                  >
                    <KeyRound size={12} /> Verify OTP + Security Questions &amp; Restore
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {cs?.pendingConfirmation && !cs?.signedIn && (
        <div className="settings-group">
          <div className="settings-group-label">Verify 6-Digit Email OTP</div>
          <div className="card-section" style={{ padding: 14, gap: 10 }}>
            <div style={{ display: 'flex', gap: 8 }}>
              <input
                className="field-input"
                placeholder="6-digit email OTP"
                value={confirmCode}
                onChange={(e) => setConfirmCode(e.target.value)}
              />
              <button
                className="btn btn-sm"
                onClick={() => postToHost({ type: 'cloud_resend_code', email })}
              >
                Resend
              </button>
              <button
                className="btn btn-sm btn-primary"
                onClick={() =>
                  postToHost({
                    type: 'cloud_confirm',
                    email,
                    code: confirmCode,
                    password: accountPassword,
                  })
                }
              >
                Verify &amp; Sign In
              </button>
            </div>
          </div>
        </div>
      )}

      {cs?.signedIn && !cs.envelopeInitialized && (
        <div className="settings-group">
          <div className="settings-group-label">Initialize Encrypted Vault &amp; Security Questions</div>
          <div className="card-section" style={{ padding: 14, gap: 10 }}>
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
              <input
                className="field-input"
                type="password"
                placeholder="Vault Passphrase (min 8 chars)"
                value={masterPassphrase}
                onChange={(e) => setMasterPassphrase(e.target.value)}
              />
              <input
                className="field-input"
                type="password"
                placeholder="Confirm Passphrase"
                value={confirmPassphrase}
                onChange={(e) => setConfirmPassphrase(e.target.value)}
              />
            </div>
            <label style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={rememberOnDevice}
                onChange={(e) => setRememberOnDevice(e.target.checked)}
              />
              Keep vault key sealed inside OS encrypted storage on this device
            </label>
            <div>
              <button
                className="btn btn-sm btn-primary"
                disabled={masterPassphrase.length < 8 || masterPassphrase !== confirmPassphrase}
                onClick={() => {
                  postToHost({
                    type: 'cloud_setup_vault',
                    masterPassphrase,
                    rememberOnDevice,
                  });
                  setMasterPassphrase('');
                  setConfirmPassphrase('');
                }}
              >
                <KeyRound size={13} /> Initialize Vault &amp; Start Syncing
              </button>
            </div>
          </div>
        </div>
      )}

      {cs?.signedIn && cs.envelopeInitialized && !cs.unlocked && (
        <div className="settings-group">
          <div className="settings-group-label">Unlock Cloud Vault</div>
          <div className="card-section" style={{ padding: 14, gap: 10 }}>
            <div style={{ display: 'flex', gap: 8 }}>
              <button
                className={`btn btn-sm ${unlockMode === 'passphrase' ? 'btn-primary' : ''}`}
                onClick={() => setUnlockMode('passphrase')}
              >
                Passphrase
              </button>
              <button
                className={`btn btn-sm ${unlockMode === 'savecode' ? 'btn-primary' : ''}`}
                onClick={() => setUnlockMode('savecode')}
              >
                User Save Code
              </button>
            </div>

            {unlockMode === 'passphrase' ? (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <input
                  className="field-input"
                  style={{ flex: '1 1 240px' }}
                  type="password"
                  placeholder="Enter Vault Passphrase"
                  value={masterPassphrase}
                  onChange={(e) => setMasterPassphrase(e.target.value)}
                />
                <button
                  className="btn btn-sm btn-primary"
                  onClick={() => {
                    postToHost({
                      type: 'cloud_unlock_passphrase',
                      masterPassphrase,
                      rememberOnDevice,
                    });
                    setMasterPassphrase('');
                  }}
                >
                  <Unlock size={13} /> Unlock &amp; Sync
                </button>
              </div>
            ) : (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                <input
                  className="field-input"
                  placeholder="BREX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
                  value={saveCodeInput}
                  onChange={(e) => setSaveCodeInput(e.target.value)}
                />
                <input
                  className="field-input"
                  type="password"
                  placeholder="Optional: set a new Passphrase (8+ chars)"
                  value={newMasterPass}
                  onChange={(e) => setNewMasterPass(e.target.value)}
                />
                <div>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={() => {
                      postToHost({
                        type: 'cloud_unlock_save_code',
                        saveCode: saveCodeInput,
                        newMasterPassphrase: newMasterPass,
                        rememberOnDevice,
                      });
                      setSaveCodeInput('');
                      setNewMasterPass('');
                    }}
                  >
                    <KeyRound size={13} /> Recover &amp; Sync Vault
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {cs?.signedIn && cs.unlocked && (
        <>
          <div className="settings-group">
            <div className="settings-group-label">Connected Devices (Windows, Linux &amp; Android)</div>
            <div className="card-section" style={{ padding: 14, gap: 8 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Simultaneous live sync active when unlocked.
                </span>
                <button
                  className="btn btn-sm"
                  onClick={() => postToHost({ type: 'cloud_refresh_devices' })}
                >
                  <RefreshCw size={12} /> Refresh List
                </button>
              </div>
              {(cs.connectedDevices ?? []).map((dev) => {
                const isSelf = dev.deviceId === cs.deviceId;
                return (
                  <div key={dev.deviceId} className="setting-row">
                    <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                      {deviceIcon(dev.platform)}
                      <div>
                        <div style={{ fontWeight: 600, fontSize: 12.5 }}>
                          {dev.deviceName} {isSelf ? '(This Device)' : ''}
                        </div>
                        <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                          {dev.platform} · {dev.engine} · Last seen {new Date(dev.lastSeenUtc).toLocaleTimeString()}
                        </div>
                      </div>
                    </div>
                    {!isSelf && (
                      <button
                        className="btn btn-sm btn-danger"
                        onClick={() => postToHost({ type: 'cloud_revoke_device', deviceId: dev.deviceId })}
                      >
                        Revoke
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          </div>

          <div className="settings-group">
            <div className="settings-group-label">Cloud Recovery Security Questions (Argon2id)</div>
            <div className="card-section" style={{ padding: 14, gap: 10 }}>
              <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                {cs.hasSecurityQuestions
                  ? 'Two encrypted recovery questions are saved on AWS alongside Email OTP.'
                  : 'Add 2 security questions so Email OTP password recovery also restores your E2EE vault.'}
              </div>
              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
                <select className="field-select" value={secQ1} onChange={(e) => setSecQ1(e.target.value)}>
                  {SECQA_PRESETS.map((q) => (
                    <option key={q} value={q}>
                      {q}
                    </option>
                  ))}
                </select>
                <input
                  className="field-input"
                  type="password"
                  placeholder="New Answer 1"
                  value={secA1}
                  onChange={(e) => setSecA1(e.target.value)}
                />
                <select className="field-select" value={secQ2} onChange={(e) => setSecQ2(e.target.value)}>
                  {SECQA_PRESETS.map((q) => (
                    <option key={q} value={q}>
                      {q}
                    </option>
                  ))}
                </select>
                <input
                  className="field-input"
                  type="password"
                  placeholder="New Answer 2"
                  value={secA2}
                  onChange={(e) => setSecA2(e.target.value)}
                />
              </div>
              <div>
                <button
                  className="btn btn-sm btn-primary"
                  disabled={secA1.trim().length < 2 || secA2.trim().length < 2}
                  onClick={() => {
                    postToHost({
                      type: 'cloud_save_secqa',
                      questions: [secQ1, secQ2],
                      answers: [secA1.trim(), secA2.trim()],
                    });
                    setSecA1('');
                    setSecA2('');
                  }}
                >
                  <ShieldCheck size={12} /> {cs.hasSecurityQuestions ? 'Update Security Questions' : 'Save Security Questions'}
                </button>
              </div>
            </div>
          </div>
        </>
      )}

      <div className="settings-group">
        <div className="settings-group-label">Synced Categories &amp; Portable Backup</div>
        <div className="card-section" style={{ padding: 14, gap: 10 }}>
          {(
            [
              ['cloudSyncPasswords', 'Passwords Vault, Contact Card & AI API Keys', s.cloudSyncPasswords ?? true],
              ['cloudSyncProfile', 'User Profile, Member ID Card & Security Preferences', s.cloudSyncProfile ?? true],
              ['cloudSyncSpacesBookmarks', 'Spaces, Pinned Tabs, Open Tabs, Bookmarks & Decks', s.cloudSyncSpacesBookmarks ?? true],
              ['cloudSyncHistoryRules', 'Browsing History, Veil Rules, Site Styles & Permissions', s.cloudSyncHistoryRules ?? true],
            ] as const
          ).map(([key, label, checked]) => (
            <label key={key} style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 13 }}>
              <span>{label}</span>
              <input
                type="checkbox"
                checked={checked}
                onChange={(e) =>
                  postToHost({ type: 'update_settings', patch: { [key]: e.target.checked } })
                }
              />
            </label>
          ))}

          <div style={{ borderTop: '1px solid var(--border-subtle)', paddingTop: 10, display: 'flex', flexDirection: 'column', gap: 8 }}>
            <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
              <div style={{ fontWeight: 500, fontSize: 12.5 }}>Portable Encrypted Archive (.brexenc)</div>
              <button
                className="btn btn-sm btn-ghost"
                onClick={() => setShowEmergencyCode((p) => !p)}
              >
                {showEmergencyCode ? 'Hide Advanced Backup' : 'Advanced Backup'}
              </button>
            </div>
            {showEmergencyCode && (
              <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
                <input
                  className="field-input"
                  style={{ flex: '1 1 220px' }}
                  type="password"
                  placeholder="Passphrase or BREX-XXXX Save Code"
                  value={offlineSecret}
                  onChange={(e) => setOfflineSecret(e.target.value)}
                />
                <label style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12 }}>
                  <input
                    type="checkbox"
                    checked={offlineUseCode}
                    onChange={(e) => setOfflineUseCode(e.target.checked)}
                  />
                  Use Save Code
                </label>
                <button
                  className="btn btn-sm"
                  onClick={() =>
                    postToHost({
                      type: 'cloud_export_backup',
                      masterPassphrase: offlineSecret,
                    })
                  }
                >
                  <Download size={12} /> Export .brexenc
                </button>
                <button
                  className="btn btn-sm"
                  onClick={() =>
                    postToHost({
                      type: 'cloud_import_backup',
                      secret: offlineSecret,
                      useSaveCode: offlineUseCode,
                    })
                  }
                >
                  <Upload size={12} /> Restore .brexenc
                </button>
              </div>
            )}
          </div>

          {cs?.signedIn && (
            <div style={{ display: 'flex', justifyContent: 'flex-end', paddingTop: 6 }}>
              {!confirmDelete ? (
                <button className="btn btn-sm btn-danger" onClick={() => setConfirmDelete(true)}>
                  <Trash2 size={12} /> Delete Cloud Account
                </button>
              ) : (
                <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                  <span style={{ fontSize: 12, color: '#fca5a5' }}>Permanently wipe server S3 + DynamoDB + Cognito?</span>
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={() => {
                      postToHost({ type: 'cloud_delete_account' });
                      setConfirmDelete(false);
                    }}
                  >
                    Confirm Wipe
                  </button>
                  <button className="btn btn-sm" onClick={() => setConfirmDelete(false)}>
                    Cancel
                  </button>
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
