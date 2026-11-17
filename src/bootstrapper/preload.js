'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('pipBootstrap', {
  checkStatus: () => ipcRenderer.invoke('bootstrap:status'),
  runAction: (action, opts = {}) => ipcRenderer.invoke('bootstrap:run', action, opts),
  launchApp: () => ipcRenderer.invoke('bootstrap:launch'),
  minimize: () => ipcRenderer.send('bootstrap:minimize'),
  close: () => ipcRenderer.send('bootstrap:close'),
  onProgress: (fn) => {
    const listener = (_e, data) => fn(data);
    ipcRenderer.on('bootstrap:progress', listener);
    return () => ipcRenderer.removeListener('bootstrap:progress', listener);
  }
});
