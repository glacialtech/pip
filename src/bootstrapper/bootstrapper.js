'use strict';
const $ = (id) => document.getElementById(id);
const api = window.pipBootstrap;

const MASCOT_STATE = {
  idle: { expression: 'neutral' },
  checking: { expression: 'curious' },
  working: { anim: true, label: 'working' },
  ready: { expression: 'proud' },
  happy: { expression: 'happy' },
  error: { expression: 'sad' }
};
const barPet = window.PixelMascot?.mount($('barMascot'), { px: 24 });
const heroPet = window.PixelMascot?.mount($('heroMascot'), { px: 38 });

let busy = false;
let currentStatus = null;
let includeOllama = false;
let choiceTouched = false;

function setState(state, text, mascotKey) {
  $('island').dataset.state = state;
  $('stateText').textContent = text;
  const spec = MASCOT_STATE[mascotKey || state] || MASCOT_STATE.idle;
  barPet?.apply(spec);
  heroPet?.apply(spec);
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
  for (const id of ['primaryBtn', 'refreshBtn', 'repairBtn', 'uninstallBtn', 'launchTopBtn', 'optNoOllama', 'optWithOllama']) {
    const el = $(id);
    if (el) el.disabled = disabled;
  }
}

function syncChoiceUI() {
  $('optNoOllama')?.setAttribute('aria-checked', String(!includeOllama));
  $('optWithOllama')?.setAttribute('aria-checked', String(includeOllama));

  const st = currentStatus;
  if (!st) return;

  if (st.ollama?.ok) {
    $('optOllamaDesc').textContent = `${st.ollama.version} is already on this PC — choosing this keeps Ollama enabled in Settings.`;
    setBadge($('optOllamaTag'), 'Detected', 'ok');
  } else {
    $('optOllamaDesc').textContent = 'Downloads and installs Ollama alongside pip so you can run free local models on your PC.';
    setBadge($('optOllamaTag'), 'Local AI', 'ok');
  }

  if (!includeOllama) {
    $('ollamaDetail').textContent = 'Not included — Ollama will be greyed out in Settings (ollama not installed).';
    setBadge($('ollamaBadge'), 'Not included', '');
  } else if (st.ollama?.ok) {
    $('ollamaDetail').textContent = `${st.ollama.version} · included (runs only when enabled in Settings)`;
    setBadge($('ollamaBadge'), 'Included', 'ok');
  } else {
    $('ollamaDetail').textContent = 'Will be downloaded and installed alongside pip.';
    setBadge($('ollamaBadge'), 'Will install', 'warn');
  }

  const v = st.version || {};
  if (st.build?.ok) {
    const upToDate = v.checked && !v.updateAvailable;
    const savedInc = st.ollama?.included;
    const choiceDiffers = savedInc === null ? choiceTouched : savedInc !== includeOllama;
    $('primaryBtn').hidden = upToDate && !choiceDiffers;
    if (upToDate && choiceDiffers) {
      $('primaryBtn').textContent = includeOllama ? 'Add Ollama & Apply' : 'Switch to without Ollama';
    } else {
      $('primaryBtn').textContent = includeOllama ? 'Update pip + Ollama' : 'Update & Build';
    }
  } else {
    $('primaryBtn').hidden = false;
    $('primaryBtn').textContent = includeOllama ? 'Install pip + Ollama' : 'Install pip';
  }
}

function selectOllamaChoice(withOllama) {
  if (busy) return;
  includeOllama = Boolean(withOllama);
  choiceTouched = true;
  syncChoiceUI();
}

function renderStatus(st) {
  currentStatus = st;
  if (!choiceTouched && typeof st.ollama?.included === 'boolean') {
    includeOllama = st.ollama.included;
  }

  if (st.node?.ok) {
    $('nodeDetail').textContent = `${st.node.version} · ${st.node.modules ? 'node_modules installed' : 'packages will be installed'}`;
    setBadge($('nodeBadge'), st.node.modules ? 'Ready' : 'Needs npm install', st.node.modules ? 'ok' : 'warn');
  } else {
    $('nodeDetail').textContent = 'Node.js 20+ was not found on PATH.';
    setBadge($('nodeBadge'), 'Missing', 'err');
  }

  if (st.python?.ok) {
    $('pythonDetail').textContent = `${st.python.version} · local Whisper STT & Kokoro TTS ready`;
    setBadge($('pythonBadge'), 'Ready', 'ok');
  } else {
    $('pythonDetail').textContent = 'Optional — install Python 3.10+ for local voice servers.';
    setBadge($('pythonBadge'), 'Optional', 'warn');
  }

  if (st.rust?.ok) {
    $('rustDetail').textContent = `${st.rust.binary} · low-latency Win32 desktop & hotkey bridge`;
    setBadge($('rustBadge'), 'Ready', 'ok');
  } else {
    $('rustDetail').textContent = 'Will be staged during build.';
    setBadge($('rustBadge'), 'Pending', 'warn');
  }

  const v = st.version || {};
  if (st.build?.ok) {
    $('launchTopBtn').hidden = false;
    const upToDate = v.checked && !v.updateAvailable;
    if (v.updateAvailable) {
      $('buildDetail').textContent = `Installed v${v.current} · update to v${v.latest} available`;
      setBadge($('buildBadge'), 'Update ready', 'warn');
      setState('ready', `Update available — pip ${v.latest}`, 'ready');
    } else if (upToDate) {
      $('buildDetail').textContent = `${st.build.exePath} · v${v.current} · up to date`;
      setBadge($('buildBadge'), 'Up to date', 'ok');
      setState('ready', `pip is up to date (v${v.current})`, 'happy');
    } else {
      // Couldn't reach GitHub to check — keep the button so a rebuild is still possible.
      $('buildDetail').textContent = `${st.build.exePath}${v.current ? ' · v' + v.current : ''} · couldn’t check for updates`;
      setBadge($('buildBadge'), 'Installed', 'ok');
      setState('ready', 'pip is installed', 'ready');
    }
  } else {
    $('buildDetail').textContent = 'Not packaged yet — choose your download option above, then click Install pip.';
    setBadge($('buildBadge'), 'Not built', 'warn');
    $('launchTopBtn').hidden = true;
    setState('idle', 'Choose option to install', 'idle');
  }

  syncChoiceUI();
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
    install: 'Installing & building pip…',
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
      choiceTouched = false;
      if (res.status) renderStatus(res.status);
    } else {
      setBadge($('pctBadge'), 'Failed', 'err');
      $('stepTitle').textContent = 'Action did not complete';
      $('stepSub').textContent = res?.error || 'Check the log below for details.';
      $('topStatus').textContent = 'Failed';
      $('topStatus').style.color = '#f1a39b';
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
$('optNoOllama').onclick = () => selectOllamaChoice(false);
$('optWithOllama').onclick = () => selectOllamaChoice(true);
$('primaryBtn').onclick = () => runBootstrapAction('install', { includeOllama });
$('repairBtn').onclick = () => runBootstrapAction('repair', { includeOllama });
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

checkEnvironment();
