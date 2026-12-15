import { useState } from 'react';
import { ArchiveRestore, Download, Upload } from 'lucide-react';
import { Favicon } from '../../components/Favicon';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';

export function ArchiveAndImportPage({ mode }: { mode: 'archive' | 'import' }) {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const [selectedBrowser, setSelectedBrowser] = useState(
    snapshot?.detectedBrowsers?.[0]?.browserName || '',
  );
  const [selectedProfile, setSelectedProfile] = useState(
    snapshot?.detectedBrowsers?.[0]?.profiles?.[0]?.id || '',
  );

  if (!snapshot) return null;

  if (mode === 'archive') {
    return (
      <div className="internal-page">
        <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
          <h2 style={{ fontSize: 20, fontWeight: 600, letterSpacing: '-0.02em' }}>Archived Tabs</h2>
          <div className="card-section">
            {snapshot.archive.length === 0 ? (
              <p style={{ color: 'var(--text-muted)' }}>No auto-archived tabs yet.</p>
            ) : (
              snapshot.archive.map((a) => (
                <div key={a.id} className="setting-row">
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, minWidth: 0, flex: 1 }}>
                    <Favicon url={a.url} fallbackTitle={a.title} size={15} />
                    <div style={{ minWidth: 0 }}>
                      <div style={{ fontWeight: 500 }}>{a.title || a.url}</div>
                      <div style={{ fontSize: 11.5, color: 'var(--text-muted)' }}>{a.url}</div>
                    </div>
                  </div>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={() => postToHost({ type: 'restore_archive_tab', id: a.id })}
                  >
                    <ArchiveRestore size={12} /> Restore
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      </div>
    );
  }

  const currentBrowser =
    snapshot.detectedBrowsers.find((b) => b.browserName === selectedBrowser) ||
    snapshot.detectedBrowsers[0];

  return (
    <div className="internal-page">
      <div style={{ maxWidth: 880, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <h2 style={{ fontSize: 20, fontWeight: 600, letterSpacing: '-0.02em' }}>Import &amp; Export</h2>

        <div className="card-section">
          <div style={{ fontWeight: 600 }}>Import from Installed Browsers</div>
          {snapshot.detectedBrowsers.length === 0 ? (
            <p style={{ color: 'var(--text-muted)' }}>No external browser profiles auto-detected.</p>
          ) : (
            <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr auto auto', gap: 8 }}>
              <select
                className="field-select"
                value={currentBrowser?.browserName || ''}
                onChange={(e) => {
                  const br = e.target.value;
                  setSelectedBrowser(br);
                  const found = snapshot.detectedBrowsers.find((x) => x.browserName === br);
                  const pid = found?.profiles?.[0]?.id || '';
                  setSelectedProfile(pid);
                  if (pid) {
                    postToHost({ type: 'import_preview', browserName: br, profileId: pid });
                  }
                }}
              >
                {snapshot.detectedBrowsers.map((b) => (
                  <option key={b.browserName} value={b.browserName}>
                    {b.browserName}
                  </option>
                ))}
              </select>

              <select
                className="field-select"
                value={selectedProfile}
                onChange={(e) => {
                  setSelectedProfile(e.target.value);
                  postToHost({
                    type: 'import_preview',
                    browserName: currentBrowser?.browserName,
                    profileId: e.target.value,
                  });
                }}
              >
                {(currentBrowser?.profiles || []).map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>

              <button
                className="btn"
                onClick={() =>
                  postToHost({
                    type: 'import_preview',
                    browserName: currentBrowser?.browserName,
                    profileId: selectedProfile,
                  })
                }
              >
                Scan
              </button>
              <button
                className="btn btn-primary"
                onClick={() =>
                  postToHost({
                    type: 'import_execute',
                    browserName: currentBrowser?.browserName,
                    profileId: selectedProfile,
                    bookmarks: true,
                    history: true,
                    passwords: true,
                  })
                }
              >
                <Upload size={13} /> Import All
              </button>
            </div>
          )}

          {snapshot.importPreview && (
            <div style={{ fontSize: 12.5, color: 'var(--text-secondary)' }}>
              Ready to import: <b>{snapshot.importPreview.bookmarksCount}</b> bookmarks ·{' '}
              <b>{snapshot.importPreview.historyCount}</b> history visits ·{' '}
              <b>{snapshot.importPreview.passwordsCount}</b> logins.
            </div>
          )}
        </div>

        <div className="card-section">
          <div style={{ fontWeight: 600 }}>Import & Export Files</div>
          <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
            <button className="btn" onClick={() => postToHost({ type: 'import_file' })}>
              <Upload size={13} /> Import HTML / CSV / JSON File…
            </button>
            <button className="btn" onClick={() => postToHost({ type: 'export_spaces' })}>
              <Download size={13} /> Export Spaces Bundle
            </button>
            <button className="btn" onClick={() => postToHost({ type: 'export_bookmarks' })}>
              <Download size={13} /> Export Bookmarks HTML
            </button>
            <button className="btn" onClick={() => postToHost({ type: 'export_passwords' })}>
              <Download size={13} /> Export Passwords CSV
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
