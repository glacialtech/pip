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
  box.textContent = (box.textContent === 'pip bootstrapper ready.' ? '' : box.textContent + '\n') + clean;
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
    $('nodeDetail').textContent = 'Connected · can download and update pip from GitHub.';
    setBadge($('nodeBadge'), 'Online', 'ok');
  } else {
    $('nodeDetail').textContent = 'Offline — connect to the internet to install or update pip.';
    setBadge($('nodeBadge'), 'Offline', 'err');
  }

  if (st.python?.ok) {
    $('pythonDetail').textContent = `${st.python.version} · local Whisper STT & Kokoro TTS ready`;
    setBadge($('pythonBadge'), 'Ready', 'ok');
  } else {
    $('pythonDetail').textContent = 'Optional — install Python 3.10+ for local voice servers.';
    setBadge($('pythonBadge'), 'Optional', 'warn');
  }

  if (st.ollama?.ok) {
    $('ollamaDetail').textContent = `${st.ollama.version} · runs only when a local model is selected`;
    setBadge($('ollamaBadge'), 'Ready', 'ok');
  } else {
    $('ollamaDetail').textContent = 'Optional — cloud AI keys work without Ollama.';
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
      setState('ready', `Update available — pip ${st.latest}`, 'ready');
    } else if (st.checked && st.current) {
      $('primaryBtn').textContent = 'Reinstall';
      $('buildDetail').textContent = `${st.installPath} · v${st.current} · up to date`;
      setBadge($('buildBadge'), 'Up to date', 'ok');
      setState('ready', `pip is up to date (v${st.current})`, 'happy');
    } else {
      $('primaryBtn').textContent = 'Update pip';
      $('buildDetail').textContent = `${st.installPath}${st.current ? ' · v' + st.current : ''} · tap Update to reinstall the latest`;
      setBadge($('buildBadge'), 'Installed', 'ok');
      setState('ready', 'pip is installed', 'ready');
    }
  } else {
    $('buildDetail').textContent = 'Not installed yet — click Install pip to download and set up pip.';
    setBadge($('buildBadge'), 'Not installed', 'warn');
    $('primaryBtn').hidden = false;
    $('primaryBtn').textContent = 'Install pip';
    $('launchTopBtn').hidden = true;
    setState('idle', 'Ready to install', 'idle');
  }
}

async function checkEnvironment() {
  if (busy) return;
  setState('working', 'Checking PC…', 'checking');
  try {
    const st = await api.checkStatus();
    renderStatus(st);
  } catch (err) {
    setState('error', 'Status check failed', 'error');
    appendLog('Error checking environment: ' + (err.message || err));
  }
}

async function runBootstrapAction(action, opts = {}) {
  if (busy) return;
  setButtonsDisabled(true);
  $('topStatus').textContent = '';
  $('progressBar').style.width = '6%';
  setBadge($('pctBadge'), 'Running…', 'warn');
  const labelMap = {
    install: 'Installing pip…',
    repair: 'Repairing pip installation…',
    uninstall: 'Uninstalling pip…'
  };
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
      $('topStatus').style.color = '#7ccf93';
      setState('ready', action === 'uninstall' ? 'Uninstalled' : 'All set', 'happy');
      if (res.status) renderStatus(res.status);
    } else {
      setBadge($('pctBadge'), 'Failed', 'err');
      $('stepTitle').textContent = 'Action did not complete';
      $('stepSub').textContent = res?.error || 'Check the log below for details.';
      $('topStatus').textContent = 'Failed';
      $('topStatus').style.color = '#f1a39b';
      appendLog('ERROR: ' + (res?.error || 'unknown error'));
      setState('error', 'Needs attention', 'error');
    }
  } catch (err) {
    setBadge($('pctBadge'), 'Error', 'err');
    $('stepTitle').textContent = 'Error';
    $('stepSub').textContent = err.message || String(err);
    appendLog('ERROR: ' + (err.message || err));
    setState('error', 'Failed', 'error');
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
    await api.launchApp();
  } catch (err) {
    appendLog('Could not launch pip: ' + (err.message || err));
    $('launchTopBtn').disabled = false;
    $('launchTopBtn').textContent = 'Open pip';
  }
};

$('uninstallBtn').onclick = () => {
  if (busy) return;
  $('uninstallModal').hidden = false;
};
$('uninstallCancel').onclick = () => {
  $('uninstallModal').hidden = true;
};
$('uninstallKeep').onclick = () => {
  $('uninstallModal').hidden = true;
  runBootstrapAction('uninstall', { removeData: false });
};
$('uninstallAll').onclick = () => {
  $('uninstallModal').hidden = true;
  runBootstrapAction('uninstall', { removeData: true });
};

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    if (!$('uninstallModal').hidden) {
      $('uninstallModal').hidden = true;
    } else if (!busy) {
      api.close();
    }
  }
});

initMascots();
checkEnvironment();
