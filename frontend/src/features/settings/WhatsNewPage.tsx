import { Sparkles } from 'lucide-react';
import { useBrowserStore } from '../../stores/browserStore';

export function WhatsNewPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  return (
    <div className="internal-page">
      <div style={{ maxWidth: 780, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <Sparkles size={24} style={{ color: 'var(--accent)' }} />
          <h2 style={{ fontSize: 24, fontWeight: 700 }}>
            What&apos;s New in Brexzen Search {snapshot?.version || '1.0.44'}
          </h2>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Windows 11 Minimize/Restore Compositor Fix &amp; Polar Glass Setup (v1.0.44)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Eliminated the blank/blurred window bug when minimizing and restoring in Glass mode by fixing DWM system backdrop
            detachment, guarding iconic CEF/WebView2 geometry layouts, disabling native occlusion throttling, and running a two-phase
            compositor wake settle. Also refreshed Windows Setup wizards with adaptive Dark &amp; Light Polar Glass artwork.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Rebrand to Brexzen Search, Glass Logo, BugHunter Fixes &amp; Clean Groups (v1.0.43)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Rebranded across Windows, Windows Lite, and Android as <strong>Brexzen Search</strong> with a frosted liquid Glass Logo,
            styled Dark &amp; Light HiDPI installers, cleaner expandable Tab Groups (double-click to rename, hover actions),
            and BugHunter hardening across IPC, autofill, updater URLs, and Android WebView isolation.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Windows Lite Edition, Slimmer Builds &amp; Modular Engine (v1.0.42)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Added <strong>Brexzen Search Lite</strong> powered by Windows WebView2 (~5 MB portable / ~4 MB setup),
            cut standalone CEF installer &amp; DLL footprint via single-locale staging, symbol stripping,
            LTO size tuning, and code-split React chunks, and polished responsive tablet &amp; mobile layouts.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Favorites Management &amp; Active Tab Unloading</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Hover any Favorite tile to remove it with one click, right-click for the full Favorite
            context menu, or click <strong>Close Tab</strong> / press <strong>Ctrl+W</strong> while browsing a Favorite
            to unload the live Chromium tab back to sleep without losing your pinned Favorite.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Standalone Chromium (CEF) Engine</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Powered directly by Chromium Embedded Framework (CEF) with hardware acceleration,
            multi-process Chromium sandboxing, isolated profile &amp; space cookie stores, DevTools,
            and zero dependency on installed system WebView2 or Edge runtimes.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>React + TypeScript Glass Shell</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Complete modular UI rebuild with React, TypeScript, and Zustand running on the
            privileged <code>brex://app/</code> origin, strictly isolated from external web content.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>OKLab Spaces, Split Views, AI &amp; Decks Studio</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Continuous 0–11 rotary Space contrast tuning, 2–4 pane resizable Split Views,
            Better Meetings call+notes pairing, DPAPI-protected Passwords &amp; AI keys,
            Shield tracker blocking, Dusk page darkening, and built-in PDF / screenshot tools.
          </p>
        </div>
      </div>
    </div>
  );
}
