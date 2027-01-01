(() => {
  if (window.__searchMediaSniffer) return;
  const isTopFrame = (() => {
    try { return window.self === window.top; } catch { return false; }
  })();
  if (!isTopFrame) return;

  const post = (obj) => { try { window.brexPage?.postMessage(JSON.stringify(obj)); } catch {} };
  const netDiscovered = new Map();
  const MEDIA_EXT_RE = /\.(mp4|webm|m4v|mov|m3u8|mpd|mp3|m4a|aac|ogg|opus|wav|flac|png|jpe?g|webp|gif|avif)(\?.*)?$/i;

  const inferKindAndExt = (url, hintKind) => {
    const clean = url.split('#')[0];
    const path = clean.split('?')[0].toLowerCase();
    if (hintKind === 'audio' || /\.(mp3|m4a|aac|ogg|opus|wav|flac)$/.test(path)) return ['audio', path.split('.').pop() || 'mp3'];
    if (hintKind === 'stream' || /\.(m3u8|mpd)$/.test(path)) return ['stream', path.split('.').pop() || 'm3u8'];
    if (hintKind === 'video' || /\.(mp4|webm|m4v|mov)$/.test(path)) return ['video', path.split('.').pop() || 'mp4'];
    if (hintKind === 'image' || /\.(png|jpe?g|webp|gif|avif)$/.test(path)) return ['image', path.split('.').pop() || 'jpg'];
    return [hintKind || 'video', 'bin'];
  };

  const trackUrl = (rawUrl, kindHint, label, resolution) => {
    if (!rawUrl || typeof rawUrl !== 'string') return;
    if (!/^https?:\/\//i.test(rawUrl)) return;
    if (netDiscovered.size >= 40 && !netDiscovered.has(rawUrl)) return;
    const [kind, ext] = inferKindAndExt(rawUrl, kindHint);
    const fallbackTitle = (() => {
      try {
        const u = new URL(rawUrl);
        const seg = u.pathname.split('/').filter(Boolean).pop() || u.hostname;
        return seg.slice(0, 80);
      } catch {
        return rawUrl.slice(0, 80);
      }
    })();
    netDiscovered.set(rawUrl, {
      url: rawUrl,
      kind,
      ext,
      title: (label || fallbackTitle || document.title || 'Media').trim().slice(0, 100),
      resolution: resolution || '',
    });
  };

  const scanMediaDom = () => {
    try {
      const entries = performance.getEntriesByType?.('resource') || [];
      for (const e of entries) {
        if (e.name && MEDIA_EXT_RE.test(e.name)) {
          trackUrl(e.name, undefined, '', '');
        }
      }
    } catch {}

    document.querySelectorAll('video').forEach((v, idx) => {
      const res = v.videoWidth && v.videoHeight ? `${v.videoWidth}x${v.videoHeight}` : '';
      const title = v.getAttribute('title') || v.getAttribute('aria-label') || (document.title ? `${document.title} (Video ${idx + 1})` : `Video ${idx + 1}`);
      if (v.currentSrc && /^https?:\/\//i.test(v.currentSrc)) {
        trackUrl(v.currentSrc, 'video', title, res);
      }
      if (v.src && /^https?:\/\//i.test(v.src)) {
        trackUrl(v.src, 'video', title, res);
      }
      v.querySelectorAll('source[src]').forEach((s) => {
        trackUrl(s.src, s.type?.includes('audio') ? 'audio' : 'video', title, res);
      });
      if (v.poster && /^https?:\/\//i.test(v.poster)) {
        trackUrl(v.poster, 'image', `${title} (Poster)`, '');
      }
    });

    document.querySelectorAll('audio').forEach((a, idx) => {
      const title = a.getAttribute('title') || a.getAttribute('aria-label') || `Audio ${idx + 1}`;
      if (a.currentSrc && /^https?:\/\//i.test(a.currentSrc)) trackUrl(a.currentSrc, 'audio', title, '');
      if (a.src && /^https?:\/\//i.test(a.src)) trackUrl(a.src, 'audio', title, '');
      a.querySelectorAll('source[src]').forEach((s) => trackUrl(s.src, 'audio', title, ''));
    });

    document.querySelectorAll('img').forEach((img) => {
      const w = img.naturalWidth || img.width || 0;
      const h = img.naturalHeight || img.height || 0;
      if (w >= 180 && h >= 180) {
        const src = img.currentSrc || img.src;
        if (src && /^https?:\/\//i.test(src)) {
          trackUrl(src, 'image', img.alt || img.title || '', `${w}x${h}`);
        }
      }
    });

    const ogVid = document.querySelector('meta[property="og:video"], meta[property="og:video:url"], meta[property="og:video:secure_url"]')?.content;
    if (ogVid) trackUrl(ogVid, 'video', document.title || 'Page Video', '');
    const ogAudio = document.querySelector('meta[property="og:audio"]')?.content;
    if (ogAudio) trackUrl(ogAudio, 'audio', document.title || 'Page Audio', '');

    const order = { stream: 0, video: 1, audio: 2, image: 3 };
    const items = Array.from(netDiscovered.values())
      .sort((a, b) => (order[a.kind] ?? 4) - (order[b.kind] ?? 4))
      .slice(0, 32);
    post({ type: 'media_detected', items });
    return items;
  };

  if (typeof PerformanceObserver !== 'undefined') {
    try {
      const po = new PerformanceObserver((list) => {
        let added = false;
        for (const e of list.getEntries()) {
          if (e.name && MEDIA_EXT_RE.test(e.name) && !netDiscovered.has(e.name)) {
            trackUrl(e.name, undefined, '', '');
            added = true;
          }
        }
        if (added) scheduleScan();
      });
      po.observe({ type: 'resource', buffered: true });
    } catch {}
  }

  let timer = null;
  const scheduleScan = () => {
    if (timer) return;
    timer = setTimeout(() => {
      timer = null;
      scanMediaDom();
    }, 650);
  };

  window.__search = window.__search || {};
  window.__search.scanMedia = scanMediaDom;
  window.__searchMediaSniffer = { scan: scanMediaDom };

  const mo = new MutationObserver(scheduleScan);
  mo.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['src'] });
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', scheduleScan, { once: true });
  } else {
    setTimeout(scanMediaDom, 500);
  }
})();
