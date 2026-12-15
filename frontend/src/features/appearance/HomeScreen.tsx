import { useState } from 'react';
import { ArrowUp } from 'lucide-react';
import { AutotypeSuggestionList, getAutotypeHint } from '../../components/AutotypeSuggestions';
import { Favicon } from '../../components/Favicon';
import {
  isLightOrbitalTheme,
  isOrbitalTheme,
  OrbitalWallpaper,
} from '../../components/OrbitalWallpaper';
import { postToHost } from '../../services/ipc';
import { useBrowserStore } from '../../stores/browserStore';
import type { OmniboxResult } from '../../types/browser';
import { appAssetUrl, HOME_THEME_PRESETS } from '../../utils/browser';

const ENGINE_LABELS: Record<string, string> = {
  google: 'Google',
  duckDuckGo: 'DuckDuckGo',
  bing: 'Bing',
  brave: 'Brave Search',
  ecosia: 'Ecosia',
  kagi: 'Kagi',
  custom: 'Search',
};

const QUICK_SITES = [
  { title: 'Wikipedia', url: 'https://www.wikipedia.org' },
  { title: 'GitHub', url: 'https://github.com' },
  { title: 'MDN Web Docs', url: 'https://developer.mozilla.org' },
  { title: 'Hacker News', url: 'https://news.ycombinator.com' },
];

export function HomeScreen() {
  const snapshot = useBrowserStore((s) => s.snapshot);
  const openModal = useBrowserStore((s) => s.openModal);
  const results = useBrowserStore((s) => s.omniboxResults);
  const queryOmnibox = useBrowserStore((s) => s.queryOmnibox);
  const [query, setQuery] = useState('');
  const [focused, setFocused] = useState(false);
  const [selectedIdx, setSelectedIdx] = useState(-1);

  if (!snapshot) return null;
  const activeSpace = snapshot.spaces.find((sp) => sp.id === snapshot.activeSpaceId) || snapshot.spaces[0];
  const effectiveThemeId = activeSpace?.homeTheme || snapshot.settings.homeTheme || 'orbitalEclipse';
  const preset = HOME_THEME_PRESETS.find((p) => p.id === effectiveThemeId);
  const engName = ENGINE_LABELS[snapshot.settings.searchEngine] || 'Google';
  const isHorizonClean = effectiveThemeId === 'horizonBlue';
  const hasOrbital = isOrbitalTheme(effectiveThemeId);
  const isLightWp = isLightOrbitalTheme(effectiveThemeId);

  const bgStyle =
    isHorizonClean || hasOrbital
      ? undefined
      : effectiveThemeId === 'solid'
        ? snapshot.settings.homeSolidHex
        : effectiveThemeId === 'gradient'
          ? `linear-gradient(${snapshot.settings.homeGradientAngle}deg, ${snapshot.settings.homeGradientHexA}, ${snapshot.settings.homeGradientHexB})`
          : preset?.preview || 'linear-gradient(155deg, var(--wash-a), var(--wash-b))';

  const flatBookmarks: Array<{ id: string; title: string; url: string }> = [];
  const walk = (nodes: Array<NonNullable<typeof snapshot.bookmarks>>) => {
    for (const n of nodes) {
      if (n.url) flatBookmarks.push({ id: n.id, title: n.title, url: n.url });
      if (n.children?.length) walk(n.children);
    }
  };
  if (snapshot.bookmarks) walk([snapshot.bookmarks]);

  const showSuggestions = focused && query.trim().length > 0 && results.length > 0;
  const autotypeHint = query.trim().length > 0 ? getAutotypeHint(query, results) : null;

  const executeItem = (item: OmniboxResult) => {
    setQuery('');
    setFocused(false);
    setSelectedIdx(-1);
    if (item.kind === 'command' && item.commandId) {
      postToHost({ type: 'trigger_command', commandId: item.commandId });
    } else if ((item.kind === 'openTab' || item.kind === 'pinnedTab') && item.tabId) {
      postToHost({ type: 'select_tab', tabId: item.tabId, focusContent: true });
    } else {
      postToHost({ type: 'navigate', input: item.target, shift: false });
    }
  };

  const submitQuery = (e: React.FormEvent) => {
    e.preventDefault();
    if (selectedIdx >= 0 && results[selectedIdx]) {
      executeItem(results[selectedIdx]);
      return;
    }
    if (query.trim()) {
      postToHost({ type: 'navigate', input: query.trim(), shift: false });
      setQuery('');
      setFocused(false);
    }
  };

  return (
    <div
      className={`home-screen ${isHorizonClean ? 'home-horizon-clean' : ''} ${hasOrbital ? 'has-orbital' : ''} ${isLightWp ? 'is-light-wallpaper' : ''}`}
      style={bgStyle ? { background: bgStyle } : undefined}
    >
      {hasOrbital && <OrbitalWallpaper variant={effectiveThemeId} />}
      <div className="home-hero-horizon">
        <div className="horizon-clean-mark" aria-label="Brexzen Search">
          <img
            src={appAssetUrl('/icon.png')}
            alt="Brexzen Search"
            className="horizon-glass-logo"
          />
        </div>

        <div className="home-composer-wrap">
          <div className="home-composer-beam">
          <form className="home-composer-card" onSubmit={submitQuery}>
            <div className="autotype-input-stack">
              {autotypeHint && (
                <div className="autotype-ghost-mirror" aria-hidden="true">
                  <span style={{ color: 'transparent' }}>{query}</span>
                  <span className="autotype-ghost-suffix">{autotypeHint.suffix}</span>
                  <span className="autotype-tab-pill">Tab</span>
                </div>
              )}
              <input
                className="home-composer-input"
                placeholder={`Search ${engName}, enter a website URL, or >command…`}
                value={query}
                onFocus={() => {
                  setFocused(true);
                  if (query.trim()) queryOmnibox(query);
                }}
                onBlur={() => setTimeout(() => setFocused(false), 120)}
                onChange={(e) => {
                  const v = e.target.value;
                  setQuery(v);
                  setSelectedIdx(-1);
                  queryOmnibox(v);
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Tab' && autotypeHint) {
                    e.preventDefault();
                    setQuery(autotypeHint.fullText);
                    queryOmnibox(autotypeHint.fullText);
                  } else if (e.key === 'ArrowDown' && showSuggestions) {
                    e.preventDefault();
                    setSelectedIdx((i) => Math.min(results.length - 1, i + 1));
                  } else if (e.key === 'ArrowUp' && showSuggestions) {
                    e.preventDefault();
                    setSelectedIdx((i) => Math.max(-1, i - 1));
                  } else if (e.key === 'Escape') {
                    setFocused(false);
                    setSelectedIdx(-1);
                  }
                }}
                autoFocus
              />
            </div>
            <div className="home-composer-foot">
              <div className="home-composer-tags">
                <button
                  type="button"
                  className="home-composer-chip"
                  onClick={() => postToHost({ type: 'navigate', input: 'search://bookmarks' })}
                >
                  Bookmarks
                </button>
                <button
                  type="button"
                  className="home-composer-chip"
                  onClick={() => postToHost({ type: 'navigate', input: 'search://history' })}
                >
                  History
                </button>
                <button
                  type="button"
                  className="home-composer-chip"
                  onClick={() => postToHost({ type: 'create_split' })}
                >
                  Split Search
                </button>
                <button
                  type="button"
                  className="home-composer-chip"
                  onClick={() => postToHost({ type: 'navigate', input: 'search://doc' })}
                >
                  Documents
                </button>
              </div>
              <button type="submit" className="home-composer-submit" title="Search / Navigate">
                <ArrowUp size={15} />
              </button>
            </div>
          </form>
          </div>

          {showSuggestions && (
            <div className="home-autotype-dropdown">
              <AutotypeSuggestionList
                results={results}
                selectedIdx={selectedIdx}
                onHover={setSelectedIdx}
                onSelect={executeItem}
                maxItems={6}
                lightSurface
              />
            </div>
          )}
        </div>

        {(snapshot.settings.showHomeBookmarksGrid || snapshot.settings.showHomeSiteTiles) && !isHorizonClean && (
          <div className="home-tiles-grid">
            {snapshot.settings.showHomeSiteTiles &&
              QUICK_SITES.map((q) => (
                <button
                  key={q.url}
                  className="home-tile-pill"
                  onClick={() => postToHost({ type: 'navigate', input: q.url })}
                >
                  <Favicon url={q.url} fallbackTitle={q.title} size={13} />
                  <span>{q.title}</span>
                </button>
              ))}
            {snapshot.settings.showHomeBookmarksGrid &&
              flatBookmarks.slice(0, 8).map((b) => (
                <button
                  key={b.id}
                  className="home-tile-pill"
                  onClick={() => postToHost({ type: 'navigate', input: b.url })}
                >
                  <Favicon url={b.url} fallbackTitle={b.title} size={13} />
                  <span>{b.title}</span>
                </button>
              ))}
          </div>
        )}
      </div>

      <button
        type="button"
        className="home-theme-corner"
        title="Customize New Tab Theme"
        onClick={() => openModal('themes')}
      >
        <span
          style={{
            width: 8,
            height: 8,
            borderRadius: '50%',
            background: activeSpace?.colourHex || 'var(--accent)',
          }}
        />
        <span>{preset?.label || 'Space Wash'}</span>
      </button>
    </div>
  );
}
