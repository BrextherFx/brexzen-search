(() => {
  window.__search = window.__search || {};

  window.__search.extractPageContent = (maxChars = 14000) => {
    const title = document.title || '';
    const url = location.href;
    const sel = window.getSelection()?.toString()?.trim() || '';
    const main = document.querySelector('main, article, [role="main"]') || document.body;
    const raw = (main?.innerText || document.body?.innerText || '').replace(/\n{3,}/g, '\n\n').trim();
    const content = raw.length > maxChars ? raw.slice(0, maxChars) + '\n…' : raw;
    return { title, url, selectedText: sel, text: content };
  };

  window.__search.extractPageText = (maxChars = 14000) => {
    const res = window.__search.extractPageContent(maxChars);
    return typeof res === 'string' ? res : (res?.text ?? '');
  };
})();
