'use strict';

(() => {
  const g = window.pip;
  const $ = (id) => document.getElementById(id);

  let toastT = 0;
  function toast(msg, err) {
    const el = $('toast'); if (!el) return;
    el.textContent = msg; el.classList.toggle('error', Boolean(err)); el.hidden = false;
    clearTimeout(toastT); toastT = setTimeout(() => { el.hidden = true; }, err ? 6000 : 2200);
  }

  const EXPR = ['neutral', 'happy', 'curious', 'proud', 'love', 'wink', 'surprised', 'focused', 'sleepy', 'sad', 'angry'];
  const STATES = ['idle', 'listening', 'thinking', 'speaking', 'working', 'alert', 'needs', 'notify', 'sleep'];
  const SOUNDS = ['listen', 'agentStart', 'agentDone', 'needsYou', 'tap', 'drop', 'undock', 'sketch'];
  const QUICK = ['status', 'errors', 'fg', 'apps', 'integrations', 'spotify', 'config api', 'help'];

  let mascot = null, inited = false;

  function chip(label, onClick) {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'btn small'; b.textContent = label; b.onclick = onClick;
    return b;
  }

  async function copyText(text) {
    try { await navigator.clipboard.writeText(text); return true; }
    catch {
      // WebView2 can refuse the async clipboard when the island isn't focused; fall back.
      const ta = document.createElement('textarea'); ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
      document.body.appendChild(ta); ta.select();
      let ok = false; try { ok = document.execCommand('copy'); } catch {}
      ta.remove(); return ok;
    }
  }

  function init() {
    if (inited || !$('devExpr')) return; inited = true;

    $('devReplayTour')?.addEventListener('click', () => {
      if (!window.PipTour) return toast('Tour unavailable', true);
      $('settingsBack')?.click();
      setTimeout(() => window.PipTour.start({}), 180);
    });
    $('devResetTour')?.addEventListener('click', async () => {
      try { await g?.setSettings?.({ onboardingDone: false }); toast('Tour will show on next launch.'); }
      catch { toast('Could not update settings.', true); }
    });

    const img = $('devMascot');
    if (img && window.PixelMascot) mascot = window.PixelMascot.mount(img, { px: 64 });
    else if (img && window.Mascot) img.src = window.Mascot.STATE.idle.src;
    const exprWrap = $('devExpr');
    if (exprWrap) EXPR.forEach((e) => exprWrap.appendChild(chip(e, () => {
      mascot?.setExpression(e);
      const n = $('devMascotName'); if (n) n.textContent = e;
    })));

    const stWrap = $('devStates');
    if (stWrap) STATES.forEach((s) => stWrap.appendChild(chip(s, () => {
      try { g?.setState?.(s); } catch {  }
      try { if (mascot && window.Mascot) mascot.apply(window.Mascot.forState(s)); } catch {  }
    })));

    const sWrap = $('devSounds');
    if (sWrap) SOUNDS.forEach((k) => sWrap.appendChild(chip(k, () => {
      if (!window.PipEarcons || !window.PipEarcons.play(k)) toast('Sounds are off or unavailable.', true);
    })));

    $('devSpeak')?.addEventListener('click', async () => {
      try { await g?.speak?.("Hi, I'm Pip. This is a voice test."); toast('Speaking…'); }
      catch { toast('Voice test failed.', true); }
    });

    renderDiag();
    $('devCopyDiag')?.addEventListener('click', async () => {
      toast((await copyText(await diagText())) ? 'Diagnostics copied.' : 'Copy failed.', false);
    });
    // A bare location.reload() left the island closed while the backend still thought it was
    // open, so nothing came back. The backend reloads every window and reopens this page.
    const reload = async (scope) => {
      try { await g.devReloadUi({ scope, reopen: 'developer' }); }
      catch { location.reload(); }
    };
    $('devReload')?.addEventListener('click', () => reload('all'));
    $('devReloadHome')?.addEventListener('click', () => reload('home'));
    $('devExportLogs')?.addEventListener('click', async () => {
      try {
        const r = await g.devExportLogs();
        toast('Saved ' + String(r?.path || '').split(/[\\/]/).pop() + ' to Downloads');
        if (r?.path) g.devOpen?.({ reveal: r.path }).catch(() => {});
      } catch (e) { toast('Export failed: ' + (e?.message || e), true); }
    });
    $('devOpenData')?.addEventListener('click', () => g.devOpen?.({}).catch((e) => toast(String(e?.message || e), true)));

    initTerminal();
  }

  // ── Debug terminal ────────────────────────────────────────────────
  const term = { last: 0, timer: 0, history: [], hIdx: -1, max: 1500 };

  function termVisible() {
    const sv = $('settingsView');
    return sv && !sv.classList.contains('hidden') && sv.dataset.activeCat === 'developer' && !document.hidden;
  }

  function termAppend(text, cls) {
    const out = $('devTermOut'); if (!out) return;
    const follow = $('devTermFollow')?.checked !== false;
    const row = document.createElement('div');
    row.className = 'dev-term-line' + (cls ? ' ' + cls : '');
    row.textContent = text;
    out.appendChild(row);
    while (out.childElementCount > term.max) out.firstElementChild.remove();
    if (follow) out.scrollTop = out.scrollHeight;
  }

  function fmtTime(ts) {
    const d = new Date(ts);
    return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, '0')).join(':');
  }

  async function pollLogs(force) {
    if (!force && !termVisible()) return;
    try {
      const r = await g.devLogs({ since: term.last, errorsOnly: Boolean($('devTermErrors')?.checked), limit: 400 });
      for (const l of r?.lines || []) {
        if (l.source === 'terminal' && String(l.msg).startsWith('> ')) continue; // already echoed locally
        termAppend(`${fmtTime(l.ts)} ${String(l.level).padEnd(5)} [${l.source}] ${l.msg}`, 'lvl-' + l.level);
      }
      term.last = Math.max(term.last, Number(r?.last) || 0);
      $('devTermDot')?.classList.toggle('live', true);
    } catch {
      $('devTermDot')?.classList.toggle('live', false);
    }
  }

  async function runCommand(line) {
    const cmd = line.trim(); if (!cmd) return;
    term.history = [cmd, ...term.history.filter((h) => h !== cmd)].slice(0, 50);
    term.hIdx = -1;
    termAppend('pip> ' + cmd, 'cmd');
    if (cmd === 'clear' || cmd === 'cls') { $('devTermOut').replaceChildren(); return; }
    const input = $('devTermInput'); if (input) input.disabled = true;
    try {
      const r = await g.devExec(cmd);
      termAppend(String(r?.out ?? ''), r?.ok === false ? 'lvl-error out' : 'out');
      if (/^(status|diag)$/.test(cmd)) renderDiag();
    } catch (e) {
      termAppend(String(e?.message || e), 'lvl-error out');
    } finally {
      if (input) { input.disabled = false; input.focus(); }
      pollLogs(true);
    }
  }

  function initTerminal() {
    const form = $('devTermForm'), input = $('devTermInput');
    if (!form || !input) return;
    termAppend('pip debug terminal — type help. Live logs from every pip window stream in below.', 'dim');
    form.addEventListener('submit', (e) => { e.preventDefault(); const v = input.value; input.value = ''; runCommand(v); });
    input.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
        if (!term.history.length) return;
        e.preventDefault();
        term.hIdx = Math.max(-1, Math.min(term.history.length - 1, term.hIdx + (e.key === 'ArrowUp' ? 1 : -1)));
        input.value = term.hIdx < 0 ? '' : term.history[term.hIdx];
      } else if (e.key === 'l' && e.ctrlKey) {
        e.preventDefault(); $('devTermOut').replaceChildren();
      } else if (e.key === 'Escape') {
        e.stopPropagation(); input.blur();
      }
    });
    $('devTermClear')?.addEventListener('click', () => $('devTermOut').replaceChildren());
    $('devTermCopy')?.addEventListener('click', async () => {
      const text = [...$('devTermOut').children].map((n) => n.textContent).join('\n');
      toast((await copyText(text)) ? 'Terminal copied.' : 'Copy failed.');
    });
    $('devTermErrors')?.addEventListener('change', () => { $('devTermOut').replaceChildren(); term.last = 0; pollLogs(true); });
    const quick = $('devTermQuick');
    if (quick) QUICK.forEach((q) => quick.appendChild(chip(q, () => runCommand(q))));
    term.timer = setInterval(() => pollLogs(false), 1000);
    document.addEventListener('visibilitychange', () => pollLogs(false));
  }

  // ── Diagnostics ───────────────────────────────────────────────────
  function versions() {
    const ua = navigator.userAgent;
    const pick = (re) => (ua.match(re) || [])[1] || '?';
    return { runtime: window.__TAURI__ ? 'Tauri 2 (Rust)' : 'WebView', chrome: pick(/(?:Edg|Chrome)\/([\d.]+)/) };
  }

  async function renderDiag() {
    const el = $('devDiag'); if (!el) return;
    const v = versions();
    let s = null;
    try { s = await g?.devSnapshot?.(); } catch {}
    const rows = [];
    if (s) {
      rows.push(['pip', `${s.version} · ${s.build}`]);
      rows.push(['Uptime', `${s.uptime} · pid ${s.pid}${s.memoryMb != null ? ` · ${s.memoryMb} MB RAM` : ''}`]);
      rows.push(['State', `${s.state}${s.islandOpen ? ' · island open' : ''}${s.controlOn ? ' · PC control on' : ''}`]);
      rows.push(['Model', `${s.provider}${s.model ? ' · ' + s.model : ''}`]);
      rows.push(['Voice', `listen: ${s.stt ?? 'default'} · speak: ${s.tts ?? 'default'}`]);
      const hk = s.hotkeys || {};
      rows.push(['Hotkeys', [hk.talk && `talk ${hk.talk}`, hk.dictation && `dictate ${hk.dictation}`, hk.clipboard && `copy ${hk.clipboard}`].filter(Boolean).join(' · ') || 'none set']);
      rows.push(['Integrations', (s.integrations || []).length ? s.integrations.join(', ') : 'none connected']);
      rows.push(['Spotify', s.spotify?.connected ? `connected (${s.spotify.mode || '?'})` : 'not connected']);
      rows.push(['Windows', Object.entries(s.windows || {}).map(([k, val]) => `${k} ${val}`).join(' · ')]);
      rows.push(['Logs', `${s.logs?.lines ?? 0} lines · ${s.logs?.warnings ?? 0} warnings · ${s.logs?.errors ?? 0} errors`]);
      rows.push(['Data folder', s.dataDir]);
    }
    rows.push(['WebView2', v.chrome]);
    rows.push(['Screen', `${screen.width}×${screen.height} @ ${window.devicePixelRatio}x`]);
    rows.push(['Language', navigator.language]);
    el.replaceChildren();
    rows.forEach(([k, val]) => {
      const r = document.createElement('div'); r.className = 'dev-diag-row';
      const b = document.createElement('b'); b.textContent = k;
      const sp = document.createElement('span'); sp.textContent = String(val ?? '');
      if (k === 'Logs' && s?.logs?.errors) sp.classList.add('bad');
      r.append(b, sp); el.appendChild(r);
    });
  }

  async function diagText() {
    const v = versions();
    let st = '', snap = '';
    try { const s = await g?.getSettings?.(); if (s) st = redact(s); } catch {  }
    try { snap = JSON.stringify(await g?.devSnapshot?.(), null, 2); } catch {  }
    let errs = '';
    try { errs = (await g.devExec('errors'))?.out || ''; } catch {  }
    return [
      'pip diagnostics',
      `${v.runtime} · WebView2 ${v.chrome}`,
      `${screen.width}x${screen.height}@${window.devicePixelRatio}x · ${navigator.language}`,
      `UA ${navigator.userAgent}`,
      '',
      'Snapshot:', snap,
      '',
      'Recent warnings/errors:', errs,
      '',
      'Settings (secrets removed):', st
    ].join('\n');
  }

  function redact(obj) {
    const SECRET = /key|token|pass|secret|authorization|cookie|refresh|verifier|bundle/i;
    const walk = (o) => {
      if (!o || typeof o !== 'object') return o;
      if (Array.isArray(o)) return o.map(walk);
      const out = {};
      for (const [k, val] of Object.entries(o)) out[k] = SECRET.test(k) && !/hotkey$/i.test(k) ? (val ? '«redacted»' : val) : walk(val);
      return out;
    };
    try { return JSON.stringify(walk(obj), null, 2); } catch { return '{}'; }
  }

  // Refresh the snapshot whenever the Developer page is opened.
  const obs = new MutationObserver(() => { if (termVisible()) { renderDiag(); pollLogs(true); } });
  const sv = $('settingsView');
  if (sv) obs.observe(sv, { attributes: true, attributeFilter: ['data-active-cat', 'class'] });

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
