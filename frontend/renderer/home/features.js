(function () {
  'use strict';
  const H = window.PipHome, g = H.g, $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text != null) n.textContent = text; return n; };
  let project = null, projects = [], page = null, guide = null, threadGeneration = 0, initialized = false;
  const drafts = new Map(), key = () => H.getThreadId() || '_draft';
  const selected = () => drafts.get(key()) || [];
  const api = { init, hasAttachments: () => Boolean(selected().length), sendOptions: () => ({ attachmentIds: selected().map((a) => a.id), projectId: project }), sent, threadChanged, projectId: () => project, projects: () => projects, loadProjects, renderJobs, openGuideDrawer: (gVal) => { if (gVal) guide = gVal; showDrawer('guide', false); }, renderMemories: () => window.FeatureSettings.memories(), onCategory: (cat) => window.FeatureSettings.category(cat) };
  function button(text, fn, cls = 'cap-tool') { const b = el('button', cls, text); b.type = 'button'; b.onclick = async () => { try { await fn(); } catch (error) { H.announce(error.message, true); } }; return b; }
  function redrawFiles() {
    const list = $('attachmentChips'); if (!list) return; list.replaceChildren();
    for (const file of selected()) {
      const chip = el('div', 'attachment-chip'); chip.append(el('span', '', file.name), el('small', '', file.error ? 'Needs attention' : `${Math.max(1, Math.round(file.size / 1024))} KB`));
      const remove = button('×', () => { drafts.set(key(), selected().filter((a) => a.id !== file.id)); redrawFiles(); H.updateComposer(); }, ''); remove.setAttribute('aria-label', `Remove ${file.name} from this message`); chip.append(remove); chip.title = file.error || file.name; list.append(chip);
    }
    H.updateComposer(); window.islandLayout?.();
  }
  async function importPaths(paths) {
    if (!paths.length) return; const scope = key(), threadId = H.getThreadId(); const result = await g.addAttachments(paths, threadId); const files = Array.isArray(result) ? result : result.files || result.attachments || [];
    const old = drafts.get(scope) || []; drafts.set(scope, [...old, ...files.filter((a) => !old.some((v) => v.id === a.id))]); if (scope === key()) redrawFiles();
    const errors = files.filter((a) => a.error); if (errors.length) H.announce(errors.map((a) => `${a.name}: ${a.error}`).join('\n'), true);
  }
  async function pickFiles() {
    const scope = key(); const result = await g.pickAttachments(H.getThreadId()); const files = Array.isArray(result) ? result : result?.files || result?.attachments || [];
    const old = drafts.get(scope) || []; drafts.set(scope, [...old, ...files.filter((a) => !old.some((v) => v.id === a.id))]); if (scope === key()) redrawFiles();
  }
  function sent(ids) { if (!ids.length) return; const used = new Set(ids); for (const [scope, files] of drafts) drafts.set(scope, files.filter((a) => !used.has(a.id))); redrawFiles(); }
  async function loadProjects() {
    if (!g.listProjects) return; projects = await g.listProjects(); const select = $('projectSelect'); if (!select) return;
    select.replaceChildren(new Option('Across projects', '')); for (const item of projects) select.append(new Option(item.name, item.id)); select.value = project || ''; window.FeatureSettings?.memoryScopes();
  }
  async function threadChanged(threadId) {
    const generation = ++threadGeneration; const row = H.getThreads().find((t) => t.id === threadId); project = row?.project_id || row?.projectId || (threadId ? null : project); if ($('projectSelect')) $('projectSelect').value = project || '';
    redrawFiles(); guide = null;
    if (g.getGuide && threadId) { try { const value = await g.getGuide(threadId); if (generation !== threadGeneration) return; guide = value; } catch {} }
    if (page) await showDrawer(page, false);
  }
  function drawerHead(title) { const drawer = $('capDrawer'); drawer.replaceChildren(); const header = el('div', 'cap-drawer-head'); header.append(el('h3', '', title), button('Close', () => showDrawer(null), 'btn small')); drawer.append(header); return drawer; }
  async function showDrawer(next, toggle = true) {
    if (toggle && next === page) next = null; page = next; const drawer = $('capDrawer'); drawer.hidden = !next;
    document.querySelectorAll('[data-cap-page]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.capPage === next)));
    if (!next) { window.islandLayout?.(); return; }
    if (next === 'tasks') await renderDrawerTasks(); else if (next === 'context') await renderContext(); else if (next === 'guide') renderGuide();
    window.islandLayout?.();
  }
  async function renderDrawerTasks() {
    const drawer = drawerHead('Your tasks');
    const form = el('form', 'task-followup'), input = el('input'); input.placeholder = 'Hand pip a task…'; input.setAttribute('aria-label', 'New background task');
    const start = el('button', 'btn small', 'Start'); start.type = 'submit';
    form.append(input, start); form.onsubmit = async (event) => { event.preventDefault(); if (!input.value.trim()) return; start.disabled = true; try { await g.startJob(input.value.trim(), undefined, { projectId: project, threadId: H.getThreadId() }); await renderDrawerTasks(); await renderJobs(); } catch (error) { H.announce(error.message, true); } finally { start.disabled = false; } }; drawer.append(form);
    try {
      const rawTasks = await g.listJobs();
      const tasks = rawTasks.filter((t) => (t.details?.phase || t.status) !== 'done');
      const activeTasks = tasks.filter((t) => !['done', 'failed', 'stopped', 'interrupted', 'error'].includes(t.details?.phase || t.status));
      window.PipAssignUniqueColors?.(tasks);
      const refreshAll = async () => { await renderDrawerTasks(); await renderJobs(); };
      if (tasks.length) {
        const bar = el('div', 'tasks-bulk-bar');
        const finished = tasks.filter((t) => ['done', 'failed', 'stopped', 'interrupted'].includes(t.details?.phase || t.status));
        if (finished.length && g.deleteJob) bar.append(button('Clear stopped', async () => { for (const t of finished) await g.deleteJob(t.id); await refreshAll(); }, 'btn small ctl-remove'));
        if (bar.children.length) drawer.append(bar);
      }
      if (window.PipBlobStage && activeTasks.length) drawer.append(window.PipBlobStage(activeTasks, { g, openThread: H.selectThread, refresh: refreshAll }));
      if (!tasks.length) drawer.append(el('p', 'cap-muted', 'Plans, progress and completed files will appear here — or just ask in chat and pip will spin up a colored mascot job automatically.'));
      tasks.slice(0, 12).forEach((task, index) => drawer.append(window.PipTaskCard(task, { g, openThread: H.selectThread, refresh: refreshAll, announce: H.announce, index })));
    }
    catch (error) { drawer.append(el('p', 'cap-status cap-error', error.message)); }
  }
  async function renderJobs() {
    const list = $('jobs'); if (!list || !g.listJobs) return; try {
      const tasks = await g.listJobs();
      window.PipAssignUniqueColors?.(tasks);
      const visible = tasks.filter((t) => !['done', 'failed', 'stopped', 'interrupted', 'error'].includes(t.details?.phase || t.status)).slice(0, 6);
      const tasksBtn = document.querySelector('[data-cap-page="tasks"]');
      if (tasksBtn) tasksBtn.textContent = visible.length ? `Tasks · ${visible.length}` : 'Tasks';
      $('jobsWrap').hidden = !visible.length; list.replaceChildren();
      visible.forEach((task, idx) => {
        const phase = task.details?.phase || task.status;
        const row = el('div', 'job');
        if (window.PipJobBlob && window.PipBlobInfo && window.PipBlobMood) {
          row.append(window.PipJobBlob(window.PipBlobInfo(task, idx).key, window.PipBlobMood(phase, task.details?.mood), { size: 'sm' }));
        }
        const open = button(task.details?.name || task.prompt, () => { H.selectThread(task.thread_id); showDrawer('tasks', false); }, 'job-open');
        row.append(open);
        list.append(row);
      });
    } catch (error) { H.announce('Could not load tasks: ' + error.message, true); }
  }
  async function renderContext() {
    const drawer = drawerHead('Context for this conversation'), tid = H.getThreadId();
    if (!tid) { drawer.append(el('p', 'cap-muted', 'Screen context appears here after you ask pip to look at your screen.')); return; }
    try {
      const context = await g.getScreenContext(tid), entries = Array.isArray(context) ? context : context?.entries || context?.observations || (context ? [context] : []);
      if (!entries.length) drawer.append(el('p', 'cap-muted', 'No screen context saved. Ask about your screen to create an observation.'));
      for (const observation of entries.slice(-5)) { const row = el('div', 'cap-entry'); row.append(el('b', '', observation.app || observation.title || 'Screen observation'), el('p', '', observation.summary || observation.description || observation.text || 'Observation recorded'), el('p', 'cap-muted', observation.createdAt || observation.timestamp ? new Date(observation.createdAt || observation.timestamp).toLocaleString() : '')); drawer.append(row); }
      const actions = el('div', 'cap-actions'); actions.append(button('Clear screen context', async () => { await g.clearScreenContext(tid); await renderContext(); }, 'btn small')); drawer.append(actions);
      if (g.listAttachments) { const files = await g.listAttachments(tid); if (files.length) { drawer.append(el('h3', '', 'Conversation files')); const output = el('div', 'task-files'); for (const file of files) output.append(button(file.name, () => g.openArtifact(file.id), 'file-chip')); drawer.append(output); } }
    } catch (error) { drawer.append(el('p', 'cap-status cap-error', error.message)); }
  }
  function renderGuide() {
    const drawer = drawerHead('A step at a time'); const active = guide && !['done', 'complete', 'stopped', 'cancelled'].includes(guide.status || guide.state);
    if (active) {
      drawer.append(el('p', 'cap-status', guide.instruction || guide.currentStep?.instruction || guide.currentStep?.text || guide.message || guide.goal || 'Look at the highlighted control. Continue when you’re ready.'));
      if (guide.stepIndex != null || guide.step != null) drawer.append(el('p', 'cap-muted', `Step ${Number(guide.stepIndex ?? guide.step) + 1} · Pip is watching and will advance automatically when you do this step`));
      const input = el('input'); input.placeholder = 'What changed? (optional)'; input.setAttribute('aria-label', 'Walkthrough update'); drawer.append(input); const actions = el('div', 'cap-actions');
      actions.append(button('I’ve done that →', async () => { guide = await g.continueGuide(guide.id, input.value.trim()); renderGuide(); }, 'btn small primary'), button('Look again', async () => { guide = await g.continueGuide(guide.id, input.value.trim() || 'Recheck the current screen and point to the next control.'); renderGuide(); }, 'btn small'), button('Stop walkthrough', async () => { await g.stopGuide(guide.id); guide = null; renderGuide(); }, 'btn small')); drawer.append(actions);
    } else {
      drawer.append(el('p', 'cap-muted', 'Tell pip what you want to learn. It checks the screen, points to one control, and waits while you try it.'));
      const form = el('form', 'task-followup'), input = el('input'); input.placeholder = 'Show me how to…'; input.setAttribute('aria-label', 'Walkthrough goal'); const start = el('button', 'btn small', 'Start'); start.type = 'submit'; form.append(input, start); form.onsubmit = async (event) => { event.preventDefault(); const goal = input.value.trim(); if (!goal) return; start.disabled = true; try { let tid = H.getThreadId(); if (!tid) { const thread = await g.createThread(goal.slice(0, 50)); await H.renderThreads(); await H.selectThread(thread.id); tid = thread.id; } guide = await g.startGuide(tid, goal); renderGuide(); } catch (error) { H.announce(error.message, true); } finally { start.disabled = false; } }; drawer.append(form);
    }
    window.islandLayout?.();
  }
  async function init() {
    if (initialized) return; initialized = true; const composer = document.querySelector('.composer'), toolbar = el('div', 'cap-toolbar'), chips = el('div', 'attachment-list'); chips.id = 'attachmentChips'; toolbar.append(button('Attach', pickFiles));
    for (const [name, target] of [['Guide', 'guide'], ['Context', 'context'], ['Tasks', 'tasks']]) { const b = button(name, () => showDrawer(target)); b.dataset.capPage = target; b.setAttribute('aria-pressed', 'false'); toolbar.append(b); }
    const select = el('select'); select.id = 'projectSelect'; select.setAttribute('aria-label', 'Conversation project'); select.onchange = async () => { const next = select.value || null; try { if (H.getThreadId()) await g.setThreadProject(H.getThreadId(), next); project = next; H.announce(next ? 'Conversation assigned to project' : 'Conversation uses shared context'); } catch (error) { select.value = project || ''; H.announce(error.message, true); } }; toolbar.append(select); composer.prepend(toolbar, chips);
    const drawer = el('section', 'cap-drawer'); drawer.id = 'capDrawer'; drawer.hidden = true; drawer.setAttribute('aria-label', 'Conversation tools'); composer.before(drawer);
    const chat = document.querySelector('.chat'); let dragDepth = 0; chat.addEventListener('dragenter', (event) => { if (event.dataTransfer?.types.includes('Files')) { event.preventDefault(); dragDepth++; chat.classList.add('dragging'); } }); chat.addEventListener('dragover', (event) => { if (event.dataTransfer?.types.includes('Files')) { event.preventDefault(); event.dataTransfer.dropEffect = 'copy'; } }); chat.addEventListener('dragleave', () => { if (--dragDepth <= 0) chat.classList.remove('dragging'); }); chat.addEventListener('drop', async (event) => { event.preventDefault(); dragDepth = 0; chat.classList.remove('dragging'); try { const paths = [...event.dataTransfer.files].map((file) => g.getFilePath(file)).filter(Boolean); if (!paths.length) return H.announce('Drop files from your computer here.'); await importPaths(paths); } catch (error) { H.announce(error.message, true); } });
    window.FeatureSettings.init(H, api); await loadProjects();
    g.onJobUpdated?.(() => { renderJobs(); if (page === 'tasks') renderDrawerTasks(); });
    g.onJobsSpawned?.(() => { renderJobs(); if (page === 'tasks') renderDrawerTasks(); });
    g.onGuideChanged?.((value) => { if (value.threadId === H.getThreadId() || value.thread_id === H.getThreadId()) { guide = value; if (page === 'guide') renderGuide(); } });
    g.onOpenThread?.(({ threadId }) => H.selectThread(threadId));
  }
  window.Features = api;
})();
