(() => {
  window.__search = window.__search || {};
  const post = (obj) => { try { window.brexPage?.postMessage(JSON.stringify(obj)); } catch {} };

  let picking = false;
  let allowMoveResize = false;
  let hovered = null;
  let rules = [];

  const ensureVeilStyle = () => {
    let st = document.getElementById('__search_curtain_style');
    if (!st) {
      st = document.createElement('style');
      st.id = '__search_curtain_style';
      (document.head || document.documentElement).appendChild(st);
    }
    st.textContent = rules
      .map(r => `${r.selector || r.Selector}{display:none !important;visibility:hidden !important;}`)
      .join('\n');
  };

  const buildSelector = (el) => {
    if (!el || el === document.body || el === document.documentElement) return '';
    if (el.id && /^[A-Za-z_][\w-]*$/.test(el.id)) return `#${CSS.escape(el.id)}`;
    const parts = [];
    let cur = el;
    for (let depth = 0; cur && cur !== document.body && depth < 4; depth++) {
      let part = cur.tagName.toLowerCase();
      if (cur.classList?.length) {
        const cls = Array.from(cur.classList).filter(c => !c.startsWith('__search')).slice(0, 2);
        if (cls.length) part += '.' + cls.map(c => CSS.escape(c)).join('.');
      }
      parts.unshift(part);
      cur = cur.parentElement;
    }
    return parts.join(' > ');
  };

  window.__search.applyVeilRules = (list) => {
    rules = Array.isArray(list) ? list : [];
    ensureVeilStyle();
  };

  window.__search.startCurtain = (moveResize) => {
    picking = true;
    allowMoveResize = !!moveResize;
    document.body.style.cursor = 'crosshair';
  };

  window.__search.stopCurtain = () => {
    picking = false;
    document.body.style.cursor = '';
    if (hovered) hovered.style.outline = '';
    hovered = null;
  };

  document.addEventListener('mousemove', (e) => {
    if (!picking) return;
    if (hovered) hovered.style.outline = '';
    const el = document.elementFromPoint(e.clientX, e.clientY);
    if (el && el !== document.body && el !== document.documentElement) {
      hovered = el;
      hovered.style.outline = '2px dashed #6366f1';
    }
  }, true);

  document.addEventListener('click', (e) => {
    if (!picking) return;
    e.preventDefault();
    e.stopPropagation();
    const target = hovered || e.target;
    const selector = buildSelector(target);
    if (selector) {
      if (target) target.style.outline = '';
      const label = (target?.innerText || target?.tagName || 'Element').trim().slice(0, 48);
      post({ type: 'veil_pick', host: location.hostname, selector, label });
    }
  }, true);

  document.addEventListener('keydown', (e) => {
    if (picking && e.key === 'Escape') {
      window.__search.stopCurtain();
      post({ type: 'veil_done' });
    }
  }, true);
})();
