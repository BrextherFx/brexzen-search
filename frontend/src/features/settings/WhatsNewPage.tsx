import { Sparkles } from 'lucide-react';
import { useBrowserStore } from '../../stores/browserStore';

export function WhatsNewPage() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  return (
    <div className="internal-page">
      <div style={{ maxWidth: 780, margin: '0 auto', display: 'flex', flexDirection: 'column', gap: 16 }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <Sparkles size={24} style={{ color: 'var(--accent)' }} />
          <h2 style={{ fontSize: 22, fontWeight: 600, letterSpacing: '-0.02em' }}>
            What&apos;s New in Brexzen Search {snapshot?.version || '1.0.52'}
          </h2>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>CEF Crash Fix, Adblocker, Media Downloader, Screenshot Studio &amp; Search-Bar Copy/Paste (v1.0.52)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Fixed the <code>libcef.dll</code> Alloy <code>0xc0000005</code> crash triggered on sites using Federated Credential
            Management (FedCM) plus added renderer crash recovery logging; upgraded the Shield Adblocker with third-party ad
            path filtering, YouTube ad skipping &amp; cosmetic hiding, and Shield modal controls; added a built-in Media
            Downloader (auto-sniffing page video/audio/images with live streaming transfers &amp; immediate cancel); built
            Screenshot Studio (<strong>Visible Page</strong>, interactive <strong>Select Area</strong> crosshair, and{' '}
            <strong>Full Page</strong> PNG capture with annotation ink, cropping, clipboard copy, and Save PNG); fixed{' '}
            <code>Ctrl+A</code> and right-click Cut/Copy/Paste in the Search Bar and inputs; and wired the production
            <code>https://sync.brexzen.site</code> AWS + Cloudflare Cloud Sync backend by default.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Cloud Profile Setup, Real-Time Sync &amp; Unslop Mobile Redesign (v1.0.51)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Redesigned Profile Setup &amp; Account Switcher with Email Login, Password, 6-digit Email OTP verification,
            Cloud Security Questions, Holographic Member ID syncing, and automatic real-time multi-device sync across
            Windows, Linux, and Android (History, Passwords Vault, AI Keys, Spaces, Pins, Open Tabs, Bookmarks &amp; Shield Rules) —
            alongside major speed &amp; RAM optimizations (`Performance &amp; Memory Mode`), hardened CORS/CSP &amp; clipboard auto-clear,
            and a clean <code>unslop</code> mobile browser redesign for Android.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Cross-Platform Security, MCP SSE/Automation &amp; Quality Release (v1.0.50)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Hardened MCP Bearer auth defaults, URL scheme validation (blocking <code>javascript:</code>/<code>data:</code>),
            loopback <code>Origin</code> checks, HTTP chunked/SSE transport compliance, async WebView2 Promise eval, Rust-polled{' '}
            <code>browser_wait_for</code>, live CLI &amp; Settings port binding, and <code>browser_type</code> reliability across CEF,
            WebView2, Linux GTK3/WebKitGTK, and Android — plus UI fixes (<code>Wake Tab</code>, Favorite unload, ARIA switches,{' '}
            <code>AppearanceLook::System</code>, Excel <code>IFERROR</code>/CSV preservation, Linux UAF/overlay fixes, and signed Android APK).
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>System MCP Server, Remote Debugging &amp; Linux Desktop Edition (v1.0.49)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Added a built-in Model Context Protocol (<code>2024-11-05</code>) System Server and Remote Debugging suite across
            Windows (CEF &amp; WebView2), Linux (GTK3 + WebKitGTK), and Android (Compose + WebView). Connect Antigravity,
            Claude Desktop, Cursor, or VS Code via loopback HTTP/SSE (<code>http://127.0.0.1:9229/mcp</code>) or{' '}
            <code>--mcp-stdio</code>, inspect live Chromium CDP / WebKit Inspector / Android ADB DevTools, evaluate JS,
            automate DOM actions, read Office/PDF/Excel documents, and run Linux builds natively via{' '}
            <code>scripts/build-linux.sh</code>.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Excel Formula Engine (90+ Functions) &amp; Component UI Redesign (v1.0.48)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Added full Excel formula parsing and live evaluation on Windows &amp; Android across Math/Trig,
            Statistical, Logical, Lookup (<code>VLOOKUP</code>, <code>XLOOKUP</code>, <code>INDEX/MATCH</code>),
            Text, Date/Time, Financial (<code>PMT</code>, <code>FV</code>, <code>PV</code>, <code>NPV</code>),
            and Info functions — including automatic calculation of uncached <code>&lt;f&gt;</code> cells, an interactive
            <code>fx</code> Formula Bar, <strong>Show fx</strong> toggle, live column quick-stats footer, and searchable
            Functions catalog. Rebuilt shell and mobile UIs on reusable primitives guided by{' '}
            <code>unslop</code> (by @heydamir, CC BY 4.0) with tabular numerals, clean Graphite/Ink surfaces, and fixed
            Member Pass &amp; Settings layout bugs.
          </p>
        </div>

        <div className="card-section">
          <h3 style={{ fontSize: 15, fontWeight: 600 }}>Universal Document Studio — PDF, Word, Excel, PowerPoint, EPUB &amp; Code (v1.0.47)</h3>
          <p style={{ color: 'var(--text-secondary)' }}>
            Open PDFs, Microsoft Word (<code>.docx</code>, <code>.doc</code>, <code>.odt</code>, <code>.rtf</code>),
            multi-sheet Excel spreadsheets (<code>.xlsx</code>, <code>.xls</code>, <code>.xlsm</code>, <code>.xlsb</code>,
            <code>.ods</code>, <code>.csv</code>, <code>.tsv</code>), PowerPoint decks (<code>.pptx</code>, <code>.ppt</code>,
            <code>.odp</code>), EPUB eBooks, Markdown, JSON, XML, and source files directly inside tabs or Split View panes —
            with offline reading themes, cell inspection &amp; CSV export, PDF Visual + Reader Mode toggle, and built-in Ask AI summarization.
          </p>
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
