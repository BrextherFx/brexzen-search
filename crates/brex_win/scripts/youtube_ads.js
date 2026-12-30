(() => {
  if (window.__searchYoutubeAds) return;
  window.__searchYoutubeAds = { enabled: true };
  if (!/(^|\.)youtube\.com$|(^|\.)youtube-nocookie\.com$/i.test(location.hostname)) return;

  const cleanYouTube = () => {
    if (!window.__searchYoutubeAds.enabled) return;

    const skip = document.querySelector('.ytp-ad-skip-button, .ytp-skip-ad-button, .ytp-ad-skip-button-modern');
    if (skip) skip.click();

    const adShowing = document.querySelector('.ad-showing');
    if (adShowing) {
      const video = document.querySelector('video');
      if (video && Number.isFinite(video.duration) && video.duration > 0 && video.duration < 180) {
        video.muted = true;
        video.playbackRate = 8;
        if (video.duration - video.currentTime > 0.5)
          video.currentTime = video.duration - 0.1;
      }
    }

    document.querySelectorAll('ytd-ad-slot-renderer, ytd-banner-promo-renderer, .ytp-ad-overlay-container')
      .forEach(el => { el.style.display = 'none'; });
  };

  setInterval(cleanYouTube, 600);
})();
