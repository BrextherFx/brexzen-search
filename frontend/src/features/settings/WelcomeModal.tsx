import { useMemo, useState } from 'react';
import {
  Check,
  ChevronLeft,
  ChevronRight,
  Compass,
  Layers,
  Palette,
  Shield,
  Sparkles,
  UserCheck,
} from 'lucide-react';
import { BrexMemberIdCard } from '../../components/BrexMemberIdCard';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import { appAssetUrl, OFFICIAL_SWATCH_FALLBACK } from '../../utils/browser';

const SETUP_STEPS = [
  { key: 'look', label: '1. Look' },
  { key: 'workspace', label: '2. Workspace' },
  { key: 'privacy', label: '3. Privacy & AI' },
  { key: 'identity', label: '4. Your ID' },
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
      <div className="setup-shell" onClick={(e) => e.stopPropagation()}>
        {/* Arc-inspired Top Ribbon */}
        <div className="setup-topbar">
          <div className="setup-brand">
            <img src={appAssetUrl('/icon.png')} alt="" style={{ width: 22, height: 22, borderRadius: 6 }} />
            <div>
              <div style={{ fontWeight: 700, fontSize: 13.5, lineHeight: 1.1 }}>Brexzen Search</div>
              <div style={{ fontSize: 10.5, color: 'var(--text-muted)' }}>Chromium Setup</div>
            </div>
          </div>

          <div className="setup-progress-track" role="tablist" aria-label="Onboarding steps">
            {SETUP_STEPS.map((st, idx) => (
              <button
                key={st.key}
                type="button"
                className={`setup-step-pill ${idx === step ? 'is-active' : idx < step ? 'is-done' : ''}`}
                onClick={() => {
                  setValidationMsg('');
                  setStep(idx);
                }}
              >
                {idx < step && <Check size={11} />}
                {st.label}
              </button>
            ))}
          </div>

          <button
            type="button"
            className="btn btn-sm"
            onClick={() => persistIdentityAndFinish()}
          >
            Skip Setup
          </button>
        </div>

        {/* Main Content Stage */}
        <div className="setup-content">
          {step === 0 && (
            <>
              <div className="setup-hero-head">
                <div className="setup-kicker">
                  <Sparkles size={12} /> Welcome to your calmer browser
                </div>
                <h2>Meet Brexzen Search</h2>
                <p>
                  Native Chromium speed inside a translucent Rust glass shell. Pick the vibe for your workspace.
                </p>
              </div>

              <div className="setup-look-grid">
                <button
                  type="button"
                  className={`setup-look-card ${s.look === 'dark' || s.homeTheme === 'orbitalEclipse' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'dark', homeTheme: 'orbitalEclipse' } })
                  }
                >
                  <div className="setup-look-preview dark" style={{ background: 'radial-gradient(circle at 20% 50%, #9b3520 0%, #2b1411 32%, #090a0e 74%)' }}>
                    <div style={{ width: 26, borderRadius: 6, background: 'rgba(255,255,255,0.08)' }} />
                    <div style={{ flex: 1, borderRadius: 6, background: 'rgba(255,255,255,0.04)' }} />
                  </div>
                  <div>
                    <div style={{ fontWeight: 650, fontSize: 13 }}>Eclipse Noir</div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>Orbital stipple dark wallpaper</div>
                  </div>
                </button>

                <button
                  type="button"
                  className={`setup-look-card ${s.look === 'light' || s.homeTheme === 'orbitalZenith' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'light', homeTheme: 'orbitalZenith' } })
                  }
                >
                  <div className="setup-look-preview light" style={{ background: 'radial-gradient(circle at 50% 45%, #3d4856 0%, #9fb1c4 18%, #e9e6df 56%)' }}>
                    <div style={{ width: 26, borderRadius: 6, background: 'rgba(15,23,42,0.12)' }} />
                    <div style={{ flex: 1, borderRadius: 6, background: 'rgba(255,255,255,0.58)' }} />
                  </div>
                  <div>
                    <div style={{ fontWeight: 650, fontSize: 13 }}>Zenith Ivory</div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>Archival paper orbital studio</div>
                  </div>
                </button>

                <button
                  type="button"
                  className={`setup-look-card ${s.homeTheme === 'horizonBlue' ? 'is-selected' : ''}`}
                  onClick={() =>
                    postToHost({ type: 'update_settings', patch: { look: 'dark', homeTheme: 'horizonBlue' } })
                  }
                >
                  <div className="setup-look-preview horizon">
                    <div style={{ width: 26, borderRadius: 6, background: 'rgba(147,197,253,0.2)' }} />
                    <div style={{ flex: 1, borderRadius: 6, background: 'rgba(255,255,255,0.08)' }} />
                  </div>
                  <div>
                    <div style={{ fontWeight: 650, fontSize: 13, display: 'inline-flex', alignItems: 'center', gap: 5 }}>
                      <Palette size={13} /> Horizon Blue
                    </div>
                    <div style={{ fontSize: 11, color: 'var(--text-muted)' }}>Signature cosmic cobalt hero</div>
                  </div>
                </button>
              </div>

              <div style={{ display: 'flex', justifyContent: 'center' }}>
                <button
                  type="button"
                  className="btn"
                  onClick={() => persistIdentityAndFinish('search://importing')}
                >
                  Import Bookmarks &amp; Passwords from Chrome / Edge / Arc…
                </button>
              </div>
            </>
          )}

          {step === 1 && (
            <>
              <div className="setup-hero-head">
                <div className="setup-kicker">
                  <Layers size={12} /> Command Bar &amp; Split Workspaces
                </div>
                <h2>Designed like a Command Center</h2>
                <p>Configure floating navigation, Split View panes, and load a ready-to-explore Arc-style sidebar.</p>
              </div>

              <div className="setup-feature-grid">
                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Floating Search on New Tab</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Press Ctrl+T or Ctrl+L for centered frosted Omnibox
                    </div>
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
                    {s.newTabOpensOmnibox ? 'Enabled' : 'Disabled'}
                  </button>
                </div>

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Instant Split View Search</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Ctrl+Alt+N focuses inline Split Pane search &amp; autotype
                    </div>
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
                    {s.splitOpensSearch ? 'Enabled' : 'Disabled'}
                  </button>
                </div>

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Arc Sidebar Preset</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Compact icons-only pin dock + vertical Space spaces
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'apply_arc_preset' })}
                  >
                    Apply Preset
                  </button>
                </div>

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Demo Workspace</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Populate 4-col Favorites, Read Later &amp; Road Trip folders
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => postToHost({ type: 'load_demo_workspace' })}
                  >
                    <Sparkles size={12} /> Load Demo
                  </button>
                </div>
              </div>
            </>
          )}

          {step === 2 && (
            <>
              <div className="setup-hero-head">
                <div className="setup-kicker">
                  <Shield size={12} /> Privacy Shield, Dusk &amp; AI
                </div>
                <h2>Protected &amp; Ready Out of the Box</h2>
                <p>Built-in tracker defense, adaptive dark mode for bright pages, and private AI page analysis.</p>
              </div>

              <div className="setup-feature-grid">
                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Brexzen Search Privacy Shield</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Blocks ad trackers, strips click tracking &amp; sends Sec-GPC: 1
                    </div>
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

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Dusk Auto-Darkening</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Gently dims harsh white pages while preserving photos
                    </div>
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
                    {s.darkenLightPages ? 'Enabled' : 'Disabled'}
                  </button>
                </div>

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Built-in AI Sidecar</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Offline analyzer ready now + DPAPI encrypted cloud API keys
                    </div>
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
                    {s.aiEnabled ? 'Ready' : 'Disabled'}
                  </button>
                </div>

                <div className="setup-feature-card">
                  <div>
                    <div style={{ fontWeight: 600, fontSize: 13 }}>Windows Default Browser</div>
                    <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
                      Open links &amp; searches directly inside Brexzen Search
                    </div>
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
                  <div className="setup-kicker">
                    <UserCheck size={12} /> Final Step · Your Browser Pass
                  </div>
                  <h2 style={{ fontSize: 22, fontWeight: 750, letterSpacing: '-0.02em' }}>
                    Create your Brexzen ID
                  </h2>
                  <p style={{ color: 'var(--text-secondary)', fontSize: 12.5, marginTop: 4 }}>
                    Personalize your workspace card after setup — hover to tilt in 3D or flip to inspect your pass.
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

        {/* Bottom Wizard Navigation */}
        <div className="setup-footer">
          <button
            type="button"
            className="btn"
            disabled={step === 0}
            onClick={() => {
              setValidationMsg('');
              setStep((p) => Math.max(0, p - 1));
            }}
          >
            <ChevronLeft size={14} /> Back
          </button>

          <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>
            Step {step + 1} of {SETUP_STEPS.length}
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
