'use strict';

class CaptureProtection {
  constructor({ windows, preferred } = {}) {
    this.windows = typeof windows === 'function' ? windows : () => [];
    this.preferred = typeof preferred === 'function' ? preferred : () => true;
    this.leases = 0;
  }

  active() { return this.leases > 0 || Boolean(this.preferred()); }

  apply() {
    const enabled = this.active();
    for (const window of this.windows()) {
      if (!window || window.isDestroyed?.()) continue;
      try { window.setContentProtection(enabled); } catch {}
    }
    return enabled;
  }

  acquire() {
    this.leases += 1;
    this.apply();
    let released = false;
    return () => {
      if (released) return;
      released = true;
      this.leases = Math.max(0, this.leases - 1);
      this.apply();
    };
  }
}

module.exports = { CaptureProtection };
