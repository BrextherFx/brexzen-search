import { useMemo, useRef, useState } from 'react';
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Compass,
  Eye,
  EyeOff,
  KeyRound,
  MailCheck,
  ShieldCheck,
} from 'lucide-react';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { appAssetUrl, OFFICIAL_SWATCH_FALLBACK } from '../../utils/browser';

const SETUP_STEPS = [
  { key: 'look', label: '1. Look' },
  { key: 'account', label: '2. Login & OTP' },
  { key: 'security', label: '3. Security Questions' },
  { key: 'identity', label: '4. Member ID' },
];

const SUGGESTED_ROLES = [
  'Developer',
  'Designer',
  'Student',
  'Founder',
  'Researcher',
  'Creator',
];

const SECURITY_QUESTION_PRESETS = [
  'What city did you grow up in?',
  "What was your first pet's name?",
  'What was the name of your first school?',
  'What is your favorite book or movie?',
  'What street did you live on as a child?',
  "What is your mother's maiden name?",
];

export function WelcomeModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const [step, setStep] = useState(0);

  const s = snapshot?.settings;
  const cs = snapshot?.cloudSync;
  const activeSpace =
    snapshot?.spaces.find((sp) => sp.id === snapshot.activeSpaceId) ?? snapshot?.spaces[0];

  // Identity / Member ID
  const [firstName, setFirstName] = useState(() => s?.memberFirstName || '');
  const [age, setAge] = useState(() => s?.memberAge || '');
  const [role, setRole] = useState(() => s?.memberRole || 'Developer');
  const [validationMsg, setValidationMsg] = useState('');

  // Cloud Account + OTP + Forgot Password
  const [authTab, setAuthTab] = useState<'register' | 'signin' | 'forgot'>('register');
  const [email, setEmail] = useState(() => cs?.email || '');
  const [accountPassword, setAccountPassword] = useState('');
  const [showPw, setShowPw] = useState(false);
  const [otpDigits, setOtpDigits] = useState<string[]>(['', '', '', '', '', '']);
  const [forgotOtpSent, setForgotOtpSent] = useState(false);
  const [unlockPassphrase, setUnlockPassphrase] = useState('');
  const otpRefs = useRef<Array<HTMLInputElement | null>>([]);

  // 2 Cloud Security Questions
  const [q1, setQ1] = useState(
    () => cs?.securityQuestions?.[0] || SECURITY_QUESTION_PRESETS[0],
  );
  const [q2, setQ2] = useState(
    () => cs?.securityQuestions?.[1] || SECURITY_QUESTION_PRESETS[1],
  );
  const [a1, setA1] = useState('');
  const [a2, setA2] = useState('');
  const [showAnswers, setShowAnswers] = useState(false);

  const generatedId = useMemo(
    () => s?.memberIdNumber || String(20037 + Math.floor(Math.random() * 8000)).padStart(6, '0'),
    [s?.memberIdNumber],
  );

  if (!snapshot || !s) return null;

  const otpCode = otpDigits.join('');

  const handleOtpInput = (idx: number, raw: string) => {
    const clean = raw.replace(/\D/g, '');
    if (clean.length > 1) {
      const sliced = clean.slice(0, 6).split('');
      const next = [...otpDigits];
      for (let i = 0; i < 6; i++) {
        next[i] = sliced[i] || '';
      }
      setOtpDigits(next);
      const focusIdx = Math.min(5, sliced.length);
      otpRefs.current[focusIdx]?.focus();
      return;
    }
    const next = [...otpDigits];
    next[idx] = clean;
    setOtpDigits(next);
    if (clean && idx < 5) {
      otpRefs.current[idx + 1]?.focus();
    }
  };

  const handleOtpKeyDown = (idx: number, e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Backspace' && !otpDigits[idx] && idx > 0) {
      otpRefs.current[idx - 1]?.focus();
    }
  };

  const persistIdentityAndFinish = (navigateTo?: string, validateId = false) => {
    const trimmedName = firstName.trim();
    const trimmedAge = age.trim();
    const trimmedRole = role.trim();

    if (validateId && (!trimmedName || !trimmedAge || !trimmedRole)) {
      setValidationMsg('Enter your First Name, Age, and Role to mint your Brexzen Member ID.');
      return;
    }

    postToHost({
      type: 'update_settings',
      patch: {
        welcomed: true,
        ...(trimmedName ? { memberFirstName: trimmedName } : {}),
        ...(trimmedAge ? { memberAge: trimmedAge } : {}),
        ...(trimmedRole ? { memberRole: trimmedRole } : {}),
        memberIdNumber: generatedId,
      },
    });
    closeAllModals();
    if (navigateTo) {
      postToHost({ type: 'navigate', input: navigateTo });
    }
  };

  const handlePrimaryAuthSubmit = () => {
    setValidationMsg('');
    if (!email.trim() || !email.includes('@')) {
      setValidationMsg('Enter a valid email address.');
      return;
    }
    if (authTab === 'register') {
      if (accountPassword.length < 12) {
        setValidationMsg('Use at least 12 characters for your account password.');
        return;
      }
      postToHost({
        type: 'cloud_register',
        email: email.trim(),
        password: accountPassword,
      });
    } else if (authTab === 'signin') {
      if (!accountPassword) {
        setValidationMsg('Enter your account password.');
        return;
      }
      postToHost({
        type: 'cloud_sign_in',
        email: email.trim(),
        password: accountPassword,
      });
    } else {
      postToHost({
        type: 'cloud_forgot_password',
        email: email.trim(),
      });
      setForgotOtpSent(true);
    }
  };

  const handleSaveSecurityAndSync = () => {
    setValidationMsg('');
    if (a1.trim().length < 2 || a2.trim().length < 2) {
      setValidationMsg('Answer both Security Questions (2+ characters each) so you can recover your vault.');
      return;
    }
    if (cs?.signedIn && !cs.envelopeInitialized) {
      const passToUse = accountPassword.length >= 8 ? accountPassword : unlockPassphrase;
      if (passToUse.length < 8) {
        setValidationMsg('Enter an 8+ character password in Step 2 (or below) to lock your vault.');
        return;
      }
      postToHost({
        type: 'cloud_setup_vault',
        masterPassphrase: passToUse,
        rememberOnDevice: true,
        questions: [q1, q2],
        answers: [a1.trim(), a2.trim()],
      });
      setStep(3);
      return;
    }
    if (cs?.signedIn && cs.unlocked) {
      postToHost({
        type: 'cloud_save_secqa',
        questions: [q1, q2],
        answers: [a1.trim(), a2.trim()],
      });
      setStep(3);
      return;
    }
    setValidationMsg('Sign in or confirm your 6-digit Email OTP in Step 2 first.');
  };

  return (
    <div className="setup-backdrop">
      <div
        className={`setup-shell ${step >= 1 ? 'is-wide' : ''}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="setup-topbar">
          <div className="setup-brand">
            <img
              src={appAssetUrl('/icon.png')}
              alt=""
              style={{ width: 22, height: 22, borderRadius: 6 }}
            />
            <div>
              <div style={{ fontWeight: 650, fontSize: 13 }}>Brexzen Search</div>
              <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                Profile &amp; Cloud Setup · Syncs across Windows, Linux &amp; Android
              </div>
            </div>
          </div>

          <div className="setup-progress-track" role="tablist" aria-label="Onboarding steps">
            {SETUP_STEPS.map((st, idx) => (
              <button
                key={st.key}
                type="button"
                title={st.label}
                aria-label={st.label}
                aria-selected={idx === step}
                className={`setup-step-bar ${idx === step ? 'is-active' : idx < step ? 'is-done' : ''}`}
                onClick={() => {
                  setValidationMsg('');
                  setStep(idx);
                }}
              />
            ))}
          </div>

          <button
            type="button"
            className="btn btn-sm btn-ghost"
            onClick={() => persistIdentityAndFinish()}
          >
            Use Local Only
          </button>
        </div>

        <div className="setup-content">
          {step === 0 && (
            <>
              <div className="setup-hero-head">
                <img
                  src={appAssetUrl('/icon.png')}
                  alt="Brexzen Search Logo"
                  className="setup-hero-emblem"
                />
                <h2>Meet Brexzen Search</h2>
                <p>Quiet, fast workspace with zero-knowledge sync everywhere.</p>
              </div>

              <div className="setup-look-grid">
                <button
                  type="button"
                  className={`setup-look-card ${s.look === 'dark' || s.homeTheme === 'orbitalEclipse' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'dark', homeTheme: 'orbitalEclipse' } })
                  }
                >
                  <div
                    className="setup-look-preview dark"
                    style={{ background: 'radial-gradient(circle at 22% 52%, #9b3520 0%, #2b1411 32%, #090a0e 76%)' }}
                  >
                    <div style={{ width: 20, borderRadius: 5, background: 'rgba(255,255,255,0.1)' }} />
                    <div style={{ flex: 1, borderRadius: 5, background: 'rgba(255,255,255,0.04)' }} />
                  </div>
                  <div className="setup-look-label">Eclipse Noir</div>
                </button>

                <button
                  type="button"
                  className={`setup-look-card ${s.look === 'light' || s.homeTheme === 'orbitalZenith' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'light', homeTheme: 'orbitalZenith' } })
                  }
                >
                  <div
                    className="setup-look-preview light"
                    style={{ background: 'radial-gradient(circle at 50% 45%, #3d4856 0%, #9fb1c4 18%, #ebe8e1 58%)' }}
                  >
                    <div style={{ width: 20, borderRadius: 5, background: 'rgba(15,23,42,0.12)' }} />
                    <div style={{ flex: 1, borderRadius: 5, background: 'rgba(255,255,255,0.62)' }} />
                  </div>
                  <div className="setup-look-label">Zenith Ivory</div>
                </button>

                <button
                  type="button"
                  className={`setup-look-card ${s.homeTheme === 'horizonBlue' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'dark', homeTheme: 'horizonBlue' } })
                  }
                >
                  <div className="setup-look-preview horizon">
                    <div style={{ width: 20, borderRadius: 5, background: 'rgba(147,197,253,0.22)' }} />
                    <div style={{ flex: 1, borderRadius: 5, background: 'rgba(255,255,255,0.08)' }} />
                  </div>
                  <div className="setup-look-label">Horizon Blue</div>
                </button>
              </div>

              <div className="setup-row-list">
                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Privacy Shield</div>
                    <div className="setup-row-desc">Blocks trackers, strips telemetry params &amp; sends GPC</div>
                  </div>
                  <button
                    type="button"
                    className={`btn btn-sm ${s.shieldEnabled ? 'btn-primary' : ''}`}
                    onClick={() =>
                      postToHost({
                        type: 'update_settings',
                        patch: { shieldEnabled: !s.shieldEnabled },
                      })
                    }
                  >
                    {s.shieldEnabled ? 'Active' : 'Paused'}
                  </button>
                </div>
                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Windows Default Browser</div>
                    <div className="setup-row-desc">Open links cleanly inside Brexzen Search</div>
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => persistIdentityAndFinish('search://importing')}
                    >
                      Import Data
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => postToHost({ type: 'set_default_browser' })}
                    >
                      <Compass size={12} /> Set Default
                    </button>
                  </div>
                </div>
              </div>
            </>
          )}

          {step === 1 && (
            <div className="setup-grid-2col">
              <div className="setup-panel">
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                  <div className="setup-auth-tabs" role="tablist">
                    <button
                      type="button"
                      className={`setup-auth-tab ${authTab === 'register' ? 'is-active' : ''}`}
                      onClick={() => {
                        setValidationMsg('');
                        setAuthTab('register');
                      }}
                    >
                      Create Profile
                    </button>
                    <button
                      type="button"
                      className={`setup-auth-tab ${authTab === 'signin' ? 'is-active' : ''}`}
                      onClick={() => {
                        setValidationMsg('');
                        setAuthTab('signin');
                      }}
                    >
                      Sign In (Restore Data)
                    </button>
                    <button
                      type="button"
                      className={`setup-auth-tab ${authTab === 'forgot' ? 'is-active' : ''}`}
                      onClick={() => {
                        setValidationMsg('');
                        setAuthTab('forgot');
                      }}
                    >
                      Forgot Password
                    </button>
                  </div>

                  {cs?.signedIn && (
                    <span className="sync-ok-tag">
                      <ShieldCheck size={12} style={{ display: 'inline', verticalAlign: '-2px' }} /> Cloud Connected
                    </span>
                  )}
                </div>

                {!cs?.signedIn ? (
                  <>
                    <div style={{ display: 'grid', gridTemplateColumns: authTab === 'forgot' ? '1fr' : '1fr 1fr', gap: 10 }}>
                      <label className="setup-field-label">
                        Email Address
                        <input
                          className="field-input"
                          name="cloudEmail"
                          type="email"
                          placeholder="you@example.com"
                          value={email}
                          onChange={(e) => setEmail(e.target.value)}
                        />
                      </label>

                      {authTab !== 'forgot' && (
                        <label className="setup-field-label">
                          {authTab === 'register' ? 'Create Password (12+ chars)' : 'Account Password'}
                          <div style={{ position: 'relative', display: 'flex', alignItems: 'center' }}>
                            <input
                              className="field-input"
                              name="cloudPassword"
                              type={showPw ? 'text' : 'password'}
                              style={{ width: '100%', paddingRight: 32 }}
                              placeholder="Min 12 characters"
                              value={accountPassword}
                              onChange={(e) => setAccountPassword(e.target.value)}
                            />
                            <button
                              type="button"
                              className="icon-btn"
                              style={{ position: 'absolute', right: 3, width: 24, height: 24 }}
                              onClick={() => setShowPw((p) => !p)}
                              title={showPw ? 'Hide password' : 'Show password'}
                            >
                              {showPw ? <EyeOff size={13} /> : <Eye size={13} />}
                            </button>
                          </div>
                        </label>
                      )}
                    </div>

                    <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                      <button
                        type="button"
                        className="btn btn-primary"
                        disabled={Boolean(cs?.syncing)}
                        onClick={handlePrimaryAuthSubmit}
                      >
                        <MailCheck size={14} />{' '}
                        {authTab === 'register'
                          ? 'Send Email OTP & Create Profile'
                          : authTab === 'signin'
                            ? 'Sign In & Restore All Data'
                            : 'Send Password Reset OTP'}
                      </button>
                      <span style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                        Encrypted before leaving your device. No raw server config required.
                      </span>
                    </div>

                    {(cs?.pendingConfirmation || (authTab === 'forgot' && forgotOtpSent)) && (
                      <div style={{ borderTop: '1px solid var(--border-subtle)', paddingTop: 12, display: 'flex', flexDirection: 'column', gap: 10 }}>
                        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                          <span style={{ fontSize: 12, fontWeight: 600 }}>6-Digit Email OTP Verification Code</span>
                          <button
                            type="button"
                            className="btn btn-sm btn-ghost"
                            onClick={() =>
                              postToHost({
                                type: authTab === 'forgot' ? 'cloud_forgot_password' : 'cloud_resend_code',
                                email: email.trim(),
                              })
                            }
                          >
                            Resend code
                          </button>
                        </div>
                        <div className="otp-digit-grid">
                          {otpDigits.map((d, idx) => (
                            <input
                              key={idx}
                              ref={(el) => {
                                otpRefs.current[idx] = el;
                              }}
                              className="otp-digit-box"
                              inputMode="numeric"
                              maxLength={6}
                              value={d}
                              onChange={(e) => handleOtpInput(idx, e.target.value)}
                              onKeyDown={(e) => handleOtpKeyDown(idx, e)}
                              aria-label={`OTP digit ${idx + 1}`}
                            />
                          ))}
                        </div>

                        {authTab === 'forgot' && (
                          <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                            <input
                              className="field-input"
                              type="password"
                              placeholder="New Account Password (12+ chars)"
                              value={accountPassword}
                              onChange={(e) => setAccountPassword(e.target.value)}
                            />
                            <input
                              className="field-input"
                              type="password"
                              placeholder="Security Question 1 Answer"
                              value={a1}
                              onChange={(e) => setA1(e.target.value)}
                            />
                            <input
                              className="field-input"
                              type="password"
                              placeholder="Security Question 2 Answer"
                              value={a2}
                              onChange={(e) => setA2(e.target.value)}
                            />
                            <button
                              type="button"
                              className="btn btn-primary"
                              disabled={otpCode.length !== 6 || accountPassword.length < 12}
                              onClick={() =>
                                postToHost({
                                  type: 'cloud_recover_secqa',
                                  email: email.trim(),
                                  otpCode,
                                  newPassword: accountPassword,
                                  answers: [a1.trim(), a2.trim()],
                                })
                              }
                            >
                              Verify OTP + Questions &amp; Restore Vault
                            </button>
                          </div>
                        )}

                        {authTab !== 'forgot' && (
                          <button
                            type="button"
                            className="btn btn-primary"
                            disabled={otpCode.length !== 6}
                            onClick={() =>
                              postToHost({
                                type: 'cloud_confirm',
                                email: email.trim(),
                                code: otpCode,
                                password: accountPassword,
                              })
                            }
                          >
                            Verify 6-Digit OTP &amp; Continue
                          </button>
                        )}
                      </div>
                    )}
                  </>
                ) : (
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                    <div style={{ fontSize: 13.5, fontWeight: 600 }}>
                      Signed in as {cs.email}
                    </div>
                    <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                      {cs.unlocked
                        ? 'Your E2EE vault is unlocked and syncing History, Tabs, Passwords, and Member ID.'
                        : cs.envelopeInitialized
                          ? 'Enter your vault passphrase below to finish restoring data on this device.'
                          : 'Continue to Step 3 to add your 2 Cloud Security Questions and initialize sync.'}
                    </div>
                    {cs.envelopeInitialized && !cs.unlocked && (
                      <div style={{ display: 'flex', gap: 8 }}>
                        <input
                          className="field-input"
                          type="password"
                          placeholder="Master Passphrase"
                          value={unlockPassphrase}
                          onChange={(e) => setUnlockPassphrase(e.target.value)}
                        />
                        <button
                          type="button"
                          className="btn btn-primary"
                          onClick={() =>
                            postToHost({
                              type: 'cloud_unlock_passphrase',
                              masterPassphrase: unlockPassphrase,
                              rememberOnDevice: true,
                            })
                          }
                        >
                          Unlock Vault
                        </button>
                      </div>
                    )}
                    <div style={{ display: 'flex', gap: 8 }}>
                      <button
                        type="button"
                        className="btn btn-primary"
                        onClick={() => setStep(cs.hasSecurityQuestions ? 3 : 2)}
                      >
                        {cs.hasSecurityQuestions ? 'Review Member ID →' : 'Set Up Security Questions →'}
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => postToHost({ type: 'cloud_sign_out' })}
                      >
                        Switch Account
                      </button>
                    </div>
                  </div>
                )}

                {(cs?.lastError || validationMsg) && (
                  <div style={{ fontSize: 11.5, color: '#fca5a5' }}>
                    {validationMsg || cs?.lastError}
                  </div>
                )}
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <BrexMemberIdCard
                  firstName={firstName || email.split('@')[0] || 'Member'}
                  age={age}
                  role={role}
                  spaceName={activeSpace?.name || 'Personal'}
                  spaceHex={activeSpace?.colourHex || '#6366f1'}
                  memberIdNumber={generatedId}
                  compact
                  shieldEnabled={s.shieldEnabled}
                  aiEnabled={s.aiEnabled}
                />
                <div className="sync-summary-card">
                  <div style={{ fontSize: 12.5, fontWeight: 600 }}>Real-Time Multi-Device Sync</div>
                  <div className="sync-summary-row">
                    <span>Browsing History, Tabs &amp; Sessions</span>
                    <span className="sync-ok-tag">Windows · Linux · Android</span>
                  </div>
                  <div className="sync-summary-row">
                    <span>Saved Passwords, Vault &amp; AI Keys</span>
                    <span className="sync-ok-tag">E2EE AES-256-GCM</span>
                  </div>
                  <div className="sync-summary-row">
                    <span>Bookmarks, Spaces &amp; Pin Folders</span>
                    <span className="sync-ok-tag">Auto-Sync Active</span>
                  </div>
                  <div className="sync-summary-row">
                    <span>Member ID, Preferences &amp; Shield Rules</span>
                    <span className="sync-ok-tag">Instant Restore</span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {step === 2 && (
            <div className="setup-grid-2col">
              <div className="setup-panel">
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 8 }}>
                  <div>
                    <div style={{ fontSize: 14, fontWeight: 600 }}>Cloud Recovery Security Questions</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Hashed locally with Argon2id zero-knowledge proofs before upload.
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm btn-ghost"
                    onClick={() => setShowAnswers((p) => !p)}
                  >
                    {showAnswers ? <EyeOff size={13} /> : <Eye size={13} />}
                  </button>
                </div>

                <label className="setup-field-label">
                  Security Question 1
                  <select
                    className="field-select"
                    value={q1}
                    onChange={(e) => setQ1(e.target.value)}
                  >
                    {SECURITY_QUESTION_PRESETS.map((q) => (
                      <option key={q} value={q}>
                        {q}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="setup-field-label">
                  Answer 1 (Saved Encrypted)
                  <input
                    className="field-input"
                    type={showAnswers ? 'text' : 'password'}
                    placeholder="Type answer 1…"
                    value={a1}
                    onChange={(e) => setA1(e.target.value)}
                  />
                </label>

                <label className="setup-field-label">
                  Security Question 2
                  <select
                    className="field-select"
                    value={q2}
                    onChange={(e) => setQ2(e.target.value)}
                  >
                    {SECURITY_QUESTION_PRESETS.map((q) => (
                      <option key={q} value={q}>
                        {q}
                      </option>
                    ))}
                  </select>
                </label>

                <label className="setup-field-label">
                  Answer 2 (Saved Encrypted)
                  <input
                    className="field-input"
                    type={showAnswers ? 'text' : 'password'}
                    placeholder="Type answer 2…"
                    value={a2}
                    onChange={(e) => setA2(e.target.value)}
                  />
                </label>

                {cs?.signedIn && !cs.envelopeInitialized && accountPassword.length < 8 && (
                  <label className="setup-field-label">
                    Vault Passphrase (8+ chars)
                    <input
                      className="field-input"
                      type="password"
                      placeholder="Choose vault encryption passphrase"
                      value={unlockPassphrase}
                      onChange={(e) => setUnlockPassphrase(e.target.value)}
                    />
                  </label>
                )}

                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
                  <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                    <KeyRound size={12} style={{ display: 'inline', verticalAlign: '-2px' }} /> AES-256-GCM Zero-Knowledge
                  </span>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={handleSaveSecurityAndSync}
                  >
                    Save Questions &amp; Enable Sync →
                  </button>
                </div>

                {(cs?.lastError || validationMsg) && (
                  <div style={{ fontSize: 11.5, color: '#fca5a5' }}>
                    {validationMsg || cs?.lastError}
                  </div>
                )}
              </div>

              <div className="sync-summary-card">
                <div style={{ fontSize: 13, fontWeight: 600 }}>Why Security Questions Matter</div>
                <p style={{ fontSize: 12, color: 'var(--text-secondary)', lineHeight: 1.5 }}>
                  Unlike normal websites, Brexzen never sees your vault password. Saving two encrypted answers alongside your 6-digit Email OTP guarantees you can recover every password, tab, and Member ID cleanly on any Windows, Linux, or Android device.
                </p>
                {cs?.hasSecurityQuestions && (
                  <div className="sync-summary-row" style={{ paddingTop: 6 }}>
                    <span>Existing Questions Saved</span>
                    <span className="sync-ok-tag">Active on Cloud ✓</span>
                  </div>
                )}
                {snapshot.cloudSaveCodeReveal && (
                  <div style={{ paddingTop: 8, borderTop: '1px solid var(--border-subtle)', fontSize: 11.5 }}>
                    <div style={{ fontWeight: 600, marginBottom: 4 }}>Emergency User Save Code</div>
                    <code style={{ wordBreak: 'break-all' }}>{snapshot.cloudSaveCodeReveal}</code>
                  </div>
                )}
              </div>
            </div>
          )}

          {step === 3 && (
            <div className="setup-id-split">
              <div className="setup-id-form">
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 600, letterSpacing: '-0.02em' }}>
                    Create your Brexzen ID
                  </h2>
                  <p style={{ color: 'var(--text-secondary)', fontSize: 12.5, marginTop: 4 }}>
                    Personalize your workspace card. It syncs across all your devices once cloud sync is active.
                  </p>
                </div>

                <div className="setup-form-row-2">
                  <label className="setup-field-label">
                    First Name
                    <input
                      className="field-input"
                      name="memberFirstName"
                      placeholder="e.g. Alex"
                      value={firstName}
                      onChange={(e) => {
                        setValidationMsg('');
                        setFirstName(e.target.value);
                      }}
                    />
                  </label>

                  <label className="setup-field-label">
                    Age
                    <input
                      className="field-input"
                      name="memberAge"
                      type="number"
                      min={10}
                      max={120}
                      placeholder="21"
                      value={age}
                      onChange={(e) => {
                        setValidationMsg('');
                        setAge(e.target.value);
                      }}
                    />
                  </label>
                </div>

                <div className="setup-field-label">
                  <span>Role</span>
                  <div className="setup-role-chips">
                    {SUGGESTED_ROLES.map((r) => (
                      <button
                        key={r}
                        type="button"
                        className={`setup-role-chip ${role.trim().toLowerCase() === r.toLowerCase() ? 'is-active' : ''}`}
                        onClick={() => {
                          setValidationMsg('');
                          setRole(r);
                        }}
                      >
                        {r}
                      </button>
                    ))}
                  </div>
                  <input
                    className="field-input"
                    name="memberRole"
                    placeholder="Or type your role (e.g. Indie Hacker)…"
                    value={role}
                    onChange={(e) => {
                      setValidationMsg('');
                      setRole(e.target.value);
                    }}
                  />
                </div>

                {activeSpace && (
                  <div className="setup-field-label">
                    <span>Space Accent</span>
                    <div className="theme-swatches" style={{ justifyContent: 'flex-start' }}>
                      {OFFICIAL_SWATCH_FALLBACK.map((sw) => (
                        <button
                          key={sw.theme}
                          type="button"
                          title={sw.name}
                          className={`theme-swatch ${activeSpace.colourHex.toLowerCase() === sw.hex.toLowerCase() ? 'is-selected' : ''}`}
                          style={{
                            '--swatch': sw.hex,
                            '--swatch-2': sw.secondary,
                          } as React.CSSProperties}
                          onClick={() =>
                            postToHost({
                              type: 'update_space',
                              spaceId: activeSpace.id,
                              colourHex: sw.hex,
                            })
                          }
                        />
                      ))}
                    </div>
                  </div>
                )}

                {validationMsg && (
                  <div style={{ fontSize: 11.5, color: '#fca5a5' }}>{validationMsg}</div>
                )}
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
                <BrexMemberIdCard
                  firstName={firstName}
                  age={age}
                  role={role}
                  spaceName={activeSpace?.name || 'Personal'}
                  spaceHex={activeSpace?.colourHex || '#6366f1'}
                  memberIdNumber={generatedId}
                  preview
                  shieldEnabled={s.shieldEnabled}
                  aiEnabled={s.aiEnabled}
                />
                <div className="sync-summary-card">
                  <div className="sync-summary-row">
                    <span>Profile &amp; Cloud Sync</span>
                    <span className="sync-ok-tag">
                      {cs?.unlocked ? 'Cloud Linked ✓' : 'Ready to Sync'}
                    </span>
                  </div>
                  <div className="sync-summary-row">
                    <span>OTP &amp; Recovery Questions</span>
                    <span className="sync-ok-tag">
                      {cs?.hasSecurityQuestions ? 'Saved (2 Qs + OTP)' : 'Add anytime in Profile'}
                    </span>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>

        <div className="setup-footer">
          <button
            type="button"
            className="btn btn-sm btn-ghost"
            disabled={step === 0}
            onClick={() => {
              setValidationMsg('');
              setStep((p) => Math.max(0, p - 1));
            }}
          >
            <ChevronLeft size={14} /> Back
          </button>

          <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
            {step + 1} / {SETUP_STEPS.length}
          </div>

          <div style={{ display: 'flex', gap: 8 }}>
            {step < SETUP_STEPS.length - 1 ? (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => setStep((p) => Math.min(SETUP_STEPS.length - 1, p + 1))}
              >
                {step === 1 && !cs?.signedIn ? 'Skip Cloud & Continue' : 'Continue'}{' '}
                <ChevronRight size={14} />
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => persistIdentityAndFinish(undefined, true)}
              >
                <Check size={14} /> Mint ID &amp; Start Browsing
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
