(function (root) {
  'use strict';
  const terminal = new Set(['done', 'failed', 'stopped']);
  const BLOBS = {
    red:    { key: 'red',    hex: '#ff5c5c', name: 'Fenrir',   label: 'Fenrir',   filter: 'hue-rotate(150deg) saturate(1.38) brightness(1.02)' },
    yellow: { key: 'yellow', hex: '#f5c542', name: 'Baldr',    label: 'Baldr',    filter: 'hue-rotate(202deg) saturate(1.55) brightness(1.12)' },
    green:  { key: 'green',  hex: '#38d26b', name: 'Freya',    label: 'Freya',    filter: 'hue-rotate(288deg) saturate(1.32) brightness(1.04)' },
    orange: { key: 'orange', hex: '#ff9f43', name: 'Heimdall', label: 'Heimdall', filter: 'hue-rotate(176deg) saturate(1.48) brightness(1.06)' },
    purple: { key: 'purple', hex: '#a855f7', name: 'Skadi',    label: 'Skadi',    filter: 'hue-rotate(68deg) saturate(1.35) brightness(1.03)' },
    cyan:   { key: 'cyan',   hex: '#06b6d4', name: 'Mimir',    label: 'Mimir',    filter: 'hue-rotate(336deg) saturate(1.3) brightness(1.06)' },
    pink:   { key: 'pink',   hex: '#ec4899', name: 'Idunn',    label: 'Idunn',    filter: 'hue-rotate(116deg) saturate(1.4) brightness(1.05)' },
    blue:   { key: 'blue',   hex: '#4c8dff', name: 'Tyr',      label: 'Tyr',      filter: 'hue-rotate(0deg) saturate(1.12)' }
  };
  const CORE_KEYS = ['red', 'yellow', 'green', 'orange'];
  const BLOB_KEYS = ['red', 'yellow', 'green', 'orange', 'purple', 'cyan', 'pink', 'blue'];
  const ROLE_MAP = {
    red: 'red', fenrir: 'red', research: 'red',
    yellow: 'yellow', baldr: 'yellow', deploy: 'yellow', writing: 'yellow',
    green: 'green', freya: 'green', code: 'green',
    orange: 'orange', heimdall: 'orange', ops: 'orange', desktop: 'orange',
    purple: 'purple', skadi: 'purple', design: 'purple', creative: 'purple',
    cyan: 'cyan', mimir: 'cyan', data: 'cyan', analysis: 'cyan',
    pink: 'pink', idunn: 'pink', social: 'pink', media: 'pink',
    blue: 'blue', tyr: 'blue', general: 'blue', assistant: 'blue'
  };
  const HEX_MAP = {
    '#ff5c5c': 'red', '#ff5f57': 'red',
    '#f5c542': 'yellow', '#ffd34e': 'yellow',
    '#38d26b': 'green', '#35c759': 'green',
    '#ff9f43': 'orange',
    '#a855f7': 'purple',
    '#06b6d4': 'cyan',
    '#ec4899': 'pink',
    '#4c8dff': 'blue'
  };
  const PHASE_LABELS = {
    waiting_approval: 'Needs approval',
    planning: 'Planning',
    working: 'Working',
    verifying: 'Verifying',
    queued: 'Starting',
    running: 'Working',
    paused: 'Paused',
    interrupted: 'Paused',
    stopped: 'Stopped',
    done: 'Done',
    failed: 'Failed'
  };
  const MOOD_MASCOT_ART = {
    working:  '../../../assets/mascot/anim/thinking-extra.gif',
    approval: '../../../assets/mascot/anim/exclamation.gif',
    stressed: '../../../assets/mascot/anim/alert.gif',
    done:     '../../../assets/mascot/expr/proud.svg',
    failed:   '../../../assets/mascot/expr/sad.svg',
    paused:   '../../../assets/mascot/expr/sleepy.svg',
    idle:     '../../../assets/mascot/expr/neutral.svg'
  };

  function hashKey(seed, palette = BLOB_KEYS) {
    const str = String(seed || '');
    let h = 2166136261;
    for (let i = 0; i < str.length; i++) h = Math.imul(h ^ str.charCodeAt(i), 16777619);
    return palette[(h >>> 0) % palette.length];
  }

  function blobInfo(task, fallbackIdx = 0) {
    if (task && task._assignedBlobKey && BLOBS[task._assignedBlobKey]) {
      return BLOBS[task._assignedBlobKey];
    }
    const d = task?.details || {};
    const rawKey = String(d.blobColor || task?.blobColor || d.role || '').trim().toLowerCase();
    if (ROLE_MAP[rawKey]) return BLOBS[ROLE_MAP[rawKey]];
    const rawHex = String(d.color || task?.color || '').trim().toLowerCase();
    if (HEX_MAP[rawHex]) return BLOBS[HEX_MAP[rawHex]];
    if (typeof fallbackIdx === 'number' && fallbackIdx >= 0 && !task?.id && !task?.prompt) {
      return BLOBS[BLOB_KEYS[fallbackIdx % BLOB_KEYS.length]];
    }
    return BLOBS[hashKey(task?.id || task?.prompt || fallbackIdx)];
  }

  function assignUniqueColors(tasks = []) {
    const used = new Set();
    for (let i = 0; i < tasks.length; i++) {
      const t = tasks[i];
      if (!t || typeof t !== 'object') continue;
      let preferred = blobInfo(t, i).key;
      if (used.has(preferred) && used.size < BLOB_KEYS.length) {
        preferred = BLOB_KEYS.find((k) => !used.has(k)) || BLOB_KEYS[i % BLOB_KEYS.length];
      }
      used.add(preferred);
      t._assignedBlobKey = preferred;
    }
    return tasks;
  }

  function blobMood(phase, detailMood) {
    if (detailMood === 'stressed') return 'stressed';
    if (!phase || phase === 'idle') return 'idle';
    if (phase === 'waiting_approval') return 'approval';
    if (phase === 'done') return 'done';
    if (phase === 'failed') return 'failed';
    if (phase === 'paused' || phase === 'stopped' || phase === 'interrupted') return 'paused';
    return 'working';
  }

  const dom = (doc, tag, className, text) => {
    const value = doc.createElement(tag);
    if (className) value.className = className;
    if (text != null) value.textContent = text;
    return value;
  };

  const SVG_ICONS = {
    run: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7.6 5.4c0-1.05 1.16-1.69 2.05-1.14l10.1 6.35c.84.53.84 1.75 0 2.28L9.65 19.24c-.89.55-2.05-.09-2.05-1.14V5.4Z"/></svg>',
    pause: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6.5" y="5" width="4.2" height="14" rx="1.5"/><rect x="13.3" y="5" width="4.2" height="14" rx="1.5"/></svg>',
    stop: '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2.6"/></svg>',
    check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12.5 4.5 4.5 9.5-9.5"/></svg>',
    close: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" aria-hidden="true"><path d="M7 7l10 10M17 7 7 17"/></svg>',
    alert: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" aria-hidden="true"><path d="M12 7v6m0 4h.01"/></svg>',
    chat: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 17 17 7M9 7h8v8"/></svg>'
  };

  function transportState(task, shiftHeld = false) {
    const d = task?.details || {}, phase = d.phase || task?.status || 'queued';
    if (['paused', 'interrupted', 'stopped', 'failed', 'done'].includes(phase)) {
      if (shiftHeld && (phase === 'paused' || phase === 'interrupted')) return 'stop';
      return 'run';
    }
    if (shiftHeld || ['queued', 'planning', 'waiting_approval'].includes(phase)) {
      return 'stop';
    }
    return 'pause';
  }

  function createTransportButton(task, { g = {}, refresh = () => {}, announce = () => {}, size = 'md', doc = root?.document } = {}) {
    const btn = dom(doc, 'button', `task-transport-btn size-${size}`);
    btn.type = 'button';
    let currentMode = transportState(task, false);

    const applyMode = (mode) => {
      currentMode = mode;
      btn.dataset.mode = mode;
      btn.className = `task-transport-btn size-${size} state-${mode}`;
      btn.innerHTML = SVG_ICONS[mode] || SVG_ICONS.run;
      const phase = task?.details?.phase || task?.status || 'queued';
      const label = mode === 'pause'
        ? 'Pause task (Shift+click or right-click to stop)'
        : mode === 'stop'
          ? 'Stop task'
          : (phase === 'paused' || phase === 'interrupted')
            ? 'Resume task (Right-click to stop)'
            : 'Run task';
      btn.title = label;
      btn.setAttribute('aria-label', label);
    };

    applyMode(currentMode);

    btn.onmousemove = (e) => {
      const next = transportState(task, Boolean(e?.shiftKey));
      if (next !== currentMode) applyMode(next);
    };
    btn.onmouseleave = () => {
      const next = transportState(task, false);
      if (next !== currentMode) applyMode(next);
    };
    btn.oncontextmenu = async (e) => {
      if (e?.preventDefault) e.preventDefault();
      if (e?.stopPropagation) e.stopPropagation();
      const phase = task?.details?.phase || task?.status || 'queued';
      if (terminal.has(phase)) return;
      applyMode('stop');
      btn.disabled = true;
      try {
        await g.stopJob?.(task.id);
        await refresh();
      } catch (err) {
        announce(err?.message || String(err), true);
      } finally {
        btn.disabled = false;
      }
    };
    btn.onclick = async (e) => {
      if (e?.stopPropagation) e.stopPropagation();
      const mode = transportState(task, Boolean(e?.shiftKey));
      btn.disabled = true;
      try {
        if (mode === 'pause') {
          applyMode('run');
          await g.pauseJob?.(task.id);
        } else if (mode === 'stop') {
          applyMode('run');
          await g.stopJob?.(task.id);
        } else {
          applyMode('pause');
          await g.resumeJob?.(task.id);
        }
        await refresh();
      } catch (err) {
        announce(err?.message || String(err), true);
      } finally {
        btn.disabled = false;
      }
    };
    return btn;
  }

  function createJobBlob(colorKey, mood = 'working', { size = 'md', doc = root?.document } = {}) {
    const info = BLOBS[ROLE_MAP[colorKey] || colorKey] || BLOBS.red;
    const wrap = dom(doc, 'span', `job-blob blob-${info.key} size-${size}`);
    wrap.dataset.mood = mood;
    wrap.dataset.color = info.key;
    wrap.setAttribute('aria-hidden', 'true');
    wrap.style.setProperty('--blob', info.hex);
    wrap.style.setProperty('--mascot-filter', info.filter);

    const body = dom(doc, 'span', 'job-blob-body mascot-avatar');
    const img = dom(doc, 'img', 'job-mascot-img');
    img.setAttribute('alt', `${info.label} Pip mascot`);
    const PM = (typeof window !== 'undefined' ? (root || window).PixelMascot : (root && root.PixelMascot));
    if (PM) PM.mount(img, { fitParent: true }).apply(PM.moodArt(mood));
    else { const artSrc = MOOD_MASCOT_ART[mood] || MOOD_MASCOT_ART.working; img.src = artSrc; img.setAttribute('src', artSrc); }
    body.append(img);

    const prop = dom(doc, 'span', 'job-blob-prop');
    if (mood === 'approval') prop.innerHTML = SVG_ICONS.alert;
    else if (mood === 'done') prop.innerHTML = SVG_ICONS.check;
    else if (mood === 'failed') prop.innerHTML = SVG_ICONS.close;
    else if (mood === 'paused') prop.innerHTML = SVG_ICONS.pause;
    wrap.append(body, prop);
    return wrap;
  }

  function assignStageSlots(tasks = []) {
    assignUniqueColors(tasks);
    const neededKeys = tasks.length > 4
      ? BLOB_KEYS.slice(0, Math.min(BLOB_KEYS.length, Math.max(4, tasks.length)))
      : [...CORE_KEYS];
    for (const t of tasks) {
      const k = blobInfo(t).key;
      if (!neededKeys.includes(k) && tasks.length > 4) neededKeys.push(k);
    }
    const slots = Object.fromEntries(neededKeys.map((k) => [k, null]));
    const isLive = (t) => {
      const p = t?.details?.phase || t?.status || '';
      return !terminal.has(p) && p !== 'paused' && p !== 'interrupted';
    };
    const overflow = [];
    for (const t of tasks.filter(isLive)) {
      const k = blobInfo(t).key;
      if (k in slots && !slots[k]) slots[k] = t;
      else overflow.push(t);
    }
    for (const t of overflow) {
      const free = Object.keys(slots).find((k) => !slots[k]);
      if (free) slots[free] = t;
    }
    const restOverflow = [];
    for (const t of tasks) {
      if (isLive(t)) continue;
      const k = blobInfo(t).key;
      if (k in slots && !slots[k]) slots[k] = t;
      else restOverflow.push(t);
    }
    for (const t of restOverflow) {
      const free = Object.keys(slots).find((k) => !slots[k]);
      if (free) slots[free] = t;
    }
    return slots;
  }

  function blobStage(tasks = [], { g = null, openThread = () => {}, refresh = () => {}, doc = root?.document } = {}) {
    const stage = dom(doc, 'section', 'blob-stage');
    stage.setAttribute('aria-label', 'Background job mascots');
    const slots = assignStageSlots(tasks);
    const slotKeys = Object.keys(slots);
    if (slotKeys.length > 4) stage.className += ' multi-crew';

    for (const key of slotKeys) {
      const info = BLOBS[key] || BLOBS.red, task = slots[key];
      const d = task?.details || {}, phase = task ? (d.phase || task.status || 'queued') : 'idle';
      const mood = task ? blobMood(phase, d.mood) : 'idle';
      const tile = dom(doc, task ? 'button' : 'div', `blob-slot blob-${key} mood-${mood}`);
      if (task) tile.type = 'button';
      tile.style.setProperty('--blob', info.hex);
      const art = dom(doc, 'div', 'blob-slot-art');
      art.append(createJobBlob(key, mood, { size: 'lg', doc }), dom(doc, 'span', 'blob-shadow'));
      const meta = dom(doc, 'div', 'blob-slot-meta');
      const title = dom(doc, 'div', 'blob-slot-title', task ? (d.name || task.name || task.prompt || `${info.label} job`) : info.label);
      const plan = d.plan || [];
      const stepPrefix = plan.length && mood === 'working' ? `${Math.min((d.step || 0) + 1, plan.length)}/${plan.length} · ` : '';
      const subText = !task
        ? 'Ready for a job'
        : phase === 'waiting_approval'
          ? (d.pendingApproval?.why || 'Needs your approval')
          : mood === 'working'
            ? stepPrefix + (d.currentAction || PHASE_LABELS[phase] || 'Working…')
            : phase === 'done'
              ? ((d.artifacts?.length ? `Saved ${d.artifacts[0].name}` : 'Finished'))
              : (phase === 'paused' || phase === 'interrupted')
                ? 'Paused · click to resume'
                : (d.message || (phase === 'failed' ? 'Failed · click to see why' : PHASE_LABELS[phase] || phase));
      const sub = dom(doc, 'div', 'blob-slot-sub', subText);
      meta.append(title, sub);
      tile.append(art, meta);

      if (task) {
        tile.title = `${info.label} mascot · ${task.prompt || title.textContent}`;
        tile.onclick = () => {
          const cardEl = doc.getElementById?.('task-card-' + task.id);
          if (cardEl?.scrollIntoView) {
            cardEl.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
            cardEl.classList.remove('flash'); void cardEl.offsetWidth; cardEl.classList.add('flash');
          } else {
            openThread(task.thread_id || task.threadId);
          }
        };
      }
      stage.append(tile);
    }
    return stage;
  }

  function taskCard(task, { g = {}, openThread = () => {}, refresh = () => {}, announce = () => {}, compact = false, index = 0, doc = root?.document } = {}) {
    const detail = task.details || {}, phase = detail.phase || task.status || 'queued';
    const info = blobInfo(task, index), mood = blobMood(phase, detail.mood);
    const card = dom(doc, 'article', `task-card ${phase} blob-${info.key}`);
    if (task.id) card.id = 'task-card-' + task.id;
    card.dataset.blob = info.key;
    card.style.setProperty('--blob', info.hex);

    const top = dom(doc, 'div', 'task-card-head');
    const blob = createJobBlob(info.key, mood, { size: 'md', doc });
    const open = dom(doc, 'button', 'task-title', detail.name || task.name || task.prompt || 'Background task');
    open.title = task.prompt || open.textContent;
    open.onclick = () => openThread(task.thread_id || task.threadId);
    top.append(blob, open, dom(doc, 'span', 'task-phase', PHASE_LABELS[phase] || phase));
    if (detail.then) top.append(dom(doc, 'span', 'task-handoff-pill', (detail.then.name || 'Next')));
    card.append(top);

    const plan = detail.plan || [];
    const isRunning = !terminal.has(phase) && phase !== 'paused' && phase !== 'interrupted';
    if (plan.length || isRunning) {
      const prog = dom(doc, 'div', 'task-progress');
      const bar = dom(doc, 'span', 'task-progress-bar');
      const pct = phase === 'done'
        ? 100
        : plan.length
          ? Math.max(12, Math.min(96, Math.round(((detail.step || 0) + (isRunning ? 0.5 : 0)) / plan.length * 100)))
          : (isRunning ? 38 : 0);
      bar.style.setProperty('--pct', `${pct}%`);
      prog.append(bar);
      card.append(prog);
    }

    const isMultiAiPrompt = phase === 'waiting_approval' && detail.pendingApproval?.kind === 'multi_ai';
    card.append(dom(doc, 'p', 'task-action', phase === 'waiting_approval'
      ? (isMultiAiPrompt
          ? `${detail.pendingApproval.label}${detail.pendingApproval.why ? ' · ' + detail.pendingApproval.why : ''}`
          : (detail.pendingApproval?.why || 'Waiting for your approval'))
      : (detail.currentAction || detail.message || (phase === 'done' ? 'Result ready' : (phase === 'paused' || phase === 'interrupted') ? 'Paused, type in chat to continue or stop' : phase === 'failed' ? 'Task failed. Send a follow-up in chat to retry.' : phase === 'stopped' ? 'Task stopped. Send a follow-up in chat to run it again.' : 'Waiting for the next step'))));

    if (plan.length) {
      const details = dom(doc, 'details', 'task-plan'); details.open = !compact && !terminal.has(phase);
      details.append(dom(doc, 'summary', '', `Plan · ${Math.min(detail.step || 0, plan.length)}/${plan.length}`));
      const list = dom(doc, 'ol');
      plan.forEach((step, idx) => {
        const item = dom(doc, 'li', idx < (detail.step || 0) ? 'complete' : idx === detail.step ? 'current' : '', typeof step === 'string' ? step : step.label || step.title || 'Step');
        list.append(item);
      });
      details.append(list); card.append(details);
    }

    const artifacts = detail.artifacts || task.artifacts || [];
    if (artifacts.length) {
      const list = dom(doc, 'div', 'task-files');
      for (const artifact of artifacts) {
        const button = dom(doc, 'button', 'file-chip', artifact.name || artifact.filename || String(artifact.path || '').split(/[\\/]/).pop() || 'Output file');
        button.disabled = !artifact.id;
        button.title = artifact.id ? 'Open output file' : 'Output saved with this task';
        button.onclick = () => g.openArtifact(artifact.id).catch((e) => announce(e.message, true));
        if (artifact.id) {
          button.draggable = true;
          button.title = 'Open output file · drag out to save it anywhere';
          button.addEventListener?.('dragstart', (e) => { e.preventDefault(); g.dragArtifact(artifact.id).catch((err) => announce(err.message, true)); });
        }
        list.append(button);
      }
      card.append(list);
    }

    if (task.result && terminal.has(phase)) {
      const result = dom(doc, 'details', 'task-result');
      result.append(dom(doc, 'summary', '', phase === 'done' ? 'View result' : 'Details'), dom(doc, 'p', '', task.result));
      card.append(result);
    }

    const controls = dom(doc, 'div', 'task-controls');
    const action = (label, fn, extraCls = '') => {
      const button = dom(doc, 'button', `btn small task-ctl-btn ${extraCls}`.trim(), label);
      button.type = 'button';
      button.onclick = async () => { button.disabled = true; try { await fn(); await refresh(); } catch (error) { announce(error.message, true); } finally { button.disabled = false; } };
      controls.append(button);
    };

    if (phase === 'waiting_approval') {
      action(isMultiAiPrompt ? 'Use all AIs' : 'Allow', () => g.approveJob(task.id), 'ctl-primary');
      action(isMultiAiPrompt ? 'Just primary' : 'Skip', () => g.denyJob(task.id));
    }
    action('Open chat', () => openThread(task.thread_id || task.threadId));
    if (terminal.has(phase) && g.deleteJob) {
      const rmBtn = dom(doc, 'button', 'task-transport-btn size-sm state-dismiss');
      rmBtn.type = 'button';
      rmBtn.innerHTML = SVG_ICONS.close;
      rmBtn.title = 'Remove from list';
      rmBtn.setAttribute('aria-label', 'Remove from list');
      rmBtn.onclick = async () => { rmBtn.disabled = true; try { await g.deleteJob(task.id); await refresh(); } catch (e) { announce(e.message, true); } finally { rmBtn.disabled = false; } };
      controls.append(rmBtn);
    }
    card.append(controls);

    {
      const form = dom(doc, 'form', 'task-followup'), input = dom(doc, 'input');
      input.placeholder = isRunning ? 'Steer or adjust this running task…' : 'Follow up or adjust this task…';
      input.setAttribute('aria-label', 'Task follow-up'); input.maxLength = 2000;
      const send = dom(doc, 'button', 'btn small', 'Send'); send.type = 'submit';
      form.append(input, send);
      form.onsubmit = async (event) => {
        event.preventDefault(); const value = input.value.trim(); if (!value) return;
        send.disabled = true;
        try { await g.followupJob(task.id, value); input.value = ''; await refresh(); }
        catch (error) { announce(error.message, true); }
        finally { send.disabled = false; }
      };
      card.append(form);
    }
    return card;
  }

  const exportsObj = { BLOBS, BLOB_KEYS, SVG_ICONS, blobInfo, blobMood, assignUniqueColors, transportState, createTransportButton, createJobBlob, assignStageSlots, blobStage, taskCard };
  if (root) {
    root.PipTaskCard = taskCard;
    root.PipBlobStage = blobStage;
    root.PipJobBlob = createJobBlob;
    root.PipBlobInfo = blobInfo;
    root.PipBlobMood = blobMood;
    root.PipAssignUniqueColors = assignUniqueColors;
    root.PipTransportButton = createTransportButton;
    root.PipTaskIcons = SVG_ICONS;
  }
  if (typeof module !== 'undefined' && module.exports) module.exports = exportsObj;
})(typeof window !== 'undefined' ? window : null);
