'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Mock a lightweight browser environment to test pet.js logic
function setupDomMock() {
  const listeners = {};
  const globalStorage = {};
  
  const mockLocalStorage = {
    getItem: (k) => globalStorage[k] || null,
    setItem: (k, v) => { globalStorage[k] = String(v); },
    removeItem: (k) => { delete globalStorage[k]; },
    clear: () => { for (const k in globalStorage) delete globalStorage[k]; }
  };

  class MockElement {
    constructor(tag = 'div') {
      this.tagName = tag.toUpperCase();
      this.classList = new Set();
      this.classList.add = (...cls) => cls.forEach(c => this.classList.addKey(c));
      this.classList.addKey = (c) => Set.prototype.add.call(this.classList, c);
      this.classList.remove = (...cls) => cls.forEach(c => Set.prototype.delete.call(this.classList, c));
      this.classList.toggle = (c, force) => {
        if (force === undefined) {
          if (this.classList.has(c)) { this.classList.remove(c); return false; }
          else { this.classList.add(c); return true; }
        }
        if (force) this.classList.add(c); else this.classList.remove(c);
        return force;
      };
      this.classList.contains = (c) => this.classList.has(c);
      this.style = {};
      this.children = [];
      this.attributes = {};
      this.listeners = {};
    }
    appendChild(child) { this.children.push(child); return child; }
    insertBefore(newEl, ref) {
      const idx = this.children.indexOf(ref);
      if (idx === -1) this.children.push(newEl);
      else this.children.splice(idx, 0, newEl);
      return newEl;
    }
    removeChild(child) {
      const idx = this.children.indexOf(child);
      if (idx !== -1) this.children.splice(idx, 1);
      return child;
    }
    remove() { }
    setAttribute(k, v) { this.attributes[k] = String(v); }
    getAttribute(k) { return this.attributes[k]; }
    removeAttribute(k) { delete this.attributes[k]; }
    addEventListener(ev, fn) { (this.listeners[ev] = this.listeners[ev] || []).push(fn); }
    removeEventListener(ev, fn) {
      if (this.listeners[ev]) this.listeners[ev] = this.listeners[ev].filter(f => f !== fn);
    }
    dispatchEvent(ev) {
      const list = this.listeners[ev.type] || [];
      list.forEach(fn => fn(ev));
    }
    querySelector(sel) {
      if (sel.startsWith('#')) {
        const id = sel.slice(1);
        return this.findById(id);
      }
      if (sel.startsWith('.')) {
        const cls = sel.slice(1);
        return this.findByClass(cls);
      }
      return null;
    }
    findById(id) {
      if (this.id === id) return this;
      for (const ch of this.children) {
        if (ch.findById) {
          const res = ch.findById(id);
          if (res) return res;
        }
      }
      return null;
    }
    findByClass(cls) {
      if (this.classList && this.classList.has(cls)) return this;
      for (const ch of this.children) {
        if (ch.findByClass) {
          const res = ch.findByClass(cls);
          if (res) return res;
        }
      }
      return null;
    }
    getContext() {
      return {
        fillStyle: '',
        fillRect: () => {},
        clearRect: () => {}
      };
    }
  }

  const documentMock = {
    createElement: (tag) => new MockElement(tag),
    addEventListener: (ev, fn) => { (listeners[ev] = listeners[ev] || []).push(fn); },
    removeEventListener: (ev, fn) => {
      if (listeners[ev]) listeners[ev] = listeners[ev].filter(f => f !== fn);
    },
    hidden: false
  };

  const windowMock = {
    addEventListener: (ev, fn) => { (listeners[ev] = listeners[ev] || []).push(fn); },
    removeEventListener: (ev, fn) => {
      if (listeners[ev]) listeners[ev] = listeners[ev].filter(f => f !== fn);
    },
    matchMedia: () => ({ matches: false }),
    requestAnimationFrame: (fn) => setTimeout(fn, 16),
    cancelAnimationFrame: (id) => clearTimeout(id)
  };

  return {
    document: documentMock,
    window: windowMock,
    localStorage: mockLocalStorage,
    MockElement
  };
}

test('Moonlit Meadow: day/night automatic switching schedule (06:00 to 18:00)', () => {
  const code = fs.readFileSync(path.join(__dirname, '../src/renderer/notch/pet.js'), 'utf8');
  const dom = setupDomMock();
  const sandbox = {
    window: dom.window,
    document: dom.document,
    localStorage: dom.localStorage,
    performance: { now: () => Date.now() },
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval
  };
  
  // Execute pet.js in sandbox
  const vm = require('node:vm');
  vm.createContext(sandbox);
  vm.runInContext(code, sandbox);

  const getDayNight = sandbox.window.PipPet.getDayNight;
  assert.ok(typeof getDayNight === 'function', 'getDayNight must be exposed');

  // Test boundaries:
  // 05:59 -> night
  assert.equal(getDayNight(new Date(2026, 5, 1, 5, 59, 0)), 'night');
  // 06:00 -> day
  assert.equal(getDayNight(new Date(2026, 5, 1, 6, 0, 0)), 'day');
  // 12:00 -> day
  assert.equal(getDayNight(new Date(2026, 5, 1, 12, 0, 0)), 'day');
  // 17:59 -> day
  assert.equal(getDayNight(new Date(2026, 5, 1, 17, 59, 59)), 'day');
  // 18:00 -> night
  assert.equal(getDayNight(new Date(2026, 5, 1, 18, 0, 0)), 'night');
  // 23:59 -> night
  assert.equal(getDayNight(new Date(2026, 5, 1, 23, 59, 0)), 'night');
  // 00:00 -> night
  assert.equal(getDayNight(new Date(2026, 5, 1, 0, 0, 0)), 'night');
});

test('Moonlit Meadow: horizontal 8-segment gauges update and expose accessibility stats', () => {
  const code = fs.readFileSync(path.join(__dirname, '../src/renderer/notch/pet.js'), 'utf8');
  const dom = setupDomMock();
  const sandbox = {
    window: dom.window,
    document: dom.document,
    localStorage: dom.localStorage,
    performance: { now: () => Date.now() },
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval
  };
  
  const vm = require('node:vm');
  vm.createContext(sandbox);
  vm.runInContext(code, sandbox);

  const home = new dom.MockElement('div');
  home.id = 'roam';
  const petHost = new dom.MockElement('div');
  petHost.id = 'roamMascot';
  home.appendChild(petHost);

  const rowXp = new dom.MockElement('div'); rowXp.id = 'rowXp';
  const rowHunger = new dom.MockElement('div'); rowHunger.id = 'rowHunger';
  const rowHappy = new dom.MockElement('div'); rowHappy.id = 'rowHappy';
  
  const xpSegs = new dom.MockElement('div'); xpSegs.id = 'petXpSegs'; rowXp.appendChild(xpSegs);
  const hungerSegs = new dom.MockElement('div'); hungerSegs.id = 'petHungerSegs'; rowHunger.appendChild(hungerSegs);
  const happySegs = new dom.MockElement('div'); happySegs.id = 'petHappySegs'; rowHappy.appendChild(happySegs);

  home.appendChild(rowXp);
  home.appendChild(rowHunger);
  home.appendChild(rowHappy);

  const feedBtn = new dom.MockElement('button'); feedBtn.id = 'petFeed'; home.appendChild(feedBtn);
  const petBtn = new dom.MockElement('button'); petBtn.id = 'petPet'; home.appendChild(petBtn);
  const lvlCv = new dom.MockElement('canvas'); lvlCv.id = 'petLevelCv'; home.appendChild(lvlCv);

  // Mount pet with 100% hunger and 100% happiness
  const mounted = sandbox.window.PipPet.mount({
    home,
    pet: petHost,
    rowXp,
    rowHunger,
    rowHappy,
    xpSegs,
    hungerSegs,
    happySegs,
    feedBtn,
    petBtn,
    levelCv: lvlCv
  });

  // Verify 8 segments created per gauge
  assert.equal(xpSegs.children.length, 8, 'XP gauge must have 8 segments');
  assert.equal(hungerSegs.children.length, 8, 'Hunger gauge must have 8 segments');
  assert.equal(happySegs.children.length, 8, 'Happy gauge must have 8 segments');

  // Verify full segments for initial 100% stats
  const filledHunger = hungerSegs.children.filter(s => s.classList.contains('filled')).length;
  assert.equal(filledHunger, 8, '100% hunger must fill 8 segments');

  const filledHappy = happySegs.children.filter(s => s.classList.contains('filled')).length;
  assert.equal(filledHappy, 8, '100% happy must fill 8 segments');

  // Verify tooltips and ARIA attributes
  assert.equal(rowHunger.getAttribute('aria-valuenow'), '100');
  assert.equal(rowHunger.getAttribute('aria-valuetext'), '100%');
  assert.equal(rowHunger.title, 'Hunger: 100%');

  assert.equal(rowHappy.getAttribute('aria-valuenow'), '100');
  assert.equal(rowHappy.getAttribute('aria-valuetext'), '100%');
  assert.equal(rowHappy.title, 'Happiness: 100%');

  // Clean up
  mounted.destroy();
});

test('Moonlit Meadow: pet position, state and level persist across theme switches', () => {
  const code = fs.readFileSync(path.join(__dirname, '../src/renderer/notch/pet.js'), 'utf8');
  const dom = setupDomMock();
  const sandbox = {
    window: dom.window,
    document: dom.document,
    localStorage: dom.localStorage,
    performance: { now: () => Date.now() },
    setTimeout,
    clearTimeout,
    setInterval,
    clearInterval
  };
  
  const vm = require('node:vm');
  vm.createContext(sandbox);
  vm.runInContext(code, sandbox);

  const home = new dom.MockElement('div');
  const petHost = new dom.MockElement('div');
  home.appendChild(petHost);

  const mounted = sandbox.window.PipPet.mount({
    home,
    pet: petHost
  });

  // Switch to night
  mounted.applyTheme('night');
  assert.ok(home.classList.contains('is-night'));
  assert.ok(!home.classList.contains('is-day'));

  // Switch to day
  mounted.applyTheme('day');
  assert.ok(home.classList.contains('is-day'));
  assert.ok(!home.classList.contains('is-night'));

  // Verify pet host remains intact and mounted
  assert.equal(home.children[0], petHost);
  const stats = mounted.getStats();
  assert.equal(stats.level, 1);
  assert.equal(stats.xp, 0);

  mounted.destroy();
});
