(() => {
  window.__search = window.__search || {};
  const post = (obj) => {
    try {
      window.brexPage?.postMessage(JSON.stringify(obj));
    } catch {}
  };

  let lastBucket = -1;
  const reportProgress = () => {
    const doc = document.documentElement;
    const max = Math.max(1, (doc.scrollHeight || 1) - window.innerHeight);
    const ratio = Math.max(0, Math.min(1, window.scrollY / max));
    const bucket = Math.round(ratio * 20);
    if (bucket !== lastBucket) {
      lastBucket = bucket;
      post({ type: 'read_progress', progress: ratio });
    }
  };
  window.addEventListener('scroll', reportProgress, { passive: true });

  window.__search.restoreScroll = (x, y) => {
    try {
      window.scrollTo(x || 0, y || 0);
    } catch {}
  };

  window.__search.getScrollState = () => ({
    x: window.scrollX || 0,
    y: window.scrollY || 0,
  });

  window.__search.extractArticle = () => {
    const candidate =
      document.querySelector('article') ||
      document.querySelector('main') ||
      document.querySelector('[role="main"]') ||
      document.body;

    if (!candidate) {
      return {
        title: document.title || 'Reader View',
        author: '',
        siteName: location.hostname || '',
        url: location.href,
        readMinutes: 1,
        text: '',
        paragraphs: [],
        blocks: [],
        html: '',
      };
    }

    const clone = candidate.cloneNode(true);
    clone
      .querySelectorAll(
        'script, style, noscript, nav, aside, header, footer, form, iframe, svg, .ad, [aria-hidden="true"]',
      )
      .forEach((n) => n.remove());

    const blocks = [];
    const seen = new Set();
    clone.querySelectorAll('h1, h2, h3, h4, p, blockquote, pre, li').forEach((el) => {
      if (el.closest('li') && el.tagName !== 'LI') return;
      const t = (el.innerText || el.textContent || '').replace(/\s+/g, ' ').trim();
      if (t.length < 2 || seen.has(t)) return;
      if (el.tagName === 'P' && t.length < 20 && blocks.length > 0) return;
      seen.add(t);
      blocks.push({ tag: el.tagName.toLowerCase(), text: t });
    });

    const rawText = (clone.innerText || clone.textContent || '').trim();
    const paragraphs = blocks.length
      ? blocks.map((b) => b.text)
      : rawText
          .split(/\n{2,}/)
          .map((s) => s.replace(/\s+/g, ' ').trim())
          .filter((s) => s.length > 2);

    const heading =
      document.querySelector('article h1, main h1, h1')?.innerText?.trim() ||
      document.title ||
      location.hostname ||
      'Reader View';
    const author =
      document.querySelector('meta[name="author"], meta[property="article:author"]')?.getAttribute('content') || '';
    const siteName =
      document.querySelector('meta[property="og:site_name"]')?.getAttribute('content') ||
      location.hostname.replace(/^www\./, '');
    const joined = paragraphs.join('\n\n');
    const words = joined.split(/\s+/).filter(Boolean).length;
    const readMinutes = Math.max(1, Math.round(words / 220));

    return {
      title: heading,
      author,
      siteName,
      url: location.href,
      readMinutes,
      text: joined,
      paragraphs,
      blocks,
      html: clone.innerHTML,
    };
  };

  const WRAP_ID = '__brexzen-reader-wrap';
  const PREFS_KEY = '__brexzen_reader_prefs';
  let prevHtmlOverflow = '';
  let prevBodyOverflow = '';
  let escHandler = null;

  const loadPrefs = () => {
    try {
      const parsed = JSON.parse(localStorage.getItem(PREFS_KEY) || '{}');
      return {
        size: Math.min(28, Math.max(14, Number(parsed.size) || 19)),
        theme: ['sepia', 'paper', 'night'].includes(parsed.theme) ? parsed.theme : 'sepia',
        font: parsed.font === 'sans' ? 'sans' : 'serif',
      };
    } catch {
      return { size: 19, theme: 'sepia', font: 'serif' };
    }
  };

  const savePrefs = (prefs) => {
    try {
      localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {}
  };

  const closeReader = (notify = true) => {
    const existing = document.getElementById(WRAP_ID);
    if (existing) existing.remove();
    if (document.documentElement) {
      document.documentElement.style.overflow = prevHtmlOverflow;
    }
    if (document.body) {
      document.body.style.overflow = prevBodyOverflow;
    }
    if (escHandler) {
      window.removeEventListener('keydown', escHandler, true);
      escHandler = null;
    }
    if (notify) {
      post({ type: 'reader_state', active: false });
    }
  };

  window.__search.setReaderMode = (enabled) => {
    if (!enabled) {
      closeReader(false);
      return false;
    }

    closeReader(false);
    const article = window.__search.extractArticle();
    const prefs = loadPrefs();

    prevHtmlOverflow = document.documentElement ? document.documentElement.style.overflow : '';
    prevBodyOverflow = document.body ? document.body.style.overflow : '';
    if (document.documentElement) document.documentElement.style.overflow = 'hidden';
    if (document.body) document.body.style.overflow = 'hidden';

    const host = document.createElement('div');
    host.id = WRAP_ID;
    host.style.cssText = 'position:fixed;inset:0;z-index:2147483600;';
    const shadow = host.attachShadow({ mode: 'open' });

    const style = document.createElement('style');
    style.textContent = `
      :host { all: initial; }
      .shell {
        position: fixed; inset: 0; overflow-y: auto;
        transition: background 180ms ease, color 180ms ease;
        padding: 22px 24px 96px;
        box-sizing: border-box;
      }
      .shell[data-theme="sepia"] { --bg: #f6efe2; --fg: #231f1a; --muted: rgba(35,31,26,0.62); --bar: rgba(246,239,226,0.88); --border: rgba(35,31,26,0.12); --pill: rgba(35,31,26,0.06); --accent: #b45309; --code: rgba(35,31,26,0.06); }
      .shell[data-theme="paper"] { --bg: #fafafa; --fg: #18181b; --muted: rgba(24,24,27,0.60); --bar: rgba(250,250,250,0.90); --border: rgba(24,24,27,0.10); --pill: rgba(24,24,27,0.06); --accent: #4f46e5; --code: rgba(24,24,27,0.05); }
      .shell[data-theme="night"] { --bg: #0f1218; --fg: #e8ecef; --muted: rgba(232,236,239,0.60); --bar: rgba(15,18,24,0.88); --border: rgba(255,255,255,0.12); --pill: rgba(255,255,255,0.08); --accent: #38bdf8; --code: rgba(255,255,255,0.08); }
      .shell { background: var(--bg); color: var(--fg); font-family: 'Segoe UI', system-ui, sans-serif; }
      .toolbar {
        position: sticky; top: 12px; z-index: 5;
        max-width: 780px; margin: 0 auto 30px;
        display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap;
        padding: 8px 14px; border-radius: 999px;
        background: var(--bar); border: 1px solid var(--border);
        backdrop-filter: blur(18px);
        box-shadow: 0 10px 30px rgba(0,0,0,0.12);
      }
      .brand { display: flex; align-items: center; gap: 8px; font-size: 12px; font-weight: 700; letter-spacing: 0.02em; }
      .meta-pill { font-size: 11px; font-weight: 600; color: var(--muted); padding: 3px 9px; border-radius: 999px; background: var(--pill); }
      .controls { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
      .ctrl-btn {
        border: 1px solid transparent; background: var(--pill); color: var(--fg);
        border-radius: 999px; padding: 5px 10px; font-size: 11.5px; font-weight: 600;
        cursor: pointer; font-family: inherit; transition: background 120ms, border-color 120ms;
      }
      .ctrl-btn:hover { border-color: var(--border); }
      .ctrl-btn.is-active { background: var(--accent); color: #fff; }
      .sep { width: 1px; height: 16px; background: var(--border); margin: 0 2px; }
      .article { max-width: 680px; margin: 0 auto; line-height: 1.75; }
      .article[data-font="serif"] { font-family: Georgia, 'Iowan Old Style', Cambria, serif; }
      .article[data-font="sans"] { font-family: 'Segoe UI', system-ui, -apple-system, sans-serif; }
      .title { font-size: 1.9em; line-height: 1.2; font-weight: 800; margin: 0 0 12px; letter-spacing: -0.02em; }
      .byline { font-family: 'Segoe UI', system-ui, sans-serif; font-size: 13px; color: var(--muted); margin: 0 0 28px; padding-bottom: 16px; border-bottom: 1px solid var(--border); }
      p { margin: 0 0 1.25em; }
      h2, h3, h4 { line-height: 1.3; margin: 1.6em 0 0.55em; font-weight: 700; }
      blockquote { margin: 1.4em 0; padding: 2px 0 2px 16px; border-left: 3px solid var(--accent); color: var(--muted); font-style: italic; }
      pre { background: var(--code); padding: 14px 16px; border-radius: 10px; overflow-x: auto; font: 13.5px/1.55 Consolas, monospace; margin: 1.3em 0; }
      li { margin: 0 0 0.65em; }
      .empty { color: var(--muted); font-style: italic; }
    `;
    shadow.appendChild(style);

    const shell = document.createElement('div');
    shell.className = 'shell';
    shell.setAttribute('data-theme', prefs.theme);

    const toolbar = document.createElement('div');
    toolbar.className = 'toolbar';

    const brand = document.createElement('div');
    brand.className = 'brand';
    const titleSpan = document.createElement('span');
    titleSpan.textContent = 'Brexzen Reader';
    const readSpan = document.createElement('span');
    readSpan.className = 'meta-pill';
    readSpan.textContent = `~${article.readMinutes || 1} min read`;
    brand.append(titleSpan, readSpan);

    const controls = document.createElement('div');
    controls.className = 'controls';

    const articleEl = document.createElement('article');
    articleEl.className = 'article';
    articleEl.setAttribute('data-font', prefs.font);
    articleEl.style.fontSize = `${prefs.size}px`;

    const mkBtn = (label, onClick) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'ctrl-btn';
      b.textContent = label;
      b.addEventListener('click', onClick);
      return b;
    };

    const decBtn = mkBtn('A-', () => {
      prefs.size = Math.max(14, prefs.size - 1);
      articleEl.style.fontSize = `${prefs.size}px`;
      savePrefs(prefs);
    });
    const incBtn = mkBtn('A+', () => {
      prefs.size = Math.min(28, prefs.size + 1);
      articleEl.style.fontSize = `${prefs.size}px`;
      savePrefs(prefs);
    });

    const themeBtns = ['sepia', 'paper', 'night'].map((t) => {
      const btn = mkBtn(t.charAt(0).toUpperCase() + t.slice(1), () => {
        prefs.theme = t;
        shell.setAttribute('data-theme', t);
        themeBtns.forEach((x, idx) => x.classList.toggle('is-active', ['sepia', 'paper', 'night'][idx] === t));
        savePrefs(prefs);
      });
      if (prefs.theme === t) btn.classList.add('is-active');
      return btn;
    });

    const fontBtns = ['serif', 'sans'].map((f) => {
      const btn = mkBtn(f === 'serif' ? 'Serif' : 'Sans', () => {
        prefs.font = f;
        articleEl.setAttribute('data-font', f);
        fontBtns.forEach((x, idx) => x.classList.toggle('is-active', ['serif', 'sans'][idx] === f));
        savePrefs(prefs);
      });
      if (prefs.font === f) btn.classList.add('is-active');
      return btn;
    });

    const exitBtn = mkBtn('Exit', () => closeReader(true));

    const sep1 = document.createElement('span');
    sep1.className = 'sep';
    const sep2 = document.createElement('span');
    sep2.className = 'sep';
    const sep3 = document.createElement('span');
    sep3.className = 'sep';

    controls.append(decBtn, incBtn, sep1, ...themeBtns, sep2, ...fontBtns, sep3, exitBtn);
    toolbar.append(brand, controls);
    shell.appendChild(toolbar);

    const h1 = document.createElement('h1');
    h1.className = 'title';
    h1.textContent = article.title;
    articleEl.appendChild(h1);

    const metaParts = [article.siteName, article.author, `${article.readMinutes || 1} min read`].filter(Boolean);
    const byline = document.createElement('div');
    byline.className = 'byline';
    byline.textContent = metaParts.join(' · ');
    articleEl.appendChild(byline);

    if (article.blocks && article.blocks.length > 0) {
      let currentList = null;
      for (const blk of article.blocks) {
        if (blk.tag === 'li') {
          if (!currentList) {
            currentList = document.createElement('ul');
            articleEl.appendChild(currentList);
          }
          const li = document.createElement('li');
          li.textContent = blk.text;
          currentList.appendChild(li);
          continue;
        }
        currentList = null;
        if (blk.tag === 'h1' && blk.text === article.title) continue;
        const tag = ['h2', 'h3', 'h4', 'blockquote', 'pre'].includes(blk.tag) ? blk.tag : 'p';
        const node = document.createElement(tag);
        node.textContent = blk.text;
        articleEl.appendChild(node);
      }
    } else if (article.paragraphs && article.paragraphs.length > 0) {
      for (const line of article.paragraphs) {
        const p = document.createElement('p');
        p.textContent = line;
        articleEl.appendChild(p);
      }
    } else {
      const p = document.createElement('p');
      p.className = 'empty';
      p.textContent = 'No readable article body was detected on this page.';
      articleEl.appendChild(p);
    }

    shell.appendChild(articleEl);
    shadow.appendChild(shell);
    document.documentElement.appendChild(host);

    escHandler = (ev) => {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        closeReader(true);
      }
    };
    window.addEventListener('keydown', escHandler, true);
    post({ type: 'reader_state', active: true });
    return true;
  };
})();
