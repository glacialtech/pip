// pip — window.pip compatibility shim (Tauri backend).
// Injected into every window as an initialization script so the existing Electron
// renderer runs byte-for-byte unchanged. It recreates the exact surface the old
// Electron preload (src/preload/preload.js) exposed, mapped onto Tauri's invoke/event.
//
// Conventions agreed with the Rust side (src-tauri/src/ipc.rs):
//   - every command takes a single argument named `payload` (any JSON value or null)
//   - event channel names are identical to the old Electron IPC channel names
(function () {
  'use strict';
  if (window.pip) return;

  // Resolve the Tauri API LAZILY (at call time, not at init time). The global-tauri
  // script and our init script both run at document-start and their order is not
  // guaranteed — so we must never depend on __TAURI__ existing the moment this runs.
  // window.pip is always defined; each call resolves the API when it actually fires.
  function T() {
    var t = window.__TAURI__;
    if (!t || !t.core || !t.event) throw new Error('[pip-shim] Tauri API not ready');
    return t;
  }

  // Forward renderer errors to the Rust log so UI breakage is visible during the port.
  function report(kind, msg) {
    try { T().core.invoke('pip_log', { payload: { kind: kind, msg: String(msg).slice(0, 500) } }); } catch (e) {}
  }
  window.addEventListener('error', function (e) {
    report('error', (e.message || '') + ' @ ' + (e.filename || '') + ':' + (e.lineno || ''));
  });
  window.addEventListener('unhandledrejection', function (e) {
    report('reject', (e.reason && e.reason.message) || e.reason || '');
  });

  // Fire a backend command. Always wraps the value as { payload } so every Rust
  // command has the same simple signature.
  function inv(cmd, payload) {
    try {
      return T().core.invoke(cmd, { payload: payload === undefined ? null : payload });
    } catch (err) {
      console.error('[pip-shim] invoke ' + cmd + ' failed', err);
      return Promise.reject(err);
    }
  }
  // Subscribe to a backend event. Returns a synchronous unsubscribe fn (matches the
  // old preload's `sub`), even though Tauri's listen() resolves asynchronously.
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

    accountAuth: function (payload) { return inv('account_auth', payload); },
    accountStatus: function () { return inv('account_status'); },
    accountLogout: function () { return inv('account_logout'); },
    accountCheckout: function (which) { return inv('account_checkout', which); },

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

    // Electron exposed a synchronous path from a dropped File via webUtils; Tauri
    // delivers dropped paths through its own drag-drop event instead. Best-effort here.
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
    deleteRoutine: function (id) { return inv('routines_remove', id); },
    pauseRoutine: function (id, paused) { return inv('routines_pause', { id: id, paused: paused }); },
    runRoutine: function (id) { return inv('routines_run', id); },
    onRoutinesChanged: function (cb) { return on('routines:changed', cb); },

    onVoiceCommand: function (cb) { return on('voice:command', cb); },
    finishDictation: function (text) { return inv('voice_dictate', text); },

    sendChat: function (threadId, text, opts) {
      opts = opts || {};
      return inv('chat_send', { threadId: threadId, text: text, attachmentIds: opts.attachmentIds || [], projectId: opts.projectId || null, trigger: opts.trigger === 'voice' ? 'voice' : 'text' });
    },
    precaptureScreen: function () { return inv('screen_precapture'); },
    onChatReset: function (cb) { return on('chat:reset', cb); },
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
      // Send bytes as a plain array so they survive JSON IPC.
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

    onIslandOpen: function (cb) { return on('island:open', cb); },
    onIslandClose: function (cb) { return on('island:close', cb); },
    onIslandBlurred: function (cb) { return on('island:blurred', cb); },
    islandHit: function (inside) { return inv('island_hit', Boolean(inside)); },
    homeReady: function () { return inv('home_ready'); },
    islandCollapsing: function () { return inv('island_collapsing'); },
    islandCollapsed: function () { return inv('island_collapsed'); }
  };
})();
