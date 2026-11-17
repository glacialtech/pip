// Real local neural speech -> Whisper transcription. Uses isolated ports, and
// always stops the helper processes this test launched. No microphone required.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { AudioServices, setAudioServices } = require('../../src/main/audio-services');
const { transcribe, speak } = require('../../src/main/llm');
const { fetchAudioCatalog } = require('../../src/main/audio-catalog');

async function main() {
  const manager = new AudioServices();
  setAudioServices(manager);
  const cfg = {
    stt: { mode: 'api', baseUrl: 'http://127.0.0.1:18123', model: 'whisper-1', language: 'en' },
    tts: { mode: 'api', baseUrl: 'http://127.0.0.1:18124', model: 'kokoro', voice: 'af_heart', format: 'wav' },
    manageWhisper: true, manageTts: true,
    voice: { rate: 1 }, audioStartupTimeoutMs: 240000
  };
  let last = '';
  manager.on('status', (s) => {
    const line = `STT ${s.stt.state} / TTS ${s.tts.state}`;
    if (line !== last) { console.log(line); last = line; }
  });
  try {
    const started = Date.now();
    const warmup = await manager.warmup(cfg);
    for (const r of warmup) if (r.status === 'rejected') throw r.reason;
    assert.equal(manager.status().stt.state, 'ready');
    assert.equal(manager.status().tts.state, 'ready');
    const models = await fetchAudioCatalog(cfg, 'stt');
    const voices = await fetchAudioCatalog(cfg, 'tts', {}, true);
    assert.ok(models.some((item) => item.id === 'small.en'));
    assert.ok(voices.some((item) => item.id === 'af_heart'));
    console.log(JSON.stringify({ whisperModels: models.length, speakingVoices: voices.length }));
    const alternate = voices.find((item) => item.id === 'am_michael') || voices.find((item) => item.id !== 'af_heart');
    assert.ok(alternate);
    const other = await speak({ cfg: { ...cfg, tts: { ...cfg.tts, voice: alternate.id } }, text: 'This is another Pip voice.' });
    assert.ok(other.data.byteLength > 1000);
    console.log(JSON.stringify({ selectedVoiceVerified: alternate.id }));
    const sentence = 'Hello, I am Pip. I can hear your voice and speak naturally.';
    const synthesized = Date.now();
    const audio = await speak({ cfg, text: sentence });
    const wav = Buffer.from(audio.data);
    assert.equal(audio.mime, 'audio/wav');
    assert.equal(wav.toString('ascii', 0, 4), 'RIFF');
    assert.ok(wav.length > 24000, 'Expected audible speech, not an empty WAV');
    const output = path.join(__dirname, 'output');
    fs.mkdirSync(output, { recursive: true });
    const sample = path.join(output, 'pip-natural-voice.wav');
    fs.writeFileSync(sample, wav);
    console.log(JSON.stringify({ synthesisMs: Date.now() - synthesized, wavBytes: wav.length, sample }));
    const text = await transcribe({ cfg, audioBuffer: wav, mime: 'audio/wav' });
    assert.match(text, /hear.*voice/i);
    console.log(JSON.stringify({ ok: true, transcript: text, elapsedMs: Date.now() - started }));
    const webmPath = path.join(output, 'pip-microphone.webm');
    const encoded = spawnSync(manager.python(), [path.join(__dirname, 'encode_webm.py'), sample, webmPath], { windowsHide: true, encoding: 'utf8' });
    assert.equal(encoded.status, 0, encoded.stderr || 'Could not encode browser-style WebM');
    const webmText = await transcribe({ cfg, audioBuffer: fs.readFileSync(webmPath), mime: 'audio/webm;codecs=opus' });
    assert.match(webmText, /hear.*voice/i);
    console.log(JSON.stringify({ browserWebm: true, transcript: webmText }));
    // User-owned servers must survive manager.stop().
    const borrowed = new AudioServices();
    await borrowed.ensure('tts', cfg);
    assert.equal(borrowed.status().tts.owned, false);
    borrowed.stop();
    assert.equal((await manager.health('tts', { base: cfg.tts.baseUrl })).ready, true);
    console.log('Borrowed-service ownership check passed.');
  } finally {
    manager.stop();
    setAudioServices(null);
  }
  assert.equal((await manager.health('tts', { base: cfg.tts.baseUrl })).reachable, false);
  assert.equal((await manager.health('stt', { base: cfg.stt.baseUrl })).reachable, false);
  console.log('Owned speech processes stopped successfully.');
}

main().catch((err) => { console.error(err); process.exitCode = 1; });
