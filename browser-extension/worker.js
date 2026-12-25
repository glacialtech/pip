'use strict';
// 2: input carries what was judged (expect), and key, focused and claim exist.
const PROTOCOL = 2;
let activeController = null, reconnect = false, disconnecting = false, rehelloAt = 0;
const presenceTabs = new Set();
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const httpUrl = (value) => { const url = new URL(value); if (!['http:', 'https:'].includes(url.protocol)) throw new Error('Only HTTP and HTTPS pages are supported.'); return url.href; };
async function status(message, signal) {
  const saved = await chrome.storage.local.get('connectionStatus');
  if (!signal?.aborted && saved.connectionStatus !== message) await chrome.storage.local.set({ connectionStatus: message });
}
async function settings() {
  const saved = await chrome.storage.local.get(['endpoint', 'token', 'clientId', 'pausedConflict']);
  if (!saved.token) return null;
  if (!/^[a-f0-9]{64}$/.test(saved.token)) throw new Error('Copy a new pairing code from Pip Settings → Browser.');
  if (!saved.clientId) { saved.clientId = crypto.randomUUID(); await chrome.storage.local.set({ clientId: saved.clientId }); }
  const url = new URL(saved.endpoint || 'http://127.0.0.1:17374');
  if (url.hostname !== '127.0.0.1' || url.protocol !== 'http:') throw new Error('The bridge must be on 127.0.0.1.');
  return { ...saved, endpoint: url.origin };
}
async function request(saved, route, body, signal) {
  const timeout = AbortSignal.timeout(route === '/poll' ? 25000 : 10000);
  const response = await fetch(saved.endpoint + route, { method: body === undefined ? 'GET' : 'POST',
    headers: { Authorization: 'Bearer ' + saved.token, 'Content-Type': 'application/json', 'X-Pip-Client': saved.clientId },
    body: body === undefined ? undefined : JSON.stringify(body), signal: AbortSignal.any([signal, timeout]),
    cache: 'no-store', redirect: 'error', credentials: 'omit' });
  if (response.status === 401 || response.status === 403) throw new Error('Pairing rejected. Copy the address and code from Pip Settings → Browser.');
  if (response.status === 409) {
    const data = await response.json().catch(() => ({}));
    const msg = String(data.error || '');
    if (/another browser profile/i.test(msg)) {
      const err = new Error('Another browser profile is connected. Open this popup and choose Connect to Pip to use this profile.');
      err.conflict = true;
      throw err;
    }
    const err = new Error(msg || 'Session reset, reconnecting…');
    err.rehello = true;
    throw err;
  }
  if (response.status === 204) return null;
  const data = await response.json(); if (!response.ok) throw new Error(data.error || 'Pip is unavailable.'); return data;
}
async function loop() {
  if (activeController || disconnecting) return;
  activeController = new AbortController();
  const { signal } = activeController;
  try {
    const saved = await settings();
    if (!saved || saved.pausedConflict || signal.aborted) return;
    await status('Connecting…', signal);
    const hello = await request(saved, '/hello', { clientId: saved.clientId, browser: navigator.userAgent.includes('Edg/') ? 'Edge' : 'Chrome', protocol: PROTOCOL }, signal);
    await status('Connected to Pip', signal);
    while (!signal.aborted) {
      const started = Date.now();
      const command = await request(saved, '/poll', undefined, signal);
      await chrome.runtime.getPlatformInfo();
      if (signal.aborted) return;
      if (!command) {
        // Also support a bridge that returns 204 immediately instead of long polling.
        if (Date.now() - started < 200) await wait(200);
        continue;
      }
      let answer;
      try {
        if (Date.now() - command.createdAt > 30000) throw new Error('This command expired before execution. Retry it.');
        // Pip may have stopped waiting while the page was loading. Asked right
        // before a change, so a stopped or timed out action never runs late.
        const claim = async () => {
          if (Date.now() > (command.expiresAt ?? Infinity)) throw new Error('This command expired before execution.');
          if (hello?.protocol >= 2) await request(saved, '/claim', { id: command.id }, signal);
        };
        answer = { id: command.id, ok: true, result: await perform(command, signal, claim) };
      } catch (err) { answer = { id: command.id, ok: false, error: err.message, ...(err.code ? { code: String(err.code) } : {}) }; }
      if (signal.aborted) return;
      try { await request(saved, '/result', answer, signal); } catch (err) { if (!/expired/.test(err.message)) throw err; }
    }
  } catch (err) {
    if (!signal.aborted) {
      if (err.rehello && Date.now() - rehelloAt > 2000) {
        rehelloAt = Date.now();
        reconnect = true;
      } else {
        if (err.conflict) await chrome.storage.local.set({ pausedConflict: true });
        await status(err.name === 'TimeoutError' || err.name === 'TypeError'
          ? 'Cannot reach Pip. Check the local address and open Pip to reconnect.' : err.message, signal);
      }
    }
  } finally {
    activeController = null;
    if (reconnect) { reconnect = false; loop(); }
  }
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
async function perform({ taskId, taskTitle = '', call, expiresAt }, signal, claim = async () => {}) {
  if (call.action === 'tabs') {
    const { tabs: owned } = await taskTabs(taskId);
    const { kept } = await keptTabs(taskId);
    return { tabs: (await chrome.tabs.query({})).filter((t) => /^https?:/.test(t.url || '')).map((t) => ({ tabId: t.id, title: t.title, url: t.url, owned: owned.includes(t.id), kept: kept.includes(t.id), active: t.active })) };
  }
  if (call.action === 'open') {
    const active = call.active === true, url = httpUrl(call.url);
    await claim();
    const tab = await chrome.tabs.create({ url, active });
    const { tabs } = await taskTabs(taskId); let groupId;
    for (const id of tabs) { try { const existing = await chrome.tabs.get(id); if (existing.groupId !== -1 && existing.windowId === tab.windowId) { groupId = existing.groupId; break; } } catch {} }
    const label = String(taskTitle || call.taskTitle || taskId || 'Task').trim().slice(0, 25);
    try {
      const newGroup = groupId == null;
      groupId = await chrome.tabs.group({ tabIds: tab.id, ...(newGroup ? {} : { groupId }) });
      // Never collapse an existing group the user may be reading.
      if (newGroup || active) await chrome.tabGroups.update(groupId, { title: 'Pip · ' + label, color: 'blue', collapsed: !active });
    } catch {}
    await remember(taskId, tab.id);
    const ready = (await settledTab(tab.id).catch(() => tab)) || tab;
    const out = { tabId: tab.id, title: ready.title || tab.title || '', url: ready.url || tab.url || call.url, groupId, opened: true };
    if (call.observe === true && chrome.scripting?.executeScript) {
      try {
        const obs = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: pageAction, args: [{ action: 'observe' }] });
        if (obs?.[0]?.result && !obs[0].result.error) out.observation = obs[0].result;
      } catch {}
    }
    return out;
  }
  if (call.action === 'navigate') {
    const tab = await ownedTab(taskId, call.tabId);
    const nextUrl = httpUrl(call.url);
    await claim();
    await chrome.tabs.update(tab.id, { url: nextUrl, ...(call.active === true ? { active: true } : {}) });
    await wait(150);
    const ready = (await settledTab(tab.id).catch(() => tab)) || tab;
    const out = { tabId: tab.id, title: ready.title || '', url: ready.url || nextUrl, navigated: true };
    if (call.observe !== false && chrome.scripting?.executeScript) {
      try {
        const obs = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: pageAction, args: [{ action: 'observe' }] });
        if (obs?.[0]?.result && !obs[0].result.error) out.observation = obs[0].result;
      } catch {}
    }
    return out;
  }
  if (call.action === 'finish') {
    await claim();
    const { mapping: tabMap, tabs } = await taskTabs(taskId);
    const { mapping: keptMap, kept } = await keptTabs(taskId);
    let closedCount = 0;
    for (const id of tabs) {
      if (kept.includes(id)) {
        if (presenceTabs.has(id)) { presenceTabs.delete(id); try { await chrome.scripting.executeScript({ target: { tabId: id }, func: () => globalThis.__pipPresence?.clear?.() }); } catch {} }
        continue;
      }
      presenceTabs.delete(id);
      try { await chrome.tabs.remove(id); closedCount++; } catch {  }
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

  const looking = call.action === 'observe' || call.action === 'extract';
  // focused reads too, but only where pip is allowed to press the key.
  const readOnly = looking || call.action === 'focused';
  const tab = looking ? await settledTab(call.tabId) : await ownedTab(taskId, call.tabId);
  httpUrl(tab.url);
  if (call.action === 'close') { await claim(); presenceTabs.delete(tab.id); await chrome.tabs.remove(tab.id); return { tabId: tab.id, closed: true }; }
  if (call.action === 'screenshot') {
    const [active] = await chrome.tabs.query({ windowId: tab.windowId, active: true });
    if (active?.id !== tab.id) throw new Error('This tab is in the background. Use observe; screenshots require it already visible, without taking your focus.');
    if (presenceTabs.has(tab.id)) { try { await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => globalThis.__pipPresence?.hide?.(true) }); } catch {} }
    const image = await chrome.tabs.captureVisibleTab(tab.windowId, { format: 'png' });
    if (presenceTabs.has(tab.id)) { try { await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: () => globalThis.__pipPresence?.hide?.(false) }); } catch {} }
    return { tabId: tab.id, url: tab.url, image };
  }
  if (!looking) await settledTab(tab.id);
  signal?.throwIfAborted();
  if (!readOnly) { await claim(); presenceTabs.add(tab.id); }
  const preChildIds = !readOnly && chrome.tabs?.query
    ? new Set((await chrome.tabs.query({}).catch(() => [])).map((t) => t.id))
    : null;
  let results, navTriggered = false;
  try {
    results = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: pageAction, args: [{ ...call, ...(expiresAt ? { expiresAt } : {}) }] });
  } catch (err) {
    if (!readOnly && /frame .* removed|document .* unloaded|execution context .* destroyed|tab .* closed|cannot access/i.test(String(err?.message || err))) {
      navTriggered = true;
    } else {
      throw err;
    }
  }
  if (!navTriggered && (!results?.[0] || results[0].result === undefined)) {
    if (!readOnly) navTriggered = true;
    else throw new Error('The page did not return a result. Wait for it to finish loading, then observe again.');
  }
  let result;
  if (navTriggered) {
    await wait(250);
    const afterTab = await settledTab(tab.id);
    httpUrl(afterTab.url);
    if (call.observe === false) return { tabId: tab.id, ...await openedFrom(taskId, tab, preChildIds), navigated: true, title: afterTab.title || '', url: afterTab.url };
    const obsRes = await chrome.scripting.executeScript({ target: { tabId: tab.id }, func: pageAction, args: [{ action: 'observe' }] });
    const obs = obsRes?.[0]?.result;
    if (!obs || obs.error) throw new Error(obs?.error || 'The page navigated, observe it again once loaded.');
    result = { navigated: true, title: afterTab.title || obs.title || '', url: afterTab.url || obs.url, observation: obs };
  } else {
    result = results[0].result;
    if (result && result.error) throw Object.assign(new Error(result.error), result.code ? { code: result.code } : {});
    // The next step of a batch must not land on a page that is going away.
    if (call.observe === false && (await chrome.tabs.get(tab.id)).status === 'loading') {
      const after = await settledTab(tab.id);
      result = { ...result, navigated: true, title: after.title || '', url: after.url };
    }
  }
  return { tabId: tab.id, ...result, ...await openedFrom(taskId, tab, preChildIds) };
}
// Tabs the page opened itself. They join the task, and the newest is reported.
async function openedFrom(taskId, tab, before) {
  if (!before) return {};
  const spawned = (await chrome.tabs.query({}).catch(() => []))
    .filter((t) => !before.has(t.id) && t.openerTabId === tab.id && /^https?:/i.test(t.url || t.pendingUrl || ''));
  for (const child of spawned) {
    await remember(taskId, child.id);
    if (tab.groupId != null && tab.groupId !== -1 && chrome.tabs.group) {
      try { await chrome.tabs.group({ tabIds: child.id, groupId: tab.groupId }); } catch {}
    }
  }
  const newest = spawned.at(-1);
  return newest ? { openedTabId: newest.id, openedUrl: newest.url || newest.pendingUrl || '' } : {};
}

async function pageAction(call) {
  try {
    const MAX_ELEMENTS = 80, NODE_BUDGET = 9000, OFFSCREEN_MARGIN = 0.75;
    const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
    const styleOf = (el) => { try { return getComputedStyle(el); } catch { return null; } };
    const rectOf = (el) => el.getBoundingClientRect();
    const onscreen = (r) => r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
    const nearView = (r) => r.width > 0 && r.height > 0 && r.bottom > -innerHeight * OFFSCREEN_MARGIN && r.top < innerHeight * (1 + OFFSCREEN_MARGIN) && r.right > 0 && r.left < innerWidth;
    const fail = (code, message) => Object.assign(new Error(message), { code });
    const NOT_TEXT = /^(checkbox|radio|button|submit|reset|image|file|range|color|hidden)$/;
    const typeOf = (el) => (el.getAttribute?.('type') || '').toLowerCase();
    const isText = (el) => el.tagName === 'TEXTAREA' || !!el.isContentEditable || (el.tagName === 'INPUT' && !NOT_TEXT.test(typeOf(el)));
    const SENSITIVE_HINT = /\b(passwords?|passcode|passphrase|passwd|pwd|otp|2 ?fa|mfa|two factor|one time code|verification code|auth(?:enticat(?:or|ion))? code|security code|recovery (?:code|phrase)|seed phrase|cvv2?|cvc2?|csc|card (?:number|num|no)|cc (?:number|num|csc|cvc|cvv|exp)|credit card|ssn|social security|lozink[aeu]|sifr[aeu](?!\s+(?:artik|proizvod|rob|uslug|kup|dobavljac|djelatnost))|broj (?:\w+ )?kartice|sigurnosni kod|kartennummer|numero de (?:carte|tarjeta)|contrasena|mot de passe|passwort|kennwort|senha)\b/i;
    // "newPassword", "card_number" and "sifra" with its accent read as plain words.
    const spaced = (text) => String(text).normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[-_\s.]+/g, ' ');
    const sensitive = (el) => {
      try {
        if (el.matches('input[type=password],input[type=hidden]')) return true;
        const ac = el.getAttribute('autocomplete') || '';
        if (/(?:^|[\s-])(?:password|current-password|new-password|cc-[a-z-]+|transaction-[a-z-]+|one-time-code)/i.test(ac)) return true;
        if (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable) {
          const parts = [el.getAttribute('name'), el.getAttribute('id'), el.getAttribute('placeholder'), el.getAttribute('aria-label'), el.labels?.[0]?.innerText].filter(Boolean).map(spaced);
          if (parts.some((p) => /^pin$/i.test(p.trim())) || SENSITIVE_HINT.test(parts.join(' | '))) return true;
        }
      } catch {}
      return false;
    };
    const secureRole = (el) => {
      try {
        if (sensitive(el)) return true;
        return /^(password|securetext|secure-text-field)$/.test(roleOf(el));
      } catch { return false; }
    };
    const layerOf = (el) => {
      try {
        if (el.closest('[role="menu"],[role="listbox"]')) return 'menu';
        if (el.closest('[popover]:popover-open')) return 'popover';
        if (el.closest('dialog[open],[role="dialog"],[role="alertdialog"],[aria-modal="true"]')) return 'dialog';
      } catch {}
      return '';
    };
    const hidden = (el) => { const s = styleOf(el); return !s || s.visibility === 'hidden' || s.display === 'none' || Number(s.opacity) === 0; };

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
    const visibleOf = (el) => {
      if (isText(el)) return '';
      if (el.tagName === 'INPUT' && /^(submit|button|reset)$/.test(typeOf(el)) && el.value) return slice(el.value);
      return slice(el.innerText);
    };
    const combineName = (label, visible) => {
      const a = slice(label), v = slice(visible);
      if (!a) return v;
      if (!v) return a;
      const ac = a.toLowerCase().replace(/\s+/g, ''), vc = v.toLowerCase().replace(/\s+/g, '');
      if (ac.includes(vc)) return a;
      if (vc.includes(ac)) return v;
      if (a.length + 3 + v.length <= 80) return `${a} (${v})`;
      const vPart = v.slice(0, Math.max(40, 80 - 3 - a.length)).trimEnd();
      const aPart = a.slice(0, 80 - 3 - vPart.length).trimEnd();
      return `${aPart} (${vPart})`;
    };
    const nameOf = (el) => {
      try {
        const visible = visibleOf(el);
        const aria = el.getAttribute('aria-label'); if (aria && aria.trim()) return combineName(aria, visible);
        const by = el.getAttribute('aria-labelledby');
        if (by) { const t = by.split(/\s+/).map((id) => el.ownerDocument?.getElementById?.(id)?.innerText || '').join(' '); if (t.trim()) return combineName(t, visible); }
        if (el.labels && el.labels[0] && el.labels[0].innerText.trim()) return combineName(el.labels[0].innerText, visible);
        // What stands in a field is its value. As a name it would change with
        // every letter, and tell the policy nothing about where Enter goes.
        if (isText(el)) {
          const hint = ['aria-placeholder', 'data-placeholder', 'placeholder', 'title', 'name', 'id'].map((key) => (el.getAttribute(key) || '').trim()).find(Boolean);
          return slice(hint || (roleOf(el) || 'textbox') + ' (unlabeled)');
        }
        if (visible) return visible;
        const img = el.querySelector && el.querySelector('img[alt]'); if (img && img.getAttribute('alt').trim()) return slice(img.getAttribute('alt'));
        const st = el.querySelector && el.querySelector('svg title'); if (st && st.textContent.trim()) return slice(st.textContent);
        const childLabeled = el.querySelector && el.querySelector('[aria-label],[title]');
        if (childLabeled) {
          const ca = childLabeled.getAttribute('aria-label') || childLabeled.getAttribute('title') || '';
          if (ca.trim()) return slice(ca);
        }
        const inner = slice(el.innerText || el.textContent); if (inner) return inner;
        if (el.title && el.title.trim()) return slice(el.title);
        const ph = el.getAttribute('placeholder'); if (ph && ph.trim()) return slice(ph);
        const tt = el.getAttribute('data-tooltip') || el.getAttribute('data-title') || el.getAttribute('data-testid'); if (tt) return slice(tt);
        const named = el.getAttribute('name') || el.getAttribute('id'); if (named) return slice(named);
        let base = roleOf(el) || el.tagName.toLowerCase();
        if (el.tagName === 'A' && el.href) { try { const segs = new URL(el.href).pathname.split('/').filter(Boolean).slice(-2).join('/'); if (segs) base += ' ' + decodeURIComponent(segs).slice(0, 48); } catch {} }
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
      const ancestor = (el) => { let p = el.parentElement || (el.getRootNode() instanceof ShadowRoot ? el.getRootNode().host : null); while (p) { if (set.has(p)) return p; p = p.parentElement || (p.getRootNode() instanceof ShadowRoot ? p.getRootNode().host : null); } return null; };
      return list.filter((el) => {
        const a = ancestor(el); if (!a) return true;
        if (a.tagName === 'LABEL' && a.control === el) return true;
        if (PRESENTATIONAL.test(el.tagName)) return false;
        const re = rectOf(el), ra = rectOf(a), ae = re.width * re.height, aa = ra.width * ra.height;
        return !(aa > 0 && ae >= 0.6 * aa);
      });
    };

    const settle = async (quiet = 300, most = 2500) => {
      const start = Date.now();
      while (document.readyState !== 'complete' && Date.now() - start < most) await new Promise((r) => setTimeout(r, 100));
      await new Promise((resolve) => {
        let last = Date.now(), done = false, obs;
        const finish = () => { if (done) return; done = true; try { obs.disconnect(); } catch {} resolve(); };
        try { obs = new MutationObserver(() => { last = Date.now(); }); obs.observe(document.documentElement, { subtree: true, childList: true, attributes: true, characterData: true }); } catch { return finish(); }
        const tick = () => { if (Date.now() - last > quiet || Date.now() - start > most) return finish(); setTimeout(tick, 100); };
        setTimeout(tick, 120);
      });
    };

    // Numbers start again on every page, so a ref alone cannot tell two pages apart.
    const pageId = () => (globalThis.__pipPage ||= Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 10));
    // The control that would really get a key, through shadow roots and frames.
    const activeNode = () => {
      let el = document.activeElement;
      for (let depth = 0; el && depth < 20; depth++) {
        let inner = el.shadowRoot?.activeElement;
        if (!inner && /^I?FRAME$/.test(el.tagName)) { try { inner = el.contentDocument?.activeElement; } catch {} }
        if (!inner) break;
        el = inner;
      }
      return el || document.body;
    };

    const observe = async () => {
      await settle();
      const prev = globalThis.__pipRefs;
      const sameUrl = prev && prev.url === location.href ? prev.keys : null;
      const nextKeys = new Set();
      let addedCount = 0;
      const found = dedupe(collect());
      // A label beside its own visible field would only show the same name twice.
      const doubled = (el) => el.tagName === 'LABEL' && el.control && found.includes(el.control) && !hidden(el.control) && onscreen(rectOf(el.control));
      const list = found.filter((el) => !hidden(el) && !doubled(el) && !(el.closest && el.closest('[aria-hidden="true"],[inert]')) && nearView(rectOf(el)));
      const layerRank = { menu: 0, popover: 1, dialog: 2, '': 3 };
      list.sort((a, b) => {
        const la = layerRank[layerOf(a)] ?? 3, lb = layerRank[layerOf(b)] ?? 3;
        if (la !== lb) return la - lb;
        const ra = rectOf(a), rb = rectOf(b), va = onscreen(ra) ? 0 : 1, vb = onscreen(rb) ? 0 : 1;
        return va !== vb ? va - vb : ra.top - rb.top;
      });
      const focusedNow = activeNode(), version = (prev?.version || 0) + 1, nodes = new Map(), elements = [];
      for (const el of list) {
        if (elements.length >= MAX_ELEMENTS) break;
        const ref = `g${version}-${elements.length + 1}`; nodes.set(ref, el);
        const ty = (el.getAttribute && el.getAttribute('type') || '').toLowerCase();
        const secure = secureRole(el), role = secure ? 'password' : effectiveRole(el), name = nameOf(el), sig = `${role}:${name}`;
        nextKeys.add(sig);
        const rec = { ref, role, name };
        if (el === focusedNow) rec.focused = true;
        if (secure) rec.secure = true;
        const layer = layerOf(el); if (layer) rec.layer = layer;
        if (sameUrl && !sameUrl.has(sig)) { rec.added = true; addedCount++; }
        if (el.tagName === 'A' && el.href && /^https?:/i.test(el.href)) {
          try {
            const u = new URL(el.href);
            const rel = u.origin === location.origin ? (u.pathname + u.search) : u.href;
            if (rel && rel !== '/' && rel !== (location.pathname + location.search)) rec.href = rel.slice(0, 120);
          } catch {}
        }
        if (el.tagName === 'INPUT' && ty) rec.type = ty;
        if (isText(el)) rec.editable = true;
        if (el.disabled || el.getAttribute('aria-disabled') === 'true') rec.disabled = true;
        if (el.checked || el.getAttribute('aria-checked') === 'true') rec.checked = true;
        const exp = el.getAttribute('aria-expanded'); if (exp === 'true' || exp === 'false') rec.expanded = exp === 'true';
        if (el.tagName === 'SELECT') rec.options = [...el.options].slice(0, 20).map((o) => ({ value: o.value, label: slice(o.label || o.text) }));
        if (rec.editable && !secure) { const v = String(el.value || el.textContent || ''); if (v.trim()) rec.value = v.replace(/\s+/g, ' ').trim().slice(0, 60); }
        if (!onscreen(rectOf(el))) rec.offscreen = true;
        elements.push(rec);
      }
      const targets = new Map(elements.map((el) => [el.ref, { role: el.role, name: el.name, layer: el.layer || '' }]));
      globalThis.__pipRefs = { version, page: pageId(), nodes, targets, keys: nextKeys, url: location.href };
      const se = document.scrollingElement || document.documentElement || document.body || { scrollHeight: 0 };
      return { page: pageId(), title: document.title, url: location.href, viewport: { width: innerWidth, height: innerHeight, scrollY: Math.round(scrollY) }, elements, ...(sameUrl ? { addedCount } : {}), truncated: list.length > elements.length, canScrollDown: (se.scrollHeight - scrollY - innerHeight) > 4, canScrollUp: scrollY > 4 };
    };

    const changed = (ref) => {
      const refs = globalThis.__pipRefs, node = refs?.nodes.get(ref), seen = refs?.targets?.get(ref);
      return !node || !node.isConnected || !seen || seen.role !== (secureRole(node) ? 'password' : effectiveRole(node)) || seen.name !== nameOf(node) || seen.layer !== layerOf(node);
    };
    const resolve = (ref, expect) => {
      const refs = globalThis.__pipRefs, node = refs && refs.nodes.get(ref);
      if (!node || !node.isConnected || (expect?.page && expect.page !== refs.page)) throw fail('stale_target', 'stale_target: the page changed since it was observed. Observe the page again.');
      if (secureRole(node)) throw fail('PASSWORD_FIELD', 'PASSWORD_FIELD: enter passwords and payment details yourself.');
      if (changed(ref) || (expect?.name && expect.name !== nameOf(node).trim()) || hidden(node) || !nearView(rectOf(node))) {
        throw fail('stale_target', 'stale_target: the control changed or moved. Observe the page again.');
      }
      if (node.disabled || node.getAttribute('aria-disabled') === 'true') throw new Error('That control is disabled.');
      return node;
    };
    const bringIntoView = async (node) => { if (!onscreen(rectOf(node))) { try { node.scrollIntoView({ block: 'center', inline: 'center' }); } catch {} await new Promise((r) => setTimeout(r, 250)); } };
    const centerOf = (node) => {
      const view = node.ownerDocument?.defaultView || globalThis, r = rectOf(node);
      return [clamp(r.left + r.width / 2, 1, (view.innerWidth ?? innerWidth) - 1), clamp(r.top + r.height / 2, 1, (view.innerHeight ?? innerHeight) - 1)];
    };
    // Throws when something lies over the control, in its own shadow root or in
    // any page around it.
    const uncovered = (node) => {
      globalThis.__pipPresence?.hide?.(true);
      try {
        let el = node, [x, y] = centerOf(node);
        for (let depth = 0; el?.getRootNode && depth < 20; depth++) {
          const root = el.getRootNode(), top = root.elementFromPoint?.(x, y);
          const own = !top || top === el || el.contains(top) || top.contains(el) || top.closest?.('label')?.control === el;
          if (!own) throw fail('covered', 'Another element covers this control. Observe the page again before acting.');
          if (root.host) { el = root.host; continue; }
          let frame = null; try { frame = root.defaultView?.frameElement; } catch {}
          if (!frame) break;
          const r = rectOf(frame); x += r.left + (frame.clientLeft || 0); y += r.top + (frame.clientTop || 0); el = frame;
        }
      } finally { globalThis.__pipPresence?.hide?.(false); }
    };
    // Every acting call gets its control here, after the last wait before it acts.
    const ready = async (step) => {
      await bringIntoView(resolve(step.ref, step.expect));
      const node = resolve(step.ref, step.expect);
      uncovered(node); inTime();
      return node;
    };
    const inTime = () => { if (call.expiresAt && Date.now() > call.expiresAt) throw fail('expired', 'This command expired before it could run. Nothing was done.'); };
    const fireClick = (node) => {
      const [cx, cy] = centerOf(node);
      const base = { bubbles: true, cancelable: true, composed: true, view: globalThis.window, clientX: cx, clientY: cy };
      try { node.dispatchEvent(new PointerEvent('pointerover', { ...base, pointerId: 1, isPrimary: true })); } catch {}
      try { node.dispatchEvent(new PointerEvent('pointerdown', { ...base, pointerId: 1, button: 0, buttons: 1, isPrimary: true })); } catch {}
      try { node.dispatchEvent(new MouseEvent('mousedown', { ...base, button: 0, buttons: 1 })); } catch {}
      if (node.focus) { try { node.focus({ preventScroll: true }); } catch {} }
      try { node.dispatchEvent(new PointerEvent('pointerup', { ...base, pointerId: 1, button: 0, buttons: 0, isPrimary: true })); } catch {}
      try { node.dispatchEvent(new MouseEvent('mouseup', { ...base, button: 0, buttons: 0 })); } catch {}
      node.click?.();
    };

    // ---- what a key would reach ----
    const isButton = (el) => effectiveRole(el) === 'button';
    const multiline = (el) => el.tagName === 'TEXTAREA' || (!!el.isContentEditable && el.getAttribute('aria-multiline') !== 'false');
    const defaultButton = (form) => [...(form?.elements || [])].find((el) => (el.tagName === 'BUTTON' && !/^(button|reset)$/.test(typeOf(el))) || (el.tagName === 'INPUT' && /^(submit|image)$/.test(typeOf(el))));
    const describe = (node) => {
      const secure = secureRole(node), form = node.form || node.closest?.('form') || null, submit = defaultButton(form);
      const page = !node || /^(BODY|HTML)$/.test(node.tagName) && !node.isContentEditable;
      const out = { role: page ? 'page' : secure ? 'password' : effectiveRole(node), name: page ? '' : nameOf(node), editable: isText(node), secure };
      if (/^I?FRAME$/.test(node.tagName)) out.frame = true;
      if (page) return out;
      if (out.editable) out.multiline = multiline(node);
      if (typeOf(node) === 'search' || roleOf(node) === 'searchbox' || node.closest?.('[role="search"],search')) out.search = true;
      if (form) out.form = { action: String(form.getAttribute('action') || '').slice(0, 120), ...(submit ? { submit: nameOf(submit) } : {}) };
      const current = node.getAttribute('aria-activedescendant'), option = current && node.getRootNode().getElementById?.(current);
      if (option) out.option = { role: effectiveRole(option), name: nameOf(option) };
      // A message box often has no label of its own. The buttons beside it say
      // whether Enter sends.
      if (out.editable) {
        for (let box = node.parentElement, i = 0; box && i < 6; box = box.parentElement, i++) {
          const beside = [...box.querySelectorAll('button,[role="button"],input[type="submit"]')].filter((el) => !hidden(el) && !node.contains(el));
          if (beside.length) { if (beside.length <= 12) out.beside = beside.map(nameOf); break; }
        }
      }
      return out;
    };
    const sameSpot = (a, b) => a.role === b.role && a.name === b.name && a.secure === b.secure
      && (a.form?.submit || '') === (b.form?.submit || '') && (a.option?.name || '') === (b.option?.name || '');
    // Keeps what was judged, so the key can be bound to the very same control.
    const lookAt = (node) => {
      const seen = describe(node), id = `f${(globalThis.__pipFocus?.n || 0) + 1}`;
      globalThis.__pipFocus = { n: Number(id.slice(1)), id, node, seen };
      return { focus: id, ...seen, page: pageId(), version: globalThis.__pipRefs?.version || 0, title: document.title, url: location.href };
    };
    const stillFocused = (expect) => {
      const kept = globalThis.__pipFocus, node = activeNode();
      if (!expect?.focus) throw fail('unchecked', 'Pip has to look at the focused control before it presses a key.');
      if (!kept || kept.id !== expect.focus || expect.page !== pageId() || kept.node !== node || !node.isConnected || !sameSpot(kept.seen, describe(node))
        || expect.role !== kept.seen.role || expect.name !== kept.seen.name) {
        throw fail('focus_moved', 'The focus moved before the key was pressed. Nothing was pressed. Observe the page again.');
      }
      return node;
    };
    const KEYS = { enter: { key: 'Enter', code: 'Enter', keyCode: 13 }, tab: { key: 'Tab', code: 'Tab', keyCode: 9 }, esc: { key: 'Escape', code: 'Escape', keyCode: 27 }, escape: { key: 'Escape', code: 'Escape', keyCode: 27 }, backspace: { key: 'Backspace', code: 'Backspace', keyCode: 8 }, delete: { key: 'Delete', code: 'Delete', keyCode: 46 }, up: { key: 'ArrowUp', code: 'ArrowUp', keyCode: 38 }, down: { key: 'ArrowDown', code: 'ArrowDown', keyCode: 40 }, left: { key: 'ArrowLeft', code: 'ArrowLeft', keyCode: 37 }, right: { key: 'ArrowRight', code: 'ArrowRight', keyCode: 39 }, space: { key: ' ', code: 'Space', keyCode: 32 }, home: { key: 'Home', code: 'Home', keyCode: 36 }, end: { key: 'End', code: 'End', keyCode: 35 } };
    const TYPES_TEXT = /^( |Backspace|Delete)$/;
    const insert = (node, text) => {
      const doc = node.ownerDocument;
      try { if (doc.execCommand('insertText', false, text)) return; } catch {}
      if (typeof node.setRangeText === 'function') { node.setRangeText(text, node.selectionStart, node.selectionEnd, 'end'); node.dispatchEvent(new Event('input', { bubbles: true })); }
    };
    // Browsers ignore the default action of a scripted key, so it is done here,
    // and only when the page did not handle the key itself.
    const defaultAction = (k, node, submitting) => {
      const doc = node.ownerDocument, text = isText(node);
      if (k.key === 'Enter') {
        const form = node.form || node.closest?.('form');
        if (!text && (node.tagName === 'A' || node.tagName === 'BUTTON' || node.tagName === 'SUMMARY' || (node.tagName === 'INPUT' && isButton(node)))) node.click();
        else if (text && multiline(node) && !submitting) insert(node, '\n');
        else if (text && form) { const button = defaultButton(form); if (button) button.click(); else form.requestSubmit(); }
      } else if (k.key === ' ') {
        if (text) insert(node, ' ');
        else if (/^(BUTTON|SUMMARY|INPUT)$/.test(node.tagName)) node.click();
        else globalThis.window?.scrollBy?.({ top: innerHeight * 0.85, behavior: 'instant' });
      } else if (text && (k.key === 'Backspace' || k.key === 'Delete')) {
        try { doc.execCommand(k.key === 'Delete' ? 'forwardDelete' : 'delete'); } catch {}
      } else if (k.key === 'Tab') {
        const stops = [...doc.querySelectorAll('a[href],button,input,select,textarea,summary,[tabindex],[contenteditable=""],[contenteditable="true"]')]
          .filter((el) => el.tabIndex >= 0 && !el.disabled && !hidden(el) && rectOf(el).width > 0);
        stops[(stops.indexOf(node) + 1) % (stops.length || 1)]?.focus();
      }
    };
    const pressKey = (name, node, submitting = false) => {
      const k = KEYS[String(name || '').toLowerCase().trim()];
      if (!k) throw new Error('Unsupported key. Use enter, tab, esc, backspace, delete, up, down, left, right, space, home, or end.');
      if (/^I?FRAME$/.test(node.tagName)) throw fail('focus_unknown', 'The focus is inside a frame of another site, where pip cannot see the control.');
      if (secureRole(node) && TYPES_TEXT.test(k.key)) throw fail('PASSWORD_FIELD', 'PASSWORD_FIELD: enter passwords and payment details yourself.');
      const fire = (type) => node.dispatchEvent(new KeyboardEvent(type, { key: k.key, code: k.code, keyCode: k.keyCode, which: k.keyCode, bubbles: true, cancelable: true, composed: true }));
      let open = fire('keydown');
      if (open && (k.key === 'Enter' || k.key === ' ')) open = fire('keypress');
      if (open && node.isConnected && activeNode() === node) defaultAction(k, node, submitting);
      if (node.isConnected) fire('keyup');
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

    const runStep = async (step) => {
      checkStopped();
      const act = step.action;
      if (act === 'scroll') { inTime(); showPresence('scrolling…', null); globalThis.window?.scrollBy?.({ top: clamp(Number(step.amount) || 600, -6000, 6000), behavior: 'instant' }); return { scrolled: Number(step.amount) || 600 }; }
      if (act === 'key') {
        const node = stillFocused(step.expect); inTime();
        showPresence('pressing ' + step.keys, node);
        pressKey(step.keys, node);
        return { pressed: step.keys, on: { role: step.expect.role, name: step.expect.name } };
      }
      if (!['click', 'type', 'select'].includes(act)) throw new Error('Unsupported page action.');
      const node = await ready(step);
      if (act === 'click') {
        showPresence('clicking ' + nameOf(node), node);
        fireClick(node);
        return { clicked: step.ref };
      }
      if (act === 'type') {
        if (!isText(node)) throw new Error('Choose an editable text field.');
        if (node.readOnly) throw new Error('That field is read-only.');
        showPresence('typing in ' + nameOf(node), node);
        const text = String(step.text ?? '');
        if (node.focus) { try { node.focus({ preventScroll: true }); } catch {} }
        // Some sites turn a plain field into a password field once it is focused.
        if (secureRole(node)) throw fail('PASSWORD_FIELD', 'PASSWORD_FIELD: enter passwords and payment details yourself.');
        if (node.tagName === 'INPUT' || node.tagName === 'TEXTAREA') {
          const prevVal = node.value;
          // The setter of the page's own frame; the one of the top window refuses the node.
          const view = node.ownerDocument?.defaultView || globalThis;
          const proto = (node.tagName === 'TEXTAREA' ? view.HTMLTextAreaElement : view.HTMLInputElement)?.prototype;
          const desc = proto && Object.getOwnPropertyDescriptor(proto, 'value');
          if (desc?.set) desc.set.call(node, text); else node.value = text;
          try { node._valueTracker?.setValue?.(prevVal); } catch {}
          try { node.dispatchEvent(new InputEvent('input', { bubbles: true, data: text, inputType: 'insertText' })); }
          catch { node.dispatchEvent(new Event('input', { bubbles: true })); }
          node.dispatchEvent(new Event('change', { bubbles: true }));
        } else {
          // Editors keep their own copy of the text and only follow real edits.
          let done = false;
          try { node.ownerDocument.defaultView.getSelection().selectAllChildren(node); done = node.ownerDocument.execCommand('insertText', false, text); } catch {}
          if (!done) { node.textContent = text; node.dispatchEvent(new InputEvent('input', { bubbles: true, data: text, inputType: 'insertText' })); }
        }
        const out = { typed: step.ref, characters: text.length };
        if (step.submit !== true) return out;
        // Typing can enable or rename the button that Enter presses.
        const now = describe(node);
        if (activeNode() !== node || (step.expect && (now.form?.submit || '') !== (step.expect.submit || ''))) {
          throw fail('focus_moved', 'The text was typed, but Enter was not pressed because the form changed. Observe the page again.');
        }
        pressKey('enter', node, true);
        return { ...out, submitted: true };
      }
      const wanted = String(step.value), options = node.tagName === 'SELECT' ? [...node.options] : [];
      const option = options.find((o) => o.value === wanted) || options.find((o) => slice(o.label || o.text) === wanted);
      if (!option) throw new Error('Choose an option returned by observe.');
      showPresence('selecting ' + wanted, node);
      node.value = option.value; node.dispatchEvent(new Event('input', { bubbles: true })); node.dispatchEvent(new Event('change', { bubbles: true }));
      return { selected: option.value };
    };

    checkStopped();
    if (call.action === 'observe') return await observe();
    if (call.action === 'extract') { const t = (document.body?.innerText || '').replace(/\n{3,}/g, '\n\n'); return { title: document.title, url: location.href, text: t.slice(0, 20000), truncated: t.length > 20000 }; }
    if (call.action === 'focused') return lookAt(call.ref ? resolve(call.ref, call.expect) : activeNode());
    if (call.action === 'point') {
      const target = globalThis.__pipRefs?.nodes.get(call.ref);
      if (!target || !target.isConnected) throw new Error('That element reference is stale, observe the page again.');
      if (sensitive(target)) throw new Error('Pip will not point at a password/payment field.');
      await bringIntoView(target);
      drawPointer(target, call.shape || 'arrow', String(call.text || '').slice(0, 60));
      const r = rectOf(target);
      return { pointed: call.ref, shape: call.shape || 'arrow', at: { x: +((r.left + r.width / 2) / innerWidth).toFixed(3), y: +((r.top + r.height / 2) / innerHeight).toFixed(3) } };
    }
    if (call.action === 'batch') throw new Error('Pip sends the steps of a batch one at a time. Update the Pip app.');
    const address = globalThis.location?.href;
    const did = await runStep(call);
    // Between the steps of a batch the refs have to survive, so nothing is
    // observed. The reply says which of them no longer hold.
    if (call.observe === false) {
      await settle(150, 1200);
      const stale = [...(globalThis.__pipRefs?.nodes.keys() || [])].filter(changed);
      return { ...did, page: pageId(), url: location.href, title: document.title, ...(location.href !== address ? { replaced: true } : {}), ...(stale.length ? { stale } : {}) };
    }
    const observation = await observe();
    return call.action === 'scroll' ? observation : { ...did, url: location.href, observation };
  } catch (err) { return { ...(err.code ? { code: err.code } : {}), error: err.message }; }
}

async function disconnect() {
  const saved = await settings().catch(() => null);
  await chrome.storage.local.remove('token');
  await chrome.storage.local.remove('pausedConflict');
  await status('Disconnected');
  // The local disconnect must succeed even when the desktop app has exited.
  if (saved) await request(saved, '/disconnect', {}, AbortSignal.timeout(2000)).catch(() => {});
}
chrome.runtime.onMessage.addListener((message, _sender, reply) => {
  if (message.type !== 'pip:connect' && message.type !== 'pip:disconnect') return;
  const connect = message.type === 'pip:connect';
  reconnect = connect && !!activeController;
  activeController?.abort();
  if (connect) {
    chrome.storage.local.remove('pausedConflict').finally(() => { loop(); });
    reply({ message: 'Connecting…' });
    return;
  }
  disconnecting = true;
  disconnect().finally(() => { disconnecting = false; })
    .then(() => reply({ message: 'Disconnected' }), (err) => reply({ error: err.message }));
  return true;
});
async function start() {
  if (!await chrome.alarms.get('pip-reconnect')) await chrome.alarms.create('pip-reconnect', { periodInMinutes: .5 });
  await loop();
}
chrome.runtime.onInstalled.addListener(start);
chrome.runtime.onStartup.addListener(start);
chrome.alarms.onAlarm.addListener((alarm) => { if (alarm.name === 'pip-reconnect') loop(); });
loop();
