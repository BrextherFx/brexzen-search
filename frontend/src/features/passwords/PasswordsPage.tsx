import { useState } from 'react';
import { Copy, Download, Eye, KeyRound, Lock, Plus, Trash2 } from 'lucide-react';
import { UiButton, UiPageHeader } from '../../components/ui';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

export function PasswordsPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const [host, setHost] = useState('');
  const [username, setUsername] = useState('');
  const [password, setPassword] = useState('');
  const [contact, setContact] = useState(
    snapshot?.contactCard || {
      fullName: '',
      email: '',
      phone: '',
      streetAddress: '',
      city: '',
      state: '',
      postalCode: '',
      country: '',
    },
  );

  if (!snapshot) return null;

  return (
    <div className="internal-page">
      <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <UiPageHeader
          title="Passwords & Autofill Vault"
          count={snapshot.credentialsSummary.length}
          subtitle="Protected locally with Windows DPAPI · Clipboard auto-clears · Zero-knowledge Cloud Sync ready"
          actions={
            <div style={{ display: 'flex', gap: 8 }}>
              <UiButton
                onClick={() => postToHost({ type: 'cloud_lock_vault' })}
                icon={<Lock size={13} strokeWidth={1.6} />}
              >
                Lock Vault
              </UiButton>
              <UiButton
                onClick={() => postToHost({ type: 'export_passwords' })}
                icon={<Download size={13} strokeWidth={1.6} />}
              >
                Export CSV
              </UiButton>
            </div>
          }
        />

        <form
          className="card-section"
          onSubmit={(e) => {
            e.preventDefault();
            if (host.trim() && password) {
              postToHost({
                type: 'save_credential',
                host: host.trim(),
                username: username.trim(),
                password,
              });
              setHost('');
              setUsername('');
              setPassword('');
            }
          }}
        >
          <div style={{ fontWeight: 600, display: 'flex', alignItems: 'center', gap: 6 }}>
            <KeyRound size={15} /> Add Login to DPAPI Vault
          </div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr 1fr auto', gap: 8 }}>
            <input
              className="field-input"
              placeholder="Website host (e.g. github.com)"
              value={host}
              onChange={(e) => setHost(e.target.value)}
            />
            <input
              className="field-input"
              placeholder="Username or email"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
            />
            <input
              type="password"
              className="field-input"
              placeholder="Password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />
            <button type="submit" className="btn btn-primary">
              <Plus size={14} /> Save
            </button>
          </div>
        </form>

        <div className="card-section">
          {snapshot.credentialsSummary.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No saved logins yet.</p>
          ) : (
            snapshot.credentialsSummary.map((c) => {
              const revealed = snapshot.revealedCredentials?.[c.id];
              return (
                <div key={c.id} className="setting-row">
                  <div>
                    <div style={{ fontWeight: 600 }}>{c.host}</div>
                    <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                      {c.username || '(no username)'} ·{' '}
                      <code style={{ userSelect: 'text' }}>{revealed || '••••••••••'}</code>
                    </div>
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      className="btn btn-sm"
                      onClick={() => postToHost({ type: 'copy_credential_password', id: c.id })}
                      title="Copy password (auto-clears clipboard after 30s)"
                    >
                      <Copy size={12} /> Copy
                    </button>
                    <button
                      className="btn btn-sm"
                      onClick={() => postToHost({ type: 'reveal_credential', id: c.id })}
                    >
                      <Eye size={12} /> {revealed ? 'Hide' : 'Reveal'}
                    </button>
                    <button
                      className="btn btn-sm btn-danger"
                      onClick={() => postToHost({ type: 'delete_credential', id: c.id })}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                </div>
              );
            })
          )}
        </div>

        <div className="card-section">
          <div style={{ fontWeight: 600 }}>Contact Details Autofill</div>
          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
            <input
              className="field-input"
              placeholder="Full Name"
              value={contact.fullName}
              onChange={(e) => setContact({ ...contact, fullName: e.target.value })}
            />
            <input
              className="field-input"
              placeholder="Email"
              value={contact.email}
              onChange={(e) => setContact({ ...contact, email: e.target.value })}
            />
            <input
              className="field-input"
              placeholder="Phone"
              value={contact.phone}
              onChange={(e) => setContact({ ...contact, phone: e.target.value })}
            />
            <input
              className="field-input"
              placeholder="Street Address"
              value={contact.streetAddress}
              onChange={(e) => setContact({ ...contact, streetAddress: e.target.value })}
            />
          </div>
          <div>
            <button
              className="btn btn-primary"
              onClick={() => postToHost({ type: 'save_contact_card', contactCard: contact })}
            >
              Save Contact Card
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
