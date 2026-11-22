// Pip — main process entry.
'use strict';
global.__PIP_MAIN_LOADED = true;
const { app, globalShortcut, BrowserWindow, screen, session, clipboard, desktopCapturer, ipcMain } = require('electron');
const fs = require('fs');
const path = require('path');
const { ConfigStore } = require('./store');
const { Database } = require('./db');
const { AgentManager } = require('./agents');
const { AgentRunner } = require('./agent-runner');
const sysinfo = require('./sysinfo');
const W = require('./windows');
const ipc = require('./ipc');
const { AudioServices, setAudioServices } = require('./audio-services');
const { MemoryService } = require('./memory');
const { ScreenContext } = require('./screen-context');
const { Attachments } = require('./attachments');
const { BrowserBridge, BROWSER_PROMPT } = require('./browser-bridge');
const { Integrations } = require('./integrations');
const { Execution } = require('./execution');
const { Guidance } = require('./guidance');
const { RoutineScheduler } = require('./routines');
const { VoiceInput } = require('./voice-input');
const { registerFeatures } = require('./feature-ipc');
const vision = require('./vision');
const { CaptureProtection } = require('./capture-protection');
const { createOllamaManager } = require('./ollama');
const { FullscreenGuard, registerPresence } = require('./presence');
const { SkillRegistry } = require('./skills');
const { AgentWorkspaces } = require('./workspaces');
const { NotchEventManager } = require('./notch-events');

// GPU compositing keeps the transparent overlays (notch, island, cursor companion)
// cheap — in software every frame of a full-screen transparent window is pushed
// through the CPU. If the GPU process ever crashes, remember it and fall back to
// software rendering from the next launch on.
const GPU_FALLBACK = path.join(app.getPath('userData'), 'gpu-fallback');
if (process.env.PIP_NO_GPU || fs.existsSync(GPU_FALLBACK)) app.disableHardwareAcceleration();

// Idle CPU & RAM optimizations: aggressive trimming, capped renderer heaps, no background telemetry
app.commandLine.appendSwitch('js-flags', '--max-old-space-size=128');
app.commandLine.appendSwitch('enable-features', 'TrimOnMemoryPressure');
app.commandLine.appendSwitch('disable-domain-reliability');
app.commandLine.appendSwitch('disable-component-update');
app.commandLine.appendSwitch('disable-background-networking');
app.commandLine.appendSwitch('disable-breakpad');
app.commandLine.appendSwitch('disable-sync');
app.on('child-process-gone', (_e, d) => {
  if (d.type === 'GPU' && ['crashed', 'oom', 'launch-failed', 'abnormal-exit', 'integrity-failure'].includes(d.reason)) {
    try { fs.writeFileSync(GPU_FALLBACK, `${new Date().toISOString()} ${d.reason} ${d.exitCode}\n`); } catch { /* best effort */ }
    console.error('[pip] GPU process gone (' + d.reason + '); software rendering from next launch');
  }
});

let config = null, db = null, agents = null;
const win = { home: null, notch: null, companion: null, canvas: null };
const captureProtection = new CaptureProtection({
  windows: () => [win.notch, win.home, win.companion, win.canvas],
  preferred: () => Boolean(config && config.raw().awareness?.hideFromCapture !== false && config.raw().overlay?.showInScreenRecordings !== true)
});
const ollama = createOllamaManager(() => config?.raw());
let state = { state: 'idle', detail: null };
let cursorTimer = null;
let clearCursorListeners = null;
let refreshIslandPointer = null;
let audioServices = null;
const svc = {}; // runner, routines, browser, integrations, guidance, voiceInput, fullscreen, presence
// Where the Python voice helpers live. In development that's the project folder; in the
// packaged app the scripts ship read-only inside resources/, so they're copied to a
// writable folder where setup can create the Python environment and download models.
function runtimeRoot() {
  if (!app.isPackaged) return path.resolve(__dirname, '../..');
  const src = path.join(process.resourcesPath, 'runtime'), dst = path.join(app.getPath('userData'), 'runtime');
  try {
    const srcStamp = path.join(src, '.stamp'), dstStamp = path.join(dst, '.stamp');
    const want = fs.existsSync(srcStamp) ? fs.readFileSync(srcStamp, 'utf8').trim() : '';
    const have = fs.existsSync(dstStamp) ? fs.readFileSync(dstStamp, 'utf8').trim() : '';
    if (!want || want !== have || !fs.existsSync(path.join(dst, 'scripts'))) {
      fs.cpSync(src, dst, { recursive: true, force: true });
    }
  } catch (err) { console.error('[pip] runtime copy failed:', err.message); }
  return dst;
}
const extensionDir = () => app.isPackaged ? path.join(process.resourcesPath, 'browser-extension') : path.resolve(__dirname, '../../browser-extension');
const ipcCtx = {}; // filled by ipc.register (abortChats)
// The control border: a glowing screen edge + chip while Pip drives the mouse and
// keyboard. Chat turns end it explicitly; background tasks keep it alive per action.
let controlOn = false, controlTimer = null, controlTask = null;
function control(on, label = '', { hold = 20000, taskId = null, color = '', blobColor = '', agentName = '', providerName = '' } = {}) {
  clearTimeout(controlTimer);
  if (on) {
    controlOn = true; controlTask = taskId;
    let taskD = null;
    if (taskId && svc.runner) {
      try { taskD = svc.runner.get(taskId)?.details || null; } catch { /* ignore */ }
    }
    const payload = {
      on: true,
      label,
      taskId,
      color: color || taskD?.color || '',
      blobColor: blobColor || taskD?.blobColor || '',
      agentName: agentName || taskD?.name || '',
      providerName: providerName || taskD?.activeProviderName || taskD?.providerName || ''
    };
    if (win.companion && !win.companion.isDestroyed()) {
      try { win.companion.moveTop(); } catch { /* ignore */ }
    }
    if (win.notch && !win.notch.isDestroyed() && win.notch.isVisible()) {
      try { win.notch.moveTop(); } catch { /* ignore */ }
    }
    sendTo('companion', 'control:state', payload);
    controlTimer = setTimeout(() => control(false), hold); // never leave it stuck on
  } else if (controlOn) { controlOn = false; controlTask = null; sendTo('companion', 'control:state', { on: false }); }
}
// Esc while the border is up stops whatever is driving the PC.
function stopControl() {
  if (!controlOn) return;
  ipcCtx.abortChats?.();
  if (controlTask) { try { svc.runner?.pause(controlTask); } catch { /* already done */ } }
  control(false);
}

function broadcast(channel, payload) {
  for (const w of BrowserWindow.getAllWindows()) if (!w.isDestroyed()) w.webContents.send(channel, payload);
}
function sendTo(name, channel, payload) {
  let w = win[name];
  if (name === 'companion' && !w && (
    channel === 'draw:commands' || channel === 'bubble:start' || channel === 'bubble:done'
    || (channel === 'agent:step' && !payload?.done) || (channel === 'control:state' && payload?.on)
  )) w = ensureCompanion();
  if (!w || w.isDestroyed()) return;
  const send = () => { if (!w.isDestroyed()) w.webContents.send(channel, payload); };
  if (name === 'home' && !w._pipReady) {
    if (channel !== 'cursor:pos') w._pipOnReady.push(send);
  } else if (name === 'companion' && w.webContents.isLoadingMainFrame()) w.webContents.once('did-finish-load', send);
  else send();
}
function ensureCompanion() {
  if (!config.raw().companion?.enabled) return null;
  if (win.companion && !win.companion.isDestroyed()) return win.companion;
  const w = win.companion = W.createCompanionWindow();
  w.setContentProtection(captureProtection.active());
  w.once('closed', () => { if (win.companion === w) win.companion = null; });
  w.once('ready-to-show', () => {
    if (svc.fullscreen?.active) w.hide();
    refreshIslandPointer?.();
  });
  return w;
}
// Two separate drawing surfaces:
//  - drawDesktop: arrows/boxes over the REAL screen on the click-through companion
//    overlay; the mascot glides to each mark. For pointing at on-screen things.
//  - drawBoard: a diagram on the white whiteboard window, which shows itself while
//    drawing and hides when the sketch has faded (board:idle). For explanations.
function drawDesktop(commands) {
  if (!Array.isArray(commands) || !commands.length) return;
  if (islandOpen) sendTo('home', 'island:blurred');
  const dsp = screen.getDisplayNearestPoint(screen.getCursorScreenPoint());
  ensureCompanion();
  if (win.companion && !win.companion.isDestroyed()) {
    try {
      if (dsp && dsp.bounds) {
        win.companion.setBounds(dsp.bounds);
        win.companion._displayBounds = dsp.bounds;
      }
      win.companion.moveTop();
    } catch { /* ignore */ }
  }
  if (win.notch && !win.notch.isDestroyed() && win.notch.isVisible()) {
    try { win.notch.moveTop(); } catch { /* ignore */ }
  }
  sendTo('companion', 'draw:commands', { commands });
}
function ensureCanvas() {
  if (!win.canvas || win.canvas.isDestroyed()) {
    win.canvas = W.createCanvasWindow();
  }
  return win.canvas;
}

function drawBoard(commands) {
  if (!Array.isArray(commands) || !commands.length) return;
  const w = ensureCanvas();
  const send = () => {
    if (!w.isDestroyed()) {
      if (!w.isVisible()) w.showInactive();
      w.webContents.send('draw:commands', { commands });
    }
  };
  if (w.webContents.isLoading()) {
    w.webContents.once('did-finish-load', send);
  } else {
    send();
  }
}
ipcMain.handle('board:idle', () => {
  if (win.canvas && !win.canvas.isDestroyed()) {
    win.canvas.destroy();
    win.canvas = null;
  }
});
function setState(next, detail = null) {
  if (!['idle', 'listening', 'thinking', 'speaking'].includes(next)) return state;
  state = { state: next, detail };
  if (next !== 'idle') ensureCompanion();
  broadcast('state:changed', state);
  if (next === 'idle' && !islandOpen && win.home && !win.home.isDestroyed()) {
    win.home.webContents.setBackgroundThrottling(true);
  }
  return state;
}
// The conversations window lives hidden in the background (it owns the mic, voice
// and chat turn) and only appears when you ask for it from the notch.
let quitting = false, islandOpen = false;
function ensureHome() {
  if (win.home && !win.home.isDestroyed()) return win.home;
  win.home = W.createHomeWindow();
  win.home._pipOnReady = [];
  win.home.on('close', (e) => { if (!quitting) { e.preventDefault(); collapseIsland(); } });
  win.home.on('blur', onIslandBlur);
  if (config) win.home.setContentProtection(captureProtection.active());
  win.home.on('closed', () => { win.home = null; if (!quitting) app.quit(); });
  return win.home;
}
// First launch: show the home window full-screen and run the walkthrough before
// anything else. The page builds its own mock of the notch, so no island opens.
function startOnboarding() {
  const home = ensureHome();
  const run = () => {
    home.webContents.setBackgroundThrottling(false);
    // Open the real island (it unfolds from the notch), then run the walkthrough
    // over it — the page reveals and rings the island's own controls.
    islandOpen = true; islandOpenedAt = Date.now();
    home.setIgnoreMouseEvents(false);
    home.show(); home.moveTop(); home.focus();
    sendTo('home', 'island:open', { from: 'pill' });
    sendTo('home', 'onboarding:start');
    refreshIslandPointer?.();
  };
  if (home._pipReady) run(); else home._pipOnReady.push(run);
}
// The notch grows into the conversations island: hide the pill, show the island
// starting at the notch's size, and let the page animate it open.
function focusHome() {
  captureAmbient('open'); // "every message" mode: remember what you were looking at
  const home = ensureHome();
  const open = () => {
    home.webContents.setBackgroundThrottling(false);
    const notchUp = win.notch && !win.notch.isDestroyed() && win.notch.isVisible();
    sendTo('home', 'island:open', { from: notchUp ? 'panel' : 'pill' });
    if (notchUp) { win.notch.hide(); sendTo('notch', 'notch:reset'); }
    islandOpen = true; islandOpenedAt = Date.now();
    home.setIgnoreMouseEvents(false);
    home.show(); home.moveTop(); home.focus();
    refreshIslandPointer?.();
  };
  if (home._pipReady) open(); else home._pipOnReady.push(open);
}
// Fold on click-away — but only when focus really left Pip (not when it moved
// between our own windows) and not during the opening handoff.
let islandOpenedAt = 0;
function onIslandBlur() {
  setTimeout(() => {
    if (!islandOpen || Date.now() - islandOpenedAt < 700) return;
    if (win.home && !win.home.isDestroyed() && win.home.isFocused()) return;
    if (BrowserWindow.getFocusedWindow()) return; // another Pip window
    sendTo('home', 'island:blurred');
  }, 180);
}
// Ask the page to fold back into the pill; it calls islandDone() when the animation ends.
function collapseIsland() { if (islandOpen) sendTo('home', 'island:close'); }
function prepareNotchHandoff() {
  if (win.notch && !win.notch.isDestroyed() && !svc.fullscreen?.active) {
    sendTo('notch', 'notch:suppress-hover', { duration: 500, untilLeave: true });
    win.notch.showInactive();
    if (win.home?.isVisible()) win.home.moveTop();
  }
}
function islandDone() {
  islandOpen = false;
  if (!win.notch?.isVisible()) prepareNotchHandoff();
  if (win.home && !win.home.isDestroyed()) {
    win.home.setIgnoreMouseEvents(false);
    win.home.hide();
    if (state.state === 'idle') win.home.webContents.setBackgroundThrottling(true);
  }
}
// Talk / ask without opening the window: replies come through the cursor bubble.
function talk() {
  require('./llm').warmConnections(config.raw());
  captureAmbient('voice');
  const home = ensureHome();
  home.webContents.setBackgroundThrottling(false);
  sendTo('home', 'hotkey:toggle-listen');
}
function askClipboard() {
  const text = (clipboard.readText() || '').trim();
  if (!config.raw().companion?.enabled) focusHome(); else ensureHome();
  sendTo('home', 'hotkey:ask-clipboard', { text });
}
// Settings now live inside the home window as a panel — focus home and show it.
function openSettings() {
  focusHome();
  sendTo('home', 'ui:openSettings');
}
function setNotchInteractive(on) {
  if (win.notch && !win.notch.isDestroyed()) {
    win.notch.setIgnoreMouseEvents(!on);
    if (!on && win.notch.isFocused()) {
      try { win.notch.blur(); } catch { /* ignore */ }
    }
  }
}

// Grab a screenshot of the primary display as a JPEG data URL (downscaled) so the
// model can actually see the screen. A short capture-protection lease excludes all
// Pip windows without hiding them or disturbing focus, so control never blinks.
function applyCaptureProtection() { captureProtection.apply(); }
async function captureScreen() {
  const dsp = screen.getDisplayNearestPoint(screen.getCursorScreenPoint());
  const { width, height } = dsp.size;
  const scale = Math.min(1, 1280 / Math.max(1, width));
  const release = captureProtection.acquire();
  try {
    const sources = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: { width: Math.round(width * scale), height: Math.round(height * scale) } });
    const src = sources.find((s) => s.display_id === String(dsp.id)) || sources[0];
    // JPEG keeps each frame ~100 KB: quick to send and cheap in tokens.
    return src ? 'data:image/jpeg;base64,' + src.thumbnail.toJPEG(78).toString('base64') : null;
  } catch (err) { console.error('[pip] screen capture failed:', err.message); return null; }
  finally { release(); }
}

// Ambient screen awareness — how Clicky does it: no continuous recording; one frame
// is grabbed the moment you start talking (or open Conversations) and travels with
// your words, together with the front app and where your mouse is.
let ambient = null;
// Whisper vocabulary hint: open apps first, then installed Start-menu apps, so app
// names transcribe correctly ("CLion", not "Sea Lion"). Refreshed in the background.
let installedApps = [], openApps = [], vocabAt = 0;
function refreshVocabulary() {
  if (process.platform !== 'win32') return;
  vocabAt = Date.now();
  try {
    const nativeBridge = require('./native-bridge');
    if (nativeBridge.isAvailable()) {
      nativeBridge.request('vocab', {}, 2500).then((res) => {
        if (res && Array.isArray(res.installedApps) && res.installedApps.length) installedApps = res.installedApps;
        if (res && Array.isArray(res.openApps)) openApps = res.openApps;
      }).catch(() => {});
      return;
    }
  } catch {}
  const run = (cmd, cb) => require('child_process').execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', cmd], { windowsHide: true, timeout: 15000, maxBuffer: 1 << 20 }, (e, out) => { if (!e) cb(String(out).split(/\r?\n/).map((s) => s.trim()).filter(Boolean)); });
  if (!installedApps.length) run('Get-StartApps | ForEach-Object { $_.Name }', (names) => { installedApps = [...new Set(names.filter((n) => n.length <= 32 && !/uninstall|readme|help|documentation|release notes|website/i.test(n)))]; });
  run('Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { $_.ProcessName }', (names) => { openApps = [...new Set(names.filter((n) => !/^(explorer|ApplicationFrameHost|TextInputHost|SystemSettings|Pip|electron)$/i.test(n)))]; });
}
function vocabulary() {
  if (Date.now() - vocabAt > 60000) refreshVocabulary();
  // Installed apps that match an open process (clion64 -> "CLion 2025.2") lead the list.
  const keys = openApps.map((p) => p.toLowerCase().replace(/\d+$/, '')).filter((k) => k.length > 2);
  const matched = installedApps.filter((n) => keys.some((k) => n.toLowerCase().replace(/\s+/g, '').includes(k)));
  const names = [...new Set([...matched, ...openApps, ...installedApps])];
  let text = 'Pip.'; for (const n of names) { if (text.length + n.length > 700) break; text += ' ' + n + ','; }
  return text.replace(/,$/, '.');
}
async function captureAmbient(trigger, force = false) {
  const mode = config.raw().awareness?.mode || 'voice';
  if (!force && (mode === 'off' || (mode === 'voice' && trigger === 'open'))) return;
  if (!force && ambient && Date.now() - ambient.at < 1500) return; // talk + hotkey can fire together
  const at = Date.now(), p = screen.getCursorScreenPoint(), d = screen.getDisplayNearestPoint(p).bounds;
  const [shot, front] = await Promise.all([captureScreen(), svc.voiceInput?.foreground().catch(() => null)]);
  if (!shot) return;
  const r = (v) => Math.round(Math.max(0, Math.min(1, v)) * 100) / 100;
  ambient = { shot, at, trigger, front, cursor: { x: r((p.x - d.x) / d.width), y: r((p.y - d.y) / d.height) } };
}
// One frame serves one turn: voice frames stay fresh for a minute; typed messages
// (in "every message" mode) reuse the frame from opening Conversations, or take one.
async function takeAmbient(trigger, force = false) {
  const mode = config.raw().awareness?.mode || 'voice';
  if (!force && (mode === 'off' || (mode === 'voice' && trigger !== 'voice'))) return null;
  const maxAge = trigger === 'voice' ? 60000 : 5 * 60000;
  if (force || !ambient || ambient.used || Date.now() - ambient.at > maxAge) {
    ambient = null;
    await captureAmbient(trigger === 'voice' ? 'voice' : 'message', force);
  }
  if (!ambient) return null;
  ambient.used = true;
  return ambient;
}

function startCursorLoop() {
  clearInterval(cursorTimer); clearTimeout(cursorTimer); cursorTimer = null;
  clearCursorListeners?.();
  let lx = NaN, ly = NaN, nearNotch = false, lastMove = 0;
  let companionDisplayId = screen.getPrimaryDisplay().id;
  let companionBounds = screen.getPrimaryDisplay().bounds;
  let cachedNotchBounds = win.notch && !win.notch.isDestroyed() ? win.notch.getBounds() : null;
  let multiDisplays = screen.getAllDisplays().length > 1;
  let shakeAnchor = null, shakeDirection = 0, shakeFlips = [];
  const checkDockedShake = (x, now) => {
    const cfg = config.raw();
    if (!win.notch || !cfg.companion?.enabled || cfg.companion.shakeToDetach === false || svc.fullscreen?.active) return;
    if (shakeAnchor === null) { shakeAnchor = x; return; }
    const delta = x - shakeAnchor;
    if (Math.abs(delta) < 24) return;
    shakeAnchor = x;
    const direction = Math.sign(delta);
    if (shakeDirection && direction !== shakeDirection) {
      shakeFlips = shakeFlips.filter((at) => now - at < 460);
      shakeFlips.push(now);
      if (shakeFlips.length >= 4) {
        shakeFlips = [];
        ensureCompanion();
        sendTo('notch', 'notch:docked', { docked: false });
      }
    }
    shakeDirection = direction;
  };
  let homeBounds = null;
  const sendIslandPointer = (p) => {
    if (!islandOpen || !win.home || win.home.isDestroyed()) return;
    homeBounds ||= win.home.getBounds();
    sendTo('home', 'cursor:pos', { x: p.x - homeBounds.x, y: p.y - homeBounds.y });
  };
  refreshIslandPointer = () => { homeBounds = null; lx = NaN; clearTimeout(cursorTimer); tick(); };

  const refreshDisplays = () => {
    try {
      homeBounds = null;
      multiDisplays = screen.getAllDisplays().length > 1;
      companionBounds = screen.getPrimaryDisplay().bounds;
      if (win.notch && !win.notch.isDestroyed()) cachedNotchBounds = win.notch.getBounds();
    } catch {}
  };
  screen.on('display-added', refreshDisplays);
  screen.on('display-removed', refreshDisplays);
  screen.on('display-metrics-changed', refreshDisplays);
  clearCursorListeners = () => {
    for (const event of ['display-added', 'display-removed', 'display-metrics-changed']) screen.removeListener(event, refreshDisplays);
  };

  // Adaptive poll: ~60 Hz while the pointer is moving (smooth companion & hover tracking),
  // then gracefully back off to ~8 Hz, ~3 Hz, and ~1.2 Hz when idle — dropping idle CPU
  // context switches and Win32 syscalls by >85% compared to constant high-rate polling.
  const tick = () => {
    const p = screen.getCursorScreenPoint();
    if (p.x !== lx || p.y !== ly) {
      lx = p.x; ly = p.y; lastMove = Date.now();
      sendIslandPointer(p);
      const comp = win.companion && !win.companion.isDestroyed() ? win.companion : null;
      if (!comp) checkDockedShake(p.x, lastMove);
      else if (shakeAnchor !== null) { shakeAnchor = null; shakeDirection = 0; shakeFlips = []; }
      if (comp && comp.isVisible()) {
        if (multiDisplays) {
          const cb = comp._displayBounds || companionBounds;
          if (p.x < cb.x || p.x > cb.x + cb.width || p.y < cb.y || p.y > cb.y + cb.height) {
            const d = screen.getDisplayNearestPoint(p);
            if (d && d.id !== companionDisplayId) {
              companionDisplayId = d.id;
              companionBounds = d.bounds;
              comp.setBounds(d.bounds);
              comp._displayBounds = d.bounds;
            }
          }
        }
        const cb = comp._displayBounds || companionBounds;
        sendTo('companion', 'cursor:pos', { x: p.x - cb.x, y: p.y - cb.y });
      }
      // Feed the notch the cursor in its own window coords so hover-to-expand works
      // even while the pill is click-through — only near it (plus one "left" update).
      if (win.notch && !win.notch.isDestroyed() && win.notch.isVisible()) {
        if (!cachedNotchBounds) cachedNotchBounds = win.notch.getBounds();
        const nb = cachedNotchBounds;
        const near = p.y <= nb.y + nb.height + 40 && p.y >= nb.y - 40 && p.x >= nb.x - 40 && p.x <= nb.x + nb.width + 40;
        if (near || nearNotch) sendTo('notch', 'notch:cursor', { x: p.x - nb.x, y: p.y - nb.y });
        nearNotch = near;
      }
    }
    const idleMs = Date.now() - lastMove;
    const nextWait = islandOpen ? (idleMs > 400 ? 60 : 24)
      : idleMs > 4000 ? 650 : idleMs > 1500 ? 250 : idleMs > 400 ? 100 : win.companion ? 32 : 65;
    cursorTimer = setTimeout(tick, nextWait);
  };
  tick();
}

function registerHotkeys() {
  globalShortcut.unregisterAll();
  const cfg = config.raw();
  // When the Windows voice helper runs it owns the push-to-talk chord (hold to talk,
  // release to send); the plain global shortcut is only the fallback toggle.
  if (cfg.hotkey && !svc.voiceInput?.child) {
    try { globalShortcut.register(cfg.hotkey, talk); }
    catch (err) { console.error('[pip] hotkey failed', cfg.hotkey, err.message); }
  }
  // Smart feature: ask Pip about whatever's on the clipboard.
  if (cfg.askHotkey) {
    try { globalShortcut.register(cfg.askHotkey, askClipboard); } catch (err) { console.error('[pip] ask hotkey failed', cfg.askHotkey, err.message); }
  }
  // Quick inline notch prompt (TextMode).
  if (cfg.textHotkey) {
    try { globalShortcut.register(cfg.textHotkey, () => { if (!svc.presence?.openQuickPrompt()) focusHome(); }); }
    catch (err) { console.error('[pip] text hotkey failed', cfg.textHotkey, err.message); }
  }
}

function applyLoginItem() {
  // Unpackaged (npm start) Electron needs the app folder as an argument, or login opens an empty Electron.
  try { app.setLoginItemSettings({ openAtLogin: !!config.raw().launchAtLogin, path: process.execPath, args: app.isPackaged ? [] : [app.getAppPath()] }); }
  catch (err) { console.error('[pip] login item failed:', err.message); }
}

function greetLine() {
  const h = new Date().getHours();
  const t = h < 12 ? 'Morning' : h < 18 ? 'Afternoon' : 'Evening';
  return `${t} — I'm here when you need me.`;
}

// Re-apply settings that affect the main process / windows.
function applySettings() {
  svc.voiceInput?.start(config.raw());
  registerHotkeys();
  applyLoginItem();
  const cfg = config.raw();
  if (cfg.overlay?.enabled && (!win.notch || win.notch.isDestroyed())) win.notch = W.createNotchWindow();
  if (!cfg.overlay?.enabled && win.notch && !win.notch.isDestroyed()) { win.notch.destroy(); win.notch = null; }
  if (cfg.companion?.enabled && cfg.companion.dockWhenIdle === false) ensureCompanion();
  if (!cfg.companion?.enabled && win.companion && !win.companion.isDestroyed()) { win.companion.destroy(); win.companion = null; }
  svc.fullscreen?.sync();
  applyCaptureProtection();
  startCursorLoop();
  ollama.syncOllama();
}

async function start() {
  if (process.argv.includes('--bootstrapper') || process.env.PIP_BOOTSTRAPPER === '1') {
    const boot = require('../bootstrapper/main');
    boot.registerBootstrapperIpc();
    boot.createWindow();
    return;
  }
  const userData = app.getPath('userData');
  config = new ConfigStore(userData);
  try { require('./providers').initUsageStore?.(app.getPath('userData')); } catch { /* ignore */ }
  db = await new Database(app.getPath('userData')).open();
  db.markStaleJobs();
  agents = new AgentManager();
  // Capabilities: project memory, explicit screen context, files in/out, browser
  // bridge, connected apps, skills, agent workspaces, and one shared executor.
  const memory = new MemoryService({ db });
  const screenContext = new ScreenContext({ userDataDir: userData });
  const attachments = new Attachments({ userDataDir: userData });
  const rootDir = runtimeRoot();
  const skills = new SkillRegistry({ rootDir, userDataDir: userData });
  const workspaces = new AgentWorkspaces({ userDataDir: userData });
  const browser = svc.browser = new BrowserBridge({ userDataDir: userData, extensionDir: extensionDir() });
  const integrations = svc.integrations = new Integrations({ userDataDir: userData });
  const execution = new Execution({
    config, userDataDir: userData,
    downloadsDir: app.getPath('downloads'),
    documentsDir: app.getPath('documents'),
    browser, attachments, integrations, memory, screenContext, captureScreen, workspaces, skills,
    openExternalUrl: (url) => require('electron').shell.openExternal(url)
  });
  const eyes = { route: (cfg, blind) => vision.route(cfg, blind), describe: (o) => vision.describe({ ...o, ensureLocal: ollama.ensureOllamaReady }), ensureLocal: ollama.ensureOllamaReady };
  const emitRunner = (name, payload) => {
    broadcast(name, payload);
    if (name === 'job:approval') {
      svc.presence?.toast({ kind: 'warn', text: `${payload?.name || 'Task'} needs approval: ${payload?.why || payload?.label || 'desktop action'}` });
    }
  };
  const runner = svc.runner = new AgentRunner({ config, db, agents, emit: emitRunner, memory, vision: eyes,
    workspaces, skills, attachments, browser,
    execute: (calls, o) => execution.execute(calls, o),
    onTaskEnd: (taskId) => {
      execution.clearTaskState(taskId);
      sendTo('companion', 'agent:step', { taskId, done: true, usingComputer: false });
    },
    toolContext: ({ prompt } = {}) => execution.prompt(prompt), toolPrompt: BROWSER_PROMPT });
  execution.onApproval = (req, sig) => runner.requestApproval(req.taskId, req, sig);
  execution.runner = runner;
  const routines = svc.routines = new RoutineScheduler({ db, runner, emit: broadcast });
  execution.routines = routines;
  const guidance = svc.guidance = new Guidance({
    userDataDir: userData, config, captureScreen, screenContext, vision: eyes,
    draw: (commands) => drawDesktop(commands),
    announce: (step) => {
      if (!step?.instruction) return;
      sendTo('companion', 'bubble:done', { text: step.instruction });
      svc.presence?.toast({ text: step.done ? 'Walkthrough complete!' : `Step ${(step.step || 0) + 1} · ${step.instruction}` });
    }
  });
  guidance.on('changed', (value) => broadcast('guide:changed', value));
  svc.fullscreen = new FullscreenGuard({ config, win, isIslandOpen: () => islandOpen });
  svc.presence = registerPresence({
    config, db, memory, runner, win, sendTo, broadcast,
    ensureOllamaReady: ollama.ensureOllamaReady,
    onCompanionDocked: (event, docked) => {
      const companion = win.companion;
      if (!docked || !companion || companion.isDestroyed() || event.sender !== companion.webContents) return;
      if (state.state === 'idle' && !controlOn && config.raw().companion?.dockWhenIdle !== false && win.notch) companion.destroy();
    },
    onPrepareQuick: () => {
      if (islandOpen) {
        islandOpen = false;
        if (win.home && !win.home.isDestroyed()) { win.home.setIgnoreMouseEvents(false); win.home.hide(); }
      }
    }
  });
  const notchEvents = svc.notchEvents = new NotchEventManager({ config, db, routines, sendTo, broadcast });
  const voiceInput = svc.voiceInput = new VoiceInput({ rootDir });
  voiceInput.on('command', (event) => {
    if (event.title) notchEvents.checkIntegration(event.title);
    if (event.phase === 'fullscreen') return svc.fullscreen?.update(Boolean(event.active), event.process);
    if (event.phase === 'interaction') return guidance.interaction(); // a click while a walkthrough waits -> look again
    if (event.phase === 'cancel') stopControl();
    if (event.phase === 'start') {
      if (event.mode === 'chat') { require('./llm').warmConnections(config.raw()); captureAmbient('voice'); }
      ensureHome().webContents.setBackgroundThrottling(false);
    }
    sendTo('home', 'voice:command', event);
  });
  voiceInput.on('status', (status) => {
    console.error('[pip] ' + status.message);
    if (!status.ok && status.message) svc.presence?.toast({ kind: 'warn', text: status.message });
    registerHotkeys();
  });
  browser.on('status', (status) => broadcast('browser:status', status));
  browser.start().catch((err) => console.error('[pip] browser bridge:', err.message));
  audioServices = new AudioServices({ rootDir, logDir: path.join(app.getPath('userData'), 'audio-logs') });
  setAudioServices(audioServices);
  let lastAudioErr = '';
  audioServices.on('status', (status) => {
    broadcast('audio:status-changed', status);
    const err = (status?.stt?.state === 'error' && status.stt.message) || (status?.tts?.state === 'error' && status.tts.message) || '';
    if (err && err !== lastAudioErr) { lastAudioErr = err; svc.presence?.toast({ kind: 'warn', text: err }); }
    else if (!err) lastAudioErr = '';
  });
  ipcMain.handle('audio:status', () => audioServices.status());
  // island: click-through outside its shape, and the end of the fold-back animation
  ipcMain.on('home:ready', (event) => {
    const home = win.home;
    if (!home || home.webContents !== event.sender || home._pipReady) return;
    home._pipReady = true;
    for (const callback of home._pipOnReady.splice(0)) callback();
  });
  ipcMain.on('island:hit', (e, inside) => {
    if (islandOpen && win.home && !win.home.isDestroyed() && e.sender === win.home.webContents) win.home.setIgnoreMouseEvents(!inside);
  });
  ipcMain.on('island:collapsing', (e) => { if (islandOpen && e.sender === win.home?.webContents) prepareNotchHandoff(); });
  ipcMain.on('island:collapsed', (e) => { if (e.sender === win.home?.webContents) islandDone(); });
  // First-run walkthrough: the page tells us when the user finishes or skips it.
  ipcMain.on('onboarding:done', (e) => {
    if (win.home && e.sender !== win.home.webContents) return;
    try { config.set({ onboardingDone: true }); } catch { /* renderer also persists it */ }
    collapseIsland(); // fold the real island back into the notch
    if (config.raw().greetOnLaunch) setTimeout(() => sendTo('notch', 'notch:greet', { text: greetLine() }), 900);
  });
  ipcMain.handle('screen:precapture', () => { require('./llm').warmConnections(config.raw()); return captureAmbient('voice').then(() => true); }); // island mic button

  session.defaultSession.setPermissionRequestHandler((_wc, permission, cb) => {
    cb(permission === 'media' || permission === 'microphone' || permission === 'audioCapture');
  });

  execution.onDesktop = (label, meta = {}) => {
    const { taskId, tool, x, y, target } = meta;
    if (taskId) {
      let taskD = null;
      try { taskD = runner.get(taskId)?.details || null; } catch { /* ignore */ }
      const provBadge = taskD?.activeProviderName || taskD?.providerName || '';
      const prefix = taskD?.name ? `${taskD.name}${provBadge ? ` (${provBadge})` : ''} · ` : 'background task · ';
      control(true, prefix + label, {
        hold: 9000,
        taskId,
        color: taskD?.color || '',
        blobColor: taskD?.blobColor || '',
        agentName: taskD?.name || '',
        providerName: provBadge
      });
      sendTo('companion', 'agent:step', {
        taskId,
        usingComputer: true,
        name: taskD?.name || 'Agent',
        blobColor: taskD?.blobColor || '',
        color: taskD?.color || '',
        providerName: provBadge,
        say: label,
        tool,
        x,
        y,
        target
      });
      const subAgents = (agents?.list?.() || []).filter((a) => a.parentTaskId === taskId && a.state !== 'done');
      for (const sub of subAgents) {
        sendTo('companion', 'agent:step', {
          taskId,
          agentId: sub.id,
          usingComputer: true,
          name: sub.name || sub.providerName || 'Helper',
          blobColor: sub.blobColor || sub.role || '',
          color: sub.color || '',
          providerName: sub.providerName || '',
          say: sub.say || 'assisting…',
          x: sub.targetX,
          y: sub.targetY
        });
      }
    } else {
      control(true, label, { hold: 9000 });
    }
  };
  // OCR/click-by-text needs the same exclusion. A lease changes only the Windows
  // capture flag; it never hides the notch, island or mascot and never steals focus.
  require('./desktop').setCaptureGuard(async () => captureProtection.acquire());
  ipc.register(Object.assign(ipcCtx, { config, db, agents, runner, setState, getState: () => state, focusHome, openSettings, talk, askClipboard, setNotchInteractive, sendTo, drawDesktop, drawBoard, captureScreen, onSettingsChanged: applySettings,
    logControl: (line) => { try { fs.appendFileSync(path.join(app.getPath('userData'), 'control.log'), `[${new Date().toISOString()}] ${line}\n`); } catch { /* best effort */ } },
    memory, screenContext, attachments, eyes, ensureOllamaReady: ollama.ensureOllamaReady, takeAmbient, vocabulary, startGuide: (threadId, goal) => guidance.start(threadId, goal),
    toast: (p) => svc.presence?.toast(p),
    control: (on, label) => control(on, label), locate: (text) => require('./desktop').locate(text),
    skills, execute: (calls, o) => execution.execute(calls, o), toolPrompt: async () => BROWSER_PROMPT + await execution.prompt() }));
  registerFeatures({ db, runner, memory, routines, integrations, browser, attachments, screenContext, guidance, voiceInput, skills, toast: (p) => svc.presence?.toast(p), focusHome, sendTo, broadcast });
  routines.start();
  refreshVocabulary();
  voiceInput.start(config.raw());

  setTimeout(() => { try { sysinfo.collect(); } catch { /* warm the spec cache */ } }, 1500);
  ollama.syncOllama(); // bring the local brain up only if Ollama is the chosen provider

  agents.on('changed', (list) => broadcast('agents:changed', list));

  // Chat stays hidden until you press Conversations in the notch. Without the
  // notch there'd be nothing on screen, so then it opens right away.
  if (!config.raw().overlay?.enabled || process.env.PIP_SMOKE) ensureHome();
  if (!config.raw().overlay?.enabled) win.home.webContents.once('did-finish-load', focusHome);
  if (config.raw().overlay?.enabled) win.notch = W.createNotchWindow();
  if (!win.notch || config.raw().companion?.dockWhenIdle === false || process.env.PIP_SMOKE) ensureCompanion();
  applyCaptureProtection();
  // Keep the notch above the full-screen companion overlay so it stays clickable.
  if (win.notch && !win.notch.isDestroyed()) setTimeout(() => { try { win.notch.moveTop(); } catch {} }, 400);

  registerHotkeys();
  applyLoginItem();
  startCursorLoop();

  const firstRun = !config.raw().onboardingDone;
  if (firstRun && !process.env.PIP_SMOKE) setTimeout(startOnboarding, 700);
  if (config.raw().greetOnLaunch && !firstRun) setTimeout(() => sendTo('notch', 'notch:greet', { text: greetLine() }), 2500);
  setTimeout(() => { svc.notchEvents?.morningBrief().catch(() => {}); }, 3200);
  if (!process.env.PIP_SMOKE) setTimeout(() => { try { require('./updates').maybePrompt(); } catch { /* offline is fine */ } }, 8000);

  if (process.env.PIP_SMOKE) {
    const activeWins = [win.home, win.notch, win.companion].filter((w) => w && !w.isDestroyed());
    const waitWin = (w) => new Promise((res) => {
      if (!w || w.isDestroyed() || !w.webContents.isLoading()) return res();
      w.webContents.once('did-finish-load', res);
      setTimeout(res, 1200);
    });
    Promise.all(activeWins.map(waitWin)).then(() => {
      console.log('[pip] smoke ok: config + db + windows started');
      app.quit();
    });
  }
}

// Single instance — a second launch just focuses the running one (and avoids
// two processes fighting over the userData cache).
const isBootstrapperMode = process.argv.includes('--bootstrapper') || process.env.PIP_BOOTSTRAPPER === '1';
if (isBootstrapperMode) {
  try { app.setPath('userData', path.join(app.getPath('appData'), 'pip-bootstrapper')); } catch {}
  app.whenReady().then(start).catch((err) => { console.error('[pip-bootstrapper] failed to start:', err); app.quit(); });
} else if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  app.on('second-instance', (_e, argv) => {
    try {
      if (Array.isArray(argv) && argv.includes('--bootstrapper')) {
        const boot = require('../bootstrapper/main');
        boot.registerBootstrapperIpc();
        boot.createWindow();
        return;
      }
      focusHome();
    } catch { /* not ready yet */ }
  });
  app.whenReady().then(start).catch((err) => { console.error('[pip] failed to start:', err); app.quit(); });
}

app.on('window-all-closed', () => { if (process.platform !== 'darwin') app.quit(); });
app.on('activate', () => { if (BrowserWindow.getAllWindows().length === 0) start(); });

// On quit, free the local model (and stop a server we started) before exiting, so
// the model isn't left running once Pip is closed.
let cleanedUp = false;
app.on('before-quit', (e) => {
  quitting = true;
  if (cleanedUp || !config) return;
  e.preventDefault(); cleanedUp = true;
  (async () => {
    svc.runner?.shutdown(); svc.routines?.stop(); svc.voiceInput?.stop(); svc.guidance?.shutdown();
    audioServices?.stop();
    await Promise.allSettled([svc.browser?.stop(), svc.integrations?.close()]);
    try { await ollama.unloadLocalModels(); } catch { /* best effort */ }
    ollama.stopStartedOllama();
  })()
    .finally(() => app.quit());
});
app.on('will-quit', () => { globalShortcut.unregisterAll(); clearInterval(cursorTimer); clearTimeout(cursorTimer); if (db) db.close(); });
