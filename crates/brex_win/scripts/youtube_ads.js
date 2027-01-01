(() => {
  if (window.__searchYoutubeAds) return;
  window.__searchYoutubeAds = { enabled: true };
  if (!/(^|\.)youtube\.com$|(^|\.)youtube-nocookie\.com$/i.test(location.hostname)) return;

  const AD_SELECTORS = [
    'ytd-ad-slot-renderer',
    'ytd-in-feed-ad-layout-renderer',
    'ytd-display-ad-renderer',
    'ytd-promoted-sparkles-web-renderer',
    'ytd-promoted-sparkles-text-search-renderer',
    'ytd-companion-slot-renderer',
    'ytd-banner-promo-renderer',
    'ytd-statement-banner-renderer',
    'ytd-video-masthead-ad-v3-renderer',
    'ytd-primetime-promo-renderer',
    '.ytd-merch-shelf-renderer',
    '.ytp-ad-overlay-container',
    '.ytp-ad-image-overlay',
    '#masthead-ad',
    '#player-ads',
  ].join(',');

  const cleanYouTube = () => {
    if (!window.__searchYoutubeAds.enabled) return;

    const skip = document.querySelector(
      '.ytp-ad-skip-button, .ytp-skip-ad-button, .ytp-ad-skip-button-modern, button.ytp-ad-skip-button-modern, .ytp-ad-preview-container ~ .ytp-ad-skip-button-slot button',
    );
    if (skip) {
      skip.click();
    }

    const adShowing = document.querySelector('.ad-showing, .ad-interrupting');
    if (adShowing) {
      const video = document.querySelector('video');
      if (video) {
        video.muted = true;
        if (Number.isFinite(video.duration) && video.duration > 0 && video.duration < 240) {
          video.playbackRate = 16;
          if (video.duration - video.currentTime > 0.25) {
            video.currentTime = video.duration - 0.05;
          }
        }
      }
    }

    document.querySelectorAll(AD_SELECTORS).forEach((el) => {
      el.style.setProperty('display', 'none', 'important');
    });

    // Dismiss YouTube adblock enforcement dialog if present without pausing real video playback
    const enforce = document.querySelector('ytd-enforcement-message-view-model');
    if (enforce) {
      const dialog = enforce.closest('tp-yt-paper-dialog');
      if (dialog) dialog.style.setProperty('display', 'none', 'important');
      const dismissBtn = dialog?.querySelector('#dismiss-button button, button[aria-label="Close"]');
      dismissBtn?.click();
    }
  };

  let scheduled = false;
  const scheduleClean = () => {
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(() => {
      scheduled = false;
      cleanYouTube();
    });
  };

  const mo = new MutationObserver(scheduleClean);
  mo.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
  setInterval(cleanYouTube, 500);
  cleanYouTube();
})();
