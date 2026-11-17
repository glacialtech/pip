'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');
const { exec, execFile } = require('child_process');
const desktop = require('./desktop');

const PC_TOOLS_PROMPT =
  "\n\nYou can see and control THIS computer. When you need to, emit exactly one " +
  "```pip-pc``` fenced block holding a JSON array of tool calls (and a short plain " +
  "sentence outside the block saying what you're doing). Tools:\n" +
  '- {"tool":"screen"} — screenshot and actually look at the screen.\n' +
  '- {"tool":"click","x":0.5,"y":0.3} — move the mouse and click. x and y are fractions of the screen (0,0 = top-left, 1,1 = bottom-right). Add "button":"right" or "double":true if needed.\n' +
  '- {"tool":"move","x":0.5,"y":0.3} — move the mouse without clicking.\n' +
  '- {"tool":"type","text":"hello"} — type text at the focused field.\n' +
  '- {"tool":"key","keys":"ctrl+t"} — press keys/combos (e.g. "enter", "tab", "ctrl+l", "alt+tab", "win", "esc", "pagedown").\n' +
  '- {"tool":"scroll","amount":-5} — scroll the wheel (negative = down).\n' +
  '- {"tool":"open","target":"CLion"} — open an app by name (Start menu), a URL, or a file/folder path.\n' +
  '- {"tool":"focus","app":"chrome"} — bring an open app window to the front. {"tool":"windows"} lists open windows.\n' +
  '- {"tool":"navigate","app":"Discord","target":"username"} — find and open a named person/channel/page inside an app; Discord uses its quick switcher and verifies the destination before continuing.\n' +
  '- {"tool":"click_text","text":"New Project"} — click visible text anywhere on screen (works in every app). {"tool":"screen_text"} lists visible text with positions.\n' +
  '- {"tool":"ui_list"} / {"tool":"ui_click","name":"Save"} / {"tool":"ui_type","name":"Search","text":"..."} — named controls of the front window (standard Windows apps).\n' +
  '- {"tool":"wait","seconds":2} — wait for an app or page to load.\n' +
  '- {"tool":"run","cmd":"<shell command>"} — run a shell command, read its output.\n' +
  '- {"tool":"read","path":"<file>"} / {"tool":"list","path":"<folder>"} — read a file / list a folder.\n' +
  '- {"tool":"power","action":"shutdown"} — shut down the PC (also "restart", "sleep", "lock", "logoff"). Say what you\'re doing first; it happens after a few seconds.\n' +
  "To do something in the browser or any app: open or focus it, take a screen, then click/type based on what you see — look again after each step. " +
  "I'll reply with a [PC tool results] message (and the new screenshot when you took one); then answer in plain words. " +
  "Paths may start with ~ for home. Only do what the user actually asked; never anything destructive unless they clearly asked.";

// Last-ditch guard against the model firing a catastrophic DISK-WIPE command by
// mistake (run only). Power control (shutdown/restart) has its own tool and is not
// blocked. This protects you from the AI's errors, not from yourself: turn it off in
// Settings → Computer with "Let Pip run anything" to remove it entirely.
const DANGER = [
  /\brm\s+-rf\s+[\/~]/i, /\bdel\s+\/[sqf]/i, /\brd\s+\/s/i, /format(-volume)?\s+[a-z]:/i,
  /\bmkfs\b/i, /:\(\)\s*\{\s*:\|:/, /\bdiskpart\b/i, /clear-disk/i,
  /Remove-Item[\s\S]*-Recurse[\s\S]*-Force/i
];
const POWER = {
  shutdown: 'shutdown /s /t 5 /c "Pip is shutting down the PC"',
  restart: 'shutdown /r /t 5 /c "Pip is restarting the PC"',
  logoff: 'shutdown /l',
  sleep: 'rundll32.exe powrprof.dll,SetSuspendState 0,1,0',
  lock: 'rundll32.exe user32.dll,LockWorkStation'
};

function expand(p) {
  p = String(p || '').trim();
  if (p === '~') return os.homedir();
  if (p.startsWith('~/') || p.startsWith('~\\')) return path.join(os.homedir(), p.slice(2));
  return p;
}
const cap = (s, n = 4000) => { s = String(s ?? ''); return s.length > n ? s.slice(0, n) + `\n…(${s.length - n} more chars truncated)` : s; };
const frac = (v) => { v = Number(v); return isFinite(v) ? Math.max(0, Math.min(1, v)) : 0.5; };

function parsePc(text) {
  const calls = [];
  const clean = String(text || '').replace(/```pip-pc\s*([\s\S]*?)```/g, (_m, body) => {
    try { const j = JSON.parse(body.trim()); for (const it of (Array.isArray(j) ? j : [j])) if (it && it.tool) calls.push(it); }
    catch {}
    return '';
  }).replace(/\n{3,}/g, '\n\n').trim();
  return { clean, calls };
}

function runCmd(cmd, signal) {
  return new Promise((resolve) => {
    const callback = (err, stdout, stderr) => {
      const out = String(stdout || '') + (stderr ? `\n[stderr]\n${stderr}` : '');
      if (err) return resolve(`error: ${err.message}\n${out}`.trim());
      resolve(out.trim() || '(ran, no output)');
    };
    const options = { cwd: os.homedir(), timeout: 20000, maxBuffer: 1024 * 1024, windowsHide: true, signal };
    if (process.platform === 'win32') execFile('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', cmd], options, callback);
    else exec(cmd, options, callback);
  });
}

function ps(script, timeout = 15000) {
  return new Promise((resolve) => {
    execFile('powershell', ['-NoProfile', '-NonInteractive', '-Command', script],
      { timeout, windowsHide: true, maxBuffer: 1024 * 256 }, (err, stdout, stderr) => {
        if (err && !String(stdout).trim()) return resolve('error: ' + String(stderr || err.message).trim().slice(0, 300));
        resolve(String(stdout || 'ok').trim());
      });
  });
}
const PS_HEAD = "Add-Type -AssemblyName System.Windows.Forms;" +
  "Add-Type @'\nusing System;using System.Runtime.InteropServices;public class GIn{" +
  "[DllImport(\"user32.dll\")]public static extern bool SetCursorPos(int x,int y);" +
  "[DllImport(\"user32.dll\")]public static extern void mouse_event(uint f,uint dx,uint dy,uint d,int e);}\n'@;";
const BTN = { left: ['0x2', '0x4'], right: ['0x8', '0x10'], middle: ['0x20', '0x40'] };
// Escape text for SendKeys (special chars must be wrapped in braces), then for a PS single-quoted string.
function escKeys(t) { return String(t).replace(/([+^%~(){}\[\]])/g, '{$1}'); }
function psQuote(t) { return String(t).replace(/'/g, "''"); }
const NAMED = { enter: '{ENTER}', tab: '{TAB}', esc: '{ESC}', escape: '{ESC}', backspace: '{BACKSPACE}', back: '{BACKSPACE}', del: '{DELETE}', delete: '{DELETE}', up: '{UP}', down: '{DOWN}', left: '{LEFT}', right: '{RIGHT}', home: '{HOME}', end: '{END}', pageup: '{PGUP}', pagedown: '{PGDN}', space: ' ', ' ': ' ' };
function comboToSendKeys(keys) {
  const parts = String(keys).toLowerCase().split('+').map((s) => s.trim()).filter(Boolean);
  let mods = '', key = '';
  for (const p of parts) {
    if (p === 'ctrl' || p === 'control') mods += '^';
    else if (p === 'alt') mods += '%';
    else if (p === 'shift') mods += '+';
    else if (p === 'win' || p === 'cmd' || p === 'meta') return '__WIN__' + (parts[parts.length - 1] === p ? '' : parts[parts.length - 1]);
    else key = NAMED[p] || (p.length === 1 ? p : (/^f\d{1,2}$/.test(p) ? `{${p.toUpperCase()}}` : `{${p.toUpperCase()}}`));
  }
  return mods + key;
}

function screenBounds() {
  try {
    const { screen } = require('electron');
    if (screen && typeof screen.getPrimaryDisplay === 'function') {
      const b = screen.getPrimaryDisplay().bounds;
      if (b && b.width && b.height) return b;
    }
  } catch {}
  return { x: 0, y: 0, width: 1920, height: 1080 };
}

async function doInput(call) {
  if (process.platform === 'win32') {
    try {
      const tName = String(call.tool).toLowerCase();
      const nativeBridge = require('./native-bridge');
      if (nativeBridge.isAvailable()) {
        const b = screenBounds();
        if (tName === 'move' || tName === 'click') {
          const x = Math.round(b.x + b.width * frac(call.x));
          const y = Math.round(b.y + b.height * frac(call.y));
          const button = call.double ? 'double' : String(call.button || 'left').toLowerCase();
          await nativeBridge.request('input', { action: tName, x, y, button }, 2000);
          return tName === 'move' ? `moved to ${x},${y}` : `clicked ${x},${y}`;
        }
        if (tName === 'type') {
          const text = String(call.text || '');
          await nativeBridge.request('input', { action: 'type', text }, 3000);
          return `typed ${text.slice(0, 40)}`;
        }
        if (tName === 'key') {
          const key = String(call.keys || call.key || '');
          await nativeBridge.request('input', { action: 'key', key }, 2000);
          return `pressed ${key}`;
        }
        if (tName === 'scroll') {
          const delta = Math.round(Number(call.amount) || -3);
          await nativeBridge.request('input', { action: 'scroll', x: Math.round(b.width / 2), y: Math.round(b.height / 2), delta }, 2000);
          return `scrolled ${delta}`;
        }
      }
    } catch {}
  }
  const tool = String(call.tool).toLowerCase();
  if (tool === 'move' || tool === 'click') {
    const x = frac(call.x), y = frac(call.y);
    const pos = `$b=[System.Windows.Forms.Screen]::PrimaryScreen.Bounds;$x=[int]($b.Width*${x});$y=[int]($b.Height*${y});[GIn]::SetCursorPos($x,$y);`;
    if (tool === 'move') return ps(PS_HEAD + pos + '"moved to $x,$y"');
    const b = BTN[String(call.button || 'left').toLowerCase()] || BTN.left;
    const dbl = call.double ? `[GIn]::mouse_event(${b[0]},0,0,0,0);[GIn]::mouse_event(${b[1]},0,0,0,0);Start-Sleep -Milliseconds 70;` : '';
    return ps(PS_HEAD + pos + 'Start-Sleep -Milliseconds 45;' + dbl + `[GIn]::mouse_event(${b[0]},0,0,0,0);[GIn]::mouse_event(${b[1]},0,0,0,0);"clicked $x,$y"`);
  }
  if (tool === 'type') {
    const text = escKeys(call.text || '').replace(/\r?\n/g, '{ENTER}').replace(/\t/g, '{TAB}');
    return ps(PS_HEAD + `[System.Windows.Forms.SendKeys]::SendWait('${psQuote(text)}');"typed ${psQuote(String(call.text || '').slice(0, 40))}"`);
  }
  if (tool === 'key') {
    const sk = comboToSendKeys(call.keys || call.key || '');
    if (sk.startsWith('__WIN__')) {
      return ps(PS_HEAD + `[System.Windows.Forms.SendKeys]::SendWait('^{ESC}');"pressed Win"`);
    }
    return ps(PS_HEAD + `[System.Windows.Forms.SendKeys]::SendWait('${psQuote(sk)}');"pressed ${psQuote(String(call.keys || call.key || ''))}"`);
  }
  if (tool === 'scroll') {
    const amt = Math.round((Number(call.amount) || -3) * 120);
    return ps(PS_HEAD + `[GIn]::mouse_event(0x800,0,0,${amt},0);"scrolled"`);
  }
  if (tool === 'open') {
    const t = String(call.target || call.url || call.path || '').trim();
    if (!t) return 'error: no target';
    return ps(`Start-Process '${psQuote(t)}';"opened ${psQuote(t.slice(0, 80))}"`);
  }
  return `error: unknown tool "${tool}"`;
}

const navigationFailed = (value) => /^(?:error|refused):/i.test(String(value || '').trim());
const normalized = (value) => String(value || '').normalize('NFKC').toLowerCase().replace(/^@/, '').replace(/\s+/g, ' ').trim();
function showsTarget(value, target) {
  const needle = normalized(target);
  return needle.length >= 2 && normalized(value).includes(needle);
}
function defaultNavigationOps() {
  return {
    focus: (app) => desktop.focus(app),
    uiList: (filter) => desktop.uiList(filter),
    screenText: (filter) => desktop.screenText(filter),
    uiClick: (name, options) => desktop.uiClick(name, options),
    clickText: (text, options) => desktop.clickText(text, options),
    press: (keys) => doInput({ tool: 'key', keys }),
    type: (text) => doInput({ tool: 'type', text }),
    wait: (ms) => new Promise((resolve) => setTimeout(resolve, ms))
  };
}

async function navigateTarget(call, ops = defaultNavigationOps()) {
  const app = String(call.app || call.application || '').replace(/[\r\n\t]+/g, ' ').trim().slice(0, 80);
  const target = String(call.target || call.user || call.name || '').replace(/[\r\n\t]+/g, ' ').trim().slice(0, 120);
  if (!app) return 'error: say which app to navigate in';
  if (!target) return `error: say what to find inside ${app}`;

  const focused = await ops.focus(app);
  if (navigationFailed(focused)) return focused;

  if (/discord/i.test(app)) {
    await ops.press('ctrl+k');
    await ops.wait(250);
    await ops.press('ctrl+a');
    await ops.type('@' + target.replace(/^@/, ''));
    await ops.wait(700);

    let candidate = await ops.uiList(target);
    if (!showsTarget(candidate, target)) candidate = await ops.screenText(target);
    if (!showsTarget(candidate, target)) {
      await ops.press('esc');
      return `error: Discord's quick switcher did not show a result matching "${target}". Check the exact display name or username.`;
    }

    await ops.press('enter');
    await ops.wait(750);
    const picker = await ops.screenText('Where would you like to go');
    if (showsTarget(picker, 'Where would you like to go')) {
      await ops.press('esc');
      return `error: Discord kept the quick switcher open instead of selecting "${target}".`;
    }

    let destination = await ops.uiList(target);
    if (!showsTarget(destination, target)) destination = await ops.screenText(target);
    if (!showsTarget(destination, target)) return `error: Discord selected a result, but the open conversation could not be verified as "${target}".`;
    return `navigated to the Discord conversation with "${target}" and verified the name on screen; no message was sent`;
  }

  const named = await ops.uiList(target);
  let result = showsTarget(named, target) ? await ops.uiClick(target, {}) : await ops.clickText(target, {});
  if (navigationFailed(result)) return result;
  await ops.wait(500);
  return `navigated toward "${target}" in ${app}: ${result}`;
}

const DESKTOP_TOOLS = ['click', 'move', 'type', 'key', 'scroll', 'open', 'focus', 'navigate', 'ui_click', 'ui_type', 'click_text'];

async function execOne(call, signal, { allowDangerous = false } = {}) {
  const tool = String(call.tool || '').toLowerCase();
  try {
    if (tool === 'power') {
      if (process.platform !== 'win32') return 'error: power control is only wired for Windows right now.';
      const action = String(call.action || call.mode || '').toLowerCase();
      const cmd = POWER[action]; if (!cmd) return `error: power action must be one of: ${Object.keys(POWER).join(', ')}`;
      await runCmd(cmd, signal); return `${action}: the PC will ${action === 'logoff' ? 'log off' : action} in a few seconds.`;
    }
    if (DESKTOP_TOOLS.includes(tool) && process.platform !== 'win32') return 'error: desktop control is only wired for Windows right now.';
    if (['click', 'move', 'type', 'key', 'scroll'].includes(tool)) return await doInput(call);
    if (tool === 'open') return await desktop.open(call.target || call.app || call.url || call.path);
    if (tool === 'focus') return await desktop.focus(call.app || call.name || call.target);
    if (tool === 'navigate') return await navigateTarget(call);
    if (tool === 'windows') return cap(await desktop.windows());
    if (tool === 'ui_list') return cap(await desktop.uiList(call.filter || ''), 6000);
    if (tool === 'ui_click') return await desktop.uiClick(call.name || call.text || '', { type: call.type || '' });
    if (tool === 'ui_type') return await desktop.uiClick(call.name || '', { type: call.type || '', text: String(call.text ?? '') });
    if (tool === 'screen_text') return cap(await desktop.screenText(call.filter || ''), 6000);
    if (tool === 'click_text') return await desktop.clickText(call.text || call.name || '', { nth: call.nth, button: call.button, double: call.double });
    if (tool === 'wait') { const ms = Math.max(0, Math.min(10, Number(call.seconds) || 1)) * 1000; await new Promise((r) => setTimeout(r, ms)); return `waited ${ms / 1000}s`; }
    if (tool === 'run') {
      const cmd = String(call.cmd || call.command || '').trim();
      if (!cmd) return 'error: no command given';
      if (!allowDangerous && DANGER.some((re) => re.test(cmd))) return 'refused: that looks like it could wipe a disk. If you really mean it, turn on "Let Pip run anything" in Settings → Computer, then try again.';
      return cap(await runCmd(cmd, signal));
    }
    if (tool === 'read') { const p = expand(call.path); if (!p) return 'error: no path given'; return cap(fs.readFileSync(p, 'utf8'), 6000); }
    if (tool === 'stat') { const p = expand(call.path); const value = fs.statSync(p); return JSON.stringify({ path: p, bytes: value.size, isFile: value.isFile(), modifiedAt: value.mtime.toISOString() }); }
    if (tool === 'list') {
      const p = expand(call.path || os.homedir());
      return cap(fs.readdirSync(p, { withFileTypes: true }).slice(0, 300).map((d) => (d.isDirectory() ? '[dir]  ' : '[file] ') + d.name).join('\n') || '(empty folder)');
    }
    return `error: unknown tool "${tool}"`;
  } catch (err) { return `error: ${err.message}`; }
}

async function execPc(calls, signal, opts = {}) {
  const out = [];
  for (const c of calls.slice(0, 8)) {
    if (signal?.aborted) break;
    if (String(c.tool).toLowerCase() === 'screen') continue;
    const label = (c.tool === 'run' ? (c.cmd || c.command) : c.tool === 'open' ? (c.target || c.url) : c.path || (c.x != null ? `${c.x},${c.y}` : c.text || c.keys)) || '';
    out.push(`### ${c.tool} ${String(label).slice(0, 120)}\n${await execOne(c, signal, opts)}`);
  }
  return out.join('\n\n') || '(no tools run)';
}

module.exports = { PC_TOOLS_PROMPT, parsePc, execPc, execOne, expand, navigateTarget, showsTarget, DESKTOP_TOOLS };
