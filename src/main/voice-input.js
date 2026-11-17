'use strict';
const { EventEmitter } = require('node:events');
const { spawn } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
const MODIFIER = /^(commandorcontrol|cmdorctrl|command|cmd|control|ctrl|alt|option|altgr|shift|super|meta)$/i;
function validShortcut(value) {
  const parts = String(value || '').trim().split('+');
  return parts.length > 0 && !MODIFIER.test(parts.at(-1)) && /^(space|enter|tab|escape|esc|[a-z0-9]|f(?:[1-9]|1\d|2[0-4]))$/i.test(parts.at(-1));
}
class VoiceInput extends EventEmitter {
  constructor({ rootDir = path.resolve(__dirname, '../..'), spawnProcess = spawn } = {}) {
    super(); this.rootDir = rootDir; this.spawn = spawnProcess; this.child = null; this.target = null; this.generation = 0;
  }
  python() {
    const exe = path.join(this.rootDir, 'scripts/whisper-server/.venv', process.platform === 'win32' ? 'Scripts/pythonw.exe' : 'bin/python');
    return fs.existsSync(exe) ? exe : (process.env.PIP_PYTHON || (process.platform === 'win32' ? 'pythonw' : 'python'));
  }
  nativeExe() {
    const exe = path.join(this.rootDir, 'scripts', 'pip-native.exe');
    return fs.existsSync(exe) ? exe : null;
  }
  launch(args) {
    const opts = { windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'], env: { ...process.env, PYTHONUTF8: '1' } };
    if (process.platform === 'win32') opts.creationFlags = 0x08000000; // CREATE_NO_WINDOW
    const rustBin = this.nativeExe();
    if (rustBin && this.spawn === spawn) {
      return this.spawn(rustBin, args, opts);
    }
    return this.spawn(this.python(), ['-u', path.join(this.rootDir, 'scripts/voice-input.py'), ...args], opts);
  }
  start(cfg) {
    this.stop(); if (process.platform !== 'win32') return false;
    const bindings = {};
    if (validShortcut(cfg.hotkey)) bindings.chat = cfg.hotkey;
    if (validShortcut(cfg.dictationHotkey)) bindings.dictation = cfg.dictationHotkey;
    if (!Object.keys(bindings).length && cfg.overlay?.fullscreenGuard === false) return false;
    const generation = this.generation;
    const child = this.child = this.launch(['--bindings', JSON.stringify(bindings)]);
    let buffer = '';
    child.stdout.on('data', (data) => {
      buffer += data.toString(); const lines = buffer.split(/\r?\n/); buffer = lines.pop();
      for (const line of lines) try {
        if (generation !== this.generation) return;
        const event = JSON.parse(line);
        if (event.phase === 'start' && event.mode === 'dictation') this.target = { hwnd: event.hwnd, generation };
        this.emit('command', event);
      } catch { /* Non-JSON diagnostics do not become input events. */ }
    });
    child.once('error', (err) => this.emit('status', { ok: false, message: 'Voice shortcuts unavailable: ' + err.message }));
    child.once('exit', (code) => { if (this.child === child) { this.child = null; this.emit('status', { ok: false, message: 'Voice shortcut helper stopped (' + code + '). Re-save shortcuts to retry.' }); } });
    return true;
  }
  async foreground() {
    if (process.platform !== 'win32') return null;
    if (this.spawn === spawn) {
      try {
        const nativeBridge = require('./native-bridge');
        if (nativeBridge.isAvailable()) {
          const v = await nativeBridge.request('foreground', {}, 1500);
          if (v && typeof v === 'object') {
            return { title: String(v.title || '').slice(0, 200), process: String(v.process || '') };
          }
        }
      } catch {}
    }
    return new Promise((resolve) => {
      const child = this.launch(['--foreground']); let output = '';
      const timer = setTimeout(() => { child.kill(); resolve(null); }, 3000);
      child.stdout.on('data', (d) => { output += d; }); child.stderr.on('data', () => {});
      child.once('error', () => { clearTimeout(timer); resolve(null); });
      child.once('exit', () => { clearTimeout(timer); try { const v = JSON.parse(output.trim().split(/\r?\n/).at(-1)); resolve({ title: String(v.title || '').slice(0, 200), process: String(v.process || '') }); } catch { resolve(null); } });
    });
  }
  async dictate(text, { fallbackToClipboard = true } = {}) {
    text = String(text || '').trim().slice(0, 12000);
    if (!text) return { ok: false, message: 'No speech detected.' };
    const target = this.target; this.target = null;
    if (!target || target.generation !== this.generation) {
      if (fallbackToClipboard) {
        try {
          const { clipboard } = require('electron');
          clipboard.writeText(text);
          return { ok: true, copied: true, message: 'Copied to clipboard — paste with Ctrl+V' };
        } catch {}
      }
      throw new Error('Start dictation with its keyboard shortcut while the target text field is focused.');
    }
    return new Promise((resolve, reject) => {
      const child = this.launch(['--dictate']); let output = '';
      const timer = setTimeout(() => { child.kill(); reject(new Error('Dictation timed out. Your transcript is still available in Pip.')); }, 15000);
      child.stdout.on('data', (data) => { output += data; }); child.stderr.on('data', () => {});
      child.once('error', (err) => { clearTimeout(timer); reject(err); });
      child.once('exit', (code) => {
        clearTimeout(timer);
        try {
          const result = JSON.parse(output.trim().split(/\r?\n/).at(-1));
          if (code || !result.ok) {
            const errText = result.message || 'Could not insert dictation.';
            if (fallbackToClipboard && (/focus changed/i.test(errText) || /did not accept/i.test(errText))) {
              try {
                const { clipboard } = require('electron');
                clipboard.writeText(text);
                return resolve({ ok: true, copied: true, message: 'Copied to clipboard — paste with Ctrl+V' });
              } catch {}
            }
            reject(new Error(errText));
          } else {
            resolve(result);
          }
        } catch (error) {
          if (fallbackToClipboard) {
            try {
              const { clipboard } = require('electron');
              clipboard.writeText(text);
              return resolve({ ok: true, copied: true, message: 'Copied to clipboard — paste with Ctrl+V' });
            } catch {}
          }
          reject(error);
        }
      });
      child.stdin.end(JSON.stringify({ hwnd: target.hwnd, text }));
    });
  }
  stop() { this.generation++; this.target = null; if (this.child) { const child = this.child; this.child = null; child.kill(); } }
}
module.exports = { VoiceInput, validShortcut };
