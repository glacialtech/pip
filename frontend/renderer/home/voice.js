(function (root) {
  'use strict';
  const cleanSpeech = (text) => String(text || '').replace(/```[\s\S]*?(?:```|$)/g, '').replace(/::(?:link|clip|status)\[([^\]]*)\]\{[^}]*\}/g, '$1').replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').replace(/[*#`_]/g, '').trim();
  class SentenceQueue {
    constructor({ synthesize, play, onError = () => {}, enabled = () => true }) { this.synthesize = synthesize; this.play = play; this.onError = onError; this.enabled = enabled; this.generation = 0; this.reset(); }
    reset() { this.generation++; this.buffer = ''; this.received = ''; this.rendered = ''; this.spoken = ''; this.tail = Promise.resolve(); this.used = false; }
    enqueue(text) {
      const sentence = cleanSpeech(text); if (!sentence || !this.enabled()) return;
      const generation = this.generation; this.used = true; this.spoken += sentence + ' ';
      const prepared = Promise.resolve().then(() => generation === this.generation ? this.synthesize(sentence) : null);
      prepared.catch(() => {});
      this.tail = this.tail.then(async () => { if (generation !== this.generation) return; const audio = await prepared; if (audio && generation === this.generation) await this.play(audio, generation); }).catch((error) => { if (generation === this.generation) { this.generation++; this.onError(error); } });
    }
    delta(delta) {
      this.received += delta; const visible = String(this.received).replace(/```[\s\S]*?(?:```|$)/g, '');
      if (visible.startsWith(this.rendered)) this.buffer += visible.slice(this.rendered.length); this.rendered = visible;
      let match;
      while ((match = this.buffer.match(/^([\s\S]*?[.!?](?:["'’”)]?))\s+(?=[A-Z0-9\n])/))) { this.enqueue(match[1]); this.buffer = this.buffer.slice(match[0].length); }
      if (this.buffer.length > 280) { const at = this.buffer.lastIndexOf(' ', 240); if (at > 80) { this.enqueue(this.buffer.slice(0, at)); this.buffer = this.buffer.slice(at).trimStart(); } }
    }
    finish(text) {
      const final = String(text || '');
      if (final.startsWith(this.received)) { const visible = final.replace(/```[\s\S]*?(?:```|$)/g, ''); this.buffer += visible.slice(this.rendered.length); }
      else if (!this.used) this.buffer = final;
      else if (cleanSpeech(final) !== cleanSpeech(this.received)) this.buffer = final;
      this.enqueue(this.buffer); this.buffer = ''; return this.tail;
    }
  }
  function createVoiceController(ctx) {
    const g = ctx.g, $ = (id) => document.getElementById(id);
    let capture = null, captureGeneration = 0, audio = null, audioUrl = null, resolvePlayback = null, manualVersion = 0;
    let levelCtx = null, levelSrc = null, levelNode = null, levelSink = null, lastLevelAt = 0;
    function ensureLevelCtx() {
      const AC = root.AudioContext || root.webkitAudioContext; if (!AC) return null;
      if (!levelCtx) { try { levelCtx = new AC(); } catch { return null; } }
      if (levelCtx.state === 'suspended') levelCtx.resume().catch(() => {});
      return levelCtx;
    }
    function startLevelTap(stream, session) {
      stopLevelTap();
      const ctx = ensureLevelCtx(); if (!ctx || !stream) return;
      try {
        levelSrc = ctx.createMediaStreamSource(stream);
        levelNode = ctx.createScriptProcessor(1024, 1, 1);
        levelSink = ctx.createGain(); levelSink.gain.value = 0;
        levelSrc.connect(levelNode); levelNode.connect(levelSink); levelSink.connect(ctx.destination);
        const vad = Boolean(session) && session.mode === 'chat';
        const startedAt = performance.now();
        let spoke = false, lastVoiceAt = startedAt, autostopped = false;
        levelNode.onaudioprocess = (ev) => {
          const buf = ev.inputBuffer.getChannelData(0);
          let sum = 0; for (let i = 0; i < buf.length; i++) sum += buf[i] * buf[i];
          const rms = Math.sqrt(sum / buf.length);
          const level = Math.max(0, Math.min(1, Math.pow(rms * 3.4, 0.7)));
          const now = performance.now();
          if (now - lastLevelAt >= 33) {
            lastLevelAt = now;
            try { const p = g.emitVoiceLevel && g.emitVoiceLevel(level); if (p && p.catch) p.catch(() => {}); } catch {}
          }
          if (!vad || autostopped) return;
          if (level > 0.2) { spoke = true; lastVoiceAt = now; }
          else if (level > 0.12) { lastVoiceAt = now; }
          if (spoke && now - startedAt > 600 && now - lastVoiceAt > 1200) {
            autostopped = true;
            try { if (current(session) && session.recording) stop(); } catch {}
          }
        };
      } catch {}
    }
    function stopLevelTap() {
      try { if (levelNode) levelNode.onaudioprocess = null; } catch {}
      try { levelSrc && levelSrc.disconnect(); } catch {}
      try { levelNode && levelNode.disconnect(); } catch {}
      try { levelSink && levelSink.disconnect(); } catch {}
      levelSrc = levelNode = levelSink = null;
      try { const p = g.emitVoiceLevel && g.emitVoiceLevel(0); if (p && p.catch) p.catch(() => {}); } catch {}
    }
    const queue = new SentenceQueue({ enabled: () => ctx.settings()?.voice?.enabled !== false && ctx.settings()?.tts?.mode === 'api', synthesize: (text) => g.speak(text), play, onError: failSpeech });
    function state(next) { g.setState(next).catch(() => {}); }
    function failSpeech(error) { stopAudio(); ctx.status('Voice unavailable, open Voice settings'); ctx.announce(error.message || 'Local speech is unavailable.', true); }
    function stopAudio() {
      manualVersion++;
      if (audio) { audio.pause(); audio.onended = null; audio.onerror = null; audio = null; }
      if (audioUrl) { URL.revokeObjectURL(audioUrl); audioUrl = null; }
      if (resolvePlayback) { resolvePlayback(); resolvePlayback = null; }
      try { root.speechSynthesis?.cancel(); } catch {}
    }
    function stopSpeech() { queue.reset(); stopAudio(); if (!ctx.pending() && !capture) state('idle'); }
    function play(data, generation) {
      if (generation !== queue.generation) return Promise.resolve();
      stopAudio(); audioUrl = URL.createObjectURL(new Blob([data.data], { type: data.mime || 'audio/wav' })); audio = new Audio(audioUrl); audio.playbackRate = 1;
      return new Promise((resolve, reject) => {
        const current = audio; resolvePlayback = resolve;
        const done = () => { if (audio === current) { if (audioUrl) URL.revokeObjectURL(audioUrl); audioUrl = null; audio = null; resolvePlayback = null; } if (!capture && !ctx.pending()) state('idle'); resolve(); };
        current.onended = done; current.onerror = () => { done(); reject(new Error('The voice audio could not play.')); };
        current.play().then(() => { if (audio === current) { ctx.status(''); state('speaking'); } }).catch((error) => { done(); reject(error); });
      });
    }
    async function speak(text, force = false) {
      const cfg = ctx.settings(); if (!text || (!force && cfg?.voice?.enabled === false)) return false;
      stopSpeech(); const mode = cfg?.tts?.mode || 'api', spoken = cleanSpeech(text); if (!spoken) return false;
      if (mode === 'off') { if (force) ctx.announce('Choose a voice engine in Settings → Voice.'); return false; }
      if (mode === 'webspeech') {
        if (!root.speechSynthesis) { ctx.announce('System speech is unavailable. Choose Local neural voice in Settings → Voice.', true); return false; }
        const utterance = new SpeechSynthesisUtterance(spoken); utterance.rate = Number(cfg.voice.rate) || 1; utterance.pitch = Number(cfg.voice.pitch) || 1;
        utterance.voice = root.speechSynthesis.getVoices().find((v) => v.name === cfg.voice.voiceName) || null;
        utterance.onstart = () => state('speaking'); utterance.onend = () => { if (!ctx.pending() && !capture) state('idle'); }; root.speechSynthesis.speak(utterance); return true;
      }
      const generation = queue.generation;
      try { ctx.status('Preparing pip’s voice…'); const result = await g.speak(spoken); if (generation !== queue.generation) return false; await play(result, generation); return true; }
      catch (error) { if (generation === queue.generation) failSpeech(error); return false; }
    }
    function beginTurn() { stopSpeech(); }
    function delta(text) { queue.delta(text); }
    function complete(text) { if (ctx.settings()?.tts?.mode === 'webspeech') return speak(text); return queue.finish(text); }
    function setMic(on, busy = false) { ctx.listening(on); $('micBtn').classList.toggle('active', on); $('micBtn').disabled = busy; $('micBtn').setAttribute('aria-pressed', String(on)); $('micBtn').setAttribute('aria-label', on ? 'Finish recording' : 'Start recording'); }
    function current(session) { const context = ctx.context(); return capture === session && session.generation === captureGeneration && !session.discarded && (session.mode === 'dictation' || session.mode === 'clipboard' || (session.navigation === context.navigation && session.composer === context.composer && session.threadId === context.threadId)); }
    function release(session) { if (capture !== session) return; capture = null; setMic(false); ctx.status(''); if (!ctx.pending()) state('idle'); }
    function discard() {
      captureGeneration++; const old = capture; capture = null; setMic(false); if (!old) return;
      old.discarded = true; try { old.recognition?.abort(); } catch {} try { if (old.recorder?.state !== 'inactive') old.recorder?.stop(); } catch {}
      old.stream?.getTracks().forEach((track) => track.stop()); stopLevelTap(); ctx.status(''); if (!ctx.pending()) state('idle');
    }
    async function accept(session, text) {
      if (!current(session)) return; release(session); const value = String(text || '').trim();
      if (!value) { ctx.announce('No speech detected. Try speaking a little closer to the microphone.'); return; }
      if (session.mode === 'clipboard') { try { const r = await g.copyDictation(value); ctx.announce(r?.copied ? (r.style ? r.message : 'Copied to clipboard') : (r?.message || 'Could not copy to clipboard. Try again.'), !r?.copied); } catch (error) { ctx.announce(error.message, true); } }
      else if (session.mode === 'dictation') { try { const r = await g.finishDictation(value); if (r?.ok === false) ctx.announce(r.copied ? 'Focus changed, dictation copied to clipboard.' : (r.message || 'Could not insert dictation. Click into the text field and try again.'), true); else ctx.announce(r?.style ? 'Rewritten and inserted' : 'Dictation inserted'); } catch (error) { ctx.announce(error.message, true); } }
      else await ctx.send(value);
    }
    async function start({ mode = 'chat', interrupt = false } = {}) {
      if (capture?.recording) return;
      if (ctx.pending()) { if (!interrupt) { ctx.announce('Stop the current response before recording.'); return; } await g.cancelChat().catch(() => {}); ctx.cancelPending(); }
      if (ctx.settings()?.stt?.mode === 'off') { ctx.announce('Turn on transcription in Settings → Microphone.'); return; }
      discard(); stopSpeech(); if (mode === 'chat') g.precaptureScreen?.().catch(() => {});
      const context = ctx.context(); const session = capture = { ...context, generation: ++captureGeneration, mode, recording: true, discarded: false, stream: null, recorder: null };
      setMic(true); ctx.status(mode === 'clipboard' ? 'Listening… release the shortcut to copy the transcript' : mode === 'dictation' ? 'Dictating into your previous app… release the shortcut to insert' : 'Listening… release the shortcut or click the microphone to send'); state('listening');
      if (ctx.settings()?.stt?.mode === 'webspeech') return webSpeech(session);
      let stream;
      try {
        const deviceId = ctx.settings()?.voice?.inputDeviceId;
        stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, ...(deviceId ? { deviceId: { exact: deviceId } } : {}) } });
        if (!current(session) || !session.recording) { stream.getTracks().forEach((track) => track.stop()); return; }
        session.stream = stream; startLevelTap(stream, session); const chunks = [], recorder = session.recorder = new MediaRecorder(stream);
        let interimBusy = false, interimSlow = false;
        recorder.ondataavailable = async (event) => {
          if (event.data.size) chunks.push(event.data);
          if (interimBusy || interimSlow || !chunks.length || !session.recording || !current(session) || ctx.settings()?.stt?.partials === false) return;
          interimBusy = true; const t0 = performance.now();
          try {
            const soFar = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' });
            const bytes = await soFar.arrayBuffer();
            if (!session.recording || !current(session)) return;
            const text = await g.transcribe(bytes, soFar.type);
            if (text && text.trim() && session.recording && current(session)) { session.interim = text.trim(); ctx.status(text.trim()); }
          } catch {}
          finally { interimBusy = false; if (performance.now() - t0 > 2500) interimSlow = true; }
        };
        recorder.onstop = async () => {
          stream.getTracks().forEach((track) => track.stop()); stopLevelTap(); if (!current(session)) return;
          session.recording = false; const blob = new Blob(chunks, { type: recorder.mimeType || 'audio/webm' });
          if (!blob.size) return release(session);
          setMic(false, true); ctx.status(session.interim ? `“${session.interim}”` : 'Transcribing with Whisper…'); state('thinking');
          try { const bytes = await blob.arrayBuffer(); if (!current(session)) return; const text = await g.transcribe(bytes, blob.type); await accept(session, text); }
          catch (error) { if (current(session)) { release(session); ctx.status('Transcription unavailable, open Microphone settings'); ctx.announce(error.message, true); } }
        };
        stream.getAudioTracks().forEach((track) => track.addEventListener('ended', () => { if (current(session) && session.recording) { discard(); ctx.announce('Microphone disconnected. Choose another input and try again.', true); } }));
        recorder.start(1200);
      } catch (error) { stream?.getTracks().forEach((track) => track.stop()); if (current(session)) { discard(); ctx.announce(`Microphone unavailable: ${error.message}. Check mic permissions or pick another input in Settings → Microphone.`, true); } }
    }
    function webSpeech(session) {
      const Recognition = root.SpeechRecognition || root.webkitSpeechRecognition;
      if (!Recognition) { discard(); ctx.announce('Browser recognition is unavailable. Choose Whisper.', true); return; }
      const recognition = session.recognition = new Recognition(); recognition.lang = ctx.settings()?.stt?.language || 'en-US'; recognition.interimResults = true; recognition.continuous = false; let text = '';
      recognition.onresult = (event) => { if (!current(session)) return; text = [...event.results].map((result) => result[0].transcript).join(' '); ctx.status(text || 'Listening…'); };
      recognition.onerror = (event) => { if (current(session) && event.error !== 'aborted') { release(session); ctx.announce(`Speech recognition failed (${event.error}). Try again, or choose Local Whisper in Settings → Microphone.`, true); } };
      recognition.onend = () => accept(session, text); try { recognition.start(); } catch (error) { discard(); ctx.announce(error.message, true); }
    }
    function stop(discarded = false) { if (discarded) return discard(); const session = capture; if (!session) return; session.recording = false; setMic(false, true); if (session.recognition) session.recognition.stop(); else if (session.recorder && session.recorder.state !== 'inactive') session.recorder.stop(); else discard(); }
    function toggle() { return capture?.recording ? stop() : start(); }
    async function devices() {
      const el = $('voice_input'); if (!el || !navigator.mediaDevices?.enumerateDevices) return;
      try { const inputs = (await navigator.mediaDevices.enumerateDevices()).filter((d) => d.kind === 'audioinput'); el.replaceChildren(new Option('Default microphone', '')); for (const [index, device] of inputs.entries()) el.appendChild(new Option(device.label || `Microphone ${index + 1}`, device.deviceId)); el.value = ctx.settings()?.voice?.inputDeviceId || ''; }
      catch (error) { el.title = error.message; }
    }
    navigator.mediaDevices?.addEventListener('devicechange', devices);
    g.onVoiceCommand?.((command) => { if (command.phase === 'start') start({ mode: command.mode || 'chat', interrupt: true }); else if (command.phase === 'end') stop(); else if (command.phase === 'cancel') { discard(); stopSpeech(); } });
    return { speak, stopSpeech, beginTurn, delta, complete, discard, toggle, start, stop, devices, isSpeaking: () => Boolean(audio), isRecording: () => Boolean(capture?.recording) };
  }
  if (typeof module !== 'undefined' && module.exports) module.exports = { SentenceQueue, cleanSpeech };
  if (root) root.createVoiceController = createVoiceController;
})(typeof window !== 'undefined' ? window : null);
