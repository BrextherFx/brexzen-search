(() => {
  window.__search = window.__search || {};

  window.__search.agentAct = (action, selector, value) => {
    try {
      if (action === 'scroll') {
        const dy = Number(value) || 400;
        window.scrollBy({ top: dy, behavior: 'smooth' });
        return { ok: true, message: `Scrolled ${dy}px` };
      }

      const el = selector ? document.querySelector(selector) : document.activeElement;
      if (!el) return { ok: false, message: `Element not found: ${selector}` };

      el.scrollIntoView?.({ block: 'center', behavior: 'instant' });

      if (action === 'click') {
        el.click();
        return { ok: true, message: `Clicked ${selector}` };
      }

      if (action === 'fill' || action === 'type') {
        const val = value ?? '';
        if ('value' in el) {
          el.focus();
          const proto = el instanceof HTMLTextAreaElement
            ? HTMLTextAreaElement.prototype
            : HTMLInputElement.prototype;
          const nativeSetter = Object.getOwnPropertyDescriptor(proto, 'value')?.set;
          if (nativeSetter && (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) {
            nativeSetter.call(el, val);
          } else {
            el.value = val;
          }
          el.dispatchEvent(new Event('input', { bubbles: true }));
          el.dispatchEvent(new Event('change', { bubbles: true }));
          return { ok: true, message: `Filled ${selector}` };
        }
        if (el.isContentEditable) {
          el.focus();
          el.textContent = val;
          el.dispatchEvent(new Event('input', { bubbles: true }));
          return { ok: true, message: `Filled editable ${selector}` };
        }
        return { ok: false, message: `Target is not fillable: ${selector}` };
      }

      if (action === 'press') {
        const key = value || 'Enter';
        el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
        el.dispatchEvent(new KeyboardEvent('keyup', { key, bubbles: true }));
        if (key === 'Enter' && el.form) el.form.requestSubmit?.();
        return { ok: true, message: `Pressed ${key}` };
      }

      return { ok: false, message: `Unsupported action '${action}'` };
    } catch (err) {
      return { ok: false, message: String(err) };
    }
  };

  window.__search.agentQueryMatch = (selector, text) => {
    try {
      if (selector && !document.querySelector(selector)) return false;
      if (text) {
        const body = document.body?.innerText || '';
        if (!body.includes(text)) return false;
      }
      return true;
    } catch { return false; }
  };
})();
