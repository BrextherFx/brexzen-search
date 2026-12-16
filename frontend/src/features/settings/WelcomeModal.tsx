import { useMemo, useState } from 'react';
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Compass,
  Sparkles,
} from 'lucide-react';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { appAssetUrl, OFFICIAL_SWATCH_FALLBACK } from '../../utils/browser';

const SETUP_STEPS = [
  { key: 'look', label: 'Look' },
  { key: 'workspace', label: 'Workspace' },
  { key: 'privacy', label: 'Privacy & AI' },
  { key: 'identity', label: 'Your ID' },
];

const SUGGESTED_ROLES = [
  'Developer',
  'Designer',
  'Student',
  'Founder',
  'Researcher',
  'Creator',
];

export function WelcomeModal() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const closeAllModals = useBrowserStore((s) => s.closeAllModals);
  const [step, setStep] = useState(0);

  const s = snapshot?.settings;
  const activeSpace = snapshot?.spaces.find((sp) => sp.id === snapshot.activeSpaceId) ?? snapshot?.spaces[0];

  const [firstName, setFirstName] = useState(() => s?.memberFirstName || '');
  const [age, setAge] = useState(() => s?.memberAge || '');
  const [role, setRole] = useState(() => s?.memberRole || 'Developer');
  const [validationMsg, setValidationMsg] = useState('');

  const generatedId = useMemo(
    () => s?.memberIdNumber || String(20037 + Math.floor(Math.random() * 8000)).padStart(6, '0'),
    [s?.memberIdNumber],
  );

  if (!snapshot || !s) return null;

  const persistIdentityAndFinish = (navigateTo?: string, validateId = false) => {
    const trimmedName = firstName.trim();
    const trimmedAge = age.trim();
    const trimmedRole = role.trim();

    if (validateId && (!trimmedName || !trimmedAge || !trimmedRole)) {
      setValidationMsg('Enter your First Name, Age, and Role to mint your Brexzen Search Member ID.');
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

  return (
    <div className="setup-backdrop">
      <div
        className={`setup-shell ${step === 3 ? 'is-wide' : ''}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="setup-topbar">
          <div className="setup-brand">
            <img src={appAssetUrl('/icon.png')} alt="" style={{ width: 20, height: 20, borderRadius: 5 }} />
            <span style={{ fontWeight: 650, fontSize: 13 }}>Brexzen Search</span>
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
            Skip Setup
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
                <p>Fast, quiet browser designed for calm focus.</p>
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

              <div style={{ display: 'flex', justifyContent: 'center' }}>
                <button
                  type="button"
                  className="btn btn-sm btn-ghost"
                  onClick={() => persistIdentityAndFinish('search://importing')}
                >
                  Import Bookmarks &amp; Passwords…
                </button>
              </div>
            </>
          )}

          {step === 1 && (
            <>
              <div className="setup-hero-head">
                <h2>Workspace Essentials</h2>
                <p>Focused navigation and clean split spaces out of the box.</p>
              </div>

              <div className="setup-row-list">
                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Floating Search on New Tab</div>
                    <div className="setup-row-desc">Press Ctrl+T or Ctrl+L for the centered Omnibox</div>
                  </div>
                  <button
                    type="button"
                    className={`btn btn-sm ${s.newTabOpensOmnibox ? 'btn-primary' : ''}`}
                    onClick={() =>
                      postToHost({
                        type: 'update_settings',
                        patch: { newTabOpensOmnibox: !s.newTabOpensOmnibox },
                      })
                    }
                  >
                    {s.newTabOpensOmnibox ? 'On' : 'Off'}
                  </button>
                </div>

                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Instant Split View Search</div>
                    <div className="setup-row-desc">Ctrl+Alt+N focuses inline Split Pane search</div>
                  </div>
                  <button
                    type="button"
                    className={`btn btn-sm ${s.splitOpensSearch ? 'btn-primary' : ''}`}
                    onClick={() =>
                      postToHost({
                        type: 'update_settings',
                        patch: { splitOpensSearch: !s.splitOpensSearch },
                      })
                    }
                  >
                    {s.splitOpensSearch ? 'On' : 'Off'}
                  </button>
                </div>

                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Compact Sidebar Preset</div>
                    <div className="setup-row-desc">Icons-only pin dock and vertical space selector</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'apply_arc_preset' })}
                  >
                    Apply
                  </button>
                </div>

                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Demo Workspace</div>
                    <div className="setup-row-desc">Load sample Favorites, Read Later, and Groups</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'load_demo_workspace' })}
                  >
                    <Sparkles size={12} /> Load
                  </button>
                </div>
              </div>
            </>
          )}

          {step === 2 && (
            <>
              <div className="setup-hero-head">
                <h2>Private by Default</h2>
                <p>Built-in tracker defense, adaptive dusk contrast, and local AI.</p>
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
                    <div className="setup-row-title">Dusk Auto-Darkening</div>
                    <div className="setup-row-desc">Softly dims harsh light web pages</div>
                  </div>
                  <button
                    type="button"
                    className={`btn btn-sm ${s.darkenLightPages ? 'btn-primary' : ''}`}
                    onClick={() =>
                      postToHost({
                        type: 'update_settings',
                        patch: { darkenLightPages: !s.darkenLightPages },
                      })
                    }
                  >
                    {s.darkenLightPages ? 'On' : 'Off'}
                  </button>
                </div>

                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Built-in AI Sidecar</div>
                    <div className="setup-row-desc">Offline summarizer + DPAPI encrypted API keys</div>
                  </div>
                  <button
                    type="button"
                    className={`btn btn-sm ${s.aiEnabled ? 'btn-primary' : ''}`}
                    onClick={() =>
                      postToHost({
                        type: 'update_settings',
                        patch: { aiEnabled: !s.aiEnabled },
                      })
                    }
                  >
                    {s.aiEnabled ? 'Ready' : 'Off'}
                  </button>
                </div>

                <div className="setup-row-item">
                  <div>
                    <div className="setup-row-title">Windows Default Browser</div>
                    <div className="setup-row-desc">Open links and searches inside Brexzen Search</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'set_default_browser' })}
                  >
                    <Compass size={12} /> Set Default
                  </button>
                </div>
              </div>
            </>
          )}

          {step === 3 && (
            <div className="setup-id-split">
              <div className="setup-id-form">
                <div>
                  <h2 style={{ fontSize: 20, fontWeight: 600, letterSpacing: '-0.02em' }}>
                    Create your Brexzen ID
                  </h2>
                  <p style={{ color: 'var(--text-secondary)', fontSize: 12.5, marginTop: 4 }}>
                    Personalize your workspace card. Hover to tilt or click Flip ID to inspect the back.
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
                  <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 4, marginBottom: 2 }}>
                    Custom Role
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

              <div>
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
                Continue <ChevronRight size={14} />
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
