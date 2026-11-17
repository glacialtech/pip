'use strict';
const { BrowserWindow, screen, shell } = require('electron');
const path = require('path');

const PRELOAD = path.join(__dirname, '..', 'preload', 'preload.js');
const RENDERER = path.join(__dirname, '..', 'renderer');
const wp = () => ({ preload: PRELOAD, contextIsolation: true, nodeIntegration: false, sandbox: false });

function openWebLink(value) {
  try {
    const url = new URL(value);
    if (url.protocol === 'https:' || url.protocol === 'http:') shell.openExternal(url.href).catch(() => {});
  } catch {}
}
function guardNavigation(win) {
  win.webContents.setWindowOpenHandler(({ url }) => { openWebLink(url); return { action: 'deny' }; });
  win.webContents.on('will-navigate', (event, url) => { event.preventDefault(); openWebLink(url); });
}

function islandBounds() {
  const { bounds } = screen.getPrimaryDisplay();
  const width = Math.min(1000, bounds.width - 40), height = Math.min(920, Math.round(bounds.height * 0.92));
  return { x: Math.round(bounds.x + (bounds.width - width) / 2), y: bounds.y, width, height };
}
function createHomeWindow() {
  const win = new BrowserWindow({
    ...islandBounds(),
    title: 'pip', frame: false, transparent: true, resizable: false, movable: false, maximizable: false,
    fullscreenable: false, skipTaskbar: true, hasShadow: false, show: false,
    webPreferences: { ...wp(), backgroundThrottling: true }
  });
  win.setAlwaysOnTop(true, 'screen-saver');
  guardNavigation(win);
  const reposition = () => { if (!win.isDestroyed()) win.setBounds(islandBounds()); };
  screen.on('display-metrics-changed', reposition);
  win.once('closed', () => screen.removeListener('display-metrics-changed', reposition));
  win.loadFile(path.join(RENDERER, 'home', 'index.html'));
  return win;
}

function createNotchWindow() {
  const { bounds } = screen.getPrimaryDisplay();
  const width = Math.min(960, bounds.width), height = 340;
  const win = new BrowserWindow({
    width, height,
    x: Math.round(bounds.x + (bounds.width - width) / 2),
    y: bounds.y,
    frame: false, transparent: true, resizable: false, movable: false,
    skipTaskbar: true, alwaysOnTop: true, hasShadow: false, show: false,
    webPreferences: wp()
  });
  win.setAlwaysOnTop(true, 'screen-saver');
  win.setIgnoreMouseEvents(true);
  guardNavigation(win);
  const reposition = () => {
    if (win.isDestroyed()) return;
    const next = screen.getPrimaryDisplay().bounds;
    const w = Math.min(960, next.width);
    win.setBounds({ x: Math.round(next.x + (next.width - w) / 2), y: next.y, width: w, height });
  };
  screen.on('display-metrics-changed', reposition);
  win.once('closed', () => screen.removeListener('display-metrics-changed', reposition));
  win.loadFile(path.join(RENDERER, 'notch', 'index.html'));
  win.once('ready-to-show', () => win.showInactive());
  return win;
}

function createCompanionWindow() {
  const d = screen.getPrimaryDisplay();
  const b = d.bounds;
  const win = new BrowserWindow({
    x: b.x, y: b.y, width: b.width, height: b.height,
    frame: false, transparent: true, resizable: false, movable: false,
    enableLargerThanScreen: true,
    skipTaskbar: true, alwaysOnTop: true, focusable: false, hasShadow: false,
    fullscreenable: false, show: false, webPreferences: wp()
  });
  win.setAlwaysOnTop(true, 'screen-saver', 1);
  win.setIgnoreMouseEvents(true);
  guardNavigation(win);
  win.loadFile(path.join(RENDERER, 'companion', 'index.html'));
  const syncFullBounds = () => {
    if (win.isDestroyed()) return;
    const next = screen.getPrimaryDisplay().bounds;
    win._displayBounds = next;
    try { win.setBounds(next); } catch {}
  };
  win.once('ready-to-show', () => {
    syncFullBounds();
    win.showInactive ? win.showInactive() : win.show();
    syncFullBounds();
  });
  screen.on('display-metrics-changed', syncFullBounds);
  win.on('closed', () => screen.removeListener('display-metrics-changed', syncFullBounds));
  win._displayBounds = b;
  return win;
}

function createCanvasWindow() {
  const { bounds } = screen.getPrimaryDisplay();
  const width = Math.min(820, bounds.width - 60), height = Math.min(560, bounds.height - 100);
  const win = new BrowserWindow({
    width, height,
    x: Math.round(bounds.x + (bounds.width - width) / 2),
    y: Math.round(bounds.y + Math.max(90, (bounds.height - height) / 2 - 20)),
    title: 'pip', frame: false, transparent: true, backgroundColor: '#00000000',
    resizable: false, movable: true, maximizable: false, fullscreenable: false,
    skipTaskbar: true, focusable: false, hasShadow: false, show: false,
    webPreferences: wp()
  });
  win.setAlwaysOnTop(true, 'pop-up-menu');
  guardNavigation(win);
  win.loadFile(path.join(RENDERER, 'board', 'index.html'));
  return win;
}

module.exports = { createHomeWindow, createNotchWindow, createCompanionWindow, createCanvasWindow };
