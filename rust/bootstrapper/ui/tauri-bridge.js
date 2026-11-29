'use strict';

(function () {
  const T = window.__TAURI__;
  if (!T) {
    console.error('Tauri global not found — is withGlobalTauri enabled?');
    return;
  }
  const invoke = T.core.invoke;
  const listen = T.event.listen;

  window.pipBootstrap = {
    checkStatus: () => invoke('status'),
    runAction: (action, opts = {}) => invoke('run_action', { action, opts }),
    launchApp: () => invoke('launch_app'),
    minimize: () => invoke('win_minimize'),
    close: () => invoke('win_close'),
    onProgress: (fn) => {
      let unlisten = null;
      listen('bootstrap:progress', (e) => fn(e.payload)).then((u) => {
        unlisten = u;
      });
      return () => {
        if (unlisten) unlisten();
      };
    }
  };
})();
