'use strict';
const { EventEmitter } = require('events');
const { spawn, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');
const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function localEndpoint(value) {
  try {
    const u = new URL(value);
    if (u.protocol !== 'http:' || !['127.0.0.1', 'localhost', '[::1]'].includes(u.hostname) || !['', '/'].includes(u.pathname)) return null;
    return { base: u.origin, host: u.hostname === 'localhost' ? '127.0.0.1' : u.hostname.replace(/[\[\]]/g, ''), port: u.port || '80' };
  } catch { return null; }
}

// Accept a host, /v1 API base, or full endpoint without duplicating route parts.
// Pip-managed Whisper always exposes the canonical /v1 route.
function transcriptionEndpoint(stt = {}, managed = true) {
  const base = new URL(String(stt.baseUrl || 'http://127.0.0.1:8123').trim());
  if (!['http:', 'https:'].includes(base.protocol)) throw new Error('Transcription URL must use HTTP or HTTPS.');
  let route = String(stt.transcribePath || '/v1/audio/transcriptions').trim();
  const pathname = base.pathname.replace(/\/+$/, '');
  const loopback = ['localhost', '127.0.0.1', '[::1]'].includes(base.hostname);
  const knownPaths = ['', '/v1', '/audio/transcriptions', '/v1/audio/transcriptions'];
  const knownRoutes = ['/audio/transcriptions', '/v1/audio/transcriptions'];
  if (managed && loopback && base.protocol === 'http:' && knownPaths.includes(pathname) && knownRoutes.includes('/' + route.replace(/^\/+/, ''))) {
    return { baseUrl: base.origin, transcribePath: '/v1/audio/transcriptions', url: base.origin + '/v1/audio/transcriptions' };
  }
  if (/\/audio\/transcriptions$/.test(pathname)) return { baseUrl: base.href, transcribePath: route, url: base.href };
  route = '/' + route.replace(/^\/+/, '');
  const left = pathname.split('/').filter(Boolean), right = route.split('/').filter(Boolean);
  let overlap = Math.min(left.length, right.length);
  while (overlap && left.slice(-overlap).join('/') !== right.slice(0, overlap).join('/')) overlap--;
  base.pathname = '/' + [...left, ...right.slice(overlap)].join('/');
  return { baseUrl: stt.baseUrl, transcribePath: route, url: base.href };
}

class AudioServices extends EventEmitter {
  constructor({ rootDir = path.resolve(__dirname, '../..'), logDir } = {}) {
    super();
    this.rootDir = rootDir;
    this.logDir = logDir || path.join(rootDir, 'scripts', 'audio', 'output');
    this.states = Object.fromEntries(['stt', 'tts'].map((kind) => [kind, { state: 'idle', message: 'Waiting to start', endpoint: '', owned: false }]));
    this.children = new Set();
    this.services = new Map();
    this.pending = new Map();
    this.setup = null;
    this.closing = false;
  }

  status() { return structuredClone(this.states); }
  update(kind, patch) {
    const next = { ...this.states[kind], ...patch };
    if (JSON.stringify(next) === JSON.stringify(this.states[kind])) return;
    this.states[kind] = next;
    this.emit('status', this.status());
  }

  warmup(cfg) { return Promise.allSettled(['stt', 'tts'].map((kind) => this.ensure(kind, cfg))); }

  ensure(kind, cfg) {
    if (this.closing) return Promise.reject(new Error('Pip is shutting down.'));
    const opt = cfg[kind] || {};
    const endpoint = localEndpoint(opt.baseUrl);
    const managed = cfg[kind === 'stt' ? 'manageWhisper' : 'manageTts'] !== false;
    if (opt.mode !== 'api' || !endpoint || !managed) {
      this.update(kind, { state: opt.mode === 'api' ? 'external' : 'disabled', message: opt.mode === 'api' ? 'Using your configured speech endpoint' : 'Speech service is off', endpoint: opt.baseUrl || '', owned: false });
      return Promise.resolve();
    }
    const key = kind + ':' + endpoint.base;
    if (this.pending.has(key)) return this.pending.get(key);
    const operation = this.start(kind, endpoint, cfg).catch((err) => {
      this.update(kind, { state: 'error', message: err.message });
      throw err;
    }).finally(() => this.pending.delete(key));
    this.pending.set(key, operation);
    return operation;
  }

  async health(kind, endpoint) {
    try {
      const res = await fetch(endpoint.base + '/health', { signal: AbortSignal.timeout(1800) });
      const body = await res.json().catch(() => ({}));
      const service = kind === 'stt' ? 'pip-whisper' : 'pip-kokoro';
      const compatible = body.service === service || (kind === 'stt' && !body.service && body.ok === true && body.model);
      return { reachable: true, compatible: Boolean(compatible), ready: res.ok && body.ok === true, ...body };
    } catch { return { reachable: false, compatible: false, ready: false }; }
  }

  async start(kind, endpoint, cfg) {
    this.update(kind, { endpoint: endpoint.base, message: 'Checking the local speech service' });
    let health = await this.health(kind, endpoint);
    const record = this.services.get(kind);
    if (health.ready && health.compatible) {
      this.update(kind, { state: 'ready', message: health.message || 'Local speech ready', owned: Boolean(record && record.endpoint === endpoint.base) });
      return;
    }
    if (health.reachable && !health.compatible) throw new Error('Another service is using ' + endpoint.base + '. Change the speech port in Settings.');
    if (health.state === 'error') {
      if (!record) throw new Error(health.message || 'Local speech model could not load.');
      this.stopChild(record.child);
      this.services.delete(kind);
      health = { reachable: false };
    }
    if (!health.reachable) {
      this.update(kind, { state: 'installing', message: 'Preparing local speech' });
      await this.prepare(cfg);
      if (this.closing) throw new Error('Pip is shutting down.');
      health = await this.health(kind, endpoint);
      if (!health.reachable) {
        if (record && record.endpoint !== endpoint.base) this.stopChild(record.child);
        this.update(kind, { state: 'starting', message: kind === 'stt' ? 'Starting the local transcriber' : 'Starting the natural voice', owned: true });
        const script = kind === 'stt' ? path.join(this.rootDir, 'scripts', 'whisper-server', 'server.py') : path.join(this.rootDir, 'scripts', 'audio', 'tts_server.py');
        const env = { ...process.env, PYTHONUTF8: '1', PYTHONUNBUFFERED: '1', HF_HUB_DISABLE_TELEMETRY: '1', HF_HUB_DISABLE_SYMLINKS_WARNING: '1' };
        if (kind === 'stt') Object.assign(env, { PIP_WHISPER_HOST: endpoint.host, PIP_WHISPER_PORT: endpoint.port });
        else Object.assign(env, { PIP_AUDIO_HOST: endpoint.host, PIP_AUDIO_PORT: endpoint.port });
        const child = this.launch(this.python(), ['-u', script], { env, name: kind });
        this.services.set(kind, { child, endpoint: endpoint.base });
        child.once('exit', (code) => {
          if (!this.closing && this.services.get(kind)?.child === child) {
            this.services.delete(kind);
            this.update(kind, { state: 'error', owned: false, message: 'Local speech stopped (code ' + code + '). Retry or check ' + path.join(this.logDir, kind + '.log') });
          }
        });
      }
    }
    const owned = this.services.get(kind);
    const deadline = Date.now() + (cfg.audioStartupTimeoutMs || 240000);
    while (!this.closing && Date.now() < deadline) {
      const running = owned?.child;
      if (running?.spawnError) throw new Error('Could not start local speech: ' + running.spawnError.message);
      if (running?.exitCode != null) throw new Error('Local speech exited. Check ' + path.join(this.logDir, kind + '.log'));
      health = await this.health(kind, endpoint);
      if (health.compatible && health.ready) {
        this.update(kind, { state: 'ready', message: health.message || 'Local speech ready', owned: Boolean(running) });
        return;
      }
      if (health.state === 'error') throw new Error(health.message || 'Local speech model could not load.');
      this.update(kind, { state: health.state || 'loading', message: health.message || 'Loading the local speech model' });
      await wait(600);
    }
    throw new Error(this.closing ? 'Pip is shutting down.' : 'Local speech is taking too long to start. Check ' + path.join(this.logDir, kind + '.log') + ', then retry.');
  }

  python() {
    // pythonw.exe is the windowless Python on Windows — no console window ever opens.
    return path.join(this.rootDir, 'scripts', 'whisper-server', '.venv', process.platform === 'win32' ? 'Scripts/pythonw.exe' : 'bin/python');
  }

  prepare(cfg) {
    if (this.setup) return this.setup;
    const python = fs.existsSync(this.python()) ? this.python() : (process.env.PIP_PYTHON || 'python');
    const args = ['-u', path.join(this.rootDir, 'scripts', 'audio', 'setup.py')];
    if (cfg.tts?.mode === 'api' && localEndpoint(cfg.tts.baseUrl) && cfg.manageTts !== false) args.push('--tts');
    this.setup = new Promise((resolve, reject) => {
      let setupError = '';
      const child = this.launch(python, args, { env: { ...process.env, PYTHONUTF8: '1', PYTHONUNBUFFERED: '1' }, name: 'setup', onLine: (line) => {
        if (!line.startsWith('PIP_AUDIO ')) return;
        try {
          const p = JSON.parse(line.slice(14));
          if (p.stage === 'error') setupError = p.message;
          for (const kind of ['stt', 'tts']) if (['installing', 'downloading'].includes(this.states[kind].state)) this.update(kind, { state: p.stage === 'prepared' ? 'starting' : p.stage, message: p.message });
        } catch {}
      } });
      const timer = setTimeout(() => { this.stopChild(child); reject(new Error('Local voice setup timed out. Check the internet connection and ' + path.join(this.logDir, 'setup.log'))); }, 600000);
      child.once('error', (err) => { clearTimeout(timer); reject(new Error('Python could not start. Install Python 3.10–3.13, then retry. ' + err.message)); });
      child.once('exit', (code) => { clearTimeout(timer); code === 0 ? resolve() : reject(new Error(setupError || 'Local voice setup failed. Check ' + path.join(this.logDir, 'setup.log'))); });
    }).finally(() => { this.setup = null; });
    return this.setup;
  }

  launch(command, args, { env, name, onLine }) {
    fs.mkdirSync(this.logDir, { recursive: true });
    const log = fs.createWriteStream(path.join(this.logDir, name + '.log'), { flags: 'a' });
    log.write('\n[' + new Date().toISOString() + '] starting ' + name + '\n');
    // CREATE_NO_WINDOW (0x08000000) guarantees no console window for the child on Windows.
    const spawnOpts = { cwd: this.rootDir, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], env };
    if (process.platform === 'win32') spawnOpts.creationFlags = 0x08000000;
    const child = spawn(command, args, spawnOpts);
    this.children.add(child);
    let partial = '';
    child.stdout.on('data', (data) => {
      log.write(data);
      if (onLine) {
        partial += data.toString();
        const lines = partial.split(/\r?\n/); partial = lines.pop();
        for (const line of lines) onLine(line);
      }
    });
    child.stderr.on('data', (data) => log.write(data));
    child.once('error', (err) => { child.spawnError = err; log.write(err.message + '\n'); });
    child.once('close', () => { this.children.delete(child); log.end(); });
    return child;
  }

  stopChild(child) {
    if (!child || child.exitCode != null || child.killed || !child.pid) return;
    try {
      if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(child.pid), '/t', '/f'], { windowsHide: true, timeout: 5000, stdio: 'ignore' });
      else child.kill('SIGTERM');
    } catch {}
  }

  stop() {
    this.closing = true;
    for (const child of this.children) this.stopChild(child);
    this.services.clear();
  }
}

let active = null;
function setAudioServices(manager) { active = manager; }
async function ensureAudioReady(kind, cfg) { if (active) await active.ensure(kind, cfg); }

module.exports = { AudioServices, localEndpoint, transcriptionEndpoint, setAudioServices, ensureAudioReady };
