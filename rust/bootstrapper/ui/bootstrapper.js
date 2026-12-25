'use strict';
const $ = (id) => document.getElementById(id);
const api = window.pipBootstrap;

const PIX = {
  idle: { expression: 'neutral' },
  checking: { expression: 'curious' },
  working: { anim: true, animation: 'thinking-extra' },
  ready: { expression: 'proud' },
  happy: { expression: 'happy' },
  error: { expression: 'sad' }
};

let busy = false;
let currentStatus = null;
let barPet = null;
let heroPet = null;

function initMascots() {
  if (!window.PixelMascot) return;
  try {
    barPet = window.PixelMascot.mount($('barMascot'), { fitParent: true });
    heroPet = window.PixelMascot.mount($('heroMascot'), { fitParent: true });
  } catch (e) {
    console.error('pixel mascot mount failed', e);
  }
}

function setState(state, text, mascotKey) {
  $('island').dataset.state = state;
  $('stateText').textContent = text;
  const art = PIX[mascotKey || state] || PIX.idle;
  if (barPet) barPet.apply(art);
  if (heroPet) heroPet.apply(art);
}

function setBadge(el, text, kind = '') {
  el.textContent = text;
  el.className = 'badge' + (kind ? ' ' + kind : '');
}

function appendLog(line) {
  if (!line) return;
  const box = $('logBox');
  const clean = String(line).replace(/\r\n/g, '\n').trimEnd();
  if (!clean) return;
  box.textContent = (box.textContent === 'Ready' || box.textContent === 'pip bootstrapper ready.' ? '' : box.textContent + '\n') + clean;
  box.scrollTop = box.scrollHeight;
}

function setButtonsDisabled(disabled) {
  busy = disabled;
  for (const id of ['primaryBtn', 'refreshBtn', 'repairBtn', 'uninstallBtn', 'launchTopBtn']) {
    const el = $(id);
    if (el) el.disabled = disabled;
  }
}

function renderStatus(st) {
  currentStatus = st;

  if (st.online) {
    $('nodeDetail').textContent = 'Connected · downloads and updates pip from GitHub';
    setBadge($('nodeBadge'), 'Online', 'ok');
  } else {
    $('nodeDetail').textContent = 'Offline, connect to the internet to install or update pip';
    setBadge($('nodeBadge'), 'Offline', 'err');
  }

  if (st.python?.ok) {
    $('pythonDetail').textContent = `${st.python.version} · local Whisper STT & Kokoro TTS ready`;
    setBadge($('pythonBadge'), 'Ready', 'ok');
  } else {
    $('pythonDetail').textContent = 'Optional, install Python 3.10+ for local voice servers';
    setBadge($('pythonBadge'), 'Optional', 'warn');
  }

  if (st.ollama?.ok) {
    $('ollamaDetail').textContent = `${st.ollama.version} · runs only when a local model is selected`;
    setBadge($('ollamaBadge'), 'Ready', 'ok');
  } else {
    $('ollamaDetail').textContent = 'Optional, cloud AI keys work without Ollama';
    setBadge($('ollamaBadge'), 'Optional', '');
  }

  $('rustDetail').textContent = st.installDir || 'Default per-user location';
  setBadge($('rustBadge'), st.installed ? 'Installed' : 'Will be created', st.installed ? 'ok' : 'warn');

  if (st.installed) {
    $('launchTopBtn').hidden = false;
    $('primaryBtn').hidden = false;
    if (st.updateAvailable) {
      $('primaryBtn').textContent = 'Update pip';
      $('buildDetail').textContent = `Installed v${st.current} · update to v${st.latest} available`;
      setBadge($('buildBadge'), 'Update ready', 'warn');
      setState('ready', `Update available, pip ${st.latest}`, 'ready');
    } else if (st.checked && st.current) {
      $('primaryBtn').textContent = 'Reinstall';
      $('buildDetail').textContent = `${st.installPath} · v${st.current} · up to date`;
      setBadge($('buildBadge'), 'Up to date', 'ok');
      setState('ready', `pip is up to date (v${st.current})`, 'happy');
    } else {
      $('primaryBtn').textContent = 'Update pip';
      $('buildDetail').textContent = `${st.installPath}${st.current ? ' · v' + st.current : ''} · click Update pip to reinstall the latest`;
      setBadge($('buildBadge'), 'Installed', 'ok');
      setState('ready', 'pip is installed', 'ready');
    }
  } else {
    $('buildDetail').textContent = 'Not installed yet, click Install pip to download and set up pip.';
    setBadge($('buildBadge'), 'Not installed', 'warn');
    $('primaryBtn').hidden = false;
    $('primaryBtn').textContent = 'Install pip';
    $('launchTopBtn').hidden = true;
    setState('idle', 'Ready to install', 'idle');
  }
}

// Error text from the backend may lack end punctuation; add it before appending a next step.
const sentence = (s) => { const t = String(s).trim(); return /[.!?]$/.test(t) ? t : t + '.'; };

const ENV_BADGES = ['nodeBadge', 'pythonBadge', 'ollamaBadge', 'rustBadge', 'buildBadge'];

async function checkEnvironment() {
  if (busy) return;
  setButtonsDisabled(true);
  for (const id of ENV_BADGES) setBadge($(id), 'Checking');
  $('topStatus').textContent = '';
  $('topStatus').removeAttribute('data-tone');
  setState('working', 'Checking PC…', 'checking');
  try {
    const st = await api.checkStatus();
    renderStatus(st);
  } catch (err) {
    const msg = err?.message || String(err);
    for (const id of ENV_BADGES) setBadge($(id), 'Unavailable', 'err');
    setState('error', 'Status check failed', 'error');
    $('buildDetail').textContent = 'Could not check the installation. Click Check status to retry.';
    $('stepTitle').textContent = 'Status check failed';
    $('stepSub').textContent = `Could not read this PC's setup (${msg}). Click Check status to retry.`;
    $('topStatus').textContent = 'Check failed';
    $('topStatus').dataset.tone = 'error';
    appendLog('Error checking environment: ' + sentence(msg) + ' Click Check status to retry.');
  } finally {
    setButtonsDisabled(false);
  }
}

async function runBootstrapAction(action, opts = {}) {
  if (busy) return;
  setButtonsDisabled(true);
  $('topStatus').textContent = '';
  $('topStatus').removeAttribute('data-tone');
  $('progressBar').style.width = '6%';
  setBadge($('pctBadge'), 'Running…', 'warn');
  const labelMap = {
    install: 'Installing pip…',
    repair: 'Repairing pip installation…',
    uninstall: 'Uninstalling pip…'
  };
  const failTitle = { install: 'Install failed', repair: 'Repair failed', uninstall: 'Uninstall failed' }[action] || 'Setup failed';
  $('stepTitle').textContent = labelMap[action] || 'Working…';
  setState('working', labelMap[action] || 'Working…', 'working');

  try {
    const res = await api.runAction(action, opts);
    if (res?.ok) {
      $('progressBar').style.width = '100%';
      setBadge($('pctBadge'), '100%', 'ok');
      $('stepTitle').textContent = res.title || 'Completed';
      $('stepSub').textContent = res.subtitle || 'All steps finished cleanly.';
      $('topStatus').textContent = action === 'uninstall' ? 'Uninstalled' : 'Ready';
      $('topStatus').dataset.tone = 'success';
      setState('ready', action === 'uninstall' ? 'Uninstalled' : 'All set', 'happy');
      if (res.status) renderStatus(res.status);
    } else {
      $('progressBar').style.width = '0%';
      setBadge($('pctBadge'), 'Failed', 'err');
      $('stepTitle').textContent = failTitle;
      $('stepSub').textContent = res?.error
        ? `${sentence(res.error)} Review the log below, then retry or click Repair.`
        : 'The installer stopped without a reason. Check your internet connection, then retry.';
      $('topStatus').textContent = failTitle;
      $('topStatus').dataset.tone = 'error';
      appendLog('ERROR: ' + (res?.error || 'the installer returned no error detail'));
      setState('error', failTitle, 'error');
    }
  } catch (err) {
    const msg = err?.message || String(err);
    $('progressBar').style.width = '0%';
    setBadge($('pctBadge'), 'Failed', 'err');
    $('stepTitle').textContent = failTitle;
    $('stepSub').textContent = `${sentence(msg)} Review the log below, then retry or click Repair.`;
    $('topStatus').textContent = failTitle;
    $('topStatus').dataset.tone = 'error';
    appendLog('ERROR: ' + msg);
    setState('error', failTitle, 'error');
  } finally {
    setButtonsDisabled(false);
  }
}

api.onProgress((ev) => {
  if (typeof ev.percent === 'number') {
    $('progressBar').style.width = `${Math.max(4, Math.min(100, ev.percent))}%`;
    setBadge($('pctBadge'), `${Math.round(ev.percent)}%`, ev.percent >= 100 ? 'ok' : 'warn');
  }
  if (ev.title) $('stepTitle').textContent = ev.title;
  if (ev.subtitle) $('stepSub').textContent = ev.subtitle;
  if (ev.log) appendLog(ev.log);
});

$('minBtn').onclick = () => api.minimize();
$('closeBtn').onclick = () => api.close();
$('refreshBtn').onclick = () => checkEnvironment();
$('primaryBtn').onclick = () => runBootstrapAction('install');
$('repairBtn').onclick = () => runBootstrapAction('repair');
$('launchTopBtn').onclick = async () => {
  $('launchTopBtn').disabled = true;
  $('launchTopBtn').textContent = 'Opening…';
  try {
    const res = await api.launchApp();
    if (res && res.ok === false) throw new Error(res.error || 'pip.exe was not found.');
  } catch (err) {
    const msg = err?.message || String(err);
    appendLog('Could not launch pip: ' + sentence(msg) + ' Click Repair to reinstall pip, then try Open pip again.');
    $('stepTitle').textContent = 'Could not open pip';
    $('stepSub').textContent = `${sentence(msg)} Click Repair to reinstall pip, then try Open pip again.`;
    $('topStatus').textContent = 'Launch failed';
    $('topStatus').dataset.tone = 'error';
    setState('error', 'Launch failed', 'error');
    $('launchTopBtn').disabled = false;
    $('launchTopBtn').textContent = 'Open pip';
  }
};

function openUninstall() {
  $('uninstallModal').hidden = false;
  $('uninstallCancel').focus();
}
// Return focus to the Uninstall button so keyboard users land where they started.
function closeUninstall() {
  $('uninstallModal').hidden = true;
  $('uninstallBtn').focus();
}

$('uninstallBtn').onclick = () => {
  if (busy) return;
  openUninstall();
};
$('uninstallCancel').onclick = closeUninstall;
$('uninstallKeep').onclick = () => {
  closeUninstall();
  runBootstrapAction('uninstall', { removeData: false });
};
$('uninstallAll').onclick = () => {
  closeUninstall();
  runBootstrapAction('uninstall', { removeData: true });
};

document.addEventListener('keydown', (e) => {
  const modal = $('uninstallModal');
  if (e.key === 'Escape') {
    if (!modal.hidden) {
      closeUninstall();
    } else if (!busy) {
      api.close();
    }
    return;
  }
  // Keep Tab inside the dialog while it is open.
  if (e.key === 'Tab' && !modal.hidden) {
    const items = [...modal.querySelectorAll('button:not([disabled])')];
    if (!items.length) return;
    const first = items[0], last = items[items.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
    else if (!modal.contains(document.activeElement)) { e.preventDefault(); first.focus(); }
  }
});

initMascots();
checkEnvironment();
