(() => {
  if (window.__searchVideoKeys) return;
  window.__searchVideoKeys = {
    enabled: true,
    waitForClick: false,
    doubleEscFullscreen: false
  };

  let lastEscTs = 0;

  const findPrimaryVideo = (includeAudio = false) => {
    const collect = (root, out) => {
      root.querySelectorAll(includeAudio ? 'video,audio' : 'video').forEach(v => out.push(v));
      root.querySelectorAll('*').forEach(el => {
        if (el.shadowRoot) collect(el.shadowRoot, out);
      });
    };
    const all = [];
    collect(document, all);
    const media = all.filter(m => {
      if (m.tagName === 'AUDIO') {
        return Boolean(m.currentSrc || m.src) && (m.duration > 3 || !Number.isFinite(m.duration) || !m.paused);
      }
      const r = m.getBoundingClientRect();
      return r.width > 60 && r.height > 40;
    });
    if (!media.length) return null;
    media.sort((a, b) => {
      const aPlay = !a.paused && !a.ended ? 1 : 0;
      const bPlay = !b.paused && !b.ended ? 1 : 0;
      if (aPlay !== bPlay) return bPlay - aPlay;
      const ra = a.getBoundingClientRect();
      const rb = b.getBoundingClientRect();
      return (rb.width * rb.height) - (ra.width * ra.height);
    });
    return media[0];
  };

  const applyClickGate = () => {
    if (!window.__searchVideoKeys.waitForClick) return;
    document.querySelectorAll('video').forEach(v => {
      if (v.__searchClickedOk) return;
      if (!v.paused) v.pause();
      if (!v.__searchGateBound) {
        v.__searchGateBound = true;
        v.addEventListener('pointerdown', () => { v.__searchClickedOk = true; }, { once: true, capture: true });
        v.addEventListener('play', () => {
          if (window.__searchVideoKeys.waitForClick && !v.__searchClickedOk) v.pause();
        });
      }
    });
  };

  const toggleVideoPlayPause = () => {
    const v = findPrimaryVideo(true);
    const playSelectors = [
      '#movie_player .ytp-play-button',
      '.ytmusic-player-bar #play-pause-button',
      '[data-testid="control-button-playpause"]',
      '.playControls__play'
    ];
    for (const sel of playSelectors) {
      const btn = document.querySelector(sel);
      if (btn) {
        btn.click();
        return true;
      }
    }
    if (!v) return false;
    if (v.paused) {
      v.__searchClickedOk = true;
      v.play().catch(() => {});
    } else {
      v.pause();
    }
    return true;
  };
  window.__searchTogglePrimaryVideo = toggleVideoPlayPause;

  window.__searchHasActiveMedia = () => {
    try {
      const m = findPrimaryVideo(true);
      if (m && (m.duration > 3 || !Number.isFinite(m.duration) || !m.paused)) return true;
      if (navigator.mediaSession?.metadata) return true;
      return false;
    } catch { return false; }
  };

  window.__searchMediaControl = (action) => {
    try {
      if (action === 'toggle') return toggleVideoPlayPause();
      const host = location.hostname.toLowerCase();
      const isMusicApp = host.includes('spotify.com') || host.includes('music.youtube.') || host.includes('soundcloud.com') || host.includes('music.apple.');
      if (action === 'prev') {
        if (isMusicApp) {
          const btn = document.querySelector('.ytmusic-player-bar .previous-button, [data-testid="control-button-skip-back"], .skipControl__previous');
          if (btn && !btn.disabled) { btn.click(); return true; }
        }
        const m = findPrimaryVideo(true);
        if (m) {
          m.currentTime = Math.max(0, (m.currentTime || 0) - 10);
          return true;
        }
        const ytPrev = document.querySelector('#movie_player .ytp-prev-button');
        if (ytPrev) { ytPrev.click(); return true; }
        return false;
      }
      if (action === 'next') {
        if (isMusicApp) {
          const btn = document.querySelector('.ytmusic-player-bar .next-button, [data-testid="control-button-skip-forward"], .skipControl__next');
          if (btn && !btn.disabled) { btn.click(); return true; }
        }
        const m = findPrimaryVideo(true);
        if (m) {
          const cap = Number.isFinite(m.duration) && m.duration > 0 ? m.duration : (m.currentTime || 0) + 10;
          m.currentTime = Math.min(cap, (m.currentTime || 0) + 10);
          return true;
        }
        const ytNext = document.querySelector('#movie_player .ytp-next-button');
        if (ytNext) { ytNext.click(); return true; }
        return false;
      }
      return false;
    } catch { return false; }
  };

  document.addEventListener('keydown', (e) => {
    const cfg = window.__searchVideoKeys;
    const el = document.activeElement;
    const editing = el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/i.test(el.tagName));

    if (e.key === 'Escape' && document.fullscreenElement && cfg.doubleEscFullscreen) {
      const now = Date.now();
      if (now - lastEscTs > 600) {
        lastEscTs = now;
        e.preventDefault();
        e.stopPropagation();
        return;
      }
    }

    if (!cfg.enabled || editing || e.ctrlKey || e.altKey || e.metaKey) return;
    const v = findPrimaryVideo();
    if (!v) return;

    if ((e.code === 'Space' || e.key === ' ') && !e.target?.closest?.('a,input,textarea,select,summary,[contenteditable],[role="textbox"],[role="searchbox"]')) {
      const btn = e.target?.closest?.('button,[role="button"]');
      if (btn && !btn.closest?.('.html5-video-player,#movie_player,.ytmusic-player-bar,[data-testid="control-button-playpause"]')) {
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      toggleVideoPlayPause();
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      v.currentTime = Math.max(0, v.currentTime - 5);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      v.currentTime = Math.min(v.duration || 1e9, v.currentTime + 5);
    } else if ((e.key === 'm' || e.key === 'M') && !e.target?.closest?.('button,a,input')) {
      v.muted = !v.muted;
    } else if ((e.key === 'f' || e.key === 'F') && !e.target?.closest?.('button,a,input')) {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else v.requestFullscreen?.().catch(() => {});
    }
  }, true);

  let gateTimer = null;
  const syncGateTimer = () => {
    if (window.__searchVideoKeys.waitForClick) {
      applyClickGate();
      if (!gateTimer) gateTimer = setInterval(applyClickGate, 1200);
    } else if (gateTimer) {
      clearInterval(gateTimer);
      gateTimer = null;
    }
  };
  let _waitVal = false;
  Object.defineProperty(window.__searchVideoKeys, 'waitForClick', {
    get: () => _waitVal,
    set: (v) => {
      _waitVal = Boolean(v);
      syncGateTimer();
    },
    configurable: true,
  });
})();
