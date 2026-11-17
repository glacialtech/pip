// All work is explicitly requested by the authenticated local desktop app.
'use strict';
let looping = false, generation = 0, activeController = null;
const presenceTabs = new Set();
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const httpUrl = (value) => { const url = new URL(value); if (!['http:', 'https:'].includes(url.protocol)) throw new Error('Only HTTP and HTTPS pages are supported.'); return url.href; };
async function status(message) { const saved = await chrome.storage.local.get('connectionStatus'); if (saved.connectionStatus !== message) await chrome.storage.local.set({ connectionStatus: message }); }
async function settings() {
  const saved = await chrome.storage.local.get(['endpoint', 'token', 'clientId']);
  if (!saved.clientId) { saved.clientId = crypto.randomUUID(); await chrome.storage.local.set({ clientId: saved.clientId }); }
  if (!saved.token) throw new Error('Pair this extension in Pip Settings → Browser.');
  const url = new URL(saved.endpoint || 'http://127.0.0.1:17374');
  if (url.hostname !== '127.0.0.1' || url.protocol !== 'http:') throw new Error('The bridge must be on 127.0.0.1.');
  return { ...saved, endpoint: url.origin };
}
async function request(saved, route, body, signal) {
  const response = await fetch(saved.endpoint + route, { method: body === undefined ? 'GET' : 'POST',
    headers: { Authorization: 'Bearer ' + saved.token, 'Content-Type': 'application/json', 'X-Pip-Client': saved.clientId },
    body: body === undefined ? undefined : JSON.stringify(body), signal, cache: 'no-store' });
  if (response.status === 204) return null;
  const data = await response.json(); if (!response.ok) throw new Error(data.error || 'Pip is unavailable.'); return data;
}
async function loop() {
  if (looping) return;
  looping = true; const ownGeneration = generation;
  try {
    const saved = await settings();
    await request(saved, '/hello', { clientId: saved.clientId, browser: navigator.userAgent.includes('Edg/') ? 'Edge' : 'Chrome' });
    await status('Connected to Pip');
    while (ownGeneration === generation) {
      activeController = new AbortController();
      // Each poll returns in 20 seconds, under Chrome's 30-second fetch limit.
      const command = await request(saved, '/poll', undefined, activeController.signal);
      await chrome.runtime.getPlatformInfo();
      if (!command || ownGeneration !== generation) continue;
      let answer;
      try {
        if (Date.now() - command.createdAt > 30000) throw new Error('This command expired before execution. Retry it.');
        answer = { id: command.id, ok: true, result: await perform(command) };
      } catch (err) { answer = { id: command.id, ok: false, error: err.message }; }
      try { await request(saved, '/result', answer); } catch (err) { if (!/expired/.test(err.message)) throw err; }
    }
  } catch (err) { if (err.name !== 'AbortError') await status(err.message || 'Open Pip to reconnect.'); }
  finally { looping = false; activeController = null; if (ownGeneration !== generation) setTimeout(loop, 100); }
}
async function taskTabs(taskId) { const saved = await chrome.storage.session.get('taskTabs'); return { mapping: saved.taskTabs || {}, tabs: (saved.taskTabs || {})[taskId] || [] }; }
async function keptTabs(taskId) { const saved = await chrome.storage.session.get('keptTabs'); return { mapping: saved.keptTabs || {}, kept: (saved.keptTabs || {})[taskId] || [] }; }
async function remember(taskId, id) { const { mapping, tabs } = await taskTabs(taskId); if (!tabs.includes(id)) tabs.push(id); mapping[taskId] = tabs; await chrome.storage.session.set({ taskTabs: mapping }); }
async function rememberKept(taskId, id) { const { mapping, kept } = await keptTabs(taskId); if (!kept.includes(id)) kept.push(id); mapping[taskId] = kept; await chrome.storage.session.set({ keptTabs: mapping }); }
async function ownedTab(taskId, id) {
  const { tabs } = await taskTabs(taskId);
  if (!Number.isInteger(id) || !tabs.includes(id)) throw new Error('Open a dedicated tab for this task first; other task tabs cannot be changed.');
  const tab = await chrome.tabs.get(id); httpUrl(tab.url); return tab;
}
async function settledTab(id) {
  let tab = await chrome.tabs.get(id), until = Date.now() + 10000;
  while (tab.status === 'loading' && Date.now() < until) { await wait(200); tab = await chrome.tabs.get(id); }
  return tab;
}
async function perform({ taskId, taskTitle = '', call }) {
  if (call.action === 'tabs') {
    const { tabs: owned } = await taskTabs(taskId);
    const { kept } = await keptTabs(taskId);
    return { tabs: (await chrome.tabs.query({})).filter((t) => /^https?:/.test(t.url || '')).map((t) => ({ tabId: t.id, title: t.title, url: t.url, owned: owned.includes(t.id), kept: kept.includes(t.id), active: t.active })) };
  }
  if (call.action === 'open') {
    const tab = await chrome.tabs.create({ url: httpUrl(call.url), active: false });
    const { tabs } = await taskTabs(taskId); let groupId;
    for (const id of tabs) { try { const existing = await chrome.tabs.get(id); if (existing.groupId !== -1 && existing.windowId === tab.windowId) { groupId = existing.groupId; break; } } catch {} }
    const label = String(taskTitle || call.taskTitle || taskId || 'Task').trim().slice(0, 25);
    try { groupId = await chrome.tabs.group({ tabIds: tab.id, ...(groupId == null ? {} : { groupId }) }); await chrome.tabGroups.update(groupId, { title: 'Pip · ' + label, color: 'blue', collapsed: true }); } catch { /* Grouping unavailable in some Chromium builds. */ }
    await remember(taskId, tab.id); return { tabId: tab.id, title: tab.title || '', url: tab.url || call.url, groupId, opened: true };
  }
  if (call.action === 'finish') {
    const { mapping: tabMap, tabs } = await taskTabs(taskId);
    const { mapping: keptMap, kept } = await keptTabs(taskId);
    let closedCount = 0;
    for (const id of tabs) {
      if (kept.includes(id)) {
        if (presenceTabs.has(id)) { presenceTabs.delete(id); try { await chrome.scripting.executeScript({ target: { tabId: id }, func: () => globalThis.__pipPresence?.clear?.() }); } catch {} }
        continue;
      }
      presenceTabs.delete(id);
      try { await chrome.tabs.remove(id); closedCount++; } catch { /* already closed */ }
    }
    delete tabMap[taskId]; delete keptMap[taskId];
    await chrome.storage.session.set({ taskTabs: tabMap, keptTabs: keptMap });
    return { finished: true, closedCount, keptCount: kept.length };
  }
  if (call.action === 'keep') {
    const tab = await ownedTab(taskId, call.tabId);
    await rememberKept(taskId, tab.id);
    if (tab.groupId != null && tab.groupId !== -1) { try { await chrome.tabGroups.update(tab.groupId, { collapsed: false }); } catch {} }
    return { tabId: tab.id, kept: true, why: call.why || 'result' };
  }
  // observe/extract are read-only and may run on any http(s) tab; everything else must be a task-owned tab.
  const readOnly = call.action === 'observe' || call.action === 'extract';
  const tab = readOnly ? await settledTab(call.tabId) : await ownedTab(taskId, call.tabId);
  httpUrl(tab.url);
  if (call.action === 'close') { presenceTabs.delete(tab.id); await chrome.tabs.remove(tab.id); return { tabId: tab.id, closed: true }; }
  if (call.action === 'screenshot') {
    const [active] = await chrome.tabs.query({ windowId: tab.windowId, active: true });
    if (active?.id !== tab.id) throw new Error('This tab is in the background. Use observe; screenshots require it already visible, without taking your focus.');
    if (presenceTabs.has(tab.id)) { try { await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => globalThis.__pipPresence?.hide?.(true) }); } catch {} }
    const image = await chrome.tabs.captureVisibleTab(tab.windowId, { format: 'png' });
    if (presenceTabs.has(tab.id)) { try { await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => globalThis.__pipPresence?.hide?.(false) }); } catch {} }
    return { tabId: tab.id, url: tab.url, image };
  }
  await settledTab(tab.id);
  if (!readOnly) presenceTabs.add(tab.id);
  const results = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: pageAction, args: [call] });
  if (!results[0] || results[0].result === undefined) throw new Error('The page did not return a result. Wait for it to finish loading, then observe again.');
  const result = results[0].result; if (result && result.error) throw new Error(result.error);
  return { tabId: tab.id, ...result };
}

// Runs in the page's isolated world (async). Page content cannot access our pairing token.
// Returns a COMPACT snapshot: ref/role/name + non-default state flags + delta markers.
async function pageAction(call) {
  try {
    const MAX_ELEMENTS = 60, NODE_BUDGET = 9000, OFFSCREEN_MARGIN = 0.75;
    const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
    const styleOf = (el) => { try { return getComputedStyle(el); } catch { return null; } };
    const rectOf = (el) => el.getBoundingClientRect();
    const onscreen = (r) => r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
    const nearView = (r) => r.width > 0 && r.height > 0 && r.bottom > -innerHeight * OFFSCREEN_MARGIN && r.top < innerHeight * (1 + OFFSCREEN_MARGIN) && r.right > 0 && r.left < innerWidth;
    const SENSITIVE_HINT = /\b(password|passcode|passphrase|otp|2fa|mfa|two[-_\s]?factor|verification[-_\s]?code|auth(?:enticator)?[-_\s]?code|security[-_\s]?code|cvv|cvc|card[-_\s]?number|credit[-_\s]?card|ssn)\b/i;
    const sensitive = (el) => {
      try {
        if (el.matches('input[type=password],input[type=hidden]')) return true;
        const ac = el.getAttribute('autocomplete') || '';
        if (/(?:^|[\s-])(?:password|current-password|new-password|cc-[a-z-]+|transaction-[a-z-]+|one-time-code)/i.test(ac)) return true;
        if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA') {
          const hint = [el.getAttribute('name'), el.getAttribute('id'), el.getAttribute('placeholder'), el.getAttribute('aria-label'), el.labels?.[0]?.innerText].filter(Boolean).join(' ');
          if (SENSITIVE_HINT.test(hint)) return true;
        }
      } catch {}
      return false;
    };
    const hidden = (el) => { const s = styleOf(el); return !s || s.visibility === 'hidden' || s.display === 'none' || Number(s.opacity) === 0; };

    // Closed Shadow-DOM presence overlay: subtle page glow, floating cursor arrow, and "Pip · doing…" pill with Stop button.
    const ensurePresence = () => {
      if (globalThis.__pipPresence) return globalThis.__pipPresence;
      if (typeof document.createElement !== 'function') return null;
      const host = document.createElement('div');
      if (typeof host.attachShadow !== 'function' || !(document.body || document.documentElement)?.appendChild) return null;
      host.setAttribute('data-pip-presence', '1');
      host.style.cssText = 'position:fixed;inset:0;z-index:2147483646;pointer-events:none;margin:0;padding:0;border:0';
      const shadow = host.attachShadow({ mode: 'closed' });
      const style = document.createElement('style');
      style.textContent = `
        .frame { position:fixed; inset:0; pointer-events:none; box-shadow:inset 0 0 0 2px rgba(76,141,255,.68), inset 0 0 26px rgba(76,141,255,.16); transition:opacity .25s ease; }
        .cursor { position:fixed; left:0; top:0; width:22px; height:22px; pointer-events:none; transform:translate3d(-40px,-40px,0); transition:transform .22s cubic-bezier(.2,1,.3,1), opacity .2s; filter:drop-shadow(0 2px 6px rgba(0,0,0,.45)); opacity:0; }
        .pill { position:fixed; right:16px; bottom:16px; display:flex; align-items:center; gap:8px; padding:7px 12px; border-radius:999px; background:rgba(10,11,16,.94); color:#f5f5f7; font:600 12px/1.2 -apple-system,"Segoe UI",system-ui,sans-serif; box-shadow:0 8px 24px rgba(0,0,0,.42), 0 0 0 1px rgba(255,255,255,.1); pointer-events:auto; }
        .dot { width:7px; height:7px; border-radius:50%; background:#4c8dff; box-shadow:0 0 8px #4c8dff; }
        .txt { max-width:240px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; color:#d7dbe4; font-weight:500; }
        .stop { border:0; border-radius:999px; padding:3px 9px; background:#23252d; color:#ff8b85; font:600 11px inherit; cursor:pointer; }
        .stop:hover { background:#30333e; color:#ffb3ae; }
      `;
      const wrap = document.createElement('div');
      wrap.innerHTML = '<div class="frame"></div><svg class="cursor" viewBox="0 0 24 24"><path d="M4 3l15 8.5-6.8 1.9L9.3 20z" fill="#4c8dff" stroke="#fff" stroke-width="1.8" stroke-linejoin="round"/></svg><div class="pill"><span class="dot"></span><b>Pip</b><span class="txt">working…</span><button class="stop" type="button">Stop</button></div>';
      shadow.append(style, wrap);
      const cursor = wrap.querySelector('.cursor'), txt = wrap.querySelector('.txt'), stopBtn = wrap.querySelector('.stop');
      let fadeTimer = null;
      const mount = () => { if (!host.isConnected) (document.body || document.documentElement).appendChild(host); };
      stopBtn.onclick = (e) => { e.preventDefault(); e.stopPropagation(); globalThis.__pipStopped = true; api.clear(); };
      const api = {
        host,
        show(doing, node) {
          mount(); host.style.display = ''; txt.textContent = String(doing || 'working…').slice(0, 64);
          if (node && node.getBoundingClientRect) {
            const r = node.getBoundingClientRect();
            if (r.width > 0 && r.height > 0) {
              const x = clamp(r.left + r.width / 2, 6, innerWidth - 20), y = clamp(r.top + r.height / 2, 6, innerHeight - 20);
              cursor.style.opacity = '1'; cursor.style.transform = `translate3d(${Math.round(x)}px,${Math.round(y)}px,0)`;
            }
          }
          clearTimeout(fadeTimer); fadeTimer = setTimeout(() => api.clear(), 8000);
        },
        hide(off) { if (host.isConnected) host.style.display = off ? 'none' : ''; },
        clear() { clearTimeout(fadeTimer); try { host.remove(); } catch {} globalThis.__pipPresence = null; }
      };
      globalThis.__pipPresence = api;
      return api;
    };
    const showPresence = (doing, node) => { try { ensurePresence()?.show(doing, node); } catch {} };
    const checkStopped = () => { if (globalThis.__pipStopped) { globalThis.__pipStopped = false; throw new Error('Stopped from browser page.'); } };

    const INTERACTIVE_ROLES = new Set(['button', 'link', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab', 'option', 'checkbox', 'radio', 'switch', 'combobox', 'slider', 'spinbutton', 'searchbox', 'textbox', 'treeitem', 'gridcell', 'listbox']);
    const NATIVE_SEL = 'a[href],button,input,select,textarea,summary,label,[contenteditable=""],[contenteditable=true]';
    const CONTAINER = /^(BODY|HTML|MAIN|SECTION|NAV|HEADER|FOOTER|ASIDE|ARTICLE|UL|OL|FORM|DIV)$/;
    const PRESENTATIONAL = /^(IMG|SVG|SPAN|I|PICTURE|PATH|B|EM|STRONG|SMALL|LABEL|TIME|MARK)$/;
    const roleOf = (el) => (el.getAttribute('role') || '').toLowerCase();
    const isInteractive = (el) => {
      try {
        if (el.hasAttribute?.('data-pip-presence')) return false;
        if (el.matches(NATIVE_SEL)) return true;
        const r = roleOf(el); if (r && INTERACTIVE_ROLES.has(r)) return true;
        if (el.onclick || el.hasAttribute('onclick') || el.hasAttribute('jsaction') || el.hasAttribute('ng-click') || el.hasAttribute('data-action')) return true;
        const ti = el.getAttribute('tabindex'); if (ti !== null && Number(ti) >= 0 && !CONTAINER.test(el.tagName)) return true;
        if (el.isContentEditable) return true;
        if (el.childElementCount <= 6 && !CONTAINER.test(el.tagName)) { const s = styleOf(el); if (s && s.cursor === 'pointer') return true; }
      } catch {}
      return false;
    };

    const slice = (s) => (s || '').replace(/\s+/g, ' ').trim().slice(0, 80);
    const nameOf = (el) => {
      try {
        const aria = el.getAttribute('aria-label'); if (aria && aria.trim()) return slice(aria);
        const by = el.getAttribute('aria-labelledby');
        if (by) { const t = by.split(/\s+/).map((id) => el.ownerDocument.getElementById(id)?.innerText || '').join(' '); if (t.trim()) return slice(t); }
        if (el.labels && el.labels[0] && el.labels[0].innerText.trim()) return slice(el.labels[0].innerText);
        if (el.tagName === 'INPUT' && (el.type === 'submit' || el.type === 'button') && el.value) return slice(el.value);
        const img = el.querySelector && el.querySelector('img[alt]'); if (img && img.getAttribute('alt').trim()) return slice(img.getAttribute('alt'));
        const st = el.querySelector && el.querySelector('svg title'); if (st && st.textContent.trim()) return slice(st.textContent);
        const inner = slice(el.innerText || el.textContent); if (inner) return inner;
        if (el.title && el.title.trim()) return slice(el.title);
        const ph = el.getAttribute('placeholder'); if (ph && ph.trim()) return slice(ph);
        const tt = el.getAttribute('data-tooltip') || el.getAttribute('data-title') || el.getAttribute('data-testid'); if (tt) return slice(tt);
        const named = el.getAttribute('name') || el.getAttribute('id'); if (named) return slice(named);
        let base = roleOf(el) || el.tagName.toLowerCase();
        if (el.tagName === 'A' && el.href) { try { const seg = new URL(el.href).pathname.split('/').filter(Boolean).pop(); if (seg) base += ' ' + decodeURIComponent(seg).slice(0, 40); } catch {} }
        const im = el.querySelector && el.querySelector('img[src]'); if (im && im.src) { try { const seg = new URL(im.src).pathname.split('/').filter(Boolean).pop(); if (seg) base += ' ' + seg.slice(0, 30); } catch {} }
        return slice(base + ' (unlabeled)');
      } catch { return 'control'; }
    };
    const effectiveRole = (el) => {
      const r = roleOf(el); if (r) return r;
      const t = el.tagName.toLowerCase(), ty = (el.getAttribute('type') || '').toLowerCase();
      if (t === 'a') return 'link';
      if (t === 'button' || (t === 'input' && /^(button|submit|reset|image)$/.test(ty))) return 'button';
      if (t === 'input' && ty === 'checkbox') return 'checkbox';
      if (t === 'input' && ty === 'radio') return 'radio';
      if (t === 'select') return 'combobox';
      if (t === 'textarea' || t === 'input' || el.isContentEditable) return 'textbox';
      return t;
    };

    const collect = () => {
      const acc = [], guard = { n: 0 };
      const walk = (el) => {
        if (guard.n++ > NODE_BUDGET) return;
        try {
          if (el.hasAttribute?.('data-pip-presence') || el.id === '__pip_pointer__') return;
          if (isInteractive(el)) acc.push(el);
          if (el.shadowRoot) for (let c = el.shadowRoot.firstElementChild; c; c = c.nextElementSibling) walk(c);
          if (el.tagName === 'IFRAME') { try { const d = el.contentDocument; if (d && d.body) for (let c = d.body.firstElementChild; c; c = c.nextElementSibling) walk(c); } catch {} }
        } catch {}
        for (let c = el.firstElementChild; c; c = c.nextElementSibling) walk(c);
      };
      if (document.body) for (let c = document.body.firstElementChild; c; c = c.nextElementSibling) walk(c);
      return acc;
    };
    const dedupe = (list) => {
      const set = new Set(list);
      const ancestor = (el) => { let p = el.parentElement || (el.getRootNode() instanceof ShadowRoot ? el.getRootNode().host : null); while (p) { if (set.has(p)) return p; p = p.parentElement || (p.getRootNode() instanceof ShadowRoot ? el.getRootNode().host : null); } return null; };
      return list.filter((el) => {
        const a = ancestor(el); if (!a) return true;
        if (PRESENTATIONAL.test(el.tagName)) return false;
        const re = rectOf(el), ra = rectOf(a), ae = re.width * re.height, aa = ra.width * ra.height;
        return !(aa > 0 && ae >= 0.6 * aa);
      });
    };

    const settle = async () => {
      const start = Date.now();
      while (document.readyState !== 'complete' && Date.now() - start < 2500) await new Promise((r) => setTimeout(r, 100));
      await new Promise((resolve) => {
        let last = Date.now(), done = false, obs;
        const finish = () => { if (done) return; done = true; try { obs.disconnect(); } catch {} resolve(); };
        try { obs = new MutationObserver(() => { last = Date.now(); }); obs.observe(document.documentElement, { subtree: true, childList: true, attributes: true, characterData: true }); } catch { return finish(); }
        const tick = () => { if (Date.now() - last > 300 || Date.now() - start > 2500) return finish(); setTimeout(tick, 100); };
        setTimeout(tick, 120);
      });
    };

    const observe = async (opts) => {
      if (!opts || opts.settle !== false) await settle();
      const prev = globalThis.__pipRefs;
      const sameUrl = prev && prev.url === location.href ? prev.keys : null;
      const nextKeys = new Set();
      let addedCount = 0;
      const list = dedupe(collect()).filter((el) => !sensitive(el) && !hidden(el) && !(el.closest && el.closest('[aria-hidden="true"],[inert]')) && nearView(rectOf(el)));
      list.sort((a, b) => { const ra = rectOf(a), rb = rectOf(b), va = onscreen(ra) ? 0 : 1, vb = onscreen(rb) ? 0 : 1; return va !== vb ? va - vb : ra.top - rb.top; });
      const version = (prev?.version || 0) + 1, nodes = new Map(), elements = [];
      for (const el of list) {
        if (elements.length >= MAX_ELEMENTS) break;
        const ref = `g${version}-${elements.length + 1}`; nodes.set(ref, el);
        const ty = (el.getAttribute && el.getAttribute('type') || '').toLowerCase();
        const role = effectiveRole(el), name = nameOf(el), sig = `${role}:${name}`;
        nextKeys.add(sig);
        const rec = { ref, role, name };
        if (sameUrl && !sameUrl.has(sig)) { rec.added = true; addedCount++; }
        if (el.tagName === 'INPUT' && ty) rec.type = ty;
        if (el.tagName === 'TEXTAREA' || el.isContentEditable || (el.tagName === 'INPUT' && !/^(checkbox|radio|button|submit|reset|image|file|range|color)$/.test(ty))) rec.editable = true;
        if (el.disabled || el.getAttribute('aria-disabled') === 'true') rec.disabled = true;
        if (el.checked || el.getAttribute('aria-checked') === 'true') rec.checked = true;
        const exp = el.getAttribute('aria-expanded'); if (exp === 'true' || exp === 'false') rec.expanded = exp === 'true';
        if (el.tagName === 'SELECT') rec.options = [...el.options].slice(0, 20).map((o) => ({ value: o.value, label: slice(o.label || o.text) }));
        if (rec.editable && !sensitive(el)) { const v = String(el.value || el.textContent || ''); if (v.trim()) rec.value = v.replace(/\s+/g, ' ').trim().slice(0, 60); }
        if (!onscreen(rectOf(el))) rec.offscreen = true;
        elements.push(rec);
      }
      globalThis.__pipRefs = { version, nodes, keys: nextKeys, url: location.href, lastActive: prev?.lastActive || null };
      const se = document.scrollingElement || document.documentElement || document.body || { scrollHeight: 0 };
      return { title: document.title, url: location.href, viewport: { width: innerWidth, height: innerHeight, scrollY: Math.round(scrollY) }, elements, ...(sameUrl ? { addedCount } : {}), truncated: list.length > elements.length, canScrollDown: (se.scrollHeight - scrollY - innerHeight) > 4, canScrollUp: scrollY > 4 };
    };

    const resolve = (ref) => {
      const refs = globalThis.__pipRefs, node = refs && refs.nodes.get(ref);
      if (!node || !node.isConnected) throw new Error('That element reference is stale — observe the page again.');
      if (sensitive(node)) throw new Error('Refused sensitive field (password, verification code, or payment details) — enter it yourself.');
      if (node.disabled || node.getAttribute('aria-disabled') === 'true') throw new Error('That control is disabled.');
      return node;
    };
    const dismissBanner = async () => {
      if (typeof document.querySelectorAll !== 'function') return false;
      const banners = document.querySelectorAll('[id*="cookie" i],[class*="cookie" i],[id*="consent" i],[class*="consent" i],[id*="gdpr" i],[role="dialog"],[aria-modal="true"]');
      const DISMISS_TEXT = /^(accept( all( cookies)?)?|allow( all)?|agree|got it|i understand|ok|close|dismiss|reject( all)?)$/i;
      for (const box of banners) {
        if (hidden(box)) continue;
        const btns = box.querySelectorAll?.('button,a[role="button"],input[type="button"],input[type="submit"]') || [];
        for (const b of btns) {
          if (hidden(b)) continue;
          const label = slice(b.getAttribute('aria-label') || b.innerText || b.value || '');
          if (DISMISS_TEXT.test(label)) { try { b.click(); await new Promise((r) => setTimeout(r, 180)); return true; } catch {} }
        }
      }
      return false;
    };
    const bringIntoView = async (node) => { if (!onscreen(rectOf(node))) { try { node.scrollIntoView({ block: 'center', inline: 'center' }); } catch {} await new Promise((r) => setTimeout(r, 250)); } };
    const fireClick = (node) => {
      globalThis.__pipPresence?.hide?.(true);
      try {
        const r = rectOf(node), cx = clamp(r.left + r.width / 2, 1, innerWidth - 1), cy = clamp(r.top + r.height / 2, 1, innerHeight - 1);
        const top = typeof document.elementFromPoint === 'function' ? document.elementFromPoint(cx, cy) : null;
        const occluded = top && top !== node && !node.contains?.(top) && !top.contains?.(node) ? (top.tagName.toLowerCase() + (top.id ? '#' + top.id : '')) : null;
        const base = { bubbles: true, cancelable: true, composed: true, view: globalThis.window, clientX: cx, clientY: cy };
        try { node.dispatchEvent(new PointerEvent('pointerover', { ...base, pointerId: 1, isPrimary: true })); } catch {}
        try { node.dispatchEvent(new PointerEvent('pointerdown', { ...base, pointerId: 1, button: 0, buttons: 1, isPrimary: true })); } catch {}
        try { node.dispatchEvent(new MouseEvent('mousedown', { ...base, button: 0, buttons: 1 })); } catch {}
        if (node.focus) { try { node.focus({ preventScroll: true }); } catch {} }
        try { node.dispatchEvent(new PointerEvent('pointerup', { ...base, pointerId: 1, button: 0, buttons: 0, isPrimary: true })); } catch {}
        try { node.dispatchEvent(new MouseEvent('mouseup', { ...base, button: 0, buttons: 0 })); } catch {}
        node.click?.();
        return occluded;
      } finally { globalThis.__pipPresence?.hide?.(false); }
    };
    const KEYS = { enter: { key: 'Enter', code: 'Enter', keyCode: 13 }, tab: { key: 'Tab', code: 'Tab', keyCode: 9 }, esc: { key: 'Escape', code: 'Escape', keyCode: 27 }, escape: { key: 'Escape', code: 'Escape', keyCode: 27 }, backspace: { key: 'Backspace', code: 'Backspace', keyCode: 8 }, delete: { key: 'Delete', code: 'Delete', keyCode: 46 }, up: { key: 'ArrowUp', code: 'ArrowUp', keyCode: 38 }, down: { key: 'ArrowDown', code: 'ArrowDown', keyCode: 40 }, left: { key: 'ArrowLeft', code: 'ArrowLeft', keyCode: 37 }, right: { key: 'ArrowRight', code: 'ArrowRight', keyCode: 39 }, space: { key: ' ', code: 'Space', keyCode: 32 }, home: { key: 'Home', code: 'Home', keyCode: 36 }, end: { key: 'End', code: 'End', keyCode: 35 } };
    const pressKey = (name) => {
      const k = KEYS[String(name || '').toLowerCase().trim()];
      if (!k) throw new Error('Unsupported key. Use enter, tab, esc, backspace, delete, up, down, left, right, space, home, or end.');
      const target = globalThis.__pipRefs?.lastActive && globalThis.__pipRefs.lastActive.isConnected ? globalThis.__pipRefs.lastActive : (document.activeElement || document.body);
      if (target && sensitive(target)) throw new Error('Refused sensitive field (password, verification code, or payment details) — enter it yourself.');
      for (const type of ['keydown', 'keypress', 'keyup']) {
        if (type === 'keypress' && k.key !== 'Enter' && k.key.length !== 1) continue;
        try { target.dispatchEvent(new KeyboardEvent(type, { key: k.key, code: k.code, keyCode: k.keyCode, which: k.keyCode, bubbles: true, cancelable: true, composed: true })); } catch {}
      }
      if (k.key === 'Enter') { const form = target?.form || (target?.closest && target.closest('form')); if (form) { try { form.requestSubmit ? form.requestSubmit() : form.submit(); } catch {} } }
    };
    const drawPointer = (node, shape, label) => {
      const ID = '__pip_pointer__', NS = 'http://www.w3.org/2000/svg', COLOR = '#2ea6ff', HALO = 'rgba(255,255,255,.92)';
      try { document.getElementById?.(ID)?.remove(); } catch {}
      if (globalThis.__pipPointCleanup) { try { globalThis.__pipPointCleanup(); } catch {} }
      const host = document.createElement('div'); host.id = ID;
      host.style.cssText = 'position:fixed;left:0;top:0;width:100vw;height:100vh;margin:0;padding:0;border:0;z-index:2147483647;pointer-events:none';
      const svg = document.createElementNS(NS, 'svg'); svg.setAttribute('width', '100%'); svg.setAttribute('height', '100%'); svg.style.cssText = 'position:absolute;inset:0;overflow:visible';
      host.appendChild(svg); (document.body || document.documentElement).appendChild(host);
      const mk = (tag, attrs) => { const e = document.createElementNS(NS, tag); for (const k in attrs) e.setAttribute(k, attrs[k]); return e; };
      const add2 = (tag, attrs) => { svg.appendChild(mk(tag, { ...attrs, stroke: HALO, 'stroke-width': (Number(attrs['stroke-width']) || 3) + 4 })); svg.appendChild(mk(tag, attrs)); };
      const render = () => {
        const r = rectOf(node); svg.textContent = '';
        if (r.width <= 0 || r.height <= 0) { host.style.display = 'none'; return; } host.style.display = '';
        const pad = 4, x = r.left - pad, y = r.top - pad, w = r.width + pad * 2, h = r.height + pad * 2;
        if (shape === 'circle') add2('ellipse', { cx: x + w / 2, cy: y + h / 2, rx: w / 2 + 2, ry: h / 2 + 2, stroke: COLOR, 'stroke-width': 3, fill: 'none' });
        else if (shape === 'box') add2('rect', { x, y, width: w, height: h, rx: 8, stroke: COLOR, 'stroke-width': 3, fill: 'none' });
        const tx = clamp(r.left + Math.min(24, r.width / 2), 6, innerWidth - 6), ty = clamp(r.top + Math.min(16, r.height / 2), 6, innerHeight - 6);
        const ax = clamp(tx - 90, 10, innerWidth - 10), ay = clamp(ty - 72, 10, innerHeight - 10), ang = Math.atan2(ty - ay, tx - ax), hl = 13;
        add2('line', { x1: ax, y1: ay, x2: tx, y2: ty, stroke: COLOR, 'stroke-width': 4, 'stroke-linecap': 'round' });
        add2('line', { x1: tx, y1: ty, x2: tx - hl * Math.cos(ang - 0.45), y2: ty - hl * Math.sin(ang - 0.45), stroke: COLOR, 'stroke-width': 4, 'stroke-linecap': 'round' });
        add2('line', { x1: tx, y1: ty, x2: tx - hl * Math.cos(ang + 0.45), y2: ty - hl * Math.sin(ang + 0.45), stroke: COLOR, 'stroke-width': 4, 'stroke-linecap': 'round' });
        if (label) { const lx = clamp(ax - 4, 6, innerWidth - 160), ly = clamp(ay - 10, 16, innerHeight - 6); const t = mk('text', { x: lx, y: ly, 'font-family': 'system-ui,sans-serif', 'font-size': 15, 'font-weight': 700, fill: COLOR, stroke: HALO, 'stroke-width': 4, 'paint-order': 'stroke' }); t.textContent = label; svg.appendChild(t); }
      };
      render();
      let raf = 0; const onMove = () => { if (raf) return; raf = requestAnimationFrame(() => { raf = 0; render(); }); };
      addEventListener('scroll', onMove, true); addEventListener('resize', onMove, true);
      const cleanup = () => { try { removeEventListener('scroll', onMove, true); removeEventListener('resize', onMove, true); host.remove(); } catch {} clearTimeout(timer); globalThis.__pipPointCleanup = null; };
      const timer = setTimeout(cleanup, 8000); globalThis.__pipPointCleanup = cleanup;
    };

    const runStep = async (step, prefix = '') => {
      checkStopped();
      const act = step.action;
      if (act === 'wait') { const ms = clamp((Number(step.seconds) || 1) * 1000, 100, 10000); showPresence(prefix + 'waiting…', null); await new Promise((r) => setTimeout(r, ms)); return { waitedMs: ms }; }
      if (act === 'scroll') { showPresence(prefix + 'scrolling…', null); globalThis.window?.scrollBy?.({ top: clamp(Number(step.amount) || 600, -6000, 6000), behavior: 'instant' }); return { scrolled: Number(step.amount) || 600 }; }
      if (act === 'key') { showPresence(prefix + 'pressing ' + (step.keys || step.text), globalThis.__pipRefs?.lastActive); pressKey(step.keys || step.text); return { pressed: step.keys || step.text }; }
      const node = resolve(step.ref);
      if (step.dismiss) await dismissBanner();
      if (act === 'click') {
        await bringIntoView(node);
        showPresence(prefix + 'clicking ' + nameOf(node), node);
        let occludedBy = fireClick(node);
        if (occludedBy && !step.dismiss && await dismissBanner()) occludedBy = fireClick(node);
        if (globalThis.__pipRefs) globalThis.__pipRefs.lastActive = node;
        return { clicked: step.ref, url: location.href, occludedBy: occludedBy || undefined };
      }
      if (act === 'type') {
        await bringIntoView(node);
        showPresence(prefix + 'typing in ' + nameOf(node), node);
        const text = String(step.text || '');
        if (node.focus) { try { node.focus({ preventScroll: true }); } catch {} }
        if (node instanceof HTMLInputElement || node instanceof HTMLTextAreaElement) {
          const proto = node instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
          const desc = Object.getOwnPropertyDescriptor(proto, 'value');
          if (desc?.set) desc.set.call(node, text); else node.value = text;
        } else if (node.isContentEditable) { node.textContent = text; }
        else throw new Error('Choose an editable text field.');
        node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true }));
        if (globalThis.__pipRefs) globalThis.__pipRefs.lastActive = node;
        return { typed: step.ref, characters: text.length };
      }
      if (act === 'select') {
        if (!(node instanceof HTMLSelectElement) || ![...node.options].some((o) => o.value === String(step.value))) throw new Error('Choose an option returned by observe.');
        showPresence(prefix + 'selecting ' + step.value, node);
        node.value = String(step.value); node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true }));
        if (globalThis.__pipRefs) globalThis.__pipRefs.lastActive = node;
        return { selected: step.value };
      }
      throw new Error('Unsupported page action.');
    };

    // ---- dispatch ----
    checkStopped();
    if (call.action === 'observe') return await observe();
    if (call.action === 'extract') { const t = (document.body?.innerText || '').replace(/\n{3,}/g, '\n\n').slice(0, 20000); return { title: document.title, url: location.href, text: t, truncated: (document.body?.innerText || '').length > 20000 }; }
    if (call.action === 'scroll') { await runStep(call); return await observe(); }
    if (call.action === 'key') { const r = await runStep(call); return { ...r, observation: await observe() }; }
    if (call.action === 'point') {
      const target = globalThis.__pipRefs?.nodes.get(call.ref);
      if (!target || !target.isConnected) throw new Error('That element reference is stale — observe the page again.');
      if (sensitive(target)) throw new Error('Pip will not point at a password/payment field.');
      await bringIntoView(target);
      drawPointer(target, call.shape || 'arrow', String(call.text || '').slice(0, 60));
      const r = rectOf(target);
      return { pointed: call.ref, shape: call.shape || 'arrow', at: { x: +((r.left + r.width / 2) / innerWidth).toFixed(3), y: +((r.top + r.height / 2) / innerHeight).toFixed(3) } };
    }
    if (call.action === 'batch') {
      const steps = Array.isArray(call.steps) ? call.steps.slice(0, 20) : [];
      if (!steps.length) throw new Error('Batch requires at least one step.');
      const startUrl = location.href, stepResults = [];
      for (let i = 0; i < steps.length; i++) {
        const res = await runStep(steps[i], `${i + 1}/${steps.length} · `);
        stepResults.push(res);
        if (location.href !== startUrl) break; // navigated: stop so refs can be re-observed
      }
      return { batch: true, completed: stepResults.length, total: steps.length, steps: stepResults, observation: await observe() };
    }
    if (call.action === 'click' || call.action === 'type' || call.action === 'select') {
      const r = await runStep(call);
      return { ...r, observation: await observe() };
    }
    throw new Error('Unsupported page action.');
  } catch (err) { return { error: err.message }; }
}

chrome.runtime.onMessage.addListener((message, _sender, reply) => {
  if (message.type === 'pip:connect' || message.type === 'pip:disconnect') {
    generation++; activeController?.abort();
    if (message.type === 'pip:disconnect') { status('Disconnected'); reply({ message: 'Disconnected' }); }
    else { loop(); reply({ message: 'Connecting…' }); }
  }
});
chrome.runtime.onInstalled.addListener(() => { chrome.alarms.create('pip-reconnect', { periodInMinutes: .5 }); loop(); });
chrome.runtime.onStartup.addListener(loop);
chrome.alarms.onAlarm.addListener((alarm) => { if (alarm.name === 'pip-reconnect') loop(); });
loop();
