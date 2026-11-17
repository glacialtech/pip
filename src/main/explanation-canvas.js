'use strict';
const path = require('node:path');

const ACTIONS = new Set(['show', 'update', 'clear', 'close']);
const MARKS = new Set(['text', 'arrow', 'line', 'rect', 'ellipse']);
const clean = (value, limit) => String(value ?? '').replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f]/g, '').slice(0, limit);
function coordinate(value, name, fallback) {
  if (value === undefined && fallback !== undefined) return fallback;
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 0 || value > 1) throw new Error(`${name} must be a number from 0 to 1.`);
  return value;
}
function dimensions(item, defaultWidth, defaultHeight) {
  const x = coordinate(item.x, 'x'), y = coordinate(item.y, 'y');
  const width = coordinate(item.width, 'width', defaultWidth), height = coordinate(item.height, 'height', defaultHeight);
  if (width < 0.04 || height < 0.04 || x + width > 1.001 || y + height > 1.001) throw new Error('A diagram shape must fit inside the canvas and have a positive size.');
  return { x, y, width, height };
}
function array(value, name, max) {
  if (value === undefined) return [];
  if (!Array.isArray(value) || value.length > max) throw new Error(`${name} must be an array of at most ${max} items.`);
  if (value.some((entry) => !entry || typeof entry !== 'object' || Array.isArray(entry))) throw new Error(`${name} contains an invalid item.`);
  return value;
}
function validateScene(value = {}) {
  const ids = new Set();
  const nodes = array(value.nodes, 'nodes', 18).map((node) => {
    const id = clean(node.id, 64).trim(), label = clean(node.label, 120).trim();
    if (!id || ids.has(id) || !label) throw new Error('Each node needs a unique id and a label.');
    ids.add(id);
    const shape = node.shape || 'box';
    if (!['box', 'ellipse'].includes(shape)) throw new Error('Node shape must be box or ellipse.');
    return { id, label, detail: clean(node.detail, 280), shape, ...dimensions(node, 0.25, 0.18) };
  });
  const edges = array(value.edges, 'edges', 28).map((edge) => {
    const from = clean(edge.from, 64), to = clean(edge.to, 64);
    if (!ids.has(from) || !ids.has(to) || from === to) throw new Error('Edges must connect two different existing node ids.');
    return { from, to, label: clean(edge.label, 80) };
  });
  const marks = array(value.marks, 'marks', 30).map((mark) => {
    const type = mark.type;
    if (!MARKS.has(type)) throw new Error('Unknown drawing mark. Use text, arrow, line, rect or ellipse.');
    const base = { type, x: coordinate(mark.x, 'x'), y: coordinate(mark.y, 'y'), text: clean(mark.text, 160) };
    if (['arrow', 'line'].includes(type)) return { ...base, x2: coordinate(mark.x2, 'x2'), y2: coordinate(mark.y2, 'y2') };
    if (['rect', 'ellipse'].includes(type)) return { ...base, ...dimensions(mark, 0.2, 0.16) };
    if (!base.text.trim()) throw new Error('A text mark needs text.');
    return base;
  });
  return { title: clean(value.title, 100).trim() || 'Let me show you', summary: clean(value.summary, 1400), nodes, edges, marks };
}

class ExplanationCanvas {
  constructor({ BrowserWindow, ipcMain, screen, protect = () => true } = {}) {
    Object.assign(this, { BrowserWindow, ipcMain, screen, protect });
    this.window = null; this.scene = validateScene(); this.loading = null; this.registered = false;
    this.register();
  }
  register() {
    if (!this.ipcMain || this.registered) return;
    this.registered = true;
    this.onCommand = (event, action) => {
      if (!this.window || event.sender !== this.window.webContents) return;
      if (action === 'close') this.close();
      if (action === 'clear') this.clear();
    };
    this.ipcMain.on('explanation:command', this.onCommand);
    this.ipcMain.handle('explanation:get', (event) => {
      if (!this.window || event.sender !== this.window.webContents) throw new Error('Canvas is unavailable.');
      return this.scene;
    });
  }
  async ensureWindow() {
    if (this.window && !this.window.isDestroyed()) { if (this.loading) await this.loading; return this.window; }
    const work = this.screen.getDisplayNearestPoint(this.screen.getCursorScreenPoint()).workArea;
    const width = Math.min(580, work.width), height = Math.min(460, work.height);
    const win = this.window = new this.BrowserWindow({
      width, height, minWidth: Math.min(340, width), minHeight: Math.min(300, height),
      x: Math.round(work.x + work.width - width - Math.min(24, (work.width - width) / 2)),
      y: Math.round(work.y + Math.min(88, (work.height - height) / 2)),
      title: 'Pip · Canvas', frame: false, backgroundColor: '#0a0b10', resizable: true,
      minimizable: false, maximizable: false, fullscreenable: false, show: false, skipTaskbar: true,
      webPreferences: { preload: path.join(__dirname, '../preload/canvas-preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true }
    });
    win.setAlwaysOnTop(true, 'floating');
    win.setContentProtection(Boolean(this.protect()));
    win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
    win.webContents.on('will-navigate', (event) => event.preventDefault());
    win.on('closed', () => { if (this.window === win) { this.window = null; this.loading = null; } });
    const loading = win.loadFile(path.join(__dirname, '../renderer/canvas/index.html'));
    this.loading = loading;
    try { await loading; } catch (error) { if (!win.isDestroyed()) win.destroy(); throw error; }
    finally { if (this.loading === loading) this.loading = null; }
    return win;
  }
  async execute(command = {}) {
    const action = command.action || 'show';
    if (!ACTIONS.has(action)) throw new Error('Canvas action must be show, update, clear or close.');
    if (action === 'close') { this.close(); return { action, visible: false }; }
    if (action === 'clear') { this.clear(); return { action, visible: Boolean(this.window?.isVisible()) }; }
    // An update replaces supplied collections, preserving omitted title/content.
    const scene = validateScene(action === 'update' ? { ...this.scene, ...command } : command);
    this.scene = scene;
    const win = await this.ensureWindow();
    if (win.isDestroyed()) throw new Error('The canvas was closed while loading.');
    win.setContentProtection(Boolean(this.protect()));
    win.webContents.send('explanation:scene', scene);
    win.showInactive();
    return { action, visible: true, title: scene.title, nodes: scene.nodes.length, edges: scene.edges.length, marks: scene.marks.length };
  }
  clear() {
    this.scene = validateScene();
    if (this.window && !this.window.isDestroyed()) this.window.webContents.send('explanation:scene', this.scene);
  }
  close() { if (this.window && !this.window.isDestroyed()) this.window.close(); }
  dispose() {
    if (this.registered) { this.ipcMain.removeListener('explanation:command', this.onCommand); this.ipcMain.removeHandler('explanation:get'); this.registered = false; }
    this.close();
  }
}

module.exports = { ExplanationCanvas, validateScene };
