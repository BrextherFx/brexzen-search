import { useEffect, useState } from 'react';
import { faviconUrl, hostOf } from '../utils/browser';

type FaviconStage = 'local' | 's2' | 'badge';
const hostStageCache = new Map<string, FaviconStage>();

interface FaviconProps {
  url?: string | null;
  fallbackTitle?: string;
  size?: number;
}

export function Favicon({ url, fallbackTitle = '', size = 15 }: FaviconProps) {
  const localFav = faviconUrl(url);
  const rawHost = hostOf(url);
  const cleanHost = (rawHost || fallbackTitle || 'B').replace(/^www\./, '');
  const letter = (cleanHost[0] || 'B').toUpperCase();
  const s2Url = rawHost
    ? `https://www.google.com/s2/favicons?domain=${encodeURIComponent(cleanHost)}&sz=64`
    : '';
  const initialStage: FaviconStage = rawHost
    ? hostStageCache.get(rawHost) ?? (localFav ? 'local' : 'badge')
    : 'badge';
  const [stage, setStage] = useState<FaviconStage>(initialStage);

  useEffect(() => {
    setStage(
      rawHost ? hostStageCache.get(rawHost) ?? (localFav ? 'local' : 'badge') : 'badge',
    );
  }, [rawHost, localFav]);

  const src = stage === 'local' ? localFav : stage === 's2' ? s2Url : null;
  if (!src || stage === 'badge') {
    return (
      <span
        style={{
          width: size,
          height: size,
          borderRadius: 4,
          background: 'var(--accent-bg)',
          color: 'var(--accent)',
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          fontSize: Math.max(9, size - 5),
          fontWeight: 700,
          flexShrink: 0,
        }}
      >
        {letter}
      </span>
    );
  }

  return (
    <img
      src={src}
      alt=""
      loading="lazy"
      decoding="async"
      style={{
        width: size,
        height: size,
        borderRadius: 4,
        objectFit: 'contain',
        flexShrink: 0,
      }}
      onError={() => {
        const next: FaviconStage = stage === 'local' && s2Url ? 's2' : 'badge';
        if (rawHost) {
          if (hostStageCache.size >= 256) {
            const first = hostStageCache.keys().next().value;
            if (first !== undefined) hostStageCache.delete(first);
          }
          hostStageCache.set(rawHost, next);
        }
        setStage(next);
      }}
    />
  );
}
