(function () {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => { const node = document.createElement(tag); if (cls) node.className = cls; if (text != null) node.textContent = text; return node; };
  let H, F, g = (typeof window !== 'undefined' && window.pip) || null;
  function button(text, fn) { const b = el('button', 'btn small', text); b.type = 'button'; b.onclick = async () => { b.disabled = true; try { await fn(); } catch (error) { H.announce(error.message, true); } finally { b.disabled = false; } }; return b; }
  function section(id, name, desc, html) {
    H.registerCategory(id, [name, desc]);
    const nav = el('button', 'sv-nav-btn'); nav.dataset.cat = id; nav.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8 9h8M8 13h8M8 17h5"/></svg>'; nav.append(el('span', '', name)); nav.onclick = () => H.selectCategory(id);
    document.querySelector('.sv-nav').insertBefore(nav, document.querySelector('.sv-nav-foot'));
    const panel = el('section', 'sv-panel hidden'); panel.dataset.cat = id; panel.innerHTML = html; document.querySelector('.sv-scroll').append(panel);
  }
  function empty(parent, text) { parent.replaceChildren(el('p', 'cap-muted', text)); }
  function entry(name, description) { const row = el('article', 'cap-entry'), head = el('div', 'cap-entry-head'); head.append(el('b', '', name)); row.append(head); if (description) row.append(el('p', '', description)); return { row, head }; }
  async function tasks() {
    const list = $('tasksPageList'); if (!list) return;
    try {
      const rawJobs = await g.listJobs(); list.replaceChildren();
      const jobs = rawJobs.filter((t) => (t.details?.phase || t.status) !== 'done');
      const activeJobs = jobs.filter((t) => !['done', 'failed', 'stopped', 'interrupted', 'error'].includes(t.details?.phase || t.status));
      window.PipAssignUniqueColors?.(jobs);
      const openChat = (tid) => { H.selectThread(tid); document.getElementById('settingsBack')?.click(); };
      if (jobs.length) {
        const bar = el('div', 'tasks-bulk-bar');
        const finished = jobs.filter((t) => ['done', 'failed', 'stopped', 'interrupted'].includes(t.details?.phase || t.status));
        if (finished.length && g.deleteJob) bar.append(button('Clear stopped', async () => { for (const t of finished) await g.deleteJob(t.id); await tasks(); }));
        if (bar.children.length) list.append(bar);
      }
      if (window.PipBlobStage && activeJobs.length) list.append(window.PipBlobStage(activeJobs, { g, openThread: openChat, refresh: tasks }));
      if (!jobs.length) list.append(el('p', 'cap-muted', 'Hand pip a task above — or just ask in chat and a colored mascot will pick it up automatically.'));
      jobs.forEach((task, index) => list.append(window.PipTaskCard(task, { g, openThread: openChat, refresh: tasks, announce: H.announce, index })));
    } catch (error) { empty(list, error.message); }
  }
  async function browser() {
    const target = $('browserStatus');
    try { const status = await g.getBrowserStatus(); const ready = status.connected || status.state === 'connected'; target.textContent = ready ? 'Browser connected. pip can work in task-specific tabs.' : 'Install and pair the pip browser extension to use browser tasks.'; target.classList.toggle('cap-error', Boolean(status.error)); if (status.error) target.textContent = status.error; }
    catch (error) { target.textContent = error.message; target.classList.add('cap-error'); }
  }
  async function connections() {
    const list = $('connectionList');
    try {
      const items = await g.listConnections(); list.replaceChildren(); if (!items.length) return empty(list, 'Connect an MCP server to give pip tools from your apps.');
      for (const item of items) {
        const { row, head } = entry(item.name || item.id, item.url || item.endpoint || 'MCP connection');
        const state = el('span', 'cap-muted', item.status || item.state || (item.connected ? 'Connected' : 'Not connected')); head.append(state);
        const actions = el('div', 'cap-actions'); actions.append(button('Connect', async () => { const result = await g.connectConnection(item.id); H.announce(`${result.tools?.length ?? result.toolCount ?? 'MCP'} tools available`); await connections(); }), button('Edit', () => { $('connectionId').value = item.id; $('connectionName').value = item.name || ''; $('connectionUrl').value = item.url || item.endpoint || ''; $('connectionToken').value = ''; $('connectionToken').placeholder = item.hasToken ? 'Token saved · leave blank to keep it' : 'Optional bearer token'; $('connectionName').focus(); }), button('Remove', async () => { await g.deleteConnection(item.id); await connections(); })); row.append(actions); list.append(row);
      }
    } catch (error) { empty(list, error.message); }
  }
  function scheduleLabel(item) {
    if (typeof item.schedule === 'string') return item.schedule;
    const s = item.schedule || {}; if (s.type === 'interval') return `Every ${s.minutes} minutes`; if (s.type === 'once') return new Date(s.at).toLocaleString();
    return `${s.type === 'weekly' ? 'Weekly' : 'Daily'} at ${String(s.hour || 0).padStart(2, '0')}:${String(s.minute || 0).padStart(2, '0')} ${s.timezone || ''}`;
  }
  async function routines() {
    const list = $('routineList');
    try {
      const items = await g.listRoutines(); list.replaceChildren(); if (!items.length) return empty(list, 'Routines run while pip is open. A missed run is caught up once when you return.');
      for (const item of items) {
        const { row, head } = entry(item.name || item.prompt, item.prompt); head.append(el('span', 'cap-muted', item.enabled ? 'Active' : 'Paused'));
        row.append(el('p', '', scheduleLabel(item) + (item.next_run ? '\nNext: ' + new Date(item.next_run).toLocaleString() : '')));
        const actions = el('div', 'cap-actions'); actions.append(button('Run now', async () => { await g.runRoutine(item.id); H.announce('Routine started'); await tasks(); }), button(item.enabled ? 'Pause' : 'Resume', async () => { await g.pauseRoutine(item.id, Boolean(item.enabled)); await routines(); }), button('Edit', () => { $('routineId').value = item.id; $('routineName').value = item.name || ''; $('routinePrompt').value = item.prompt || ''; $('routineSchedule').value = item.scheduleText || scheduleLabel(item); $('routineSchedule').dataset.original = JSON.stringify(item.schedule); $('routineSchedule').dataset.initial = $('routineSchedule').value; $('routineName').focus(); }), button('Delete', async () => { await g.deleteRoutine(item.id); await routines(); })); row.append(actions); list.append(row);
      }
    } catch (error) { empty(list, error.message); }
  }
  async function memories() {
    const list = $('memoryList');
    try {
      const scope = $('memoryScope')?.value || 'all', query = $('memorySearch')?.value || '';
      const result = g.searchMemories ? await g.searchMemories(query, scope === 'all' ? undefined : scope || null) : await g.listMemories(); const items = Array.isArray(result) ? result : result.results || [];
      list.replaceChildren(); if (!items.length) return empty(list, query ? 'No matching memories.' : 'Nothing saved in this scope. Add a fact or tell pip to remember it.');
      for (const memory of items) {
        const row = el('article', 'mem-item'), content = el('div', 'memory-content'); const text = el('div', 'mtext', memory.content), scopeName = (F && F.projects ? F.projects() : []).find((p) => p.id === (memory.project_id || memory.projectId))?.name || 'Across projects'; content.append(text, el('div', 'mkind', `${memory.kind || 'note'} · ${scopeName}`));
        const controls = el('div', 'cap-actions'); controls.append(button('Edit', () => { const textarea = el('textarea'); textarea.value = memory.content; textarea.setAttribute('aria-label', 'Memory content'); content.replaceChildren(textarea, button('Save', async () => { await g.updateMemory(memory.id, { content: textarea.value.trim() }); await memories(); }), button('Cancel', memories)); textarea.focus(); }), button('Forget', async () => { await g.deleteMemory(memory.id); await memories(); })); row.append(content, controls); list.append(row);
      }
    } catch (error) { empty(list, error.message); }
  }
  function memoryScopes() {
    const select = $('memoryScope'); if (!select) return; const selected = select.value; select.replaceChildren(new Option('All projects', 'all'), new Option('Across projects', '')); for (const p of F.projects()) select.append(new Option(p.name, p.id)); select.value = selected || 'all';
  }
  function init(home, features) {
    H = home; F = features; g = H.g;
    section('tasks', 'Tasks', 'Watch your colored job blobs plan, execute and save files in the background.', '<div class="sv-label">New task</div><form id="newTaskForm" class="card cap-form"><label class="fld">What needs doing?<textarea id="newTaskPrompt" placeholder="Compare the CSV files in my project and save a summary…" required></textarea></label><div class="cap-actions"><button class="btn small" type="submit">Start task</button></div></form><div class="sv-label">Job blobs &amp; recent work</div><div id="tasksPageList" class="task-list-page"></div>');
    section('browser', 'Browser', 'Work in your signed-in browser, with a separate tab group for each task.', '<div class="sv-label">Connection</div><div class="card"><div class="info-row first"><b>pip browser extension</b><small id="browserStatus">Checking browser…</small></div><div class="cap-actions"><button id="browserRefresh" class="btn small">Check connection</button><button id="browserFolder" class="btn small">Open extension folder</button></div></div><div class="sv-label">Pair once</div><div class="card"><p class="cap-muted">Open chrome://extensions (or edge://extensions), enable Developer mode, choose Load unpacked and select the extension folder. Open its popup and paste the pairing token below. Keep this token private.</p><div class="cap-actions"><button id="browserPair" class="btn small">Show pairing details</button><button id="browserCopyToken" class="btn small" hidden>Copy token</button></div><p id="browserPairing" class="cap-status browser-token" hidden></p></div>');
    section('connections', 'Connected apps', 'Connect your own MCP servers. Credentials stay in pip’s main process.', '<div class="sv-label">Add or edit connection</div><form id="connectionForm" class="card cap-form"><input id="connectionId" type="hidden" /><label class="fld">Name<input id="connectionName" placeholder="My calendar tools" required maxlength="80" /></label><label class="fld">MCP server URL<input id="connectionUrl" type="url" placeholder="https://your-server.example/mcp" required /></label><label class="fld">Bearer token<input id="connectionToken" type="password" autocomplete="off" placeholder="Optional" /></label><div class="cap-actions"><button type="submit" class="btn small">Save connection</button><button id="connectionReset" type="button" class="btn small">Clear form</button></div><p class="cap-muted">Use an MCP server you already have access to. Complete any account sign-in with that service before connecting.</p></form><div class="sv-label">Connections</div><div id="connectionList" class="cap-list"></div>');
    section('routines', 'Routines', 'Run a task on a schedule while pip is open.', '<div class="sv-label">Add or edit routine</div><form id="routineForm" class="card cap-form"><input id="routineId" type="hidden" /><label class="fld">Name<input id="routineName" placeholder="Friday project recap" required maxlength="100" /></label><label class="fld">Task<textarea id="routinePrompt" placeholder="Summarize the latest files in my project" required></textarea></label><label class="fld">Schedule<input id="routineSchedule" placeholder="Every Friday at 17:00" required /></label><p class="cap-muted">Examples: every day at 09:00 · every Monday at 10:30 · every 60 minutes. Uses your local time zone.</p><div class="cap-actions"><button type="submit" class="btn small">Save routine</button><button id="routineReset" type="button" class="btn small">Clear form</button></div></form><div class="sv-label">Scheduled work</div><div id="routineList" class="cap-list"></div>');
    const filters = el('div', 'memory-filters'); filters.innerHTML = '<input id="memorySearch" type="search" placeholder="Find a memory…" aria-label="Search memories" /><select id="memoryScope" aria-label="Memory project scope"></select>'; $('memoryList').parentElement.prepend(filters);
    const projects = el('div', 'card'); projects.innerHTML = '<label class="fld">New project<span class="with-btn"><input id="newProjectName" placeholder="Project name" /><button id="createProject" class="btn small">Create</button></span></label><p class="cap-muted">Choose the project above the chat composer to keep decisions and unfinished work together.</p>'; document.querySelector('.sv-panel[data-cat="memory"]').append(el('div', 'sv-label', 'Projects'), projects);
    $('memorySearch').oninput = memories; $('memoryScope').onchange = memories; memoryScopes();
    $('createProject').onclick = async () => { const name = $('newProjectName').value.trim(); if (!name) return; try { await g.createProject({ name }); $('newProjectName').value = ''; await F.loadProjects(); memoryScopes(); H.announce('Project created'); } catch (error) { H.announce(error.message, true); } };
    $('newTaskForm').onsubmit = async (event) => { event.preventDefault(); const prompt = $('newTaskPrompt').value.trim(); if (!prompt) return; try { await g.startJob(prompt, undefined, { projectId: F.projectId(), threadId: H.getThreadId() }); $('newTaskPrompt').value = ''; await tasks(); } catch (error) { H.announce(error.message, true); } };
    $('browserRefresh').onclick = browser; $('browserFolder').onclick = () => g.openBrowserExtensionFolder().catch((e) => H.announce(e.message, true)); let pairing = null;
    $('browserPair').onclick = async () => { try { pairing = await g.getBrowserPairing(); $('browserPairing').textContent = `Endpoint: ${pairing.url || pairing.baseUrl || 'http://127.0.0.1:' + pairing.port}\nToken: ${pairing.token}`; $('browserPairing').hidden = false; $('browserCopyToken').hidden = false; } catch (error) { H.announce(error.message, true); } };
    $('browserCopyToken').onclick = () => pairing && navigator.clipboard.writeText(pairing.token).then(() => H.announce('Pairing token copied')).catch((e) => H.announce(e.message, true));
    $('connectionReset').onclick = () => $('connectionForm').reset(); $('connectionForm').onsubmit = async (event) => { event.preventDefault(); const patch = { name: $('connectionName').value.trim(), url: $('connectionUrl').value.trim() }; if ($('connectionId').value) patch.id = $('connectionId').value; if ($('connectionToken').value.trim()) patch.token = $('connectionToken').value.trim(); try { await g.saveConnection(patch); $('connectionForm').reset(); await connections(); H.announce('Connection saved'); } catch (error) { H.announce(error.message, true); } };
    $('routineReset').onclick = () => { $('routineForm').reset(); delete $('routineSchedule').dataset.original; delete $('routineSchedule').dataset.initial; }; $('routineForm').onsubmit = async (event) => { event.preventDefault(); const input = $('routineSchedule'), schedule = input.dataset.original && input.value === input.dataset.initial ? JSON.parse(input.dataset.original) : input.value.trim(); const patch = { name: $('routineName').value.trim(), prompt: $('routinePrompt').value.trim(), schedule, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, projectId: F.projectId() }; if ($('routineId').value) patch.id = $('routineId').value; try { await g.saveRoutine(patch); $('routineReset').click(); await routines(); H.announce('Routine saved'); } catch (error) { H.announce(error.message, true); } };
    const refreshTasksIfOpen = () => { if (!$('tasksPageList').closest('.sv-panel').classList.contains('hidden')) tasks(); };
    g.onJobUpdated?.(refreshTasksIfOpen); g.onJobsSpawned?.(refreshTasksIfOpen); g.onBrowserStatus?.(browser); g.onRoutinesChanged?.(routines);
  }
  async function category(cat) { $('settingsSave').hidden = ['tasks', 'browser', 'connections', 'routines', 'developer'].includes(cat); if (cat === 'tasks') await tasks(); else if (cat === 'browser') await browser(); else if (cat === 'connections') await connections(); else if (cat === 'routines') await routines(); else if (cat === 'memory') { memoryScopes(); await memories(); } }
  window.FeatureSettings = { init, category, memories, memoryScopes, tasks };
})();
