(() => {
  window.__search = window.__search || {};

  window.__search.getCaptureMetrics = () => ({
    innerWidth: window.innerWidth,
    innerHeight: window.innerHeight,
    scrollWidth: Math.max(document.documentElement.scrollWidth, document.body?.scrollWidth || 0),
    scrollHeight: Math.max(document.documentElement.scrollHeight, document.body?.scrollHeight || 0),
    scrollX: window.scrollX,
    scrollY: window.scrollY,
    dpr: window.devicePixelRatio || 1,
  });

  window.__search.startAreaCapture = () => {
    document.getElementById('__brex_shot_overlay')?.remove();
    const post = (obj) => { try { window.brexPage?.postMessage(JSON.stringify(obj)); } catch {} };

    const overlay = document.createElement('div');
    overlay.id = '__brex_shot_overlay';
    Object.assign(overlay.style, {
      position: 'fixed',
      inset: '0',
      zIndex: '2147483647',
      cursor: 'crosshair',
      background: 'rgba(6, 9, 14, 0.36)',
      userSelect: 'none',
    });

    const box = document.createElement('div');
    Object.assign(box.style, {
      position: 'fixed',
      border: '2px solid #60a5fa',
      background: 'rgba(96, 165, 250, 0.14)',
      boxShadow: '0 0 0 9999px rgba(6, 9, 14, 0.38)',
      borderRadius: '6px',
      display: 'none',
      pointerEvents: 'none',
    });

    const hint = document.createElement('div');
    Object.assign(hint.style, {
      position: 'fixed',
      top: '16px',
      left: '50%',
      transform: 'translateX(-50%)',
      padding: '7px 14px',
      borderRadius: '999px',
      background: 'rgba(15, 23, 42, 0.92)',
      color: '#f8fafc',
      font: '600 12.5px/1.3 system-ui, -apple-system, Segoe UI, sans-serif',
      border: '1px solid rgba(255,255,255,0.18)',
      boxShadow: '0 10px 28px rgba(0,0,0,0.45)',
      pointerEvents: 'none',
    });
    hint.textContent = 'Drag to select screenshot area · Release to capture · Esc to cancel';

    overlay.appendChild(box);
    overlay.appendChild(hint);
    (document.body || document.documentElement).appendChild(overlay);

    let sx = 0;
    let sy = 0;
    let dragging = false;

    const cleanup = () => {
      window.removeEventListener('keydown', onKey, true);
      overlay.remove();
    };

    const onKey = (e) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        cleanup();
      }
    };
    window.addEventListener('keydown', onKey, true);

    overlay.addEventListener('mousedown', (e) => {
      if (e.button !== 0) {
        cleanup();
        return;
      }
      dragging = true;
      sx = e.clientX;
      sy = e.clientY;
      Object.assign(box.style, {
        display: 'block',
        left: `${sx}px`,
        top: `${sy}px`,
        width: '0px',
        height: '0px',
      });
    });

    overlay.addEventListener('mousemove', (e) => {
      if (!dragging) return;
      const x = Math.min(sx, e.clientX);
      const y = Math.min(sy, e.clientY);
      const w = Math.abs(e.clientX - sx);
      const h = Math.abs(e.clientY - sy);
      Object.assign(box.style, {
        left: `${x}px`,
        top: `${y}px`,
        width: `${w}px`,
        height: `${h}px`,
      });
    });

    overlay.addEventListener('mouseup', (e) => {
      if (!dragging) return;
      dragging = false;
      const x = Math.round(Math.min(sx, e.clientX));
      const y = Math.round(Math.min(sy, e.clientY));
      const width = Math.round(Math.abs(e.clientX - sx));
      const height = Math.round(Math.abs(e.clientY - sy));
      const dpr = window.devicePixelRatio || 1;
      cleanup();
      if (width >= 12 && height >= 12) {
        requestAnimationFrame(() => {
          post({
            type: 'screenshot_region',
            x,
            y,
            width,
            height,
            dpr,
            viewportWidth: window.innerWidth,
            viewportHeight: window.innerHeight,
          });
        });
      }
    });
  };
})();
