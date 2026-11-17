'use strict';
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('pipCanvas', {
  get: () => ipcRenderer.invoke('explanation:get'),
  command: (action) => { if (['clear', 'close'].includes(action)) ipcRenderer.send('explanation:command', action); },
  onScene: (listener) => {
    const handler = (_event, scene) => listener(scene);
    ipcRenderer.on('explanation:scene', handler);
    return () => ipcRenderer.removeListener('explanation:scene', handler);
  }
});
