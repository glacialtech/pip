(function () {
  'use strict';
  if (window.pip) return;

  function T() {
    var t = window.__TAURI__;
    if (!t || !t.core || !t.event) throw new Error('[pip-shim] Tauri API not ready');
    return t;
  }

  function report(kind, msg) {
    try { T().core.invoke('pip_log', { payload: { kind: kind, source: (location.pathname.split('/').slice(-2, -1)[0] || 'ui'), msg: String(msg).slice(0, 500) } }); } catch (e) {}
  }
  window.addEventListener('error', function (e) {
    report('error', (e.message || '') + ' @ ' + (e.filename || '') + ':' + (e.lineno || ''));
  });
  window.addEventListener('unhandledrejection', function (e) {
    report('reject', (e.reason && e.reason.message) || e.reason || '');
  });
  // console.error / console.warn also land in Developer -> Debug terminal (max 10 per second).
  (function () {
    var sent = 0, since = Date.now();
    ['error', 'warn'].forEach(function (lvl) {
      var orig = console[lvl];
      console[lvl] = function () {
        try { orig.apply(console, arguments); } catch (e) {}
        var now = Date.now();
        if (now - since > 1000) { since = now; sent = 0; }
        if (sent++ >= 10) return;
        var text = Array.prototype.map.call(arguments, function (a) {
          try { return a instanceof Error ? (a.message || String(a)) : (typeof a === 'string' ? a : JSON.stringify(a)); } catch (e) { return String(a); }
        }).join(' ');
        report(lvl, text);
      };
    });
  })();

  function inv(cmd, payload) {
    try {
      return T().core.invoke(cmd, { payload: payload === undefined ? null : payload });
    } catch (err) {
      console.error('[pip-shim] invoke ' + cmd + ' failed', err);
      return Promise.reject(err);
    }
  }

  function on(channel, cb) {
    var unlisten = null, cancelled = false;
    try {
      T().event.listen(channel, function (e) { if (!cancelled) { try { cb(e.payload); } catch (err) { console.error(err); } } })
        .then(function (fn) { unlisten = fn; if (cancelled) fn(); });
    } catch (err) {
      console.error('[pip-shim] listen ' + channel + ' failed', err);
    }
    return function () { cancelled = true; if (unlisten) unlisten(); };
  }

  window.pip = {
    getSettings: function () { return inv('settings_get'); },
    setSettings: function (patch) { return inv('settings_set', patch); },
    onSettingsChanged: function (cb) { return on('settings:changed', cb); },
    listProviders: function () { return inv('providers_list'); },
    getProviderUsage: function () { return inv('providers_usage'); },
    resetProviderUsage: function () { return inv('providers_resetUsage'); },
    onUsageUpdated: function (cb) { return on('usage:updated', cb); },
    listProviderModels: function (id, slot) { return inv('providers_models', { id: id, slot: slot }); },
    listSpeechModels: function (kind, slot) { return inv('audio_models', { kind: kind, slot: slot }); },
    listSpeechVoices: function (slot) { return inv('audio_voices', slot); },
    checkProvider: function (id) { return inv('providers_health', id); },

    listThreads: function () { return inv('threads_list'); },
    createThread: function (title) { return inv('threads_create', title); },
    renameThread: function (id, title) { return inv('threads_rename', { id: id, title: title }); },
    deleteThread: function (id) { return inv('threads_delete', id); },
    listMessages: function (threadId) { return inv('messages_list', threadId); },
    onThreadCreated: function (cb) { return on('thread:created', cb); },

    openThread: function (threadId) { return inv('thread_open', threadId); },
    setThreadProject: function (threadId, projectId) { return inv('threads_project', { threadId: threadId, projectId: projectId }); },
    onOpenThread: function (cb) { return on('ui:openThread', cb); },

    addMemory: function (content, kind, opts) { opts = opts || {}; return inv('memory_add', { content: content, kind: kind, projectId: opts.projectId || null }); },
    listMemories: function () { return inv('memory_list'); },
    searchMemories: function (query, projectId) { return inv('memory_search', { query: query, projectId: projectId }); },
    updateMemory: function (id, patch) { return inv('memory_update', { id: id, patch: patch }); },
    deleteMemory: function (id) { return inv('memory_delete', id); },
    clearMemories: function () { return inv('memory_clear'); },
    listProjects: function () { return inv('projects_list'); },
    createProject: function (o) { o = o || {}; return inv('projects_create', { name: o.name, description: o.description }); },

    getFilePath: function (file) { try { return (file && file.name) || ''; } catch (e) { return ''; } },
    pickAttachments: function (threadId) { return inv('attachments_pick', threadId); },
    addAttachments: function (paths, threadId) { return inv('attachments_add', { paths: paths, threadId: threadId }); },
    listAttachments: function (threadId) { return inv('attachments_list', threadId); },
    openArtifact: function (id) { return inv('artifact_open', id); },
    revealArtifact: function (id) { return inv('artifact_reveal', id); },
    dragArtifact: function (id) { return inv('artifact_drag', id); },

    getScreenContext: function (threadId) { return inv('screen_context', threadId); },
    clearScreenContext: function (threadId) { return inv('screen_clear', threadId); },
    getGuide: function (threadId) { return inv('guide_get', threadId); },
    startGuide: function (threadId, goal) { return inv('guide_start', { threadId: threadId, goal: goal }); },
    continueGuide: function (id, note) { return inv('guide_continue', { id: id, note: note }); },
    stopGuide: function (id) { return inv('guide_stop', id); },
    onGuideChanged: function (cb) { return on('guide:changed', cb); },

    getBrowserStatus: function () { return inv('browser_status'); },
    getBrowserPairing: function () { return inv('browser_pairing'); },
    openBrowserExtensionFolder: function () { return inv('browser_extensionFolder'); },
    onBrowserStatus: function (cb) { return on('browser:status', cb); },
    listConnections: function () { return inv('connections_list'); },
    saveConnection: function (value) { return inv('connections_save', value); },
    deleteConnection: function (id) { return inv('connections_remove', id); },
    connectConnection: function (id) { return inv('connections_connect', id); },
    listRoutines: function () { return inv('routines_list'); },
    saveRoutine: function (value) { return inv('routines_save', value); },
    createRoutine: function (value) { return inv('routines_save', value); },
    deleteRoutine: function (id) { return inv('routines_remove', id); },
    pauseRoutine: function (id, paused) { return inv('routines_pause', { id: id, paused: paused }); },
    runRoutine: function (id) { return inv('routines_run', id); },
    onRoutinesChanged: function (cb) { return on('routines:changed', cb); },

    onVoiceCommand: function (cb) { return on('voice:command', cb); },
    finishDictation: function (text) { return inv('voice_dictate', text); },
    copyDictation: function (text) { return inv('voice_clip', text); },
    spotifyStatus: function () { return inv('spotify_status'); },
    spotifyConnect: function (mode) { return inv('spotify_connect', mode || 'desktop'); },
    spotifyDisconnect: function () { return inv('spotify_disconnect'); },
    spotifyPlay: function (query) { return inv('spotify_play', query); },
    spotifyPause: function () { return inv('spotify_pause'); },
    spotifyNext: function () { return inv('spotify_next'); },
    spotifyPrev: function () { return inv('spotify_prev'); },
    spotifyNow: function () { return inv('spotify_now'); },
    spotifyRepeat: function (state) { return inv('spotify_repeat', state); },
    spotifySeek: function (ms) { return inv('spotify_seek', Math.max(0, Math.round(Number(ms) || 0))); },
    integrationsStatus: function () { return inv('integrations_status'); },
    integrationsSetComposioKey: function (key) { return inv('integrations_set_composio_key', key); },
    integrationsSync: function () { return inv('integrations_sync'); },
    integrationsConnectOAuth: function (slug, name) { return inv('integrations_connect_oauth', { slug: slug, name: name }); },
    integrationsConnectDirect: function (slug, name, secret, extra) { return inv('integrations_connect_direct', { slug: slug, name: name, secret: secret, extra: extra || '' }); },
    integrationsDisconnect: function (slug) { return inv('integrations_disconnect', slug); },
    integrationsPickFolder: function () { return inv('integrations_pick_folder'); },
    integrationsCheck: function (slug) { return inv('integrations_check', String(slug || '')); },
    builtinApps: function () { return inv('apps_builtin_status'); },
    rewriteText: function (opts) { return inv('rewrite_text', opts || {}); },
    mediaControl: function (action) { return inv('media_control', action); },
    emitVoiceLevel: function (level) { return inv('voice_level', level); },
    onVoiceLevel: function (cb) { return on('voice:level', cb); },

    sendChat: function (threadId, text, opts) {
      opts = opts || {};
      return inv('chat_send', { threadId: threadId, text: text, attachmentIds: opts.attachmentIds || [], projectId: opts.projectId || null, trigger: opts.trigger === 'voice' ? 'voice' : 'text' });
    },
    precaptureScreen: function () { return inv('screen_precapture'); },
    onChatReset: function (cb) { return on('chat:reset', cb); },
    steerChat: function (threadId, text) { return inv('chat_steer', { threadId: threadId, text: text }); },
    cancelChat: function (threadId) { return inv('chat_cancel', threadId); },
    onChatDelta: function (cb) { return on('chat:delta', cb); },
    onChatDone: function (cb) { return on('chat:done', cb); },
    onChatError: function (cb) { return on('chat:error', cb); },
    onChatRouting: function (cb) { return on('chat:routing', cb); },

    setState: function (state, detail) { return inv('state_set', { state: state, detail: detail }); },
    getState: function () { return inv('state_get'); },
    onState: function (cb) { return on('state:changed', cb); },
    getBodyState: function () { return inv('body_get'); },
    onBodyState: function (cb) { return on('body:changed', cb); },
    getAudioStatus: function () { return inv('audio_status'); },
    onAudioStatus: function (cb) { return on('audio:status-changed', cb); },

    transcribe: function (arrayBuffer, mime) {

      var bytes = arrayBuffer ? Array.from(new Uint8Array(arrayBuffer)) : [];
      return inv('stt_transcribe', { data: bytes, mime: mime });
    },
    speak: function (text) {
      return inv('tts_speak', text).then(function (r) {
        if (r && typeof r.data === 'string') {
          var bin = atob(r.data), len = bin.length, buf = new Uint8Array(len);
          for (var i = 0; i < len; i++) buf[i] = bin.charCodeAt(i);
          return { data: buf.buffer, mime: r.mime };
        }
        return r;
      });
    },

    listAgents: function () { return inv('agents_list'); },
    onAgentsChanged: function (cb) { return on('agents:changed', cb); },

    startJob: function (task, name, opts) { opts = opts || {}; return inv('job_start', { task: task, name: name, projectId: opts.projectId || null, threadId: opts.threadId || null }); },
    stopJob: function (taskId) { return inv('job_stop', taskId); },
    pauseJob: function (taskId) { return inv('job_pause', taskId); },
    resumeJob: function (taskId) { return inv('job_resume', taskId); },
    deleteJob: function (taskId) { return inv('job_delete', taskId); },
    approveJob: function (taskId) { return inv('job_approve', taskId); },
    denyJob: function (taskId) { return inv('job_deny', taskId); },
    followupJob: function (taskId, text) { return inv('job_followup', { id: taskId, text: text }); },
    listJobs: function () { return inv('job_list'); },
    listSkills: function () { return inv('skills_list'); },
    onJobUpdated: function (cb) { return on('job:updated', cb); },
    onJobApproval: function (cb) { return on('job:approval', cb); },
    onThreadUpdated: function (cb) { return on('thread:updated', cb); },
    onJobDone: function (cb) { return on('job:done', cb); },
    onJobsSpawned: function (cb) { return on('jobs:spawned', cb); },

    setNotchInteractive: function (on_) { return inv('notch_setInteractive', on_); },
    setNotchHitRegion: function (r) { return inv('notch_hit_region', r); },
    setNotchHit: function (inside) { return inv('notch_hit', Boolean(inside)); },
    setNotchFocus: function (on_) { return inv('notch_focus', Boolean(on_)); },
    askNotch: function (text, threadId) { return inv('notch_ask', { text: text, threadId: threadId }); },
    cancelNotchQuick: function () { return inv('notch_cancelQuick'); },
    openExternalUrl: function (url) { return inv('notch_openUrl', String(url || '')); },
    notifyDocked: function (docked) { return inv('companion_docked', Boolean(docked)); },
    onNotchQuickOpen: function (cb) { return on('notch:quick-open', cb); },
    onNotchQuickDelta: function (cb) { return on('notch:quick-delta', cb); },
    onNotchQuickDone: function (cb) { return on('notch:quick-done', cb); },
    onNotchQuickError: function (cb) { return on('notch:quick-error', cb); },
    onNotchDocked: function (cb) { return on('notch:docked', cb); },
    onNotchToast: function (cb) { return on('notch:toast', cb); },
    onNotchLiveEvent: function (cb) { return on('notch:live-event', cb); },

    onCursorPos: function (cb) { return on('cursor:pos', cb); },
    onBubbleStart: function (cb) { return on('bubble:start', cb); },
    onBubbleDelta: function (cb) { return on('bubble:delta', cb); },
    onBubbleDone: function (cb) { return on('bubble:done', cb); },
    onBubbleCancel: function (cb) { return on('bubble:cancel', cb); },
    onDrawCommands: function (cb) { return on('draw:commands', cb); },
    boardIdle: function () { return inv('board_idle'); },
    onControlState: function (cb) { return on('control:state', cb); },
    onControlAct: function (cb) { return on('control:act', cb); },
    onControlPhase: function (cb) { return on('control:phase', cb); },
    answerReview: function (id, yes, all) { return inv('review_answer', { id: id, yes: yes, all: all }); },
    setReviewArea: function (area) { return inv('review_area', area); },
    hoverReview: function (id, on) { return inv('review_hover', { id: id, on: on }); },
    getReview: function () { return inv('review_current'); },
    onReviewState: function (cb) {
      var disposed = false, unlisten = null, revision = 0;
      T().event.listen('review:state', function (e) { revision++; if (!disposed) cb(e.payload); })
        .then(function (fn) {
          unlisten = fn;
          if (disposed) { fn(); return; }
          var before = revision;
          return inv('review_current').then(function (value) {
            if (!disposed && revision === before) cb(value);
          });
        }).catch(function (err) { console.error(err); });
      return function () { disposed = true; if (unlisten) unlisten(); };
    },
    onAgentStep: function (cb) { return on('agent:step', cb); },

    focusHome: function () { return inv('win_focusHome'); },
    openSettings: function () { return inv('win_openSettings'); },
    startListening: function () { return inv('win_talk'); },
    askClipboard: function () { return inv('win_askClipboard'); },
    quitApp: function () { return inv('app_quit'); },
    winClose: function () { return inv('win_close'); },
    winMinimize: function () { return inv('win_minimize'); },
    winToggleMaximize: function () { return inv('win_toggleMaximize'); },
    onHotkeyToggleListen: function (cb) { return on('hotkey:toggle-listen', cb); },
    onAskClipboard: function (cb) { return on('hotkey:ask-clipboard', cb); },
    onNotchGreet: function (cb) { return on('notch:greet', cb); },
    onOpenSettings: function (cb) { return on('ui:openSettings', cb); },
    onNotchCursor: function (cb) { return on('notch:cursor', cb); },
    onNotchReset: function (cb) { return on('notch:reset', cb); },
    onNotchSuppressHover: function (cb) { return on('notch:suppress-hover', cb); },

    onOnboarding: function (cb) { return on('onboarding:start', cb); },
    finishOnboarding: function () { return inv('onboarding_done'); },
    tourFullscreen: function (on) { return inv('tour_fullscreen', Boolean(on)); },

    onIslandOpen: function (cb) { return on('island:open', cb); },
    onIslandClose: function (cb) { return on('island:close', cb); },
    onIslandBlurred: function (cb) { return on('island:blurred', cb); },
    islandHit: function (inside) { return inv('island_hit', Boolean(inside)); },
    homeReady: function () { return inv('home_ready'); },
    devExec: function (line) { return inv('dev_exec', String(line || '')); },
    devLogs: function (opts) { return inv('dev_logs', opts || {}); },
    devSnapshot: function () { return inv('dev_snapshot'); },
    devReloadUi: function (opts) { return inv('dev_reload_ui', opts || {}); },
    devExportLogs: function () { return inv('dev_export_logs'); },
    devOpen: function (opts) { return inv('dev_open', opts || {}); },
    islandCollapsing: function () { return inv('island_collapsing'); },
    islandCollapsed: function () { return inv('island_collapsed'); }
  };
})();
