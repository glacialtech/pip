'use strict';
const { ipcMain, BrowserWindow, dialog, shell, clipboard } = require('electron');
const path = require('node:path');
function registerFeatures(ctx) {
  const { db, runner, memory, routines, integrations, browser, attachments, screenContext, guidance, voiceInput, skills, toast, focusHome, sendTo, broadcast } = ctx;
  const handle = (name, fn) => ipcMain.handle(name, fn);
  handle('job:get', (_e, id) => runner.get(String(id)));
  handle('job:pause', (_e, id) => runner.pause(String(id)));
  handle('job:resume', (_e, id) => runner.resume(String(id)));
  handle('job:delete', (_e, id) => runner.delete(String(id)));
  handle('job:approve', (_e, id) => runner.respondApproval(String(id), true));
  handle('job:deny', (_e, id) => runner.respondApproval(String(id), false));
  handle('job:followup', (_e, { id, text }) => runner.followup(String(id), String(text || '')));
  handle('skills:list', () => skills ? skills.list() : []);
  handle('thread:open', (_e, id) => { if (!db.getThread(id)) throw new Error('Conversation not found.'); focusHome(); sendTo('home', 'ui:openThread', { threadId: id }); return true; });
  handle('projects:list', () => memory.listProjects());
  handle('projects:create', (_e, { name, description }) => { const result = memory.createProject(name, description); broadcast('projects:changed', memory.listProjects()); return result; });
  handle('projects:update', (_e, { id, patch }) => { const result = memory.updateProject(id, patch || {}); broadcast('projects:changed', memory.listProjects()); return result; });
  handle('projects:delete', (_e, id) => { const result = memory.deleteProject(id); broadcast('projects:changed', memory.listProjects()); return result; });
  handle('threads:project', (_e, { threadId, projectId }) => { if (!db.getThread(threadId)) throw new Error('Conversation not found.'); if (projectId && !db.getProject(projectId)) throw new Error('Project not found.'); return db.assignThread(threadId, projectId || null); });
  handle('memory:search', (_e, { query, projectId }) => memory.search(String(query || ''), { projectId: projectId || null }));
  handle('memory:update', (_e, { id, patch }) => memory.update(id, patch || {}));
  handle('attachments:pick', async (event, threadId) => {
    if (threadId && !db.getThread(threadId)) throw new Error('Conversation not found.');
    const parent = BrowserWindow.fromWebContents(event.sender);
    const chosen = await dialog.showOpenDialog(parent, { title: 'Attach files to Pip', properties: ['openFile', 'multiSelections'], filters: [{ name: 'Documents and images', extensions: ['txt', 'md', 'csv', 'tsv', 'json', 'pdf', 'docx', 'png', 'jpg', 'jpeg', 'webp', 'gif'] }, { name: 'All files', extensions: ['*'] }] });
    return chosen.canceled ? [] : attachments.importFiles(chosen.filePaths, { threadId: threadId || null });
  });
  handle('attachments:add', (_e, { paths, threadId }) => { if (threadId && !db.getThread(threadId)) throw new Error('Conversation not found.'); return attachments.importFiles(paths, { threadId: threadId || null }); });
  handle('attachments:list', (_e, threadId) => attachments.list({ threadId: threadId || null }));
  handle('attachments:remove', (_e, id) => attachments.remove(id));
  handle('artifact:open', async (_e, id) => { const error = await shell.openPath(attachments.resolve(id)); if (error) throw new Error(error); return true; });
  handle('artifact:reveal', (_e, id) => { shell.showItemInFolder(attachments.resolve(id)); return true; });
  // Drag a result file out of Pip into Explorer/any app. Electron can't load SVG
  // drag icons, so use the system icon for the file type (cached per extension).
  const dragIcons = new Map();
  handle('artifact:drag', async (event, id) => {
    const { app } = require('electron');
    const file = attachments.resolve(id), ext = path.extname(file).toLowerCase();
    if (!dragIcons.has(ext)) dragIcons.set(ext, await app.getFileIcon(file, { size: 'normal' }));
    event.sender.startDrag({ file, icon: dragIcons.get(ext) }); return true;
  });
  handle('browser:status', () => browser.status());
  handle('browser:pairing', () => browser.pairing());
  handle('browser:extensionFolder', async () => { const error = await shell.openPath(browser.pairing().extensionPath); if (error) throw new Error(error); return true; });
  handle('connections:list', () => integrations.list());
  handle('connections:save', (_e, value) => integrations.save(value || {}));
  handle('connections:remove', (_e, id) => integrations.remove(id));
  handle('connections:connect', async (_e, id) => { const result = await integrations.connect(id); broadcast('connections:changed', integrations.list()); return result; });
  handle('connections:tools', (_e, id) => integrations.tools(id));
  handle('routines:list', () => routines.list());
  handle('routines:save', (_e, value) => value?.id ? routines.update(value.id, value) : routines.create(value || {}));
  handle('routines:remove', (_e, id) => routines.remove(id));
  handle('routines:pause', (_e, { id, paused }) => routines.pause(id, paused));
  handle('routines:run', (_e, id) => routines.runNow(id));
  handle('screen:context', (_e, threadId) => screenContext.get(threadId));
  handle('screen:clear', (_e, threadId) => screenContext.clear(threadId));
  handle('guide:start', (_e, { threadId, goal }) => { if (!db.getThread(threadId)) throw new Error('Conversation not found.'); return guidance.start(threadId, goal); });
  handle('guide:continue', (_e, { id, note }) => guidance.continue(id, note));
  handle('guide:stop', (_e, id) => guidance.stop(id));
  handle('guide:get', (_e, threadId) => guidance.get(threadId));
  handle('voice:dictate', async (_e, text) => {
    try { return await voiceInput.dictate(text); }
    catch (error) {
      const raw = String(text || '').trim();
      if (raw) {
        try { clipboard.writeText(raw); } catch { /* ignore */ }
        toast?.({ kind: 'warn', text: 'Focus changed — dictation copied to clipboard.' });
      }
      return { ok: false, text: String(text || ''), copied: Boolean(raw), message: error.message };
    }
  });
  handle('voice:shortcuts', () => ({ running: Boolean(voiceInput.child), supported: process.platform === 'win32' }));
}
module.exports = { registerFeatures };
