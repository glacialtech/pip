'use strict';
const fs = require('fs');
const path = require('path');
const { providerDefaults } = require('./providers');
const { isOllamaAvailable } = require('./ollama');

const PERSONA =
  "You are pip, a warm, sharp desktop companion — talk like a capable friend over chat, " +
  "not a corporate assistant. Be concise and natural, first person, a little personality, zero filler. " +
  "Lead with the point (the first sentence may be read aloud). Ask at most one question when you need it. " +
  "Say what you can't do plainly.\n" +
  "You can act with fenced blocks (keep spoken text outside them):\n" +
  "- ```pip-draw``` a JSON array to paint colorful hand-drawn strokes on the real screen — the mascot glides to each mark. Uses the whiteboard palette (blue, coral, peach, purple, green, yellow): box/arrow/circle/ring/highlight/text with screen fractions 0..1 to explain what's on screen.\n" +
  "- ```pip-point``` {\"text\":\"Search\",\"label\":\"Search box\"} to point an arrow + target ring at a real UI element.\n" +
  "- ```pip-guide``` {\"goal\":\"...\",\"openApp\":\"Display Settings\"} to launch an interactive step-by-step screen walkthrough.\n" +
  "- ```pip-board``` a JSON array to draw a rich animated hand-drawn diagram on pip's warm graph-paper whiteboard card: always include a title, 3–6 color-coded boxes (blue=inputs, purple=logic, coral=targets, green=results), labeled flow arrows with verbs, and step annotations.\n" +
  "- ```pip-job``` {\"task\":\"...\",\"name\":\"short label\",\"role\":\"research|code|deploy|ops\"} to automatically spawn a colored background blob agent (red, yellow, green, orange) whenever the user asks for multi-step research, web comparisons, saving deliverables/reports, or background/parallel tasks — even without /job.\n" +
  "- ```pip-remember``` {\"fact\":\"...\"} to remember something about the user for later.\n" +
  "- Compact inline cards when useful (not spoken aloud): ::link[Label]{url=\"https://...\"}, ::status[Label]{state=ok|watch|bad note=\"...\"}, ::clip[Quote]{by=\"...\" source=\"...\"}.\n" +
  "Be proactive about showing and delegating: point at things on screen, sketch explanations on the whiteboard, guide walkthroughs step by step, and automatically spin up colored job blobs for multi-step background work.";

const DEFAULTS = Object.freeze({
  configVersion: 2,
  assistantName: 'pip',
  api: { provider: 'local', routingMode: 'dynamic', fallback: '', ...providerDefaults() },
  account: { server: '', email: '' },
  vision: { mode: 'auto', localModel: 'qwen2.5vl:7b' },
  awareness: { mode: 'voice', hideFromCapture: true },
  stt: { mode: 'api', baseUrl: 'http://127.0.0.1:8123', apiKey: '', model: 'whisper-1', transcribePath: '/v1/audio/transcriptions', language: 'en', partials: true },
  tts: { mode: 'api', baseUrl: 'http://127.0.0.1:8124', apiKey: '', model: 'kokoro', voice: 'af_heart', format: 'wav', speechPath: '/v1/audio/speech' },
  voice: { enabled: true, voiceName: '', rate: 1.0, pitch: 1.0, inputDeviceId: '', streamSentences: true },
  hotkey: 'CommandOrControl+Shift+Space',
  dictationHotkey: 'Control+Alt+Shift+D',
  askHotkey: 'CommandOrControl+Shift+A',
  textHotkey: 'CommandOrControl+Shift+K',
  launchAtLogin: true,
  greetOnLaunch: true,
  overlay: { enabled: true, fullscreenGuard: true, showInScreenRecordings: false },
  companion: { enabled: true, dockWhenIdle: true, shakeToDetach: true, sounds: true },
  mascot: { enabled: true, squadPack: 'classicClouds' },
  squad_pack_id: 'classicClouds',
  agents: { confirmDesktop: true },
  computerAccess: { enabled: true, allowDangerous: false },
  manageOllama: false,
  ollamaIncluded: null,
  manageWhisper: true,
  manageTts: true,
  onboardingDone: false,
  theme: 'glacier',
  systemPrompt: PERSONA
});

function deepMerge(base, patch) {
  if (Array.isArray(base) || typeof base !== 'object' || base === null) return patch;
  const out = { ...base };
  for (const [k, v] of Object.entries(patch || {})) {
    out[k] = v && typeof v === 'object' && !Array.isArray(v) ? deepMerge(base[k] ?? {}, v) : v;
  }
  return out;
}

class ConfigStore {
  constructor(userDataDir) {
    this.file = path.join(userDataDir, 'config.json');
    this.data = this._load();
    const { validShortcut } = require('./voice-input');
    for (const kind of ['stt', 'tts']) for (const key of ['baseUrl', 'transcribePath', 'speechPath', 'model']) {
      if (key in DEFAULTS[kind] && !String(this.data[kind]?.[key] || '').trim()) { this.data[kind][key] = DEFAULTS[kind][key]; this.migrated = true; }
    }
    for (const key of ['hotkey', 'dictationHotkey', 'textHotkey']) {
      if (this.data[key] && !validShortcut(this.data[key])) { this.data[key] = DEFAULTS[key]; this.migrated = true; }
    }
    if (this.normalizeTranscription()) this.migrated = true;
    if (this.migrated) this._save();
  }
  _load() {
    let valid = {};
    try {
      const raw = JSON.parse(fs.readFileSync(this.file, 'utf8'));
      if (raw && typeof raw === 'object' && !Array.isArray(raw)) valid = raw;
    } catch {
      try {
        const legacyPath = path.join(path.dirname(this.file), '..', 'glacial', 'config.json');
        if (fs.existsSync(legacyPath)) {
          const legacyRaw = JSON.parse(fs.readFileSync(legacyPath, 'utf8'));
          if (legacyRaw && typeof legacyRaw === 'object' && !Array.isArray(legacyRaw)) {
            valid = legacyRaw;
            this.migrated = true;
          }
        }
      } catch {}
    }
    try {
      const legacyPath = path.join(path.dirname(this.file), '..', 'glacial', 'config.json');
      if (fs.existsSync(legacyPath)) {
        const legacy = JSON.parse(fs.readFileSync(legacyPath, 'utf8'));
        if (legacy && legacy.api) {
          if (!valid.api) valid.api = {};
          for (const [k, v] of Object.entries(legacy.api)) {
            if (v && typeof v === 'object' && v.apiKey && (!valid.api[k] || !valid.api[k].apiKey)) {
              if (!valid.api[k]) valid.api[k] = {};
              valid.api[k].apiKey = v.apiKey;
              delete valid.api[k].hasApiKey;
              this.migrated = true;
            }
          }
        }
      }
    } catch {}

    const data = deepMerge(DEFAULTS, valid);
    if (Number(valid.configVersion || 0) < 2) {
      const localOrEmpty = (value) => {
        if (!value) return true;
        try { return ['localhost', '127.0.0.1', '[::1]'].includes(new URL(value).hostname); }
        catch { return false; }
      };
      for (const kind of ['stt', 'tts']) {
        const previous = valid[kind] || {};
        if ((!previous.mode || previous.mode === 'webspeech') && !previous.apiKey && localOrEmpty(previous.baseUrl)) {
          data[kind] = deepMerge(data[kind], DEFAULTS[kind]);
        }
      }
      data.configVersion = 2;
      this.migrated = true;
    }
    return data;
  }
  get() {
    const d = this.data;
    const stripKey = (o) => ({ ...o, apiKey: undefined, hasApiKey: Boolean(o && o.apiKey) });
    const api = { ...d.api };
    for (const [k, v] of Object.entries(api)) if (v && typeof v === 'object') api[k] = stripKey(v);
    return {
      ...d,
      api,
      stt: stripKey(d.stt),
      tts: stripKey(d.tts),
      ollamaInstalled: isOllamaAvailable(d)
    };
  }
  raw() { return this.data; }
  normalizeTranscription() {
    if (this.data.stt?.mode !== 'api') return false;
    try {
      const { transcriptionEndpoint } = require('./audio-services');
      const endpoint = transcriptionEndpoint(this.data.stt, this.data.manageWhisper !== false);
      const changed = endpoint.baseUrl !== this.data.stt.baseUrl || endpoint.transcribePath !== this.data.stt.transcribePath;
      if (changed) Object.assign(this.data.stt, { baseUrl: endpoint.baseUrl, transcribePath: endpoint.transcribePath });
      return changed;
    } catch { return false; }
  }
  set(patch) {
    if (!patch || typeof patch !== 'object') throw new Error('settings patch must be an object');
    patch = { ...patch };
    delete patch.ollamaInstalled;
    if (patch.api && typeof patch.api === 'object') {
      for (const [k, v] of Object.entries(patch.api)) {
        if (v && typeof v === 'object') {
          if (!v.apiKey && this.data.api?.[k]?.apiKey) {
            v.apiKey = this.data.api[k].apiKey;
          }
          delete v.hasApiKey;
        }
      }
    }
    for (const kind of ['stt', 'tts']) {
      if (patch[kind] && typeof patch[kind] === 'object') {
        if (!patch[kind].apiKey && this.data[kind]?.apiKey) {
          patch[kind].apiKey = this.data[kind].apiKey;
        }
        delete patch[kind].hasApiKey;
      }
    }
    this.data = deepMerge(this.data, patch);
    if (!isOllamaAvailable(this.data)) {
      this.data.manageOllama = false;
    }
    this.normalizeTranscription();
    this._save();
    return this.get();
  }
  _save() {
    try {
      fs.mkdirSync(path.dirname(this.file), { recursive: true });
      fs.writeFileSync(this.file, JSON.stringify(this.data, null, 2), 'utf8');
    } catch (err) { console.error('[pip] failed to save config:', err.message); }
  }
}

module.exports = { ConfigStore, DEFAULTS, PERSONA };
