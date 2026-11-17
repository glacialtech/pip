const fs = require('fs');
const path = require('path');
const { spawn, execFile } = require('child_process');

function resolveNativeBinary() {
  const candidates = [
    process.resourcesPath ? path.join(process.resourcesPath, 'runtime', 'scripts', 'pip-native.exe') : null,
    path.join(__dirname, '..', '..', 'scripts', 'pip-native.exe'),
    path.join(process.cwd(), 'scripts', 'pip-native.exe'),
  ].filter(Boolean);
  for (const candidate of candidates) {
    try {
      if (fs.existsSync(candidate)) return candidate;
    } catch {}
  }
  return null;
}

class NativeBridge {
  constructor() {
    this.binaryPath = resolveNativeBinary();
    this.proc = null;
    this.nextId = 1;
    this.pending = new Map();
    this.buffer = '';
  }

  isAvailable() {
    if (!this.binaryPath) {
      this.binaryPath = resolveNativeBinary();
    }
    return Boolean(this.binaryPath);
  }

  _ensureDaemon() {
    if (this.proc && !this.proc.killed) return this.proc;
    if (!this.isAvailable()) return null;

    const child = spawn(this.binaryPath, ['--daemon'], {
      stdio: ['pipe', 'pipe', 'ignore'],
      windowsHide: true,
    });
    child.unref();
    if (child.stdin && typeof child.stdin.unref === 'function') child.stdin.unref();
    if (child.stdout && typeof child.stdout.unref === 'function') child.stdout.unref();

    child.stdout.setEncoding('utf8');
    child.stdout.on('data', (chunk) => {
      this.buffer += chunk;
      let idx;
      while ((idx = this.buffer.indexOf('\n')) !== -1) {
        const line = this.buffer.slice(0, idx).trim();
        this.buffer = this.buffer.slice(idx + 1);
        if (!line) continue;
        try {
          const msg = JSON.parse(line);
          const entry = this.pending.get(msg.id);
          if (entry) {
            this.pending.delete(msg.id);
            clearTimeout(entry.timer);
            if (this.pending.size === 0 && child.stdout && typeof child.stdout.unref === 'function') {
              child.stdout.unref();
            }
            if (msg.ok) entry.resolve(msg.data);
            else entry.reject(new Error(msg.error || 'Native daemon command failed'));
          }
        } catch {}
      }
    });

    const cleanup = () => {
      this.proc = null;
      for (const [, entry] of this.pending) {
        clearTimeout(entry.timer);
        entry.reject(new Error('Native daemon exited'));
      }
      this.pending.clear();
    };
    child.on('exit', cleanup);
    child.on('error', cleanup);
    this.proc = child;
    return child;
  }

  request(cmd, payload = {}, timeoutMs = 4000) {
    const child = this._ensureDaemon();
    if (!child || !child.stdin) {
      return Promise.reject(new Error('pip-native.exe unavailable'));
    }
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      if (child.stdout && typeof child.stdout.ref === 'function') {
        child.stdout.ref();
      }
      const timer = setTimeout(() => {
        this.pending.delete(id);
        if (this.pending.size === 0 && child.stdout && typeof child.stdout.unref === 'function') {
          child.stdout.unref();
        }
        reject(new Error(`Native command ${cmd} timed out`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      try {
        child.stdin.write(JSON.stringify({ id, cmd, ...payload }) + '\n');
      } catch (err) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(err);
      }
    });
  }

  execOnce(args, timeoutMs = 4000) {
    if (!this.isAvailable()) {
      return Promise.reject(new Error('pip-native.exe unavailable'));
    }
    return new Promise((resolve, reject) => {
      execFile(
        this.binaryPath,
        args,
        { windowsHide: true, timeout: timeoutMs, maxBuffer: 2 * 1024 * 1024 },
        (err, stdout) => {
          if (err) reject(err);
          else resolve((stdout || '').trim());
        },
      );
    });
  }

  stop() {
    if (this.proc && !this.proc.killed) {
      try {
        this.proc.kill();
      } catch {}
    }
    this.proc = null;
  }
}

module.exports = new NativeBridge();
module.exports.NativeBridge = NativeBridge;
module.exports.resolveNativeBinary = resolveNativeBinary;
