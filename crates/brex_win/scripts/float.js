(() => {
  window.__search = window.__search || {};
  const post = (obj) => { try { window.brexPage?.postMessage(JSON.stringify(obj)); } catch {} };

  const primaryMedia = () => {
    const list = [...document.querySelectorAll('video'), ...document.querySelectorAll('audio')];
    return list.find(m => !m.paused) || list[0] || null;
  };

  window.__search.togglePlay = () => {
    const m = primaryMedia();
    if (!m) return;
    if (m.paused) m.play().catch(() => {}); else m.pause();
  };

  window.__search.seekBy = (deltaSec) => {
    const m = primaryMedia();
    if (m) m.currentTime = Math.max(0, Math.min(m.duration || 1e9, m.currentTime + deltaSec));
  };

  window.__search.openPictureInPicture = async () => {
    const v = document.querySelector('video');
    if (v && document.pictureInPictureEnabled && !v.disablePictureInPicture) {
      try {
        if (document.pictureInPictureElement) await document.exitPictureInPicture();
        else await v.requestPictureInPicture();
        return true;
      } catch { return false; }
    }
    return false;
  };

  window.__search.captureVideoInfo = () => {
    const v = document.querySelector('video');
    if (!v) return null;
    return {
      src: v.currentSrc || v.src || '',
      title: document.title,
      paused: v.paused,
      muted: v.muted,
      currentTime: v.currentTime || 0,
      duration: Number.isFinite(v.duration) ? v.duration : 0
    };
  };

  let lastState = '';
  const emitMediaState = () => {
    const m = primaryMedia();
    const state = m ? JSON.stringify({
      type: 'media_state',
      hasMedia: true,
      isVideo: m.tagName === 'VIDEO',
      playing: !m.paused && !m.ended,
      muted: m.muted,
      title: document.title
    }) : JSON.stringify({ type: 'media_state', hasMedia: false });

    if (state !== lastState) {
      lastState = state;
      try { window.brexPage?.postMessage(state); } catch {}
    }
  };

  for (const ev of ['play', 'pause', 'ended', 'emptied', 'volumechange']) {
    document.addEventListener(ev, emitMediaState, true);
  }
  setInterval(() => {
    if (document.visibilityState === 'hidden') return;
    emitMediaState();
  }, 4000);
})();
