import type { DownloadState, TabItem } from '../types/browser';

export function hostOf(url: string | null | undefined): string {
  if (!url) return '';
  try {
    const u = new URL(url);
    return u.hostname || '';
  } catch {
    return '';
  }
}

export function isLiveWebUrl(url: string | null | undefined): boolean {
  if (!url) return false;
  const low = url.trim().toLowerCase();
  return low.startsWith('http://') || low.startsWith('https://') || low.startsWith('file://');
}

export function faviconUrl(url: string | null | undefined): string | null {
  if (!isLiveWebUrl(url)) return null;
  const h = hostOf(url);
  if (!h) return null;
  const origin =
    typeof window !== 'undefined' && window.location.origin && window.location.origin !== 'null'
      ? window.location.origin
      : 'brex://app';
  return `${origin}/favicon?host=${encodeURIComponent(h)}`;
}

export function appAssetUrl(path: string): string {
  const origin =
    typeof window !== 'undefined' && window.location.origin && window.location.origin !== 'null'
      ? window.location.origin
      : 'brex://app';
  return `${origin}${path.startsWith('/') ? path : `/${path}`}`;
}

export function tabDisplayTitle(tab: Pick<TabItem, 'customName' | 'title' | 'url'>): string {
  if (tab.customName && tab.customName.trim()) return tab.customName;
  if (tab.title && tab.title.trim()) return tab.title;
  return tab.url || 'New Tab';
}

export function formatBytes(n: number): string {
  if (!n || n <= 0) return '0 B';
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export const OFFICIAL_SWATCH_FALLBACK = [
  { theme: 'neutral', name: 'Mist', hex: '#e3e6ec', secondary: '#d3cdd6' },
  { theme: 'green', name: 'Mint', hex: '#3eb489', secondary: '#c8e8ad' },
  { theme: 'blue', name: 'Azure', hex: '#3a88c4', secondary: '#cfefe9' },
  { theme: 'purple', name: 'Iris', hex: '#5f5b9e', secondary: '#e2bebf' },
  { theme: 'yellow', name: 'Amber', hex: '#e3ac38', secondary: '#f9e6c0' },
  { theme: 'pink', name: 'Rose', hex: '#d37b8b', secondary: '#d4d5f0' },
  { theme: 'red', name: 'Crimson', hex: '#c1575c', secondary: '#fcd098' },
  { theme: 'orange', name: 'Terracotta', hex: '#d87249', secondary: '#ffd1b1' },
];

export const HOME_THEME_PRESETS: Array<{ id: string; label: string; preview: string }> = [
  { id: 'off', label: 'Space Wash', preview: 'linear-gradient(135deg, var(--wash-a), var(--wash-b))' },
  {
    id: 'orbitalEclipse',
    label: 'Eclipse Noir',
    preview: 'radial-gradient(circle at 18% 50%, #9b3520 0%, #2b1411 32%, #090a0e 74%)',
  },
  {
    id: 'orbitalZenith',
    label: 'Zenith Ivory',
    preview: 'radial-gradient(circle at 50% 45%, #3d4856 0%, #9fb1c4 18%, #e9e6df 56%)',
  },
  {
    id: 'orbitalTerracotta',
    label: 'Terracotta Orbit',
    preview: 'radial-gradient(circle at 38% 50%, #9d3a2c 0%, #c07a5f 28%, #ece4d8 64%)',
  },
  {
    id: 'orbitalLunar',
    label: 'Lunar Slate',
    preview: 'radial-gradient(circle at 20% 50%, #374151 0%, #141821 44%, #090b10 85%)',
  },
  { id: 'horizonBlue', label: 'Horizon Blue', preview: 'linear-gradient(155deg, #0b193c, #1d4ed8 55%, #38bdf8)' },
  { id: 'openRoad', label: 'Open Road', preview: 'linear-gradient(160deg, #1b2838, #3d5a80 55%, #ee6c4d)' },
  { id: 'desertHighway', label: 'Desert Highway', preview: 'linear-gradient(145deg, #432818, #99582a 55%, #ffe6a7)' },
  { id: 'coastalCliffs', label: 'Coastal Cliffs', preview: 'linear-gradient(145deg, #0f2027, #203a43 55%, #2c5364)' },
  { id: 'northernLights', label: 'Northern Lights', preview: 'linear-gradient(140deg, #041c24, #0b4f4a 52%, #22d3ee)' },
  { id: 'alpineDawn', label: 'Alpine Dawn', preview: 'linear-gradient(145deg, #2d1e2f, #6b3e5d 55%, #f7b2bd)' },
  { id: 'deepOcean', label: 'Deep Ocean', preview: 'linear-gradient(145deg, #020c1b, #0a192f 55%, #114b72)' },
  { id: 'sakuraBloom', label: 'Sakura Bloom', preview: 'linear-gradient(145deg, #3c162f, #8c2f59 55%, #f9bec7)' },
  { id: 'goldenHour', label: 'Golden Hour', preview: 'linear-gradient(145deg, #421d08, #b45309 55%, #fcd34d)' },
  { id: 'auroraMesh', label: 'Aurora Mesh', preview: 'linear-gradient(145deg, #13112c, #4c1d95 50%, #0ea5e9)' },
  { id: 'volcanicEmber', label: 'Volcanic Ember', preview: 'linear-gradient(145deg, #1e0b0b, #7f1d1d 55%, #f97316)' },
];

export const DIAL_TICKS = Array.from({ length: 12 }, (_, i) => {
  const angleDeg = -112.5 + i * 22.5;
  const rad = (angleDeg * Math.PI) / 180;
  return {
    pos: i,
    angleDeg,
    x1: Math.sin(rad) * 53,
    y1: -Math.cos(rad) * 53,
    x2: Math.sin(rad) * (i === 5 ? 62.5 : 59),
    y2: -Math.cos(rad) * (i === 5 ? 62.5 : 59),
    isStar: i === 11,
  };
});

export function isLauncherMode(): boolean {
  return window.location.search.includes('launcher=1');
}

export function isDocumentRoute(url: string | null | undefined): boolean {
  if (!url) return false;
  const low = url.trim().toLowerCase();
  return low === 'search://doc' || low.startsWith('search://doc?') || low === 'search://documents';
}

export function extractDocumentPath(url: string | null | undefined): string | null {
  if (!url) return null;
  const trimmed = url.trim();
  const qIdx = trimmed.indexOf('?');
  if (qIdx < 0) return null;
  const params = new URLSearchParams(trimmed.slice(qIdx + 1));
  const raw = params.get('path');
  return raw && raw.trim() ? raw.trim() : null;
}

export function isPdfDocumentOrFileUrl(url: string | null | undefined): boolean {
  if (!url) return false;
  const low = url.trim().toLowerCase();
  if (low.startsWith('file://') && low.split('?')[0].endsWith('.pdf')) return true;
  if (isDocumentRoute(url)) {
    const p = extractDocumentPath(url);
    return Boolean(p && p.toLowerCase().endsWith('.pdf'));
  }
  return false;
}

export function documentDisplayAddress(url: string | null | undefined): string | null {
  if (!url) return null;
  if (isDocumentRoute(url)) {
    const p = extractDocumentPath(url);
    if (!p) return 'Document Studio';
    const name = p.split(/[/\\]/).pop() || p;
    return `Document · ${name}`;
  }
  if (url.trim().toLowerCase().startsWith('file://')) {
    try {
      const parsed = new URL(url.trim());
      const seg = decodeURIComponent(parsed.pathname.split('/').filter(Boolean).pop() || '');
      if (seg) return `Local · ${seg}`;
    } catch {
      return null;
    }
  }
  return null;
}

export function isDownloadInFlight(state: DownloadState): boolean {
  return (
    state === 'downloading' ||
    state === 'pausing' ||
    state === 'paused' ||
    state === 'resuming' ||
    state === 'stalled'
  );
}

export function isDownloadPaused(state: DownloadState): boolean {
  return state === 'paused' || state === 'pausing';
}

export function downloadStateLabel(state: DownloadState): string {
  switch (state) {
    case 'downloading':
      return 'Downloading';
    case 'pausing':
      return 'Pausing';
    case 'paused':
      return 'Paused';
    case 'resuming':
      return 'Resuming';
    case 'completed':
      return 'Completed';
    case 'failed':
      return 'Failed';
    case 'cancelled':
      return 'Cancelled';
    case 'stalled':
      return 'Stalled';
  }
}
