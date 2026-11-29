(function (root) {
  'use strict';
  const CARD_RE = /::(link|clip|status)\[([^\]\n]{1,240})\]\{([^}\n]{0,400})\}/g;
  const STATES = new Set(['ok', 'watch', 'bad', 'off']);

  function parseAttrs(raw) {
    const out = {};
    const re = /([a-zA-Z_][a-zA-Z0-9_-]*)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s}]+))/g;
    for (const m of String(raw || '').matchAll(re)) {
      out[m[1].toLowerCase()] = (m[2] ?? m[3] ?? m[4] ?? '').trim();
    }
    return out;
  }

  function safeHttpUrl(value) {
    try {
      const u = new URL(String(value || '').trim());
      return (u.protocol === 'https:' || u.protocol === 'http:') ? u.href : null;
    } catch { return null; }
  }

  function parseTokens(text) {
    const str = String(text || '');
    const tokens = [];
    let last = 0;
    for (const m of str.matchAll(CARD_RE)) {
      if (m.index > last) tokens.push({ kind: 'text', type: 'text', value: str.slice(last, m.index) });
      const type = m[1], main = m[2].trim(), attrs = parseAttrs(m[3]);
      if (type === 'link') {
        const url = safeHttpUrl(attrs.url || attrs.href);
        if (url) tokens.push({ kind: 'link', type: 'link', label: main, url });
        else tokens.push({ kind: 'text', type: 'text', value: main });
      } else if (type === 'clip') {
        tokens.push({ kind: 'clip', type: 'clip', quote: main, by: (attrs.by || '').slice(0, 80), source: (attrs.source || '').slice(0, 120) });
      } else if (type === 'status') {
        const state = STATES.has(String(attrs.state || '').toLowerCase()) ? String(attrs.state).toLowerCase() : 'ok';
        tokens.push({ kind: 'status', type: 'status', label: main, state, note: (attrs.note || '').slice(0, 140) });
      }
      last = m.index + m[0].length;
    }
    if (last < str.length) tokens.push({ kind: 'text', type: 'text', value: str.slice(last) });
    return tokens;
  }

  function stripCards(text) {
    return String(text || '').replace(CARD_RE, (_m, type, main, rawAttrs) => {
      const attrs = parseAttrs(rawAttrs);
      if (type === 'status' && attrs.note) return `${main} (${attrs.note})`;
      return main;
    });
  }

  function renderToken(tok, opts = {}) {
    const doc = opts.doc || (typeof document !== 'undefined' ? document : null);
    const openUrl = opts.openUrl || opts.onOpenUrl;
    const onCopy = opts.onCopy;
    if (!doc) return null;
    if (tok.kind === 'link') {
      const btn = doc.createElement('button');
      btn.type = 'button';
      btn.className = 'gcard gcard-link';
      btn.title = tok.url;
      const lbl = doc.createElement('span'); lbl.textContent = tok.label;
      let host = '';
      try { host = new URL(tok.url).hostname.replace(/^www\./, ''); } catch {}
      btn.appendChild(lbl);
      if (host) { const h = doc.createElement('span'); h.className = 'gcard-host'; h.textContent = host; btn.appendChild(h); }
      const arr = doc.createElement('span'); arr.className = 'gcard-arrow'; arr.textContent = '↗'; btn.appendChild(arr);
      btn.addEventListener('click', (e) => {
        e.preventDefault();
        if (openUrl) openUrl(tok.url);
      });
      return btn;
    }
    if (tok.kind === 'clip') {
      const box = doc.createElement('div');
      box.className = 'gcard gcard-clip';
      const q = doc.createElement('p'); q.className = 'gcard-quote'; q.textContent = `“${tok.quote}”`;
      box.appendChild(q);
      const cite = [tok.by, tok.source].filter(Boolean).join(' · ');
      if (cite) { const meta = doc.createElement('div'); meta.className = 'gcard-meta'; meta.textContent = cite; box.appendChild(meta); }
      if (onCopy) {
        box.style.cursor = 'pointer';
        box.title = 'Click to copy quote';
        box.addEventListener('click', () => onCopy(tok.quote));
      }
      return box;
    }
    if (tok.kind === 'status') {
      const pill = doc.createElement('span');
      pill.className = `gcard gcard-status gcard-status-${tok.state}`;
      const dot = doc.createElement('span'); dot.className = 'gcard-dot'; dot.setAttribute('aria-hidden', 'true');
      const lbl = doc.createElement('span'); lbl.className = 'gcard-label'; lbl.textContent = tok.label;
      pill.append(dot, lbl);
      if (tok.note) { const note = doc.createElement('span'); note.className = 'gcard-note'; note.textContent = tok.note; pill.appendChild(note); }
      return pill;
    }
    return doc.createTextNode(tok.value || '');
  }

  function renderTokens(arg1, arg2, arg3, arg4) {
    if (typeof arg1 === 'string' || arg1 == null) {
      const opts = arg2 || {};
      const doc = opts.doc || (typeof document !== 'undefined' ? document : null);
      const frag = doc.createDocumentFragment();
      const putText = opts.textRenderer || ((el, s) => el.appendChild(doc.createTextNode(s)));
      for (const tok of parseTokens(arg1)) {
        if (tok.kind === 'text') { if (tok.value) putText(frag, tok.value); }
        else frag.appendChild(renderToken(tok, opts));
      }
      return frag;
    }
    const doc = arg1, parent = arg2, text = arg3, opts = { ...(arg4 || {}), doc };
    const putText = opts.textRenderer || ((el, s) => el.appendChild(doc.createTextNode(s)));
    for (const tok of parseTokens(text)) {
      if (tok.kind === 'text') { if (tok.value) putText(parent, tok.value); }
      else parent.appendChild(renderToken(tok, opts));
    }
    return parent;
  }

  const api = { parseTokens, stripCards, renderToken, renderTokens, safeHttpUrl };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  if (root) root.PipCards = api;
})(typeof globalThis !== 'undefined' ? globalThis : (typeof window !== 'undefined' ? window : null));
