(function (root, factory) {
  const mascot = factory();
  if (typeof module === 'object' && module.exports) module.exports = mascot;
  else root.Mascot = mascot;
})(typeof window !== 'undefined' ? window : globalThis, function () {
  'use strict';
  const BASE = '../../../assets/mascot/';
  const SQUADS = Object.freeze({
    classicClouds: { id: 'classicClouds', name: 'Classic Clouds', accent: '#4c8dff', glow: 'rgba(76,141,255,.45)', filter: 'none' },
    cyberFrost: { id: 'cyberFrost', name: 'Cyber Frost', accent: '#00e5ff', glow: 'rgba(0,229,255,.45)', filter: 'hue-rotate(170deg)' },
    amberEmber: { id: 'amberEmber', name: 'Amber Ember', accent: '#ff9800', glow: 'rgba(255,152,0,.45)', filter: 'hue-rotate(35deg) saturate(1.2)' },
    emeraldSprout: { id: 'emeraldSprout', name: 'Emerald Sprout', accent: '#10b981', glow: 'rgba(16,185,129,.45)', filter: 'hue-rotate(95deg)' },
    violetNova: { id: 'violetNova', name: 'Violet Nova', accent: '#a855f7', glow: 'rgba(168,85,247,.45)', filter: 'hue-rotate(240deg)' }
  });
  function getSquad(id) { return SQUADS[id] || SQUADS.classicClouds; }
  const EXPRESSIONS = Object.freeze(['neutral', 'attentive', 'happy', 'excited', 'curious', 'confused', 'proud', 'surprised', 'sad', 'shy', 'sleepy', 'suspicious', 'angry', 'blaze', 'frightened', 'laughing']);
  const ANIMATIONS = Object.freeze(['alert', 'exclamation', 'notification', 'sleep', 'thinking', 'thinking-extra', 'wide-eyes']);
  const expr = (n) => BASE + 'expr/' + (EXPRESSIONS.includes(n) ? n : 'neutral') + '.svg';
  const anim = (n) => BASE + 'anim/' + (ANIMATIONS.includes(n) ? n : 'thinking') + '.gif';
  // Animated GIFs ignore the CSS reduced-motion rule, so swap in a matching still face.
  const STILL_FOR_ANIM = Object.freeze({ alert: 'surprised', exclamation: 'surprised', notification: 'proud', sleep: 'sleepy', thinking: 'curious', 'thinking-extra': 'curious', 'wide-eyes': 'attentive' });
  const reducedMotion = () => typeof window !== 'undefined' && Boolean(window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches);
  function still(art) {
    if (!art || !art.anim || !reducedMotion()) return art;
    return { ...art, src: expr(STILL_FOR_ANIM[art.animation] || 'curious') };
  }

  const STATE = {
    idle:      { src: expr('neutral'),  anim: false, label: 'Here', expression: 'neutral' },
    listening: { src: anim('wide-eyes'),anim: true,  label: 'Listening', animation: 'wide-eyes' },
    thinking:  { src: anim('thinking'), anim: true,  label: 'Thinking', animation: 'thinking' },
    speaking:  { src: expr('happy'),    anim: false, label: 'Talking', expression: 'happy' },
    working:   { src: anim('thinking-extra'), anim: true, label: 'Working', animation: 'thinking-extra' },
    alert:     { src: anim('alert'),    anim: true,  label: 'Heads up', animation: 'alert' },
    needs:     { src: anim('exclamation'), anim: true, label: 'Needs you', animation: 'exclamation' },
    notify:    { src: anim('notification'), anim: true, label: 'New', animation: 'notification' },
    success:   { src: anim('notification'), anim: true, label: 'Done', animation: 'notification' },
    error:     { src: anim('exclamation'), anim: true, label: 'Needs attention', animation: 'exclamation' },
    sleep:     { src: anim('sleep'),    anim: true,  label: 'Resting', animation: 'sleep' }
  };

  const TALK_CYCLE = [expr('happy'), expr('curious'), expr('excited'), expr('neutral')];

  function forBody(body) {
    const fallback = STATE[body?.state] || STATE.idle;
    if (ANIMATIONS.includes(body?.animation)) return still({ src: anim(body.animation), anim: true, label: fallback.label, animation: body.animation });
    if (EXPRESSIONS.includes(body?.expression)) return { src: expr(body.expression), anim: false, label: fallback.label, expression: body.expression };
    return still(fallback);
  }
  function validateAction(value) {
    if (!value || typeof value !== 'object' || Array.isArray(value)) return null;
    const expression = EXPRESSIONS.includes(value.expression) ? value.expression : null;
    const animation = ANIMATIONS.includes(value.animation) ? value.animation : null;
    if (!expression && !animation) return null;
    const duration = Number(value.duration ?? value.durationMs ?? 8000);
    return { expression: expression || 'neutral', animation, duration: Number.isFinite(duration) ? Math.max(600, Math.min(10000, duration)) : 8000 };
  }
  function parseBody(text) {
    const actions = [];
    const clean = String(text || '').replace(/```pip-body\s*([\s\S]*?)```/gi, (_match, raw) => {
      try {
        const value = JSON.parse(raw.trim());
        for (const item of (Array.isArray(value) ? value : [value]).slice(0, 4)) {
          const action = validateAction(item); if (action) actions.push(action);
        }
      } catch {}
      return '';
    });
    return { clean, actions };
  }
  function visibleText(value, final = false) {
    const text = String(value || '');
    let result = '', cursor = 0;
    while (cursor < text.length) {
      const open = text.indexOf('```', cursor);
      if (open < 0) { result += text.slice(cursor); break; }
      result += text.slice(cursor, open);
      const tail = text.slice(open);
      if (/^```pip-/i.test(tail)) {
        const close = text.indexOf('```', open + 3);
        if (close < 0) return result;
        cursor = close + 3;
      } else if (!final && '```pip-'.startsWith(tail.toLowerCase())) return result;
      else { result += '```'; cursor = open + 3; }
    }
    if (!final) {
      for (const suffix of ['``', '`']) if (result.endsWith(suffix)) return result.slice(0, -suffix.length);
    }
    return result;
  }
  const SYNONYMS = {
    angry: /\b(angry|anger|mad|furious|rage|grumpy)\b|😠|😡|😤/, happy: /\b(happy|smil\w*|glad|joy\w*|cheerful)\b|😊|😀|🙂/,
    surprised: /\b(surprised?|shock\w*|astonish\w*|wow)\b|😮|😲/, laughing: /\b(laugh\w*|lol|haha\w*)\b|😂|🤣/,
    sad: /\b(sad|upset|cry\w*|unhappy|down)\b|😢|😭|☹/, frightened: /\b(frightened|scared|afraid|fear\w*|terrified)\b|😱|😨/,
    excited: /\b(excited|hyped|thrilled|pumped)\b|🤩/, confused: /\b(confused|puzzled|baffled)\b|😕/,
    curious: /\b(curious|intrigued|wondering)\b|🤔/, suspicious: /\b(suspicious|sus|skeptical)\b|🤨/,
    sleepy: /\b(sleepy|tired|drowsy)\b|😴/, shy: /\b(shy|embarrass\w*|blush\w*)\b|😳/, proud: /\b(proud)\b/,
    blaze: /\b(blaze|blazing|on fire|fired up)\b|🔥/, attentive: /\b(attentive|focused)\b/, neutral: /\b(neutral|normal face|default face)\b/
  };
  function findExpression(text) {
    let best = null, at = Infinity;
    for (const [name, re] of Object.entries(SYNONYMS)) { const m = re.exec(text); if (m && m.index < at) { at = m.index; best = name; } }
    return best;
  }
  function inferExpression(userText, replyText) {
    const user = String(userText || '').toLowerCase(), reply = String(replyText || '').toLowerCase();
    const asks = /\b(expression|face|emotion|look|mood|act|be|do|show|make|go|try|change|switch)\b/.test(user);
    const fromUser = asks ? findExpression(user) : null;
    if (fromUser) return fromUser;
    const claims = /\b(expression|face|mode|changed|switch\w*|there|now|here'?s|look|feeling)\b|[, !]/.test(reply);
    return claims && reply.length < 400 ? findExpression(reply) : null;
  }
  function promptBlock(cfg, body) {
    const provider = cfg.api?.provider || 'local';
    const model = cfg.api?.[provider]?.model || 'configured model';
    return '\n\n[pip body and runtime]\n'
      + 'You are pip running in a desktop app. Your language model is ' + model + ' through ' + (provider === 'local' ? 'local Ollama' : provider) + '. '
      + 'The visible pip mascot IS your body. You follow the pointer, look attentive while listening, think while reasoning, and move toward your drawings. '
      + 'You can express yourself through this body; lifecycle animations happen automatically. Do not claim to be disembodied. You can see the screen when a frame of it is attached to the user message (captured automatically as they talk) or after using the screen tool; never pretend to see it otherwise. The auto-captured frame is ambient context only, never open with it or describe what is on screen unless the user is actually asking about the screen; otherwise just answer what they asked. '
      + 'Your body is currently ' + (body?.state || 'idle') + ', expression ' + (body?.expression || 'neutral') + (body?.animation ? ', animation ' + body.animation : '') + '.\n'
      + 'Expressions: ' + EXPRESSIONS.join(', ') + '. Animations: ' + ANIMATIONS.join(', ') + '.\n'
      + 'To express a feeling, put one hidden fenced pip-body JSON block BEFORE your natural reply:\n'
      + '```pip-body\n{"expression":"curious","duration":4000}\n```\n'
      + 'Or {"animation":"notification","expression":"proud","duration":3000}. Duration is milliseconds, 600 to 10000. '
      + 'Use curious when exploring, confused when uncertain, proud for completed work, happy for a friendly reply, and surprised for unexpected news. '
      + 'Keep actions out of spoken prose. Never print asset paths. Use only the listed names.\n'
      + 'IMPORTANT: your face only changes when you include the block. If the user asks for a face (e.g. "do an angry one"), ALWAYS start with e.g.\n'
      + '```pip-body\n{"expression":"angry","duration":8000}\n```\nthen your words. Never say you changed expression without the block.';
  }
  const JOB_PALETTE = Object.freeze({
    red:    { key: 'red',    name: 'Fenrir',   label: 'Fenrir',   hex: '#ff5c5c', filter: 'hue-rotate(148deg) saturate(1.55) brightness(1.03)' },
    yellow: { key: 'yellow', name: 'Baldr',    label: 'Baldr',    hex: '#f5c542', filter: 'hue-rotate(205deg) saturate(1.75) brightness(1.12)' },
    green:  { key: 'green',  name: 'Freya',    label: 'Freya',    hex: '#38d26b', filter: 'hue-rotate(285deg) saturate(1.38) brightness(1.04)' },
    orange: { key: 'orange', name: 'Heimdall', label: 'Heimdall', hex: '#ff9f43', filter: 'hue-rotate(176deg) saturate(1.68) brightness(1.06)' },
    purple: { key: 'purple', name: 'Skadi',    label: 'Skadi',    hex: '#a78bfa', filter: 'hue-rotate(58deg) saturate(1.38) brightness(1.04)' },
    cyan:   { key: 'cyan',   name: 'Mimir',    label: 'Mimir',    hex: '#38bdf8', filter: 'hue-rotate(335deg) saturate(1.35) brightness(1.08)' },
    pink:   { key: 'pink',   name: 'Idunn',    label: 'Idunn',    hex: '#f472b6', filter: 'hue-rotate(112deg) saturate(1.55) brightness(1.06)' },
    blue:   { key: 'blue',   name: 'Tyr',      label: 'Tyr',      hex: '#4c8dff', filter: 'hue-rotate(0deg) saturate(1.15) brightness(1.02)' }
  });
  const ROLE_TO_COLOR = Object.freeze({
    fenrir: 'red', research: 'red',
    baldr: 'yellow', deploy: 'yellow', writing: 'yellow',
    freya: 'green', code: 'green',
    heimdall: 'orange', ops: 'orange', desktop: 'orange',
    skadi: 'purple', design: 'purple', creative: 'purple',
    mimir: 'cyan', data: 'cyan', analysis: 'cyan',
    idunn: 'pink', social: 'pink', media: 'pink', qa: 'pink',
    tyr: 'blue', general: 'blue', assistant: 'blue', sync: 'blue'
  });
  function resolveJobColor(colorOrRole) {
    const raw = String(colorOrRole || '').toLowerCase().trim();
    if (JOB_PALETTE[raw]) return JOB_PALETTE[raw];
    if (ROLE_TO_COLOR[raw] && JOB_PALETTE[ROLE_TO_COLOR[raw]]) return JOB_PALETTE[ROLE_TO_COLOR[raw]];
    const byHex = Object.values(JOB_PALETTE).find((p) => p.hex.toLowerCase() === raw);
    return byHex || JOB_PALETTE.blue;
  }
  function styleJobMascot(imgEl, colorKey, stateStr = 'working') {
    const palette = resolveJobColor(colorKey);
    const moodMap = {
      working: { src: anim('thinking-extra'), anim: true, animation: 'thinking-extra' },
      thinking: { src: anim('thinking'), anim: true, animation: 'thinking' },
      waiting: { src: anim('exclamation'), anim: true, animation: 'exclamation' },
      approval: { src: anim('exclamation'), anim: true, animation: 'exclamation' },
      done: { src: expr('proud'), anim: false, expression: 'proud' },
      failed: { src: expr('sad'), anim: false, expression: 'sad' },
      error: { src: expr('sad'), anim: false, expression: 'sad' },
      paused: { src: expr('sleepy'), anim: false, expression: 'sleepy' },
      stopped: { src: expr('sleepy'), anim: false, expression: 'sleepy' },
      idle: { src: expr('neutral'), anim: false, expression: 'neutral' }
    };
    const art = still(moodMap[String(stateStr || 'working').toLowerCase()] || moodMap.working);
    if (imgEl) {
      if (imgEl.getAttribute?.('src') !== art.src) {
        imgEl.src = art.src;
        imgEl.setAttribute?.('src', art.src);
      }
      imgEl.style.filter = `${palette.filter} drop-shadow(0 4px 10px rgba(0, 0, 0, .45))`;
    }
    return { ...palette, ...art };
  }

  return {
    base: BASE, EXPRESSIONS, ANIMATIONS, squads: SQUADS, getSquad,
    JOB_PALETTE, resolveJobColor, styleJobMascot,
    expr, anim, STATE, TALK_CYCLE, forBody, validateAction, parseBody, visibleText, promptBlock, inferExpression,
    forState(state) { return still(STATE[state] || STATE.idle); },
    talkFrame(i) { return TALK_CYCLE[i % TALK_CYCLE.length]; }
  };
});
