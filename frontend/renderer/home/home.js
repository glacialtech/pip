'use strict';
const $ = (id) => document.getElementById(id);
const g = window.pip, M = window.Mascot;
const ICON = {
  send: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5m-6 6 6-6 6 6"/></svg>',
  stop: '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>',
  more: '<svg viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="1.5"/><circle cx="12" cy="12" r="1.5"/><circle cx="19" cy="12" r="1.5"/></svg>',
  copy: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M15 8V5a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h3"/></svg>',
  voice: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"><path d="m11 5-5 4H3v6h3l5 4zM15 8a6 6 0 0 1 0 8M18 5a10 10 0 0 1 0 14"/></svg>'
};
let settings = null, currentThreadId = null, threads = [], pending = null, submitting = false;
let listening = false, navigationVersion = 0, composerVersion = 0;

let audioStatus = null, toastTimer = null, selectVersion = 0;
const transcript = $('transcript');
function announce(text, error = false) { const el = $('toast'); el.textContent = text; el.classList.toggle('error', error); el.hidden = false; clearTimeout(toastTimer); toastTimer = setTimeout(() => { el.hidden = true; }, error ? 7000 : 2500); }
function composerStatus(text) { $('composerStatus').textContent = text || ''; $('composerStatus').hidden = !text; }
function iconButton(icon, title, fn) { const b = document.createElement('button'); b.className = 'icon-button'; b.innerHTML = ICON[icon]; b.title = title; b.setAttribute('aria-label', title); b.onclick = fn; return b; }
function setStateUI(state) { const body = M.forState(state); $('island').dataset.state = state; $('stateText').textContent = ({ idle: 'Ready', listening: 'Listening', thinking: 'Thinking', speaking: 'Speaking', working: 'Working' })[state] || body.label || state; }
const brandView = window.PixelMascot ? window.PixelMascot.mount($('brandMascot'), { px: 22 }) : (window.PipBlob ? window.PipBlob.mountMascot($('brandMascot'), { size: 22, shadow: false }) : null);
if (brandView && brandView.apply) brandView.apply(M.STATE.idle); else $('brandMascot').src = M.STATE.idle.src;
setStateUI('idle');
g.onState((s) => { setStateUI(s.state); if (brandView && brandView.apply) brandView.apply(M.forState(s.state)); });

function inlineText(parent, text) {
  const Cards = window.PipCards;
  if (Cards?.parseTokens && /::(?:link|clip|status)\[/.test(text)) {
    for (const tok of Cards.parseTokens(text)) {
      if (tok.type === 'text') inlineMarkdown(parent, tok.value);
      else parent.appendChild(Cards.renderToken(tok, { openUrl: (url) => g.openExternalUrl?.(url).catch(() => {}), onCopy: (q) => navigator.clipboard?.writeText(q).catch(() => {}) }));
    }
    return;
  }
  inlineMarkdown(parent, text);
}
function inlineMarkdown(parent, text) {
  const pattern = /(`[^`\n]+`|\*\*[^*\n]+\*\*|\[[^\]\n]+\]\(https?:\/\/[^\s)]+\)|https?:\/\/[^\s<>]+)/g; let last = 0;
  for (const match of text.matchAll(pattern)) {
    parent.appendChild(document.createTextNode(text.slice(last, match.index))); const token = match[0]; let el;
    if (token.startsWith('`')) { el = document.createElement('code'); el.textContent = token.slice(1, -1); }
    else if (token.startsWith('**')) { el = document.createElement('strong'); el.textContent = token.slice(2, -2); }
    else { const link = token.match(/^\[([^\]]+)\]\((https?:\/\/[^)]+)\)$/); el = document.createElement('a'); el.textContent = link ? link[1] : token; el.href = link ? link[2] : token; el.target = '_blank'; el.rel = 'noopener noreferrer'; }
    parent.appendChild(el); last = match.index + token.length;
  }
  parent.appendChild(document.createTextNode(text.slice(last)));
}
function renderMarkdown(el, text) {
  el.replaceChildren(); const lines = String(text || '').split('\n'); let i = 0;
  while (i < lines.length) {
    const line = lines[i]; if (!line.trim()) { i++; continue; }
    if (/^\s*```/.test(line)) { const pre = document.createElement('pre'), code = document.createElement('code'), lang = line.replace(/^\s*```/, '').trim(), body = []; i++; while (i < lines.length && !/^\s*```/.test(lines[i])) body.push(lines[i++]); i++; code.textContent = body.join('\n'); pre.appendChild(code); if (lang) { const label = document.createElement('span'); label.className = 'code-language'; label.textContent = lang; pre.prepend(label); } el.appendChild(pre); continue; }
    const heading = line.match(/^(#{1,4})\s+(.+)$/); if (heading) { const h = document.createElement(heading[1].length < 3 ? 'h3' : 'h4'); inlineText(h, heading[2]); el.appendChild(h); i++; continue; }
    if (/^\s*([-*+] |\d+\. )/.test(line)) { const list = document.createElement(/^\s*\d+\./.test(line) ? 'ol' : 'ul'); while (i < lines.length && /^\s*([-*+] |\d+\. )/.test(lines[i])) { const item = document.createElement('li'); inlineText(item, lines[i++].replace(/^\s*([-*+] |\d+\. )/, '')); list.appendChild(item); } el.appendChild(list); continue; }
    if (/^>\s?/.test(line)) { const quote = document.createElement('blockquote'); inlineText(quote, line.replace(/^>\s?/, '')); el.appendChild(quote); i++; continue; }
    const p = document.createElement('p'), group = [line]; i++; while (i < lines.length && lines[i].trim() && !/^\s*(```|#{1,4}\s|[-*+]\s|\d+\.\s|>)/.test(lines[i])) group.push(lines[i++]); inlineText(p, group.join('\n')); el.appendChild(p);
  }
}
function nearBottom() { return transcript.scrollHeight - transcript.scrollTop - transcript.clientHeight < 120; }
function scrollBottom(force = false) { if (force || nearBottom()) transcript.scrollTop = transcript.scrollHeight; $('scrollLatest').hidden = nearBottom(); }
function updateHeading() { $('conversationTitle').textContent = threads.find((t) => t.id === currentThreadId)?.title || 'New conversation'; }
function formatHotkeyTokens(accel) {
  const isMac = /mac/i.test(navigator.platform || '');
  return String(accel || '').split('+').map((p) => p.trim()).filter(Boolean).map((p) => {
    const low = p.toLowerCase();
    if (low === 'commandorcontrol' || low === 'cmdorctrl') return isMac ? '⌘' : 'Ctrl';
    if (low === 'control' || low === 'ctrl') return isMac ? '⌃' : 'Ctrl';
    if (low === 'command' || low === 'cmd' || low === 'meta' || low === 'super') return isMac ? '⌘' : 'Win';
    if (low === 'shift') return isMac ? '⇧' : 'Shift';
    if (low === 'alt' || low === 'option') return isMac ? '⌥' : 'Alt';
    if (low === 'space' || low === ' ') return 'Space';
    return p.length === 1 ? p.toUpperCase() : p;
  });
}
function renderKbdInto(el, accel) {
  if (!el) return;
  el.replaceChildren();
  for (const tok of formatHotkeyTokens(accel)) {
    const k = document.createElement('kbd');
    k.textContent = tok;
    el.appendChild(k);
  }
}
function renderAllShortcutCaps() {
  for (const id of ['hotkey', 'askHotkey', 'dictationHotkey', 'textHotkey']) {
    const inp = $(id);
    const host = document.querySelector(`[data-kbd-for="${id}"]`);
    if (inp && host) renderKbdInto(host, inp.value || inp.placeholder);
  }
}
function showEmpty() {
  transcript.replaceChildren(); transcript.classList.add('is-empty'); const empty = document.createElement('div'); empty.className = 'empty'; empty.id = 'emptyHint';
  const hr = new Date().getHours();
  const dayCls = hr >= 7 && hr < 19 ? ' is-day' : '';
  empty.innerHTML = `<div class="empty-hero"><div class="empty-horizon${dayCls}" aria-hidden="true"></div><button type="button" class="empty-mascot-stage" aria-label="Say hi to pip"><img class="empty-mascot-img" alt="" width="64" height="64" /></button></div><h2>Say it, pip does it</h2><p>Talk, share your screen, or hand off a task</p><div class="suggestions"></div>`;
  const stage = empty.querySelector('.empty-mascot-stage'), stageImg = empty.querySelector('.empty-mascot-img');
  const stagePet = window.PixelMascot ? window.PixelMascot.mount(stageImg, { px: 64 }) : null;
  if (stagePet) stagePet.apply(M.STATE.idle); else stageImg.src = M.STATE.idle.src;
  stage.onclick = () => {
    if (!stagePet) return;
    stagePet.setExpression('happy');
    setTimeout(() => { if (stageImg.isConnected) stagePet.setExpression('neutral'); }, 900);
  };
  const SUGGEST_ICONS = [
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/></svg>',
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="m15.5 8.5-2 5-5 2 2-5 5-2z"/></svg>',
    '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 8 5 4-5 4"/><path d="M13 16h5"/></svg>'
  ];
  [['Look at my screen', 'Look at my screen and tell me what you see.'], ['Help me think', 'Help me think through an idea.'], ['What can you do?', 'What can you do on my computer, and how does your mascot body work?']].forEach(([label, prompt], idx) => { const b = document.createElement('button'); b.className = 'suggestion'; b.innerHTML = `${SUGGEST_ICONS[idx]}<span>${label}</span>`; b.onclick = () => { composerVersion++; discardCapture(); $('input').value = prompt; autoGrow($('input')); updateComposer(); $('input').focus(); }; empty.querySelector('.suggestions').appendChild(b); });
  transcript.appendChild(empty); $('scrollLatest').hidden = true; updateHeading();
}
function addMsg(role, text, { streaming = false } = {}) {
  $('emptyHint')?.remove(); transcript.classList.remove('is-empty'); const el = document.createElement('article'); el.className = `msg ${role}`; el.dataset.raw = text || ''; const content = document.createElement('div'); content.className = 'msg-content'; el.appendChild(content);
  if (streaming) { el.classList.add('streaming'); if (text) content.textContent = text; else content.appendChild(buildThinking()); } else if (role === 'assistant') renderMarkdown(content, text); else content.textContent = text || '';
  transcript.appendChild(el); if (role === 'assistant' && !streaming) addMessageActions(el); scrollBottom(); return el;
}
const THINK_WORDS = ['Thinking', 'Pondering', 'Reasoning', 'Mulling it over', 'Deliberating', 'Working it out', 'Considering', 'Puzzling it out', 'Noodling', 'Cogitating', 'Reflecting'];
function buildThinking() {
  const wrap = document.createElement('div'); wrap.className = 'thinking';
  const model = document.createElement('span'); model.className = 'thinking-model'; model.hidden = true;
  const word = document.createElement('span'); word.className = 'thinking-word'; word.textContent = THINK_WORDS[Math.floor(Math.random() * THINK_WORDS.length)];
  wrap.append(model, word); return wrap;
}
function applyThinkingModel(item) {
  const m = item && item.element && item.element.querySelector('.thinking-model'); if (!m) return;
  const r = item.routing;
  if (r && r.dynamic && r.model) { m.textContent = r.providerName ? `${r.providerName} · ${r.model}` : r.model; m.hidden = false; }
  else m.hidden = true;
}
function startThinking(item) {
  stopThinking(item);
  if (!item || !item.element || !item.element.querySelector('.thinking-word')) return;
  applyThinkingModel(item);
  item.thinkTimer = setInterval(() => {
    const el = item.element && item.element.querySelector('.thinking-word');
    if (!el || !el.isConnected) return stopThinking(item);
    let next; do { next = THINK_WORDS[Math.floor(Math.random() * THINK_WORDS.length)]; } while (next === el.textContent && THINK_WORDS.length > 1);
    el.textContent = next;
  }, 2200);
}
function stopThinking(item) { if (item && item.thinkTimer) { clearInterval(item.thinkTimer); item.thinkTimer = null; } }
function addMessageActions(el, routed = null) {
  let bar = el.querySelector('.message-actions');
  if (!bar) {
    bar = document.createElement('div');
    bar.className = 'message-actions';
    bar.appendChild(iconButton('copy', 'Copy response', async () => { try { await navigator.clipboard.writeText(el.dataset.raw); announce('Response copied'); } catch { announce('Could not copy. Select the text and press Ctrl+C instead.', true); } }));
    bar.appendChild(iconButton('voice', 'Read response aloud', () => speak(el.dataset.raw, true)));
    el.appendChild(bar);
  }
  if (routed && routed.name && !bar.querySelector('.routed-pill')) {
    const pill = document.createElement('span');
    pill.className = 'routed-pill';
    pill.textContent = routed.dynamic && routed.tier ? `${routed.name} · ${routed.tier}` : routed.name;
    pill.title = routed.dynamic
      ? `Dynamic routed to ${routed.name} (${routed.model || ''}), ${routed.tier} task${routed.reason ? `: ${routed.reason}` : ''}`
      : `Answered by ${routed.name} (${routed.model || ''})`;
    bar.prepend(pill);
  }
}

function dateGroup(timestamp) { const today = new Date(); today.setHours(0, 0, 0, 0); const day = Number(timestamp || 0); if (day >= +today) return 'Today'; if (day >= +today - 86400000) return 'Yesterday'; if (day >= +today - 6 * 86400000) return 'Previous 7 days'; return 'Earlier'; }
async function renderThreads() { threads = await g.listThreads(); drawThreads(); updateHeading(); }
function drawThreads() {
  const list = $('threadList'); list.replaceChildren(); const query = $('threadSearch').value.trim().toLocaleLowerCase(); let group = ''; const filtered = threads.filter((t) => String(t.title).toLocaleLowerCase().includes(query));
  if (!filtered.length) { const empty = document.createElement('p'); empty.className = 'history-empty'; empty.textContent = query ? 'No matching conversations. Try a different search.' : 'No conversations yet. Send a message to start one.'; list.appendChild(empty); return; }
  for (const t of filtered) {
    const nextGroup = query ? 'Search results' : dateGroup(t.updated_at || t.created_at); if (group !== nextGroup) { group = nextGroup; const label = document.createElement('h2'); label.className = 'history-group'; label.textContent = group; list.appendChild(label); }
    const row = document.createElement('div'); row.className = 'thread-row' + (t.id === currentThreadId ? ' active' : ''); const b = document.createElement('button'); b.className = 'thread'; b.textContent = t.title; b.title = t.title; if (t.id === currentThreadId) b.setAttribute('aria-current', 'page'); b.onclick = () => selectThread(t.id); b.ondblclick = () => startRename(row, b, t);
    const more = iconButton('more', `Options for ${t.title}`, () => {
      const wasOpen = more.getAttribute('aria-expanded') === 'true'; document.querySelectorAll('.thread-menu').forEach((menu) => menu.remove()); document.querySelectorAll('.thread-more').forEach((button) => button.setAttribute('aria-expanded', 'false')); if (wasOpen) return;
      const menu = document.createElement('div'); menu.className = 'thread-menu'; menu.setAttribute('role', 'menu');
      for (const [label, fn] of [['Rename', () => startRename(row, b, t)], ['Delete', () => removeThread(t.id, t.title)]]) { const option = document.createElement('button'); option.textContent = label; option.setAttribute('role', 'menuitem'); option.onclick = () => { menu.remove(); more.setAttribute('aria-expanded', 'false'); fn(); }; menu.appendChild(option); }
      more.setAttribute('aria-expanded', 'true'); row.appendChild(menu); menu.firstElementChild.focus(); menu.onkeydown = (e) => { if (e.key === 'Escape') { menu.remove(); more.setAttribute('aria-expanded', 'false'); more.focus(); } if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const items = [...menu.children], index = items.indexOf(document.activeElement); items[(index + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length].focus(); } };
    });
    more.classList.add('thread-more'); more.setAttribute('aria-haspopup', 'menu'); more.setAttribute('aria-expanded', 'false'); row.append(b, more); list.appendChild(row);
  }
}
function startRename(row, button, thread) { const input = document.createElement('input'); input.className = 'thread-rename'; input.value = thread.title; input.setAttribute('aria-label', 'Conversation title'); row.replaceChild(input, button); input.focus(); input.select(); let done = false; const commit = async (save) => { if (done) return; done = true; if (save && input.value.trim() && input.value.trim() !== thread.title) try { await g.renameThread(thread.id, input.value.trim()); } catch (error) { announce(error.message, true); } await renderThreads(); }; input.onkeydown = (e) => { if (e.key === 'Enter' || e.key === 'Escape') { e.preventDefault(); commit(e.key === 'Enter'); } }; input.onblur = () => commit(true); }
function removeThread(id, title) { const dialog = $('deleteDialog'); $('deleteDescription').textContent = `“${title || 'This conversation'}” will be removed from this device.`; dialog.onclose = async () => { if (dialog.returnValue !== 'delete') return; try { if (pending?.threadId === id) { await g.cancelChat(); finishPending('Stopped.'); } await g.deleteThread(id); if (id === currentThreadId) newConversation(); await renderThreads(); announce('Conversation deleted'); } catch (error) { announce(error.message, true); } }; dialog.showModal(); }
async function selectThread(id) {
  if (id !== currentThreadId) { navigationVersion++; composerVersion++; discardCapture(); stopSpeak(); }
  const version = ++selectVersion; currentThreadId = id; updateHeading(); drawThreads(); window.Features?.threadChanged(id); transcript.setAttribute('aria-busy', 'true');
  try { const messages = await g.listMessages(id); if (version !== selectVersion) return; transcript.replaceChildren(); if (!messages.length) showEmpty(); for (const m of messages) if (m.role !== 'system') addMsg(m.role, m.content); if (pending?.threadId === id) { pending.element = addMsg('assistant', pending.text, { streaming: true }); if (!pending.text) startThinking(pending); } scrollBottom(true); $('input').focus(); }
  catch (error) { if (version === selectVersion) addMsg('error', 'Could not open this conversation: ' + (error.message || 'unknown error') + '. Select it again to retry.'); } finally { if (version === selectVersion) { renderQueue(); updateComposer(); } }
}
function newConversation() { navigationVersion++; composerVersion++; discardCapture(); stopSpeak(); ++selectVersion; currentThreadId = null; window.Features?.threadChanged(null); showEmpty(); drawThreads(); $('input').value = ''; autoGrow($('input')); renderQueue(); updateComposer(); $('input').focus(); }
let cachedJobs = [];
const messageQueues = new Map();
let queueSeq = 0;
function queueKey(tid = currentThreadId) { return tid || '__new__'; }
function getQueue(tid = currentThreadId) {
  const k = queueKey(tid);
  if (!messageQueues.has(k)) messageQueues.set(k, []);
  return messageQueues.get(k);
}
function migrateQueue(fromTid, toTid) {
  const fk = queueKey(fromTid), tk = queueKey(toTid);
  if (fk === tk || !messageQueues.has(fk)) return;
  const src = messageQueues.get(fk);
  if (!src?.length) return;
  const dst = getQueue(toTid);
  dst.push(...src);
  messageQueues.delete(fk);
}
function enqueueMessage(text, extra = {}, tid = currentThreadId) {
  const clean = String(text || '').trim();
  if (!clean) return;
  getQueue(tid).push({ id: ++queueSeq, text: clean, extra });
  renderQueue();
  updateComposer();
}
function removeQueued(id, tid = currentThreadId) {
  const q = getQueue(tid);
  const idx = q.findIndex((it) => it.id === id);
  if (idx >= 0) q.splice(idx, 1);
  renderQueue();
  updateComposer();
}
function editQueued(id, tid = currentThreadId) {
  const q = getQueue(tid);
  const idx = q.findIndex((it) => it.id === id);
  if (idx < 0) return;
  const [it] = q.splice(idx, 1);
  const inp = $('input');
  inp.value = it.text;
  autoGrow(inp);
  renderQueue();
  updateComposer();
  inp.focus();
}
async function sendQueuedNow(id, tid = currentThreadId) {
  const q = getQueue(tid);
  const idx = q.findIndex((it) => it.id === id);
  if (idx < 0) return;
  const [it] = q.splice(idx, 1);
  renderQueue();
  if (pending) {
    try { await g.cancelChat(pending.threadId || currentThreadId); } catch {}
    finishPending('Stopped.');
  }
  await send(it.text, { ...(it.extra || {}), _fromQueue: true, _targetThread: tid });
}
function drainQueue(tid) {
  if (pending || submitting) return;
  const q = getQueue(tid);
  if (!q.length) return;
  const next = q.shift();
  renderQueue();
  setTimeout(() => {
    if (!pending && !submitting) {
      send(next.text, { ...(next.extra || {}), _fromQueue: true, _targetThread: tid });
    } else {
      getQueue(tid).unshift(next);
      renderQueue();
    }
  }, 60);
}
function renderQueue() {
  const tray = $('queueTray');
  if (!tray) return;
  const tid = currentThreadId;
  const q = getQueue(tid);
  tray.hidden = !q.length;
  tray.replaceChildren();
  if (!q.length) return;

  const head = document.createElement('div');
  head.className = 'queue-head';
  const title = document.createElement('span');
  title.className = 'queue-title';
  const dot = document.createElement('span');
  dot.className = 'queue-dot';
  title.append(dot, document.createTextNode(`Queued · ${q.length}`));
  head.appendChild(title);
  if (q.length > 1) {
    const clr = document.createElement('button');
    clr.type = 'button';
    clr.className = 'queue-clear';
    clr.textContent = 'Clear all';
    clr.onclick = () => { q.length = 0; renderQueue(); updateComposer(); };
    head.appendChild(clr);
  }
  tray.appendChild(head);

  const list = document.createElement('div');
  list.className = 'queue-list';
  q.forEach((it, idx) => {
    const row = document.createElement('div');
    row.className = 'queue-item';
    const num = document.createElement('span');
    num.className = 'queue-num';
    num.textContent = String(idx + 1);
    const txt = document.createElement('span');
    txt.className = 'queue-text';
    txt.textContent = it.text;
    txt.title = it.text;
    const acts = document.createElement('div');
    acts.className = 'queue-actions';

    const sendNowBtn = document.createElement('button');
    sendNowBtn.type = 'button';
    sendNowBtn.className = 'queue-btn';
    sendNowBtn.title = pending ? 'Interrupt current response and send now' : 'Send now';
    sendNowBtn.setAttribute('aria-label', sendNowBtn.title);
    sendNowBtn.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5m-6 6 6-6 6 6"/></svg>';
    sendNowBtn.onclick = () => sendQueuedNow(it.id, tid);

    const editBtn = document.createElement('button');
    editBtn.type = 'button';
    editBtn.className = 'queue-btn';
    editBtn.title = 'Edit queued message';
    editBtn.setAttribute('aria-label', 'Edit queued message');
    editBtn.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/></svg>';
    editBtn.onclick = () => editQueued(it.id, tid);

    const delBtn = document.createElement('button');
    delBtn.type = 'button';
    delBtn.className = 'queue-btn del';
    delBtn.title = 'Remove from queue';
    delBtn.setAttribute('aria-label', 'Remove from queue');
    delBtn.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18M6 6l12 12"/></svg>';
    delBtn.onclick = () => removeQueued(it.id, tid);

    acts.append(sendNowBtn, editBtn, delBtn);
    row.append(num, txt, acts);
    list.appendChild(row);
  });
  tray.appendChild(list);
}
function isJobLive(job) {
  const phase = job?.details?.phase || job?.status || '';
  return !['done', 'failed', 'stopped', 'paused', 'interrupted'].includes(phase);
}
function activeThreadJobs(tid = currentThreadId) {
  const live = cachedJobs.filter(isJobLive);
  if (tid) {
    const inThread = live.filter((j) => j.thread_id === tid || j.threadId === tid);
    if (inThread.length) return inThread;
  }
  return !tid && live.length === 1 ? live : [];
}
async function stopActiveThreadJobs() {
  const jobsToStop = activeThreadJobs();
  if (!jobsToStop.length) return false;
  for (const job of jobsToStop) {
    try { await g.stopJob(job.id); } catch {}
  }
  cachedJobs = cachedJobs.filter((j) => !jobsToStop.some((s) => s.id === j.id));
  updateComposer();
  await Promise.all([renderJobs(), reloadMessages(currentThreadId)]);
  composerStatus('Background task stopped');
  announce('Background task stopped');
  return true;
}
function updateComposer() {
  const threadJobs = activeThreadJobs();
  const hasInput = Boolean($('input').value.trim() || window.Features?.hasAttachments());
  const queueMode = Boolean(pending || submitting) && hasInput;
  const jobStopMode = !pending && threadJobs.length > 0 && !hasInput;
  const stopMode = (Boolean(pending) && !hasInput) || jobStopMode;
  $('sendBtn').disabled = !queueMode && !stopMode && !hasInput;
  $('sendBtn').classList.toggle('is-stop', stopMode);
  $('sendBtn').classList.toggle('is-queue', queueMode);
  $('sendBtn').innerHTML = stopMode ? ICON.stop : ICON.send;
  $('sendBtn').title = queueMode
    ? 'Send now (pip reads it while it works, or right after this reply)'
    : pending ? 'Stop response (Esc)' : jobStopMode ? 'Stop background task (Esc)' : 'Send message';
  $('sendBtn').setAttribute('aria-label', $('sendBtn').title);
  transcript.setAttribute('aria-busy', String((Boolean(pending) && pending.threadId === currentThreadId) || threadJobs.length > 0));
  if (!listening && !pending) {
    if (threadJobs.length > 0) {
      const j = threadJobs[0], d = j.details || {};
      const who = d.mascotName || d.name || 'Background task';
      const act = d.currentAction || d.message || 'working…';
      composerStatus(`${who} · ${act} (Esc or Stop to cancel)`);
    } else if (/· .* \(Esc or Stop to cancel\)$/.test($('composerStatus')?.textContent || '')) {
      composerStatus('');
    }
  }
}
// Hands text to the turn that is running. True: that turn took it, and it is saved as
// a user message, so it is only shown. Anything else waits in the queue. One at a time,
// so messages keep the order they were typed in.
let steering = Promise.resolve();
function steerOrQueue(turn, text, extra) {
  const attempt = steering.then(() => steerNow(turn, text, extra));
  steering = attempt.catch(() => {});
  return attempt;
}
async function steerNow(turn, text, extra) {
  const version = selectVersion;
  // Something typed earlier still waits, so this one goes behind it.
  let taken = false;
  if (pending === turn && !getQueue(turn.threadId).length) {
    try { taken = (await g.steerChat(turn.threadId, text)) === true; } catch {}
  }
  if (!taken) {
    enqueueMessage(text, extra, turn.threadId);
    // The turn ended in the meantime, so nothing else would send this.
    if (turn.completed) drainQueue(turn.threadId);
    return;
  }
  if (turn.threadId !== currentThreadId) return;
  // The conversation was opened again meanwhile and may already show it.
  if (version !== selectVersion) { await selectThread(turn.threadId); return; }
  const el = addMsg('user', text);
  if (turn.element?.isConnected) transcript.insertBefore(el, turn.element);
  scrollBottom(true);
}
async function send(text, extra = {}) {
  const typedText = String(text ?? $('input').value).trim();
  const hasAtt = text == null && !extra._fromQueue && Boolean(window.Features?.hasAttachments());
  if (submitting || pending) {
    // While busy, typed or spoken text goes to the running reply or waits; an empty send (the Stop button) cancels the reply.
    if (typedText || hasAtt) {
      const queuedText = typedText || 'Help me with these attached files.';
      const queuedExtra = { ...(text == null && !extra._fromQueue ? (window.Features?.sendOptions() || {}) : {}), ...extra };
      delete queuedExtra._fromQueue;
      delete queuedExtra._targetThread;
      if (text == null) {
        $('input').value = '';
        autoGrow($('input'));
        closeSlashMenu();
      }
      if (hasAtt) window.Features?.sent(queuedExtra.attachmentIds || []);
      const target = extra._targetThread ?? currentThreadId;
      if (pending && queuedText.toLowerCase() === '/stop') {
        await g.cancelChat(target);
        return;
      }
      if (pending && pending.threadId === target && !extra._fromQueue && !hasAtt && !queuedText.startsWith('/')) {
        updateComposer();
        await steerOrQueue(pending, queuedText, queuedExtra);
        return;
      }
      enqueueMessage(queuedText, queuedExtra, target);
      return;
    }
    if (pending && text == null) {
      await g.cancelChat(currentThreadId);
    }
    return;
  }
  if (text == null && !$('input').value.trim() && !window.Features?.hasAttachments() && activeThreadJobs().length) { await stopActiveThreadJobs(); return; }
  const clean = typedText || (hasAtt ? 'Help me with these attached files.' : ''); if (!clean) return;

  const intendedThread = extra._targetThread !== undefined ? extra._targetThread : currentThreadId;
  const intendedNavigation = navigationVersion;
  const sendOptions = { ...(extra._fromQueue ? {} : (window.Features?.sendOptions() || {})), ...extra };
  delete sendOptions._fromQueue;
  delete sendOptions._targetThread;
  composerVersion++; discardCapture(); stopSpeak(); closeSlashMenu(); $('input').value = ''; autoGrow($('input')); composerStatus('');
  let promptText = clean;
  if (clean.startsWith('/')) {
    const [, command, arg = ''] = clean.match(/^\/(\S+)(?:\s+([\s\S]*))?$/) || [];
    if (['new', 'clear'].includes(command)) return newConversation();
    if (command === 'stop') { if (pending) { await g.cancelChat(currentThreadId); return; } if (activeThreadJobs().length) { await stopActiveThreadJobs(); return; } announce('Nothing active to stop'); return; }
    if (command === 'settings') { openSettingsView(); return; }
    if (command === 'usage') { showUsageInChat(); return; }
    if (command === 'model') {
      const q = arg.trim().toLowerCase();
      if (!q || q === 'dynamic' || q === 'auto') { await selectRoutingMode('dynamic'); return; }
      const match = providers.find((p) => p.id.toLowerCase() === q || p.name.toLowerCase().includes(q));
      if (match) { await selectRoutingMode('single', match.id); return; }
      announce('Use /model dynamic or a provider name like /model openai'); return;
    }
    if (command === 'guide') {
      if (!arg.trim()) return announce('Try /guide followed by what you want to do on screen.');
      try {
        let tid = currentThreadId;
        if (!tid) {
          const thread = await g.createThread(arg.trim().slice(0, 50));
          await renderThreads();
          await selectThread(thread.id);
          tid = thread.id;
        }
        announce('Starting live walkthrough…');
        const guideRes = await g.startGuide(tid, arg.trim());
        await reloadMessages(tid).catch(() => {});
        window.Features?.openGuideDrawer?.(guideRes);
        announce('Live walkthrough started, waiting for Step 1');
      } catch (error) { announce(error.message, true); }
      return;
    }
    if (command === 'routine') {
      if (!arg.trim()) { openSettingsView(); svSelectCat('routines'); return; }
      try {
        let schedule = 'every day at 09:00', rPrompt = arg.trim();
        if (arg.includes('|')) {
          const [sPart, ...pParts] = arg.split('|');
          if (sPart.trim() && pParts.join('|').trim()) {
            schedule = sPart.trim();
            rPrompt = pParts.join('|').trim();
          }
        }
        const rName = rPrompt.slice(0, 60);
        await (g.saveRoutine || g.createRoutine)({ name: rName, prompt: rPrompt, schedule });
        addMsg('user', clean);
        addMsg('assistant', `::status[ok:Routine scheduled] **${rName}** will run \`${schedule}\`.`);
        scrollBottom(true);
        announce(`Routine scheduled (${schedule})`);
      } catch (error) { announce(error.message, true); }
      return;
    }
    if (command === 'screen') { sendOptions.forceScreen = true; promptText = arg.trim() ? `Look at my screen and answer: ${arg.trim()}` : 'Look at my screen and tell me what you see and what is most relevant.'; }
    if (command === 'search') { if (!arg.trim()) return announce('Try /search followed by a query.'); promptText = `Search the web for current information on: ${arg.trim()}`; }
    if (command === 'summarize') { promptText = arg.trim() ? `Summarize the following clearly and concisely:\n\n${arg.trim()}` : 'Summarize our conversation and key takeaways so far.'; }
    if (command === 'explain') { if (!arg.trim()) sendOptions.forceScreen = true; promptText = arg.trim() ? `Explain this clearly and simply:\n\n${arg.trim()}` : 'Look at my screen and explain what is shown simply.'; }
    if (command === 'rewrite') { if (!arg.trim()) return announce('Try /rewrite followed by text to polish.'); promptText = `Rewrite and polish the following text so it is clear, natural, and well-structured:\n\n${arg.trim()}`; }
    if (command === 'compact') { if (!currentThreadId) return announce('Nothing in this chat to compact yet.'); promptText = 'Condense our conversation so far into a tight, structured summary of key context, decisions, and next steps.'; }
    if (command === 'remember') { if (!arg.trim()) return announce('Try /remember followed by a fact.'); await g.addMemory(arg.trim(), 'note'); announce('Memory saved'); return; }
    if (command === 'job') { if (!arg.trim()) return announce('Try /job followed by a task.'); try { const res = await g.startJob(arg.trim(), undefined, { threadId: currentThreadId, projectId: window.Features?.projectId?.() }); if (!currentThreadId && res?.threadId) { currentThreadId = res.threadId; await selectThread(res.threadId); } else if (currentThreadId) { await selectThread(currentThreadId); } await Promise.all([renderThreads(), renderJobs()]); announce('Background task started'); } catch (error) { announce(error.message, true); } return; }
    if (command === 'help') { addMsg('assistant', formatSlashHelp()); return; }
  }
  submitting = true; updateComposer(); let item = null;
  try {
    const targetThread = intendedThread || (await g.createThread(clean.slice(0, 48))).id;
    if (!intendedThread && targetThread) migrateQueue(null, targetThread);
    item = { threadId: targetThread, element: null, text: '', prompt: clean, navigation: intendedNavigation }; pending = item; voice.beginTurn();
    if (navigationVersion === intendedNavigation && currentThreadId === intendedThread) {
      currentThreadId = targetThread; ++selectVersion;
      addMsg('user', clean); item.element = addMsg('assistant', '', { streaming: true }); startThinking(item); scrollBottom(true);
    }
    submitting = false; updateComposer(); renderThreads().catch(() => {});
    const result = await g.sendChat(targetThread, promptText, sendOptions); window.Features?.sent(sendOptions.attachmentIds || []);
    if (pending === item && result?.text != null) completeResponse(result);
  } catch (error) {
    if (item && pending === item) finishPending(error.message || String(error));
    else if (!item) announce(error.message || String(error), true);
  } finally { submitting = false; updateComposer(); }
}
function finishPending(error) { if (!pending) return; const item = pending; pending = null; stopThinking(item); if (item.threadId === currentThreadId && item.element?.isConnected) { item.element.classList.remove('streaming'); if (error === 'Stopped.' && item.text) { item.element.dataset.raw = item.text; renderMarkdown(item.element.querySelector('.msg-content'), item.text); addMessageActions(item.element); } else { item.element.className = 'msg error'; item.element.querySelector('.msg-content').textContent = error === 'Stopped.' ? 'Response stopped.' : error; } } updateComposer(); composerStatus(error === 'Stopped.' ? 'Response stopped' : ''); }
let lastRoutedInfo = null;
function completeResponse({ threadId, text, routed }) {
  if (routed) { lastRoutedInfo = routed; updateModeBadge(); }
  if (!pending || (threadId && pending.threadId !== threadId)) return;
  const item = pending; pending = null; item.completed = true; stopThinking(item);
  if (item.threadId === currentThreadId && item.element?.isConnected) {
    item.element.classList.remove('streaming');
    item.element.dataset.raw = text || '';
    renderMarkdown(item.element.querySelector('.msg-content'), text);
    addMessageActions(item.element, routed || lastRoutedInfo);
    scrollBottom();
    voice.complete(text);
  }
  renderQueue();
  updateComposer();
  renderThreads().catch(() => {});
  drainQueue(item.threadId);
}
g.onThreadCreated((t) => { if (pending) { const previous = pending.threadId; pending.threadId = t.id; migrateQueue(previous, t.id); if (pending.navigation === navigationVersion && currentThreadId === previous) currentThreadId = t.id; renderQueue(); } renderThreads().catch(() => {}); });
g.onChatDelta(({ threadId, delta }) => { if (!pending || (threadId && pending.threadId !== threadId)) return; if (pending.thinkTimer) stopThinking(pending); pending.text += delta; if (pending.threadId === currentThreadId && pending.navigation === navigationVersion) voice.delta(delta); if (pending.threadId === currentThreadId && pending.element?.isConnected) { const pinned = nearBottom(); pending.element.querySelector('.msg-content').textContent = pending.text; if (pinned) scrollBottom(true); } });
g.onChatDone(completeResponse); g.onChatError(({ threadId, error }) => { if (!threadId || pending?.threadId === threadId) finishPending(error); });
g.onChatRouting?.(({ threadId, providerName, model, dynamic }) => { if (!pending || (threadId && pending.threadId !== threadId)) return; pending.routing = { providerName, model, dynamic }; applyThinkingModel(pending); });
async function reloadMessages(id) { if (id && id === currentThreadId && pending?.threadId !== id) await selectThread(id); }
async function renderJobs() { try { cachedJobs = (await g.listJobs()).filter((j) => (j.details?.phase || j.status) !== 'done'); } catch { cachedJobs = []; } updateComposer(); if (window.Features?.renderJobs) return window.Features.renderJobs(); const jobs = cachedJobs.filter((job) => job.status === 'running' || job.status === 'queued').slice(0, 6), el = $('jobs'); $('jobsWrap').hidden = !jobs.length; el.replaceChildren(); for (const job of jobs) { const row = document.createElement('div'); row.className = 'job ' + job.status; const b = document.createElement('button'); b.className = 'job-open'; const dot = document.createElement('span'); dot.className = 'jdot'; const title = document.createElement('span'); title.className = 'jname'; title.textContent = job.prompt || 'Background task'; b.append(dot, title); b.onclick = () => job.thread_id && selectThread(job.thread_id); row.append(b); el.appendChild(row); } }

// Spoken words during a running turn go through send() -> steerOrQueue() like typed ones,
// so keep the voice controller able to listen while keeping the thinking state intact.
const voiceG = Object.assign(Object.create(g), { setState: (next) => g.setState(next === 'idle' && (pending || submitting) ? 'thinking' : next) });
const voice = window.createVoiceController({ g: voiceG, settings: () => settings, pending: () => false, context: () => ({ threadId: currentThreadId, navigation: navigationVersion, composer: composerVersion }), listening: (value) => { listening = value; }, status: composerStatus, announce, send: (t) => send(t, { trigger: 'voice' }), cancelPending: () => {} });
function stopSpeak() { voice.stopSpeech(); }
function speak(text, force) { return voice.speak(text, force); }
function discardCapture() { voice.discard(); }
function toggleListen() { return voice.toggle(); }
function stopListen(discard = false) { return voice.stop(discard); }
function updateVoiceToggle() { const enabled = settings?.voice?.enabled !== false; $('voiceToggle').setAttribute('aria-pressed', String(enabled)); $('voiceToggle').classList.toggle('muted', !enabled); $('voiceToggle').title = enabled ? 'Mute spoken replies' : 'Enable spoken replies'; $('voiceToggle').setAttribute('aria-label', $('voiceToggle').title); }
function updateAudioStatus(status) {
  audioStatus = status; if (!status) return; const voice = status.tts, ears = status.stt;
  if ($('ttsStatus') && voice) { $('ttsStatus').textContent = voice.message || voice.state; $('ttsStatus').dataset.state = voice.state; }
  if ($('sttStatus') && ears) { $('sttStatus').textContent = ears.message || ears.state; $('sttStatus').dataset.state = ears.state; }
  const services = [ears, voice].filter(Boolean), enabled = services.filter((s) => !['off', 'disabled'].includes(s.state));
  const failed = enabled.find((s) => s.state === 'error'), preparing = enabled.find((s) => !['idle', 'ready', 'external'].includes(s.state)), custom = enabled.some((s) => s.state === 'external');
  $('serviceStatus').dataset.state = failed ? 'error' : preparing ? 'preparing' : 'ready';
  $('serviceStatusText').textContent = failed ? 'Audio error, see Settings → Voice' : preparing ? 'Preparing local audio…' : !enabled.length ? 'Audio turned off' : custom ? 'Custom audio configured' : enabled.some((s) => s.state === 'idle') ? 'Local audio starts when needed' : 'Local audio ready';
  $('serviceStatus').title = failed ? (failed.message || 'Local audio failed. Check Settings → Voice and Microphone.') : preparing?.message || (custom ? 'Using your configured audio endpoints. Their availability is checked when used.' : !enabled.length ? 'Voice and transcription are turned off.' : 'Whisper transcription and pip’s voice run locally.');
}
const isOllamaInstalled = () => settings?.ollamaInstalled !== false && settings?.ollamaIncluded !== false;
const isProviderDisabled = (p) => (typeof p === 'string' ? p : p?.id) === 'local' && !isOllamaInstalled();

function updateModeBadge() {
  const id = settings.api.provider || 'local', cfg = settings.api[id] || {}, p = providers.find((v) => v.id === id) || { name: id, hue: '#4c8dff' };
  const dyn = isDynamicRouting();
  const ready = readyProviderList();
  const btn = $('modeBadge');
  renderKbdInto($('pttHint'), settings.hotkey || 'CommandOrControl+Shift+Space');
  const setBadgeContent = (labelText, iconId, dotHue) => {
    btn.replaceChildren();
    if (window.PipProviderIcons) {
      const logo = document.createElement('span');
      logo.className = 'mode-logo';
      logo.setAttribute('aria-hidden', 'true');
      logo.style.color = window.PipProviderIcons.getColor(iconId, dotHue || '#4c8dff');
      logo.innerHTML = window.PipProviderIcons.getSvg(iconId);
      btn.append(logo);
    } else {
      const dot = document.createElement('span');
      dot.className = 'mode-dot';
      dot.setAttribute('aria-hidden', 'true');
      dot.style.setProperty('--mode-c', dotHue || '#4c8dff');
      btn.append(dot);
    }
    const span = document.createElement('span');
    span.textContent = labelText;
    btn.append(span);
    btn.insertAdjacentHTML('beforeend', '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></svg>');
  };
  if (dyn) {
    const count = ready.filter((pr) => !pr.keyless).length || ready.length;
    const lastPart = lastRoutedInfo?.dynamic && lastRoutedInfo?.name ? ` · ${lastRoutedInfo.name}` : ` · ${count} model${count === 1 ? '' : 's'}`;
    setBadgeContent(`Dynamic${lastPart}`, 'dynamic', '#4c8dff');
    btn.title = 'Dynamic mode: picks lighter models for easy tasks and stronger models for hard tasks';
    $('navModel').textContent = 'Dynamic';
    updateVoiceToggle();
    updateSvCatSub();
    return;
  }
  if (id === 'local' && !isOllamaInstalled()) {
    setBadgeContent('Ollama (not installed)', 'local', '#848ca2');
    $('modeBadge').title = 'Ollama is not installed, pick another provider in Settings';
    $('navModel').textContent = 'Choose model';
    updateVoiceToggle();
    updateSvCatSub();
    return;
  }
  const live = id === 'local' || Boolean(cfg.hasApiKey || (p.keyOptional && cfg.baseUrl));
  const model = cfg.model || p.model || '';
  setBadgeContent(!live ? `Demo · add a ${p.name} key` : id === 'local' ? `${model || 'Ollama'} · on your PC` : `${model} · ${p.name}`, id, live ? p.hue : '#f0b44c');
  $('modeBadge').title = id === 'local' ? 'Your local Ollama model' : `${p.name} model`;
  $('navModel').textContent = p.name;
  updateVoiceToggle();
  updateSvCatSub();
}

function isDynamicRouting() {
  return settings?.api?.routingMode === 'dynamic' || settings?.api?.provider === 'dynamic';
}
function readyProviderList() {
  return providers.filter((p) => {
    if (isProviderDisabled(p)) return false;
    const s = settings?.api?.[p.id] || {};
    return Boolean(s.hasApiKey) || (p.keyOptional && Boolean(s.baseUrl)) || (p.keyless && settings?.api?.provider === 'local');
  });
}
function closeModeMenu() {
  const menu = $('modeMenu'), btn = $('modeBadge');
  if (menu) menu.hidden = true;
  if (btn) btn.setAttribute('aria-expanded', 'false');
}
async function selectRoutingMode(mode, providerId) {
  closeModeMenu();
  if (!settings) return;
  if (mode !== 'dynamic' && providerId && isProviderDisabled(providerId)) return;
  try {
    if (mode === 'dynamic') {
      settings = await g.setSettings({ api: { routingMode: 'dynamic' } });
      announce('Dynamic model selection enabled');
    } else if (providerId) {
      lastRoutedInfo = null;
      settings = await g.setSettings({ api: { routingMode: 'single', provider: providerId } });
      const p = provInfo(providerId);
      announce(`Using ${p.name} for chat`);
    }
    updateModeBadge();
  } catch (err) {
    announce(err.message || String(err), true);
  }
}
function toggleModeMenu(e) {
  e?.stopPropagation();
  const menu = $('modeMenu'), btn = $('modeBadge');
  if (!menu || !btn || !settings) return;
  if (!menu.hidden) { closeModeMenu(); return; }
  menu.replaceChildren();
  const dyn = isDynamicRouting();
  const ready = providers.filter((p) => {
    const s = settings?.api?.[p.id] || {};
    return Boolean(s.hasApiKey) || p.keyless || (p.keyOptional && Boolean(s.baseUrl));
  });
  const checkSvg = '<svg class="check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 5 5 9-10"/></svg>';
  const dynBtn = document.createElement('button');
  dynBtn.type = 'button';
  dynBtn.className = 'mode-opt' + (dyn ? ' active' : '');
  if (window.PipProviderIcons) {
    const dLogo = document.createElement('span');
    dLogo.className = 'mode-opt-logo';
    dLogo.setAttribute('aria-hidden', 'true');
    dLogo.style.color = window.PipProviderIcons.getColor('dynamic');
    dLogo.innerHTML = window.PipProviderIcons.getSvg('dynamic');
    dynBtn.appendChild(dLogo);
  }
  const dynMain = document.createElement('span');
  dynMain.className = 'mode-opt-main';
  const dynTitle = document.createElement('b');
  dynTitle.className = 'mode-opt-title';
  dynTitle.textContent = 'Dynamic';
  const dynSub = document.createElement('small');
  dynSub.className = 'mode-opt-sub';
  dynSub.textContent = 'Matches model to task difficulty';
  dynMain.append(dynTitle, dynSub);
  dynBtn.appendChild(dynMain);
  dynBtn.insertAdjacentHTML('beforeend', checkSvg);
  dynBtn.onclick = () => selectRoutingMode('dynamic');
  menu.appendChild(dynBtn);

  const sep = document.createElement('div');
  sep.className = 'mode-menu-sep';
  menu.appendChild(sep);

  for (const p of ready) {
    const slot = settings.api?.[p.id] || {};
    const disabled = isProviderDisabled(p);
    const isCurrent = !dyn && !disabled && settings.api?.provider === p.id;
    const opt = document.createElement('button');
    opt.type = 'button';
    opt.className = 'mode-opt' + (isCurrent ? ' active' : '') + (disabled ? ' is-disabled' : '');
    if (disabled) {
      opt.disabled = true;
      opt.setAttribute('aria-disabled', 'true');
      opt.title = 'Ollama (ollama not installed)';
    }
    if (window.PipProviderIcons) {
      const pLogo = document.createElement('span');
      pLogo.className = 'mode-opt-logo';
      pLogo.setAttribute('aria-hidden', 'true');
      pLogo.style.color = disabled ? '#525866' : window.PipProviderIcons.getColor(p.id, p.hue);
      pLogo.innerHTML = window.PipProviderIcons.getSvg(p.id);
      opt.appendChild(pLogo);
    }
    const main = document.createElement('span');
    main.className = 'mode-opt-main';
    const title = document.createElement('b');
    title.className = 'mode-opt-title';
    title.textContent = p.name;
    const sub = document.createElement('small');
    sub.className = 'mode-opt-sub';
    sub.textContent = disabled ? '(ollama not installed)' : (slot.model || p.model || p.tag);
    main.append(title, sub);
    opt.appendChild(main);
    const pu = providerUsage?.providers?.[p.id];
    if (!disabled && pu && pu.requests > 0) {
      const uBadge = document.createElement('span');
      uBadge.className = 'mode-opt-usage';
      uBadge.textContent = `${pu.requests} req · ${fmtTokens(pu.totalTokens)} tok`;
      opt.appendChild(uBadge);
    }
    opt.insertAdjacentHTML('beforeend', checkSvg);
    if (!disabled) opt.onclick = () => selectRoutingMode('single', p.id);
    menu.appendChild(opt);
  }
  const tot = providerUsage?.totals || { requests: 0, totalTokens: 0 };
  const foot = document.createElement('button');
  foot.type = 'button';
  foot.className = 'mode-menu-foot';
  const footLeft = document.createElement('span');
  footLeft.textContent = tot.requests > 0 ? `AI usage: ${tot.requests} req · ${fmtTokens(tot.totalTokens)} tok` : 'AI usage: 0 requests yet';
  const footRight = document.createElement('b');
  footRight.textContent = 'Details →';
  foot.append(footLeft, footRight);
  foot.onclick = () => { closeModeMenu(); openSettingsView(); svSelectCat('model'); $('usageCard')?.scrollIntoView({ behavior: 'smooth', block: 'nearest' }); };
  menu.appendChild(foot);
  menu.hidden = false;
  btn.setAttribute('aria-expanded', 'true');
}
let svProvider = 'local', providers = [], svDrafts = {}, providerUsage = { providers: {}, totals: { requests: 0, inputTokens: 0, outputTokens: 0, totalTokens: 0, errors: 0 } };
function fmtTokens(n) {
  const v = Number(n) || 0;
  if (v >= 1000000) return (v / 1000000).toFixed(1).replace(/\.0$/, '') + 'M';
  if (v >= 1000) return (v / 1000).toFixed(1).replace(/\.0$/, '') + 'k';
  return String(v);
}
async function refreshUsage() {
  try {
    if (g.getProviderUsage) providerUsage = await g.getProviderUsage();
  } catch {}
  svRenderUsage();
}
function svRenderUsage() {
  const totalLabel = $('usageTotalLabel'), totalSub = $('usageTotalSub'), ioSub = $('usageIoSub'), reqVal = $('usageReqVal'), tokVal = $('usageTokVal'), bar = $('usageBar'), list = $('usageList');
  if (!bar || !list) return;
  const tot = providerUsage?.totals || { requests: 0, inputTokens: 0, outputTokens: 0, totalTokens: 0 };
  const pMap = providerUsage?.providers || {};
  const usedIds = Object.keys(pMap).filter((id) => (pMap[id]?.requests || 0) > 0);
  if (totalLabel) totalLabel.textContent = `${tot.requests} request${tot.requests === 1 ? '' : 's'} · ${fmtTokens(tot.totalTokens)} tokens`;
  if (reqVal) reqVal.textContent = String(tot.requests || 0);
  if (tokVal) tokVal.textContent = fmtTokens(tot.totalTokens || 0);
  if (totalSub) totalSub.textContent = usedIds.length
    ? `Across ${usedIds.length} active model${usedIds.length === 1 ? '' : 's'}`
    : 'No active models yet';
  if (ioSub) {
    const ioDenom = (tot.inputTokens || 0) + (tot.outputTokens || 0);
    const inPct = ioDenom > 0 ? Math.round(((tot.inputTokens || 0) / ioDenom) * 100) : 0;
    ioSub.textContent = ioDenom > 0
      ? `${fmtTokens(tot.inputTokens)} in (${inPct}%) · ${fmtTokens(tot.outputTokens)} out`
      : '0 in · 0 out';
  }
  bar.replaceChildren();
  const denom = tot.totalTokens > 0 ? tot.totalTokens : tot.requests;
  const sortedUsed = [...usedIds].sort((a, b) => (pMap[b]?.totalTokens || 0) - (pMap[a]?.totalTokens || 0) || (pMap[b]?.requests || 0) - (pMap[a]?.requests || 0));
  if (denom > 0) {
    for (const id of sortedUsed) {
      const u = pMap[id], p = provInfo(id);
      const val = tot.totalTokens > 0 ? u.totalTokens : u.requests;
      const pct = Math.max(3, Math.round((val / denom) * 100));
      const seg = document.createElement('div');
      seg.className = 'usage-seg';
      seg.style.width = `${pct}%`;
      seg.style.background = p.hue || '#848ca2';
      seg.title = `${p.name}: ${u.requests} req · ${fmtTokens(u.totalTokens)} tok (${pct}%)`;
      bar.appendChild(seg);
    }
  }
  list.replaceChildren();
  const displayProviders = providers.filter((p) => (pMap[p.id]?.requests || 0) > 0 || provReady(p));
  if (!displayProviders.length) {
    const empty = document.createElement('div');
    empty.className = 'usage-empty';
    empty.textContent = 'No AI usage recorded yet';
    list.appendChild(empty);
    return;
  }
  displayProviders.sort((a, b) => (pMap[b.id]?.totalTokens || 0) - (pMap[a.id]?.totalTokens || 0) || (pMap[b.id]?.requests || 0) - (pMap[a.id]?.requests || 0));
  for (const p of displayProviders) {
    const u = pMap[p.id] || { requests: 0, totalTokens: 0, lastModel: '' };
    const valNum = tot.totalTokens > 0 ? u.totalTokens : u.requests;
    const share = denom > 0 ? Math.round((valNum / denom) * 100) : 0;
    const row = document.createElement('div');
    row.className = 'usage-row';
    const iconEl = window.PipProviderIcons
      ? window.PipProviderIcons.create(p.id, { size: 16, color: window.PipProviderIcons.getColor(p.id, p.hue) })
      : (() => { const d = document.createElement('span'); d.className = 'usage-dot'; d.style.setProperty('--dot-c', p.hue || '#848ca2'); return d; })();
    const name = document.createElement('span');
    name.className = 'usage-name';
    name.textContent = p.name;
    name.title = u.lastModel ? `${p.name} (${u.lastModel})` : p.name;
    const track = document.createElement('span');
    track.className = 'usage-bar-track';
    track.setAttribute('aria-hidden', 'true');
    const fill = document.createElement('span');
    fill.className = 'usage-bar-fill';
    fill.style.width = `${share}%`;
    fill.style.setProperty('--dot-c', p.hue || '#848ca2');
    track.appendChild(fill);
    const pct = document.createElement('span');
    pct.className = 'usage-pct';
    pct.textContent = `${share}%`;
    const val = document.createElement('span');
    val.className = 'usage-val';
    val.textContent = u.requests > 0 ? `${u.requests} req · ${fmtTokens(u.totalTokens)}` : '0 req';
    row.append(iconEl, name, track, pct, val);
    list.appendChild(row);
  }
}
function showUsageInChat() {
  const tot = providerUsage?.totals || { requests: 0, inputTokens: 0, outputTokens: 0, totalTokens: 0 };
  const pMap = providerUsage?.providers || {};
  const rows = providers
    .map((p) => ({ p, u: pMap[p.id] || { requests: 0, totalTokens: 0, inputTokens: 0, outputTokens: 0, lastModel: '' } }))
    .filter(({ p, u }) => u.requests > 0 || provReady(p))
    .sort((a, b) => b.u.totalTokens - a.u.totalTokens || b.u.requests - a.u.requests);
  const lines = [
    `**AI usage**, ${tot.requests} requests · ${fmtTokens(tot.totalTokens)} tokens (${fmtTokens(tot.inputTokens)} in / ${fmtTokens(tot.outputTokens)} out)`,
    ''
  ];
  if (!rows.length) lines.push('- No AI usage recorded yet. Send a message to start tracking.');
  else for (const { p, u } of rows) lines.push(`- **${p.name}**${u.lastModel ? ` (\`${u.lastModel}\`)` : ''}: ${u.requests} req · ${fmtTokens(u.totalTokens)} tokens`);
  addMsg('assistant', lines.join('\n'));
}
const SV_META = {
  model: ['Model', 'Choose where pip runs; changes save automatically'],
  computer: ['Computer', 'Control what pip can see and do on this PC'],
  voice: ['Voice & Audio', 'Spoken replies, speech recognition, and microphone'],
  presence: ['Notch & cursor', 'Desktop notch, cursor companion, and startup'],
  behavior: ['Shortcuts', 'Global hotkeys and system prompt'],
  developer: ['Developer', 'Tour replay, mascot preview, live logs, and diagnostics']
};
function updateSvCatSub(cat) {
  const sub = $('svCatSub');
  if (!sub) return;
  const activeCat = cat || $('settingsView')?.dataset.activeCat || 'model';
  if (activeCat === 'model') {
    sub.textContent = $('navModel')?.textContent || '';
  } else if (activeCat === 'connections') {
    const n = $('navCount_connections')?.textContent;
    sub.textContent = n ? `${n} active` : '';
  } else if (activeCat === 'tasks') {
    const n = $('navCount_tasks')?.textContent;
    sub.textContent = n ? `${n} active` : '';
  } else if (activeCat === 'browser') {
    sub.textContent = $('navCount_browser')?.textContent === 'Live' ? 'Connected' : '';
  } else {
    sub.textContent = '';
  }
}
function svMoveNavPill() {
  const nav = document.querySelector('.sv-nav');
  if (!nav) return;
  let pill = nav.querySelector('.sv-nav-pill');
  if (!pill) {
    pill = document.createElement('span');
    pill.className = 'sv-nav-pill';
    pill.setAttribute('aria-hidden', 'true');
    nav.prepend(pill);
  }
  const active = nav.querySelector('.sv-nav-btn.active');
  if (!active) { pill.style.opacity = '0'; return; }
  pill.style.opacity = '1';
  pill.style.transform = `translate3d(0, ${active.offsetTop}px, 0)`;
  pill.style.height = `${active.offsetHeight}px`;
}
// `opts.cat` opens a specific category (e.g. after Developer → Reload UI brings the island back).
function openSettingsView(opts) {
  if (!settings) return;
  svFill();
  const sv = $('settingsView');
  sv.classList.remove('hidden');
  sv.classList.remove('sv-opening'); void sv.offsetWidth; sv.classList.add('sv-opening');
  $('openSettings').classList.add('on');
  const cat = opts && typeof opts.cat === 'string' && document.querySelector(`.sv-nav-btn[data-cat="${CSS.escape(opts.cat)}"]`) ? opts.cat : 'model';
  svSelectCat(cat);
  islandLayout();
  requestAnimationFrame(svMoveNavPill);
  document.querySelector('.sv-nav-btn.active')?.focus();
}
function closeSettingsView() {
  svCancelShortcutRecord();
  if (svSaveTimer) { clearTimeout(svSaveTimer); svSaveTimer = null; svSave({ refreshProviders: false }); }
  window.FeatureSettings?.hideBrowserPairing();
  $('settingsView').classList.add('hidden');
  $('settingsView').classList.remove('sv-opening');
  $('openSettings').classList.remove('on');
  islandLayout();
  $('input').focus();
}
const settingsOpen = () => !$('settingsView').classList.contains('hidden');
function svSelectCat(cat) {
  const sv = $('settingsView');
  if (sv) sv.dataset.activeCat = cat || 'model';
  for (const b of document.querySelectorAll('.sv-nav-btn')) b.classList.toggle('active', b.dataset.cat === cat);
  let activePanel = null;
  for (const p of document.querySelectorAll('.sv-panel')) {
    const on = p.dataset.cat === cat;
    p.classList.toggle('hidden', !on);
    p.classList.remove('sv-enter');
    if (on) activePanel = p;
  }
  const [title, desc] = SV_META[cat] || ['Settings', ''];
  const headEl = $('svCatTitle')?.closest('.sv-top')?.firstElementChild;
  $('svCatTitle').textContent = title; $('svCatDesc').textContent = desc;
  updateSvCatSub(cat);
  if (headEl) { headEl.classList.remove('sv-head-in'); void headEl.offsetWidth; headEl.classList.add('sv-head-in'); }
  if (activePanel) { void activePanel.offsetWidth; activePanel.classList.add('sv-enter'); }
  requestAnimationFrame(svMoveNavPill);
  window.Features?.onCategory(cat); const sc = $('settingsView').querySelector('.sv-scroll'); if (sc) sc.scrollTop = 0;
}
window.addEventListener('resize', () => { if (settingsOpen()) svMoveNavPill(); });
function svToggleTtsFields() { $('tts_api_fields').classList.toggle('hidden', $('tts_mode').value !== 'api'); $('systemVoiceFields').hidden = $('tts_mode').value !== 'webspeech'; }
function svToggleSttFields() { $('stt_api_fields')?.classList.toggle('hidden', $('stt_mode').value !== 'api'); }
function svSetSeg(name, val) {
  const group = document.querySelector(`.seg[data-seg="${name}"]`);
  if (!group) return;
  for (const b of group.querySelectorAll('.seg-btn')) {
    b.setAttribute('aria-checked', String(b.dataset.val === val));
  }
}
function svSyncDeps() {
  const compEnabled = Boolean($('computerAccess_enabled')?.checked);
  const compDanger = Boolean($('computerAccess_allowDangerous')?.checked);
  const compLevel = !compEnabled ? 'off' : compDanger ? 'full' : 'safe';
  svSetSeg('computer_access', compLevel);
  const compDesc = $('computerAccessDesc');
  if (compDesc) {
    compDesc.textContent = compLevel === 'off'
      ? 'pip can only chat and will not read files, run commands, or control apps'
      : compLevel === 'full'
      ? 'Safety gate removed: pip acts immediately without asking before sending, deleting, or running shell commands'
      : 'pip can read files, run commands, and drive apps, pausing to ask before risky actions';
  }
  $('computerSubGroup')?.classList.toggle('is-collapsed', !compEnabled);

  const dyn = Boolean($('api_dynamicMode')?.checked);
  svSetSeg('routing', dyn ? 'dynamic' : 'single');
  const rDesc = $('routingDesc');
  if (rDesc) {
    rDesc.textContent = dyn
      ? 'Uses lighter models for simple requests and stronger models for harder tasks'
      : 'Always uses the selected provider below for chat';
  }

  svSetSeg('vision_mode', $('vision_mode')?.value || 'auto');
  const localSegBtn = document.querySelector('.seg[data-seg="vision_mode"] .seg-btn[data-val="local"]');
  if (localSegBtn) localSegBtn.disabled = !isOllamaInstalled();

  svSetSeg('awareness_mode', $('awareness_mode')?.value || 'voice');
  svSetSeg('tts_mode', $('tts_mode')?.value || 'api');
  svSetSeg('stt_mode', $('stt_mode')?.value || 'api');
  svToggleTtsFields();
  svToggleSttFields();

  $('voiceSubGroup')?.classList.toggle('is-off', !$('voice_enabled')?.checked);
  $('notchSubGroup')?.classList.toggle('is-off', !$('overlay_enabled')?.checked);
  $('companionSubGroup')?.classList.toggle('is-off', !$('companion_enabled')?.checked);
  const rateVal = $('voiceRateVal');
  if (rateVal && $('voice_rate')) rateVal.textContent = `${Number($('voice_rate').value || 1).toFixed(2)}×`;
}

const provInfo = (id) => providers.find((v) => v.id === id) || { id, name: id, tag: '', hue: '#4c8dff', models: [], baseUrl: '', model: '' };
const provSlot = (id) => ({ ...(settings?.api?.[id] || {}), ...(svDrafts[id] || {}) });
const provReady = (p) => {
  if (isProviderDisabled(p)) return false;
  const s = settings?.api?.[p.id] || {};
  return p.keyless || Boolean(s.hasApiKey) || (p.keyOptional && Boolean(s.baseUrl));
};
const firstAvailableProviderId = () => {
  const ready = providers.find((p) => !isProviderDisabled(p) && provReady(p));
  if (ready) return ready.id;
  const nonLocal = providers.find((p) => !isProviderDisabled(p));
  return nonLocal ? nonLocal.id : 'openai';
};
function svRenderProviders() {
  const grid = $('providerGrid'); grid.replaceChildren();
  for (const p of providers) {
    const disabled = isProviderDisabled(p);
    const b = document.createElement('button'); b.type = 'button'; b.className = 'prov-tile' + (disabled ? ' is-disabled' : ''); b.dataset.id = p.id;
    b.setAttribute('role', 'radio');
    if (disabled) {
      b.disabled = true;
      b.setAttribute('aria-disabled', 'true');
      b.setAttribute('aria-checked', 'false');
      b.title = 'Ollama (ollama not installed)';
    }
    const logo = window.PipProviderIcons
      ? window.PipProviderIcons.create(p.id, { box: true, color: disabled ? '#525866' : window.PipProviderIcons.getColor(p.id, p.hue) })
      : (() => { const d = document.createElement('span'); d.className = 'prov-dot'; d.style.setProperty('--prov-c', disabled ? '#525866' : (p.hue || '#4c8dff')); return d; })();
    const txt = document.createElement('span'); txt.className = 'txt';
    const name = document.createElement('b'); name.textContent = p.name;
    const tag = document.createElement('small');
    tag.textContent = disabled ? '(ollama not installed)' : p.tag;
    txt.append(name, tag);
    const st = document.createElement('span'); st.className = 'state' + (!disabled && provReady(p) ? ' ok' : '');
    st.textContent = disabled ? '' : p.keyless ? 'Local' : provReady(p) ? 'Ready' : p.keyOptional ? 'Set up' : 'Add key';
    b.append(logo, txt, st); b.insertAdjacentHTML('beforeend', '<svg class="check" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12 5 5 9-10"/></svg>');
    if (!disabled) b.onclick = () => { svSelectProvider(p.id); svSave({ refreshProviders: false }); };
    grid.append(b);
  }
}
function svStash() {
  if (!providers.length || isProviderDisabled(svProvider)) return;
  svDrafts[svProvider] = { model: $('pv_model').value.trim(), visionModel: $('pv_vision').value.trim(), controlModel: $('pv_control').value.trim(), baseUrl: $('pv_base').value.trim(), apiKey: $('pv_key').value };
}
function svSelectProvider(id, { stash = true } = {}) {
  if (stash) svStash();
  if (isProviderDisabled(id) || !providers.some((p) => p.id === id)) id = firstAvailableProviderId();
  svProvider = id;
  const p = provInfo(id), s = provSlot(id), saved = settings.api[id] || {};
  for (const t of document.querySelectorAll('.prov-tile')) t.setAttribute('aria-checked', String(t.dataset.id === id && !t.disabled));
  document.querySelector('.prov-card').style.setProperty('--h', p.hue);
  const pvLogo = $('pvLogo');
  if (pvLogo && window.PipProviderIcons) {
    pvLogo.style.color = window.PipProviderIcons.getColor(id, p.hue);
    pvLogo.innerHTML = window.PipProviderIcons.getSvg(id);
  }
  $('pvName').textContent = p.name; $('pvTag').textContent = p.tag;
  const badge = $('pvBadge');
  const [text, cls] = p.keyless ? ['Runs on this PC', 'ok'] : saved.hasApiKey ? ['Key saved', 'ok'] : p.keyOptional ? ['Key optional', ''] : ['Needs an API key', 'warn'];
  badge.textContent = text; badge.className = 'badge' + (cls ? ' ' + cls : '');
  $('pvKeyRow').hidden = Boolean(p.keyless);
  $('pv_key').value = s.apiKey || ''; $('pv_key').placeholder = saved.hasApiKey ? '•••••••• saved, type to replace' : p.keyHint || 'API key';
  $('pv_model').value = s.model || p.model || ''; $('pv_model').placeholder = p.model || 'model-name';
  $('pv_vision').value = s.visionModel || '';
  $('pv_control').value = s.controlModel || ''; $('pv_control').placeholder = p.controlModel || 'same as model';
  $('pv_vision').placeholder = p.noVision ? `${p.name} can't see images` : p.visionModel || 'same as model';
  $('pv_base').value = s.baseUrl || p.baseUrl || ''; $('pv_base').placeholder = p.baseUrl || 'https://your-endpoint/v1';
  $('ollamaRow').hidden = id !== 'local';
  const ollamaOk = isOllamaInstalled();
  $('ollamaRow').classList.toggle('is-disabled', !ollamaOk);
  $('manageOllama').disabled = !ollamaOk;
  if (!ollamaOk) $('manageOllama').checked = false;
  $('pvHealth').textContent = 'Check whether this model answers, has credit, and can see your screen.'; $('pvHealth').dataset.state = '';
  svRenderFallbacks();
  svRenderModels(p.models || []);
}
function svRenderFallbacks() {
  const sel = $('api_fallback'), keep = sel.value || settings.api.fallback || '';
  sel.replaceChildren(new Option('No fallback', ''));
  for (const p of providers) if (p.id !== svProvider && provReady(p)) sel.append(new Option(p.keyless ? `${p.name} (on this PC)` : p.name, p.id));
  sel.value = [...sel.options].some((o) => o.value === keep) ? keep : '';
}
async function svCheckProvider() {
  const btn = $('pvCheck'), out = $('pvHealth'); btn.disabled = true; btn.textContent = 'Checking…'; out.dataset.state = '';
  out.textContent = svProvider === 'local' ? 'Starting Ollama and loading the model, this can take a moment…' : `Asking ${provInfo(svProvider).name} for a one-word reply…`;
  try {
    const h = await g.checkProvider(svProvider);
    out.textContent = [h.message, h.vision].filter(Boolean).join(' · '); out.dataset.state = h.ok ? 'ok' : 'error';
  } catch (e) { out.textContent = String(e.message || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, ''); out.dataset.state = 'error'; }
  finally { btn.disabled = false; btn.textContent = 'Check'; }
}
function svRenderModels(list) {
  const dl = $('pvModels'); dl.replaceChildren();
  for (const m of list) { const o = document.createElement('option'); o.value = m; dl.append(o); }
  const chips = $('pvChips'); chips.replaceChildren();
  for (const m of list.slice(0, 10)) {
    const c = document.createElement('button'); c.type = 'button'; c.className = 'chip'; c.textContent = m;
    c.onclick = () => { $('pv_model').value = m; svMarkChips(); svSave({ refreshProviders: false }); };
    chips.append(c);
  }
  svMarkChips();
}
function svMarkChips() { const v = $('pv_model').value.trim(); for (const c of document.querySelectorAll('#pvChips .chip')) c.classList.toggle('on', c.textContent === v); }
async function svFetchModels() {
  const btn = $('pvFetch'); btn.disabled = true; btn.textContent = 'Fetching…';
  try {
    const ids = await g.listProviderModels(svProvider, { baseUrl: $('pv_base').value.trim(), apiKey: $('pv_key').value });
    if (ids.length) { svRenderModels(ids); announce(`Found ${ids.length} models on ${provInfo(svProvider).name}`); }
    else announce('That provider returned no models.', true);
  } catch (e) { announce(String(e.message || e).replace(/^Error invoking remote method '[^']+': (Error: )?/, ''), true); }
  finally { btn.disabled = false; btn.textContent = 'Fetch'; }
}
function svPopulateVoices() {
  const sel = $('voice_name'); if (!sel) return;
  const vs = ('speechSynthesis' in window) ? window.speechSynthesis.getVoices() : [];
  sel.replaceChildren(); const first = document.createElement('option'); first.value = ''; first.textContent = 'Choose a system voice'; sel.appendChild(first); for (const voice of vs) { const option = document.createElement('option'); option.value = voice.name; option.textContent = voice.name; sel.appendChild(option); }
  if (settings?.voice?.voiceName) sel.value = settings.voice.voiceName;
}
function svFill() {
  const s = settings;
  const ollamaOk = isOllamaInstalled();
  svDrafts = {}; svRenderProviders(); svRenderUsage();
  const rawProv = s.api.provider && s.api.provider !== 'dynamic' ? s.api.provider : 'local';
  svSelectProvider(isProviderDisabled(rawProv) ? firstAvailableProviderId() : rawProv, { stash: false });
  if ($('api_dynamicMode')) $('api_dynamicMode').checked = s.api?.routingMode === 'dynamic' || s.api?.provider === 'dynamic';
  $('manageOllama').checked = ollamaOk && Boolean(s.manageOllama);
  $('manageOllama').disabled = !ollamaOk;
  $('ollamaRow').classList.toggle('is-disabled', !ollamaOk);
  const ollamaTitle = $('ollamaRow')?.querySelector('.set-text b');
  if (ollamaTitle) ollamaTitle.textContent = ollamaOk ? 'Run Ollama only while pip is open' : 'Run Ollama only while pip is open (ollama not installed)';
  const localVisionOpt = $('vision_mode')?.querySelector('option[value="local"]');
  if (localVisionOpt) {
    localVisionOpt.disabled = !ollamaOk;
    localVisionOpt.textContent = ollamaOk ? 'Always local eyes (Qwen on this PC describes the screen)' : 'Always local eyes (ollama not installed)';
  }
  const vMode = s.vision?.mode || 'auto';
  $('vision_mode').value = (!ollamaOk && vMode === 'local') ? 'model' : vMode;
  $('api_fallback').value = (!ollamaOk && s.api.fallback === 'local') ? '' : (s.api.fallback || '');
  svRenderFallbacks();
  $('computerAccess_enabled').checked = !!(s.computerAccess && s.computerAccess.enabled);
  $('computerAccess_allowDangerous').checked = !!(s.computerAccess && s.computerAccess.allowDangerous);
  $('computerAccess_borrowMouse').checked = !!(s.computerAccess && s.computerAccess.borrowMouse);
  if ($('agents_confirmDesktop')) $('agents_confirmDesktop').checked = s.agents?.confirmDesktop !== false;
  $('awareness_mode').value = s.awareness?.mode || 'voice'; $('awareness_show').checked = s.awareness?.hideFromCapture === false;
  $('stt_mode').value = s.stt.mode || 'api'; $('stt_base').value = s.stt.baseUrl || ''; $('stt_model').value = s.stt.model || '';
  $('stt_key').value = ''; $('stt_key').placeholder = s.stt.hasApiKey ? '•••• (saved)' : 'local needs none';
  const tts = s.tts || {};
  $('tts_mode').value = tts.mode || 'api'; $('tts_base').value = tts.baseUrl || ''; $('tts_model').value = tts.model || ''; $('tts_voice').value = tts.voice || '';
  $('tts_key').value = ''; $('tts_key').placeholder = tts.hasApiKey ? '•••• (saved)' : 'local needs none';
  svToggleTtsFields();
  $('voice_enabled').checked = !!s.voice.enabled; $('voice_rate').value = s.voice.rate ?? 1;
  $('overlay_enabled').checked = !!s.overlay.enabled; $('companion_enabled').checked = !!s.companion.enabled;
  if ($('overlay_fullscreenGuard')) $('overlay_fullscreenGuard').checked = s.overlay?.fullscreenGuard !== false;
  if ($('companion_dock')) $('companion_dock').checked = s.companion?.dockWhenIdle !== false;
  if ($('companion_shake')) $('companion_shake').checked = s.companion?.shakeToDetach !== false;
  if ($('companion_sounds')) $('companion_sounds').checked = s.companion?.sounds !== false;
  $('launchAtLogin').checked = !!s.launchAtLogin; $('greetOnLaunch').checked = !!s.greetOnLaunch;
  $('hotkey').value = s.hotkey || ''; $('askHotkey').value = s.askHotkey || ''; if ($('dictationHotkey')) $('dictationHotkey').value = s.dictationHotkey || 'Control+Shift+D'; if ($('textHotkey')) $('textHotkey').value = s.textHotkey || 'CommandOrControl+Shift+K'; renderAllShortcutCaps(); voice.devices();
  $('persona').value = s.systemPrompt || '';
  svPopulateVoices();
  svSyncDeps();
}
let svSaveTimer = null, svSaving = false, svSaveQueued = false, svStatusTimer = null;
function svShowStatus(text, tone = 'ok') {
  const st = $('settingsStatus');
  if (!st) return;
  st.textContent = text;
  st.dataset.tone = tone;
  clearTimeout(svStatusTimer);
  if (text) svStatusTimer = setTimeout(() => { st.textContent = ''; }, tone === 'error' ? 4500 : 1800);
}
function svScheduleSave(delay = 500, opts = {}) {
  clearTimeout(svSaveTimer);
  svSaveTimer = setTimeout(() => { svSaveTimer = null; svSave(opts); }, delay);
}
async function svSave({ refreshProviders = false, clearKeys = false } = {}) {
  if (!settings) return;
  if (svSaving) { svSaveQueued = true; return; }
  svSaving = true;
  svStash();
  const ollamaOk = isOllamaInstalled();
  const safeProvider = isProviderDisabled(svProvider) ? firstAvailableProviderId() : svProvider;
  const routingMode = $('api_dynamicMode') && $('api_dynamicMode').checked ? 'dynamic' : 'single';
  const rawFallback = $('api_fallback').value;
  const api = { provider: safeProvider, routingMode, fallback: (!ollamaOk && rawFallback === 'local') ? '' : rawFallback };
  for (const [id, d] of Object.entries(svDrafts)) {
    const p = provInfo(id);
    api[id] = { model: d.model || p.model, visionModel: d.visionModel, controlModel: d.controlModel, baseUrl: d.baseUrl || p.baseUrl };
    if (d.apiKey) api[id].apiKey = d.apiKey;
  }
  const visionMode = (!ollamaOk && $('vision_mode').value === 'local') ? 'model' : $('vision_mode').value;
  const patch = {
    api,
    manageOllama: ollamaOk && $('manageOllama').checked,
    vision: { mode: visionMode },
    computerAccess: { enabled: $('computerAccess_enabled').checked, allowDangerous: $('computerAccess_allowDangerous').checked, borrowMouse: $('computerAccess_borrowMouse').checked },
    agents: { confirmDesktop: $('agents_confirmDesktop') ? $('agents_confirmDesktop').checked : true },
    awareness: { mode: $('awareness_mode').value, hideFromCapture: !$('awareness_show').checked },
    stt: { mode: $('stt_mode').value, baseUrl: $('stt_base').value.trim() || 'http://127.0.0.1:8123', model: $('stt_model').value.trim() || 'whisper-1' },
    tts: { mode: $('tts_mode').value, baseUrl: $('tts_base').value.trim() || 'http://127.0.0.1:8124', model: $('tts_model').value.trim() || 'kokoro', voice: $('tts_voice').value.trim() || 'af_heart' },
    voice: { enabled: $('voice_enabled').checked, voiceName: $('voice_name').value, rate: Number($('voice_rate').value), inputDeviceId: $('voice_input')?.value || '' },
    overlay: { enabled: $('overlay_enabled').checked, fullscreenGuard: $('overlay_fullscreenGuard') ? $('overlay_fullscreenGuard').checked : true },
    companion: {
      enabled: $('companion_enabled').checked,
      dockWhenIdle: $('companion_dock') ? $('companion_dock').checked : true,
      shakeToDetach: $('companion_shake') ? $('companion_shake').checked : true,
      sounds: $('companion_sounds') ? $('companion_sounds').checked : true
    },
    launchAtLogin: $('launchAtLogin').checked, greetOnLaunch: $('greetOnLaunch').checked,
    hotkey: $('hotkey').value.trim(), askHotkey: $('askHotkey').value.trim(), dictationHotkey: $('dictationHotkey')?.value.trim() || 'Control+Shift+D', textHotkey: $('textHotkey')?.value.trim() || 'CommandOrControl+Shift+K',
    systemPrompt: $('persona').value
  };
  if ($('stt_key').value) patch.stt.apiKey = $('stt_key').value;
  if ($('tts_key').value) patch.tts.apiKey = $('tts_key').value;
  try {
    settings = await g.setSettings(patch);
    updateModeBadge();
    svDrafts = {};
    if (clearKeys) {
      $('pv_key').value = '';
      $('stt_key').value = '';
      $('tts_key').value = '';
    }
    if (refreshProviders || clearKeys) {
      svRenderProviders();
      svSelectProvider(svProvider, { stash: false });
    }
    const p = provInfo(svProvider);
    const activeCat = $('settingsView')?.dataset.activeCat;
    if (activeCat === 'model' && !provReady(p)) {
      svShowStatus(`Add a ${p.name} key to use it`, 'warn');
    } else {
      svShowStatus('Saved', 'ok');
    }
  } catch (e) {
    svShowStatus(e.message || String(e), 'error');
  } finally {
    svSaving = false;
    if (svSaveQueued) {
      svSaveQueued = false;
      svSave({ refreshProviders: false });
    }
  }
}

let activeRecorder = null;
function svCancelShortcutRecord() {
  if (!activeRecorder) return;
  const { btn, id } = activeRecorder;
  activeRecorder = null;
  btn.classList.remove('recording');
  const kbd = document.createElement('span');
  kbd.className = 'kbd-group';
  kbd.dataset.kbdFor = id;
  btn.replaceChildren(kbd);
  renderAllShortcutCaps();
}
function eventToAccelerator(e) {
  const mods = [];
  if (e.ctrlKey || e.metaKey) mods.push('CommandOrControl');
  if (e.altKey) mods.push('Alt');
  if (e.shiftKey) mods.push('Shift');
  const k = e.key;
  if (['Control', 'Shift', 'Alt', 'Meta', 'OS'].includes(k)) return null;
  let main = '';
  if (k === ' ') main = 'Space';
  else if (k.length === 1) main = k.toUpperCase();
  else if (/^F([1-9]|1[0-2])$/i.test(k)) main = k.toUpperCase();
  else if (['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(k)) main = k.replace('Arrow', '');
  else if (['Enter', 'Tab', 'Home', 'End', 'PageUp', 'PageDown', 'Insert'].includes(k)) main = k;
  else return null;
  if (!mods.length && !/^F\d+$/.test(main)) return null;
  return [...mods, main].join('+');
}
function svInitShortcutRecorders() {
  for (const btn of document.querySelectorAll('.shortcut-rec[data-rec-for]')) {
    btn.addEventListener('click', (e) => {
      e.stopPropagation();
      const id = btn.dataset.recFor;
      if (activeRecorder && activeRecorder.id === id) { svCancelShortcutRecord(); return; }
      svCancelShortcutRecord();
      activeRecorder = { btn, id };
      btn.classList.add('recording');
      btn.textContent = 'Press keys…';
    });
  }
  document.addEventListener('keydown', (e) => {
    if (!activeRecorder) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Escape') { svCancelShortcutRecord(); return; }
    const { id } = activeRecorder;
    const inp = $(id);
    if (e.key === 'Backspace' || e.key === 'Delete') {
      if (inp) inp.value = inp.placeholder || '';
      svCancelShortcutRecord();
      svSave({ refreshProviders: false });
      return;
    }
    const accel = eventToAccelerator(e);
    if (!accel) return;
    if (inp) inp.value = accel;
    svCancelShortcutRecord();
    svSave({ refreshProviders: false });
  }, true);
  document.addEventListener('pointerdown', (e) => {
    if (activeRecorder && !e.target.closest('.shortcut-rec')) svCancelShortcutRecord();
  });
}
function svBindAutoSave() {
  for (const group of document.querySelectorAll('.seg[data-seg]')) {
    const name = group.dataset.seg;
    for (const btn of group.querySelectorAll('.seg-btn')) {
      btn.addEventListener('click', () => {
        if (btn.disabled) return;
        const val = btn.dataset.val;
        if (name === 'routing') {
          if ($('api_dynamicMode')) $('api_dynamicMode').checked = val === 'dynamic';
        } else if (name === 'computer_access') {
          if ($('computerAccess_enabled')) $('computerAccess_enabled').checked = val !== 'off';
          if ($('computerAccess_allowDangerous')) $('computerAccess_allowDangerous').checked = val === 'full';
        } else if (name === 'vision_mode' && $('vision_mode')) {
          $('vision_mode').value = val;
        } else if (name === 'awareness_mode' && $('awareness_mode')) {
          $('awareness_mode').value = val;
        } else if (name === 'tts_mode' && $('tts_mode')) {
          $('tts_mode').value = val;
        } else if (name === 'stt_mode' && $('stt_mode')) {
          $('stt_mode').value = val;
        }
        svSyncDeps();
        svSave({ refreshProviders: false });
      });
    }
  }

  const instantIds = [
    'manageOllama', 'api_fallback', 'agents_confirmDesktop', 'awareness_show',
    'voice_enabled', 'voice_name', 'voice_input',
    'overlay_enabled', 'overlay_fullscreenGuard',
    'companion_enabled', 'companion_dock', 'companion_shake', 'companion_sounds',
    'launchAtLogin', 'greetOnLaunch'
  ];
  for (const id of instantIds) {
    $(id)?.addEventListener('change', () => { svSyncDeps(); svSave({ refreshProviders: false }); });
  }

  $('voice_rate')?.addEventListener('input', () => {
    const rateVal = $('voiceRateVal');
    if (rateVal) rateVal.textContent = `${Number($('voice_rate').value || 1).toFixed(2)}×`;
  });
  $('voice_rate')?.addEventListener('change', () => svSave({ refreshProviders: false }));

  const debouncedTextIds = ['pv_model', 'pv_vision', 'pv_control', 'pv_base', 'tts_voice', 'tts_model', 'tts_base', 'stt_model', 'stt_base', 'persona'];
  for (const id of debouncedTextIds) {
    const el = $(id);
    if (!el) continue;
    el.addEventListener('input', () => svScheduleSave(500, { refreshProviders: false }));
    el.addEventListener('change', () => { clearTimeout(svSaveTimer); svSave({ refreshProviders: false }); });
    el.addEventListener('blur', () => { if (svSaveTimer) { clearTimeout(svSaveTimer); svSaveTimer = null; svSave({ refreshProviders: false }); } });
  }

  const keyIds = ['pv_key', 'tts_key', 'stt_key'];
  for (const id of keyIds) {
    const el = $(id);
    if (!el) continue;
    el.addEventListener('change', () => { if (el.value.trim()) svSave({ refreshProviders: id === 'pv_key', clearKeys: true }); });
    el.addEventListener('keydown', (e) => { if (e.key === 'Enter' && el.value.trim()) { e.preventDefault(); el.blur(); } });
  }
}

async function renderMemories() { if (window.Features?.renderMemories) return window.Features.renderMemories();
  const el = $('memoryList'); if (!el) return;
  let mem = []; try { mem = await g.listMemories(); } catch (error) { el.textContent = 'Could not load memories. ' + error.message; return; }
  if ($('navMemoryCount')) $('navMemoryCount').textContent = mem.length ? String(mem.length) : '';
  updateSvCatSub();
  el.innerHTML = '';
  if (!mem.length) { el.innerHTML = '<div class="mem-empty">Nothing yet. Tell me "remember that…" in chat, or add one above.</div>'; return; }
  for (const m of mem) {
    const row = document.createElement('div'); row.className = 'mem-item';
    const wrap = document.createElement('div'); wrap.style.flex = '1'; wrap.style.minWidth = '0';
    const t = document.createElement('div'); t.className = 'mtext'; t.textContent = m.content;
    const k = document.createElement('div'); k.className = 'mkind'; k.textContent = m.kind || 'note';
    wrap.appendChild(t); wrap.appendChild(k);
    const del = document.createElement('button'); del.className = 'mdel'; del.title = 'Forget this'; del.setAttribute('aria-label', 'Forget this memory');
    del.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M18 6 6 18"/><path d="M6 6l12 12"/></svg>';
    del.onclick = async () => { try { await g.deleteMemory(m.id); } catch {} renderMemories(); };
    row.appendChild(wrap); row.appendChild(del); el.appendChild(row);
  }
}
async function addMemoryFromInput() {
  const inp = $('memoryInput'); const v = inp.value.trim(); if (!v) return;
  inp.value = '';
  try { await g.addMemory(v, 'note', { projectId: window.Features?.projectId() || null }); } catch (error) { inp.value = v; announce(error.message, true); return; }
  renderMemories();
}

const SLASH_COMMANDS = [
  { cmd: 'new', arg: '', desc: 'Start a fresh conversation', needsArg: false },
  { cmd: 'model', arg: '[ai|dynamic]', desc: 'Switch AI model or enable Dynamic mode', needsArg: false },
  { cmd: 'job', arg: '<task>', desc: 'Run a multi-step background task', needsArg: true },
  { cmd: 'stop', arg: '', desc: 'Stop the active response or task in this chat', needsArg: false },
  { cmd: 'screen', arg: '[question]', desc: 'Look at your screen and answer', needsArg: false },
  { cmd: 'guide', arg: '<goal>', desc: 'Interactive step-by-step screen walkthrough', needsArg: true },
  { cmd: 'search', arg: '<query>', desc: 'Research and fetch live web results', needsArg: true },
  { cmd: 'summarize', arg: '[topic]', desc: 'Summarize this chat or pasted text', needsArg: false },
  { cmd: 'explain', arg: '[topic]', desc: 'Explain a concept or screen item simply', needsArg: false },
  { cmd: 'rewrite', arg: '<text>', desc: 'Polish, tighten, or rewrite text', needsArg: true },
  { cmd: 'remember', arg: '<fact>', desc: 'Save a fact or preference to memory', needsArg: true },
  { cmd: 'routine', arg: '<schedule>', desc: 'Schedule a recurring daily task', needsArg: false },
  { cmd: 'usage', arg: '', desc: 'Show request and token usage across AIs', needsArg: false },
  { cmd: 'compact', arg: '', desc: 'Condense conversation context', needsArg: false },
  { cmd: 'settings', arg: '', desc: 'Open pip settings', needsArg: false },
  { cmd: 'help', arg: '', desc: 'Show all available commands', needsArg: false }
];
function formatSlashHelp() {
  const lines = ['**Commands**, type `/` in the message box to filter:', ''];
  for (const c of SLASH_COMMANDS) lines.push(`- \`/${c.cmd}${c.arg ? ' ' + c.arg : ''}\`, ${c.desc}`);
  return lines.join('\n');
}
let slashMatches = [], slashIndex = 0;
function closeSlashMenu() {
  const menu = $('slashMenu');
  if (menu) { menu.hidden = true; menu.replaceChildren(); }
  slashMatches = []; slashIndex = 0;
}
function getSlashCandidates(val) {
  if (!val.startsWith('/') || val.includes('\n')) return [];
  const after = val.slice(1);
  const spaceIdx = after.indexOf(' ');
  if (spaceIdx !== -1) {
    const head = after.slice(0, spaceIdx).toLowerCase();
    const subQuery = after.slice(spaceIdx + 1).trim().toLowerCase();
    if (head === 'model') {
      const ready = providers.filter((p) => {
        const s = settings?.api?.[p.id] || {};
        return Boolean(s.hasApiKey) || p.keyless || (p.keyOptional && Boolean(s.baseUrl));
      });
      const opts = [
        { cmd: 'model dynamic', display: '/model dynamic', arg: '', desc: 'Smart auto-routing by task difficulty', needsArg: false, fill: '/model dynamic' },
        ...ready.map((p) => ({
          cmd: `model ${p.id}`,
          display: `/model ${p.id}`,
          arg: p.name,
          desc: settings?.api?.[p.id]?.model || p.model || p.tag,
          needsArg: false,
          fill: `/model ${p.id}`
        }))
      ];
      return opts.filter((o) => !subQuery || o.cmd.toLowerCase().includes(subQuery) || o.arg.toLowerCase().includes(subQuery) || o.desc.toLowerCase().includes(subQuery));
    }
    return [];
  }
  const q = after.toLowerCase();
  const starts = SLASH_COMMANDS.filter((c) => c.cmd.startsWith(q));
  const rest = SLASH_COMMANDS.filter((c) => !c.cmd.startsWith(q) && (c.cmd.includes(q) || c.desc.toLowerCase().includes(q)));
  return [...starts, ...rest].map((c) => ({
    ...c,
    display: `/${c.cmd}`,
    fill: c.needsArg || c.cmd === 'model' ? `/${c.cmd} ` : `/${c.cmd}`
  }));
}
function renderSlashMenu() {
  const menu = $('slashMenu');
  if (!menu) return;
  if (!slashMatches.length) { closeSlashMenu(); return; }
  menu.replaceChildren();
  slashMatches.forEach((item, idx) => {
    const btn = document.createElement('button');
    btn.type = 'button';
    btn.className = 'slash-item' + (idx === slashIndex ? ' active' : '');
    btn.setAttribute('role', 'option');
    btn.setAttribute('aria-selected', String(idx === slashIndex));
    const left = document.createElement('span');
    left.className = 'slash-item-left';
    const cmdEl = document.createElement('span');
    cmdEl.className = 'slash-cmd';
    cmdEl.textContent = item.display || `/${item.cmd}`;
    left.appendChild(cmdEl);
    if (item.arg) {
      const argEl = document.createElement('span');
      argEl.className = 'slash-arg';
      argEl.textContent = item.arg;
      left.appendChild(argEl);
    }
    const descEl = document.createElement('span');
    descEl.className = 'slash-desc';
    descEl.textContent = item.desc;
    btn.append(left, descEl);
    btn.onmouseenter = () => {
      slashIndex = idx;
      for (const [i, child] of [...menu.children].entries()) {
        child.classList.toggle('active', i === slashIndex);
        child.setAttribute('aria-selected', String(i === slashIndex));
      }
    };
    btn.onmousedown = (e) => { e.preventDefault(); applySlashItem(item, true); };
    menu.appendChild(btn);
  });
  menu.hidden = false;
  menu.children[slashIndex]?.scrollIntoView({ block: 'nearest' });
}
function updateSlashMenu() {
  const input = $('input');
  if (!input) return;
  const val = input.value;
  if (!val.startsWith('/') || val.includes('\n')) { closeSlashMenu(); return; }
  slashMatches = getSlashCandidates(val);
  if (!slashMatches.length) { closeSlashMenu(); return; }
  if (slashIndex >= slashMatches.length) slashIndex = 0;
  renderSlashMenu();
}
function applySlashItem(item, fromClickOrEnter = false) {
  const input = $('input');
  if (!input || !item) return;
  if (item.needsArg || (item.cmd === 'model' && input.value.trim() !== '/model')) {
    input.value = `/${item.cmd} `;
    autoGrow(input);
    updateComposer();
    input.focus();
    updateSlashMenu();
    return;
  }
  if (!fromClickOrEnter) {
    input.value = item.fill || `/${item.cmd}`;
    autoGrow(input);
    updateComposer();
    input.focus();
    updateSlashMenu();
    return;
  }
  input.value = `/${item.cmd}`;
  closeSlashMenu();
  send();
}
function autoGrow(el) { el.style.height = 'auto'; el.style.height = Math.min(el.scrollHeight, 176) + 'px'; }
async function init() {

  settings = await g.getSettings();
  providers = await g.listProviders().catch(() => []);
  try { await refreshUsage(); } catch (e) { console.error('[pip] usage render failed:', e); }
  if (g.onUsageUpdated) g.onUsageUpdated((u) => { providerUsage = u; svRenderUsage(); if (!$('settingsView').classList.contains('hidden')) svRenderProviders(); });
  if ($('usageResetBtn')) $('usageResetBtn').onclick = async () => { try { providerUsage = await g.resetProviderUsage(); svRenderUsage(); svRenderProviders(); announce('AI usage stats reset'); } catch (e) { announce(e.message, true); } };
  updateModeBadge(); showEmpty(); await renderThreads();
  $('newChat').onclick = () => { if (settingsOpen()) closeSettingsView(); newConversation(); }; $('sendBtn').onclick = () => send(); $('micBtn').onclick = () => toggleListen();
  $('modeBadge').onclick = toggleModeMenu;
  if ($('api_dynamicMode')) $('api_dynamicMode').onchange = async () => {
    try {
      settings = await g.setSettings({ api: { routingMode: $('api_dynamicMode').checked ? 'dynamic' : 'single' } });
      updateModeBadge();
    } catch {}
  };
  $('openSettings').onclick = () => (settingsOpen() ? closeSettingsView() : openSettingsView()); $('settingsBack').onclick = closeSettingsView;
  svBindAutoSave();
  svInitShortcutRecorders();
  $('threadSearch').addEventListener('input', drawThreads);
  $('toggleSidebar').onclick = () => { if (settingsOpen()) { closeSettingsView(); toggleHistory(true); $('threadSearch').focus(); return; } toggleHistory(); };
  $('voiceToggle').onclick = async () => { const enabled = settings.voice.enabled === false; if (!enabled) stopSpeak(); try { settings = await g.setSettings({ voice: { enabled } }); updateVoiceToggle(); } catch (error) { announce(error.message, true); } };
  $('scrollLatest').onclick = () => scrollBottom(true); transcript.addEventListener('scroll', () => { $('scrollLatest').hidden = nearBottom() || transcript.classList.contains('is-empty'); }, { passive: true });
  $('pvFetch').onclick = svFetchModels; $('pvCheck').onclick = svCheckProvider; $('pv_model').addEventListener('input', svMarkChips);
  for (const b of document.querySelectorAll('.sv-nav-btn')) b.onclick = () => svSelectCat(b.dataset.cat);
  if ('speechSynthesis' in window) window.speechSynthesis.onvoiceschanged = svPopulateVoices;
  $('previewVoice').onclick = async () => {
    const mode = $('tts_mode').value;
    if (mode === 'off') return announce('Choose a voice engine above before playing a sample.');
    if (svSaveTimer) { clearTimeout(svSaveTimer); svSaveTimer = null; await svSave({ refreshProviders: false }); }
    const button = $('previewVoice'); button.disabled = true; button.textContent = 'Preparing…';
    try { await speak('Hey, I’m pip. This is my voice. I’m here whenever you need a hand.', true); }
    finally { button.disabled = false; button.textContent = 'Play sample'; }
  };
  const input = $('input'); input.addEventListener('input', () => { composerVersion++; discardCapture(); autoGrow(input); updateComposer(); updateSlashMenu(); });
  input.addEventListener('keydown', (e) => {
    const menu = $('slashMenu');
    if (menu && !menu.hidden && slashMatches.length) {
      if (e.key === 'ArrowDown') { e.preventDefault(); slashIndex = (slashIndex + 1) % slashMatches.length; renderSlashMenu(); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); slashIndex = (slashIndex - 1 + slashMatches.length) % slashMatches.length; renderSlashMenu(); return; }
      if (e.key === 'Tab') { e.preventDefault(); applySlashItem(slashMatches[slashIndex], false); return; }
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); closeSlashMenu(); return; }
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        const chosen = slashMatches[slashIndex];
        const typed = input.value.trim();
        const exactCmd = `/${chosen.cmd}`;
        if (chosen && (chosen.needsArg || (typed !== exactCmd && !typed.includes(' ')))) {
          e.preventDefault();
          applySlashItem(chosen, true);
          return;
        }
      }
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); closeSlashMenu(); if (input.value.trim() || window.Features?.hasAttachments()) send(); }
  });
  document.addEventListener('keydown', (e) => { const mod = e.ctrlKey || e.metaKey; if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); closeSettingsView(); newConversation(); } else if (mod && !e.shiftKey && e.key.toLowerCase() === 'k') { e.preventDefault(); toggleHistory(true); $('threadSearch').focus(); } else if (mod && e.key === ',') { e.preventDefault(); openSettingsView(); } else if (e.key === 'Escape') { if (!$('settingsView').classList.contains('hidden')) closeSettingsView(); else if (listening) stopListen(true); else if (pending) g.cancelChat(currentThreadId); else if (activeThreadJobs().length) { e.preventDefault(); stopActiveThreadJobs(); } else if (voice.isSpeaking()) stopSpeak(); else islandClose(); } });
  document.addEventListener('pointerdown', (e) => {
    if (!e.target.closest('.thread-row')) { document.querySelectorAll('.thread-menu').forEach((menu) => menu.remove()); document.querySelectorAll('.thread-more').forEach((b) => b.setAttribute('aria-expanded', 'false')); }
    if (!e.target.closest('#modePicker')) closeModeMenu();
    if (!e.target.closest('.composer')) closeSlashMenu();
  });
  g.onOpenSettings(openSettingsView); g.onHotkeyToggleListen(toggleListen);
  g.onAskClipboard(({ text }) => { const value = String(text || '').trim(); if (!value) { announce('Clipboard is empty, copy some text first.'); input.focus(); } else send('About this:\n\n' + value.slice(0, 2000) + '\n\nWhat should I know or do with it?'); });
  g.onSettingsChanged((next) => { settings = next; updateModeBadge(); });
  g.onThreadUpdated((payload) => { const tid = payload?.threadId || payload?.id; renderThreads().catch(() => {}); reloadMessages(tid).catch(() => {}); renderJobs().catch(() => {}); });
  g.onJobsSpawned(({ count, task, tasks }) => { const first = task || tasks?.[0]; if (!currentThreadId && first?.threadId) currentThreadId = first.threadId; announce(`${count} background task${count > 1 ? 's' : ''} started`); renderThreads().catch(() => {}); renderJobs().catch(() => {}); });
  g.onJobUpdated?.((task) => { renderJobs().catch(() => {}); const tid = task?.thread_id || task?.threadId; if (tid && tid === currentThreadId) reloadMessages(tid).catch(() => {}); });
  g.onAgentsChanged(() => renderJobs().catch(() => {})); g.onJobDone((payload) => { renderJobs().catch(() => {}); if (payload?.threadId && payload.threadId === currentThreadId) reloadMessages(payload.threadId).catch(() => {}); });
  if (g.onAudioStatus) g.onAudioStatus(updateAudioStatus); if (g.getAudioStatus) g.getAudioStatus().then(updateAudioStatus).catch(() => {});
  await window.Features?.init(); await renderJobs(); updateComposer(); voice.devices(); input.focus();
}
window.PipHome = { g, getSettings: () => settings, getThreadId: () => currentThreadId, getThreads: () => threads, selectThread, send, announce, updateComposer, renderThreads, openSettings: openSettingsView, selectCategory: svSelectCat, updateCatSub: updateSvCatSub, registerCategory: (id, meta) => { SV_META[id] = meta; } };
g.onChatReset?.(({threadId}) => { if (pending?.threadId === threadId) { pending.text = ''; voice.beginTurn(); } });
window.addEventListener('beforeunload', () => { stopSpeak(); discardCapture(); });
const homeInitialized = init().catch((error) => { addMsg('error', 'Could not open conversations: ' + (error.message || 'unknown error') + '. Restart pip to try again.'); });
