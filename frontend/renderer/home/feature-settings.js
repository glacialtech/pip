(function () {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const el = (tag, cls, text) => { const node = document.createElement(tag); if (cls) node.className = cls; if (text != null) node.textContent = text; return node; };
  let H, F, g = (typeof window !== 'undefined' && window.pip) || null;
  function button(text, fn) { const b = el('button', 'btn small', text); b.type = 'button'; b.onclick = async () => { b.disabled = true; try { await fn(); } catch (error) { H.announce(error.message, true); } finally { b.disabled = false; } }; return b; }
  const NAV_ICONS = {
    tasks: '<span class="sv-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="m8.5 12.5 2.5 2.5 4.5-5"/></svg></span>',
    browser: '<span class="sv-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="m16.2 7.8-2.1 6.3-6.3 2.1 2.1-6.3 6.3-2.1z"/></svg></span>',
    connections: '<span class="sv-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22v-5M9 8V2M15 8V2M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8z"/></svg></span>',
    routines: '<span class="sv-ico" aria-hidden="true"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/></svg></span>',
  };
  let workspaceGroupAdded = false;
  function section(id, name, desc, html) {
    H.registerCategory(id, [name, desc]);
    const navHost = document.querySelector('.sv-nav'), foot = document.querySelector('.sv-nav-foot');
    if (!workspaceGroupAdded && navHost && foot) {
      workspaceGroupAdded = true;
      navHost.insertBefore(el('div', 'sv-group', 'Workspace'), foot);
    }
    const nav = el('button', 'sv-nav-btn'); nav.dataset.cat = id;
    nav.innerHTML = NAV_ICONS[id] || '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8 9h8M8 13h8M8 17h5"/></svg>';
    const cnt = el('span', 'sv-nav-count'); cnt.id = `navCount_${id}`;
    nav.append(el('span', '', name), cnt); nav.onclick = () => H.selectCategory(id);
    navHost.insertBefore(nav, foot);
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
      if ($('navCount_tasks')) $('navCount_tasks').textContent = activeJobs.length ? String(activeJobs.length) : '';
      H?.updateCatSub?.();
      window.PipAssignUniqueColors?.(jobs);
      const openChat = (tid) => { H.selectThread(tid); document.getElementById('settingsBack')?.click(); };
      if (jobs.length) {
        const bar = el('div', 'tasks-bulk-bar');
        const finished = jobs.filter((t) => ['done', 'failed', 'stopped', 'interrupted'].includes(t.details?.phase || t.status));
        if (finished.length && g.deleteJob) bar.append(button('Clear stopped', async () => { for (const t of finished) await g.deleteJob(t.id); await tasks(); }));
        if (bar.children.length) list.append(bar);
      }
      if (window.PipBlobStage && activeJobs.length) list.append(window.PipBlobStage(activeJobs, { g, openThread: openChat, refresh: tasks }));
      if (!jobs.length) list.append(el('p', 'cap-muted', 'Hand pip a task above, or just ask in chat and a colored mascot will pick it up automatically.'));
      jobs.forEach((task, index) => list.append(window.PipTaskCard(task, { g, openThread: openChat, refresh: tasks, announce: H.announce, index })));
    } catch (error) { empty(list, error.message); }
  }
  function hideBrowserPairing() {
    if (!$('browserPairing')) return;
    $('browserPairing').hidden = true;
    $('browserPairing').textContent = '';
    $('browserPair').textContent = 'Show pairing code';
  }
  async function browser() {
    const target = $('browserStatus');
    try {
      const status = await g.getBrowserStatus();
      if (status.listening === false) throw new Error('The local browser connection is unavailable. Restart pip and check again.');
      const ready = status.connected ?? (status.state === 'connected');
      target.classList.toggle('cap-error', Boolean(status.error));
      target.textContent = status.error || (ready
        ? status.outdated
          ? `${status.browser || 'Browser'} connected with an older pip extension. Reload it on the browser's extensions page so pip can click and type again.`
          : `${status.browser || 'Browser'} connected. pip can open tasks in your signed-in profile.`
        : 'No browser connected. Open the extension in the profile you use for this site.');
      if (ready) hideBrowserPairing();
      if ($('navCount_browser')) $('navCount_browser').textContent = ready ? 'Live' : '';
      H?.updateCatSub?.();
      $('browserAddress').textContent = status.url || (status.port ? 'http://127.0.0.1:' + status.port : 'Unavailable');
    } catch (error) {
      target.textContent = error.message || String(error);
      target.classList.add('cap-error');
      if ($('navCount_browser')) $('navCount_browser').textContent = '';
      H?.updateCatSub?.();
      $('browserAddress').textContent = 'Unavailable';
    }
  }
  async function browserPairing(copy) {
    if (!copy && !$('browserPairing').hidden) return hideBrowserPairing();
    try {
      const { token, url, port } = await g.getBrowserPairing();
      if (!/^[a-f0-9]{64}$/.test(token)) throw new Error('Pairing code unavailable. Restart pip and try again.');
      if ($('settingsView').dataset.activeCat !== 'browser' || $('settingsView').classList.contains('hidden')) return;
      $('browserAddress').textContent = url || 'http://127.0.0.1:' + port;
      if (copy) {
        await navigator.clipboard.writeText(token);
        hideBrowserPairing();
        H.announce('Pairing code copied');
      } else {
        $('browserPairing').textContent = token;
        $('browserPairing').hidden = false;
        $('browserPair').textContent = 'Hide pairing code';
      }
    } catch (error) { H.announce(error.message || String(error), true); }
  }
  const APP_CATALOG = [
    ['GitHub', 'Search repos, pull requests, issues, commits and workflows'],
    ['Notion', 'Read, search, create and update workspace pages and databases'],
    ['Linear', 'Create, triage, search and update issues, cycles and projects'],
    ['Slack', 'Read channels, search messages and post updates to your team'],
    ['Gmail', 'Search threads, read messages, draft replies and organize mail'],
    ['Google Calendar', 'Check availability, create events and manage schedules'],
    ['Google Drive', 'Search, read, organize and share workspace files and folders'],
    ['Google Docs', 'Create, read, summarize and edit shared documents'],
    ['Discord', 'Inspect servers, channels, messages and community activity'],
    ['Obsidian', 'Search notes, read markdown vaults and capture ideas locally'],
    ['Figma', 'Inspect frames, comments, components and version history'],
    ['YouTube', 'Search videos, playlists, channels and manage comments'],
    ['Zoom', 'Schedule meetings, check links and manage calendar invites'],
    ['Jira', 'Search, create, comment on and transition sprint tickets'],
    ['Todoist', 'Create, complete, search and organize tasks and projects'],
    ['Trello', 'Manage boards, lists, cards, checklists and labels'],
    ['Airtable', 'Read, create, update and filter structured tables and views'],
    ['Asana', 'Search projects, create tasks and track team milestones'],
    ['ClickUp', 'Manage tasks, docs, lists, spaces and comments'],
    ['Confluence', 'Search, create and update wiki pages and team docs'],
    ['Canva', 'Browse designs, export assets and collaborate on templates'],
    ['Dropbox', 'Search, upload, share and organize cloud files'],
    ['HubSpot', 'Manage contacts, companies, deals and CRM pipelines'],
    ['Miro', 'Browse boards, frames, sticky notes and team diagrams'],
    ['Salesforce', 'Inspect accounts, opportunities, leads and CRM reports'],
    ['Stripe', 'Inspect payments, customers, invoices and subscriptions'],
    ['Supabase', 'Query tables, inspect storage buckets and edge functions'],
    ['WhatsApp', 'Read and send Business messages and templates'],
    ['Zapier', 'Trigger Zaps and automate actions across thousands of apps'],
    ['Zendesk', 'Search and update support tickets, macros and users'],
  ];
  function appHue(s) { let h = 0; for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) % 360; return h; }
  let svSpotifyState = { connected: false, mode: '', canSignIn: false, hasClientId: false };
  async function refreshSvSpotify() {
    if (!g.spotifyStatus) return;
    try {
      const s = await g.spotifyStatus() || {};
      svSpotifyState = s;
      const connected = Boolean(s.connected);
      const headless = connected && s.mode === 'headless';
      const isAcct = connected && (s.mode === 'account' || headless);
      const sub = $('svSpStatus'), btn = $('svSpConnect'), adv = $('svSpAdv'), signIn = $('svSpSignIn'), cidRow = $('svSpCidRow'), hint = $('svSpHint'), badge = $('svSpBadge');
      if (sub) {
        sub.textContent = headless
          ? ('Connected · pip’s own background player, no Spotify window' + (s.name ? ' · ' + s.name : ''))
          : isAcct
          ? ('Connected' + (s.name ? ' · ' + s.name : ' · Spotify account'))
          : (connected
              ? 'Connected · Spotify app (play, pause, skip & Now Playing)'
              : (s.headlessAvailable ? 'Plays music in the background with no Spotify window (Premium), one click' : (s.canSignIn ? 'Ready, click Connect to sign in with Spotify' : 'Play, pause, skip & see live album art, one click')));
        sub.classList.toggle('is-ok', connected);
      }
      if (badge) { badge.textContent = connected ? (headless ? 'Background' : isAcct ? 'Account' : 'Connected') : 'Ready'; badge.classList.toggle('on', connected); }
      updateConnNavCount();
      if (btn) { btn.textContent = connected ? 'Disconnect' : 'Connect'; btn.className = 'btn small ' + (connected ? 'sv-sp-ghost' : 'sv-sp-btn'); btn.disabled = false; }
      if (adv) adv.hidden = isAcct;
      if (signIn) { signIn.disabled = false; signIn.textContent = 'Sign in with Spotify'; }
      if (cidRow) cidRow.hidden = Boolean(s.canSignIn && !s.hasClientId);
      if (hint && s.hasClientId) hint.innerHTML = 'Client ID saved. Click <b>Sign in with Spotify</b> above to finish linking your account.';
    } catch {}
  }
  async function runSvSpotifyConnect(mode, btn) {
    if (btn) { btn.disabled = true; btn.textContent = mode === 'desktop' ? 'Connecting…' : 'Signing in…'; }
    try {
      await g.spotifyConnect?.(mode);
      H.announce(mode === 'headless' ? 'Spotify connected, pip plays in the background' : mode === 'account' ? 'Spotify account connected' : 'Spotify connected');
    } catch (e) {
      const msg = String((e && e.message) || e || 'Could not connect to Spotify. Make sure Spotify is running and try again.');
      if (mode === 'headless') {
        try { await g.spotifyConnect?.('desktop'); } catch {}
        H.announce(/premium/i.test(msg) ? 'Background player needs Spotify Premium, connected to the Spotify app instead' : msg.replace(/^[A-Z_]+:\s*/, ''), true);
      } else if (/NO_CLIENT_ID/.test(msg)) {
        const adv = $('svSpAdv'); if (adv) { adv.hidden = false; adv.open = true; }
        $('svSpClientId')?.focus();
        H.announce('Paste a Spotify Client ID, click Save, then Sign in', true);
      } else {
        H.announce(msg.replace(/^[A-Z_]+:\s*/, ''), true);
      }
    }
    await refreshSvSpotify();
  }
  let svIntgState = { hasComposioKey: false, apps: {} };
  const SV_DIRECT = {
    obsidian: { placeholder: 'Obsidian vault folder path', url: '', pickFolder: true },
    github: { placeholder: 'GitHub token (ghp_…)', url: 'https://github.com/settings/tokens' },
    notion: { placeholder: 'Notion secret (ntn_…)', url: 'https://www.notion.so/profile/integrations' },
    linear: { placeholder: 'Linear API key (lin_api_…)', url: 'https://linear.app/settings/api' },
    slack: { placeholder: 'Slack token (xoxb-… / xoxp-…)', url: 'https://api.slack.com/apps' },
    todoist: { placeholder: 'Todoist API token', url: 'https://app.todoist.com/app/settings/integrations/developer' },
    discord: { placeholder: 'Discord Webhook URL or Bot token', url: 'https://discord.com/developers/applications' },
    'discord-bot': { placeholder: 'Discord Bot token or Webhook URL', url: 'https://discord.com/developers/applications' },
    gitlab: { placeholder: 'GitLab Personal Access Token', url: 'https://gitlab.com/-/user_settings/personal_access_tokens' },
    vercel: { placeholder: 'Vercel API token', url: 'https://vercel.com/account/tokens' },
    'hugging-face': { placeholder: 'Hugging Face token (hf_…)', url: 'https://huggingface.co/settings/tokens' },
    openai: { placeholder: 'OpenAI API key (sk-…)', url: 'https://platform.openai.com/api-keys' },
  };
  function svSlug(name) { return String(name || '').trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''); }
  function fullSvCatalog() {
    const seen = new Set(['spotify']);
    const out = [];
    for (const [n, d] of APP_CATALOG) { seen.add(n.toLowerCase()); out.push([n, d]); }
    const logos = window.PipBrandIcons?.LOGOS || {};
    for (const key of Object.keys(logos)) {
      if (seen.has(key)) continue;
      seen.add(key);
      const nice = key.replace(/\b\w/g, (c) => c.toUpperCase()).replace(/\bCrm\b/g, 'CRM').replace(/\bBi\b/g, 'BI').replace(/\bYnab\b/g, 'YNAB').replace(/\bAi\b/g, 'AI');
      out.push([nice, `Connect ${nice} so pip can read and run actions`]);
    }
    return out;
  }
  function updateConnNavCount() {
    const appsMap = svIntgState.apps || {};
    const appCount = Object.values(appsMap).filter((a) => a && a.connected).length;
    const total = appCount + (svSpotifyState.connected ? 1 : 0);
    if ($('navCount_connections')) $('navCount_connections').textContent = total ? String(total) : '';
    H?.updateCatSub?.();
  }
  async function refreshSvIntegrations() {
    try { svIntgState = (await g.integrationsStatus?.()) || { apps: {} }; }
    catch { svIntgState = { apps: {} }; }
    updateConnNavCount();
    renderSvCatalog($('svAppSearch')?.value || '');
  }
  function openSvAppDrawer(card, slug, name, initialErr = '') {
    const existing = card.querySelector('.sv-conn-drawer');
    if (existing && !initialErr) { existing.remove(); return; }
    existing?.remove();
    const drawer = el('div', 'sv-conn-drawer');
    const hint = SV_DIRECT[slug] || { placeholder: 'API token or Custom MCP URL (https://…)', url: '' };
    if (initialErr) drawer.append(el('div', 'sv-conn-err', initialErr));
    const row = el('div', 'with-btn');
    const inp = document.createElement('input');
    inp.type = hint.pickFolder ? 'text' : 'password';
    inp.placeholder = hint.placeholder; inp.spellcheck = false; inp.autocomplete = 'off';
    const go = el('button', 'btn small primary', 'Connect'); go.type = 'button';
    row.append(inp, go);
    drawer.append(row);
    const foot = el('div', 'sv-conn-drawer-foot');
    if (hint.pickFolder) {
      const pick = el('button', 'btn small', 'Browse vault folder…'); pick.type = 'button';
      pick.onclick = async () => { try { const r = await g.integrationsPickFolder?.(); if (r && r.path) { inp.value = r.path; go.click(); } } catch {} };
      foot.append(pick);
    }
    if (hint.url) {
      const lnk = el('button', 'sv-conn-link', `Get ${name} token ↗`); lnk.type = 'button';
      lnk.onclick = () => g.openExternalUrl?.(hint.url).catch(() => {});
      foot.append(lnk);
    }
    if (foot.children.length) drawer.append(foot);
    const errBox = el('div', 'sv-conn-err', ''); errBox.hidden = true; drawer.append(errBox);
    const submit = async () => {
      const val = inp.value.trim(); if (!val) { inp.focus(); return; }
      go.disabled = true; go.textContent = 'Verifying…'; errBox.hidden = true;
      try {
        svIntgState = await g.integrationsConnectDirect(slug, name, val, '');
        H.announce(`${name} connected`);
        renderSvCatalog($('svAppSearch')?.value || '');
      } catch (e) {
        go.disabled = false; go.textContent = 'Connect';
        errBox.textContent = String((e && e.message) || e || 'Could not connect with that credential. Check the token and try again.'); errBox.hidden = false;
      }
    };
    go.onclick = submit;
    inp.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); submit(); } });
    card.append(drawer);
    inp.focus();
  }
  function renderSvCatalog(filter = '') {
    const grid = $('svAppCatalog'); if (!grid) return;
    const q = filter.trim().toLowerCase();
    const appsMap = svIntgState.apps || {};
    let rows = fullSvCatalog();
    if (q) rows = rows.filter(([n, d]) => n.toLowerCase().includes(q) || d.toLowerCase().includes(q));
    rows.sort((a, b) => ((appsMap[svSlug(b[0])]?.connected ? 1 : 0) - (appsMap[svSlug(a[0])]?.connected ? 1 : 0)));
    grid.replaceChildren();
    if (!rows.length) { empty(grid, `No apps match "${filter.trim()}". You can still add a custom MCP server below.`); return; }
    const frag = document.createDocumentFragment();
    rows.forEach(([name, desc], i) => {
      const slug = svSlug(name);
      const conn = appsMap[slug] && appsMap[slug].connected ? appsMap[slug] : null;
      const card = el('article', 'sv-conn-card' + (conn ? ' is-connected' : ''));
      card.style.animationDelay = Math.min(i * 12, 220) + 'ms';
      const top = el('div', 'sv-conn-top');
      const logo = el('span', 'sv-conn-logo');
      logo.setAttribute('aria-hidden', 'true');
      if (window.PipBrandIcons) window.PipBrandIcons.apply(logo, name);
      else logo.textContent = name[0].toUpperCase();
      const meta = el('div', 'sv-conn-meta');
      const sub = el('small', conn ? 'is-ok' : '', conn ? ('Connected' + (conn.label && conn.label !== 'Connected' ? ' · ' + conn.label : '')) : desc);
      meta.append(el('b', '', name), sub);
      const btn = el('button', 'btn small sv-conn-btn' + (conn ? '' : ' primary'), conn ? 'Disconnect' : 'Connect');
      btn.type = 'button';
      btn.onclick = async () => {
        if (btn.disabled) return;
        if (conn) {
          btn.disabled = true; btn.textContent = 'Disconnecting…';
          try { svIntgState = await g.integrationsDisconnect(slug); H.announce(`${name} disconnected`); } catch {}
          renderSvCatalog($('svAppSearch')?.value || '');
          return;
        }
        if (slug === 'obsidian') {
          try {
            const r = await g.integrationsPickFolder?.();
            if (r && r.path) {
              btn.disabled = true; btn.textContent = 'Linking…';
              svIntgState = await g.integrationsConnectDirect('obsidian', 'Obsidian', r.path, '');
              H.announce('Obsidian vault connected');
              renderSvCatalog($('svAppSearch')?.value || '');
              return;
            }
          } catch {}
          openSvAppDrawer(card, slug, name);
          return;
        }
        btn.disabled = true; btn.textContent = 'Connecting…';
        try {
          svIntgState = await g.integrationsConnectOAuth(slug, name);
          H.announce(`${name} connected`);
          renderSvCatalog($('svAppSearch')?.value || '');
        } catch (err) {
          btn.disabled = false; btn.textContent = 'Connect';
          openSvAppDrawer(card, slug, name, String((err && err.message) || err || 'Sign-in was cancelled before it finished. Click Connect to try again.').replace(/^[A-Z_]+:\s*/, ''));
        }
      };
      top.append(logo, meta, btn);
      card.append(top);
      frag.append(card);
    });
    grid.append(frag);
  }
  async function connections() {
    refreshSvSpotify();
    await refreshSvIntegrations();
    const list = $('connectionList');
    try {
      const items = await g.listConnections(); list.replaceChildren(); if (!items.length) return empty(list, 'No custom MCP servers yet. Open Add or edit custom MCP server above to connect one.');
      for (const item of items) {
        const { row, head } = entry(item.name || item.id, item.url || item.endpoint || 'MCP connection');
        const state = el('span', 'cap-muted', item.status || item.state || (item.connected ? 'Connected' : 'Not connected')); head.append(state);
        const actions = el('div', 'cap-actions'); actions.append(button('Connect', async () => { const result = await g.connectConnection(item.id); H.announce(`${result.tools?.length ?? result.toolCount ?? 'MCP'} tools available`); await connections(); }), button('Edit', () => { const adv = $('svMcpAdv'); if (adv) adv.open = true; $('connectionId').value = item.id; $('connectionName').value = item.name || ''; $('connectionUrl').value = item.url || item.endpoint || ''; $('connectionToken').value = ''; $('connectionToken').placeholder = item.hasToken ? 'Token saved · leave blank to keep it' : 'Optional bearer token'; $('connectionName').focus(); }), button('Remove', async () => { await g.deleteConnection(item.id); await connections(); })); row.append(actions); list.append(row);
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
      const items = await g.listRoutines(); list.replaceChildren();
      if ($('navCount_routines')) $('navCount_routines').textContent = items.filter((r) => r.enabled).length ? String(items.filter((r) => r.enabled).length) : '';
      if (!items.length) return empty(list, 'No routines scheduled yet. Add one with the form above. Routines run while pip is open, and a missed run is caught up once when you return.');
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
      if (!query && scope === 'all' && $('navMemoryCount')) { $('navMemoryCount').textContent = items.length ? String(items.length) : ''; H?.updateCatSub?.(); }
      list.replaceChildren(); if (!items.length) return empty(list, query ? 'No memories match that search. Clear the search or switch scope.' : 'Nothing saved in this scope. Add a fact or tell pip to remember it.');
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
    section('tasks', 'Tasks', 'Background jobs and saved files', '<div class="sv-label">New task</div><form id="newTaskForm" class="card cap-form"><label class="fld">What needs doing?<textarea id="newTaskPrompt" placeholder="Compare the CSV files in my project and save a summary" required></textarea></label><div class="cap-actions"><button class="btn small primary" type="submit">Start task</button></div></form><div class="sv-label">Active &amp; recent work</div><div id="tasksPageList" class="task-list-page"></div>');
    section('browser', 'Browser', 'Signed-in browser tasks in separate tab groups', `
      <div class="sv-label">Connection</div>
      <div class="card">
        <div class="info-row first"><b>pip browser extension</b><small id="browserStatus" role="status">Checking browser…</small></div>
        <div class="cap-actions"><button id="browserRefresh" class="btn small">Check connection</button><button id="browserFolder" class="btn small">Open extension folder</button></div>
      </div>
      <div class="sv-label">Pair once</div>
      <div class="card">
        <p class="cap-muted">Open chrome://extensions or edge://extensions, turn on Developer mode and choose Load unpacked. Select the extension folder.</p>
        <p class="cap-muted">Open the extension, check the local address and paste your private pairing code. Choose Connect to Pip.</p>
        <div class="info-row"><b>Local address</b><small class="browser-token" id="browserAddress"></small></div>
        <div class="cap-actions"><button id="browserCopyToken" class="btn small primary">Copy pairing code</button><button id="browserCopyAddress" class="btn small">Copy address</button><button id="browserPair" class="btn small">Show pairing code</button></div>
        <p id="browserPairing" class="cap-status browser-token" hidden></p>
      </div>`);
    section(
      'connections',
      'Connected apps',
      'Link apps so pip can read and run actions for you',
      '<div class="sv-label">Featured</div>' +
      '<div class="card sv-sp-card">' +
        '<div class="sv-sp-row">' +
          '<span class="sv-conn-logo sv-sp-logo" aria-hidden="true"><img src="../shared/logos/spotify.svg" alt="" class="brand-logo-img" /></span>' +
          '<div class="sv-conn-meta"><div class="sv-sp-title"><b>Spotify</b><span id="svSpBadge" class="sv-sp-badge">Ready</span></div><small id="svSpStatus">Play, pause, skip &amp; see live album art, one click</small></div>' +
          '<button id="svSpConnect" type="button" class="btn small sv-sp-btn">Connect</button>' +
        '</div>' +
        '<details id="svSpAdv" class="adv sv-sp-adv"><summary>Sign in with your Spotify account (optional)</summary>' +
          '<p class="fld-note">Optional upgrade that lets pip play any song by name without opening Spotify.</p>' +
          '<div class="with-btn"><button id="svSpSignIn" type="button" class="btn small sv-sp-btn">Sign in with Spotify</button></div>' +
          '<div id="svSpCidRow" class="with-btn"><input id="svSpClientId" type="text" spellcheck="false" autocomplete="off" placeholder="Spotify Client ID" /><button id="svSpCidSave" type="button" class="btn small">Save</button></div>' +
          '<p id="svSpHint" class="fld-note">Spotify caps developer apps to a few users, so account sign-in uses your free app from developer.spotify.com with redirect URI <b>http://127.0.0.1:8899/callback</b>.</p>' +
        '</details>' +
      '</div>' +
      '<div class="sv-label">All 144 integrations</div>' +
      '<div class="sv-conn-search-wrap"><input id="svAppSearch" class="sv-conn-search" type="search" placeholder="Search apps" aria-label="Search apps" /></div>' +
      '<div id="svAppCatalog" class="sv-conn-grid"></div>' +
      '<div class="sv-label">Custom MCP servers</div>' +
      '<details id="svMcpAdv" class="card sv-adv-mcp"><summary>Add or edit custom MCP server</summary>' +
        '<form id="connectionForm" class="cap-form"><input id="connectionId" type="hidden" /><label class="fld">Name<input id="connectionName" placeholder="My calendar tools" required maxlength="80" /></label><label class="fld">MCP server URL<input id="connectionUrl" type="url" placeholder="https://your-server.example/mcp" required /></label><label class="fld">Bearer token<input id="connectionToken" type="password" autocomplete="off" placeholder="Optional" /></label><div class="cap-actions"><button type="submit" class="btn small primary">Save connection</button><button id="connectionReset" type="button" class="btn small">Clear form</button></div><p class="cap-muted">Connect any MCP server you already have access to. Credentials stay local in pip.</p></form>' +
      '</details>' +
      '<div id="connectionList" class="cap-list"></div>'
    );
    section('routines', 'Routines', 'Scheduled tasks that run while pip is open', '<div class="sv-label">Add or edit routine</div><form id="routineForm" class="card cap-form"><input id="routineId" type="hidden" /><label class="fld">Name<input id="routineName" placeholder="Friday project recap" required maxlength="100" /></label><label class="fld">Task<textarea id="routinePrompt" placeholder="Summarize the latest files in my project" required></textarea></label><label class="fld">Schedule<input id="routineSchedule" placeholder="Every Friday at 17:00" required /></label><p class="cap-muted">Examples: every day at 09:00 · every Monday at 10:30 · every 60 minutes. Uses your local time zone.</p><div class="cap-actions"><button type="submit" class="btn small primary">Save routine</button><button id="routineReset" type="button" class="btn small">Clear form</button></div></form><div class="sv-label">Scheduled work</div><div id="routineList" class="cap-list"></div>');
    const filters = el('div', 'memory-filters'); filters.innerHTML = '<input id="memorySearch" type="search" placeholder="Search memories" aria-label="Search memories" /><select id="memoryScope" aria-label="Memory project scope"></select>'; $('memoryList').parentElement.prepend(filters);
    const projects = el('div', 'card'); projects.innerHTML = '<label class="fld">New project<span class="with-btn"><input id="newProjectName" placeholder="Project name" /><button id="createProject" class="btn small">Create</button></span></label><p class="cap-muted">Choose the project above the chat composer to keep decisions and unfinished work together.</p>'; document.querySelector('.sv-panel[data-cat="memory"]').append(el('div', 'sv-label', 'Projects'), projects);
    $('memorySearch').oninput = memories; $('memoryScope').onchange = memories; memoryScopes();
    $('createProject').onclick = async () => { const name = $('newProjectName').value.trim(); if (!name) return; try { await g.createProject({ name }); $('newProjectName').value = ''; await F.loadProjects(); memoryScopes(); H.announce('Project created'); } catch (error) { H.announce(error.message, true); } };
    $('newTaskForm').onsubmit = async (event) => { event.preventDefault(); const prompt = $('newTaskPrompt').value.trim(); if (!prompt) return; try { await g.startJob(prompt, undefined, { projectId: F.projectId(), threadId: H.getThreadId() }); $('newTaskPrompt').value = ''; await tasks(); } catch (error) { H.announce(error.message, true); } };
    $('browserRefresh').onclick = browser;
    $('browserFolder').onclick = () => g.openBrowserExtensionFolder().catch((e) => H.announce(e.message || String(e), true));
    $('browserPair').onclick = () => browserPairing(false);
    $('browserCopyToken').onclick = () => browserPairing(true);
    $('browserCopyAddress').onclick = async () => {
      try {
        const addr = $('browserAddress')?.textContent?.trim();
        const url = addr && addr.startsWith('http://') ? addr : ((await g.getBrowserPairing())?.url || 'http://127.0.0.1:17374');
        await navigator.clipboard.writeText(url);
        H.announce('Local address copied');
      } catch (e) { H.announce(e.message || String(e), true); }
    };
    $('connectionReset').onclick = () => $('connectionForm').reset(); $('connectionForm').onsubmit = async (event) => { event.preventDefault(); const patch = { name: $('connectionName').value.trim(), url: $('connectionUrl').value.trim() }; if ($('connectionId').value) patch.id = $('connectionId').value; if ($('connectionToken').value.trim()) patch.token = $('connectionToken').value.trim(); try { await g.saveConnection(patch); $('connectionForm').reset(); await connections(); H.announce('Connection saved'); } catch (error) { H.announce(error.message, true); } };
    $('svAppSearch')?.addEventListener('input', (e) => renderSvCatalog(e.target.value));
    $('svSpConnect')?.addEventListener('click', async () => {
      if (svSpotifyState.connected) { try { await g.spotifyDisconnect?.(); H.announce('Spotify disconnected'); } catch {} await refreshSvSpotify(); return; }
      await runSvSpotifyConnect(svSpotifyState.headlessAvailable ? 'headless' : (svSpotifyState.canSignIn ? 'account' : 'desktop'), $('svSpConnect'));
    });
    $('svSpSignIn')?.addEventListener('click', () => runSvSpotifyConnect('account', $('svSpSignIn')));
    $('svSpCidSave')?.addEventListener('click', async () => {
      const inp = $('svSpClientId'), id = (inp?.value || '').trim(); if (!id) return;
      try { await g.setSettings?.({ integrations: { spotify: { clientId: id } } }); inp.value = ''; H.announce('Spotify Client ID saved'); } catch (e) { H.announce(e.message || 'Could not save the Spotify Client ID. Check the value and try again.', true); }
      await refreshSvSpotify();
    });
    $('svSpClientId')?.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('svSpCidSave')?.click(); } });
    $('routineReset').onclick = () => { $('routineForm').reset(); delete $('routineSchedule').dataset.original; delete $('routineSchedule').dataset.initial; }; $('routineForm').onsubmit = async (event) => { event.preventDefault(); const input = $('routineSchedule'), schedule = input.dataset.original && input.value === input.dataset.initial ? JSON.parse(input.dataset.original) : input.value.trim(); const patch = { name: $('routineName').value.trim(), prompt: $('routinePrompt').value.trim(), schedule, timezone: Intl.DateTimeFormat().resolvedOptions().timeZone, projectId: F.projectId() }; if ($('routineId').value) patch.id = $('routineId').value; try { await g.saveRoutine(patch); $('routineReset').click(); await routines(); H.announce('Routine saved'); } catch (error) { H.announce(error.message, true); } };
    const refreshTasksIfOpen = () => { if (!$('tasksPageList').closest('.sv-panel').classList.contains('hidden')) tasks(); };
    g.onJobUpdated?.(refreshTasksIfOpen); g.onJobsSpawned?.(refreshTasksIfOpen); g.onBrowserStatus?.(browser); g.onRoutinesChanged?.(routines);
    Promise.allSettled([refreshSvSpotify(), refreshSvIntegrations(), browser()]).catch(() => {});
  }
  async function category(cat) {
    hideBrowserPairing();
    $('settingsSave').hidden = ['tasks', 'browser', 'connections', 'routines', 'developer'].includes(cat);
    if (cat === 'tasks') await tasks();
    else if (cat === 'browser') await browser();
    else if (cat === 'connections') await connections();
    else if (cat === 'routines') await routines();
    else if (cat === 'memory') { memoryScopes(); await memories(); }
  }
  window.FeatureSettings = { init, category, memories, memoryScopes, tasks, hideBrowserPairing };
})();
