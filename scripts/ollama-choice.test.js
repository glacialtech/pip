'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const { ConfigStore } = require('../src/main/store');
const { isOllamaAvailable } = require('../src/main/ollama');
const { configuredProviders } = require('../src/main/providers');

test('isOllamaAvailable respects ollamaIncluded=false even when binary may exist on host', () => {
  assert.equal(isOllamaAvailable({ ollamaIncluded: false }), false);
});

test('ConfigStore exposes derived ollamaInstalled=false when ollamaIncluded=false and blocks manageOllama', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-ollama-cfg-'));
  try {
    const store = new ConfigStore(dir);
    store.set({ ollamaIncluded: false, manageOllama: true, api: { openai: { apiKey: 'sk-test-1234567890' } } });
    const view = store.get();
    assert.equal(view.ollamaIncluded, false);
    assert.equal(view.ollamaInstalled, false);
    assert.equal(view.manageOllama, false);
    assert.equal(view.api.openai.hasApiKey, true);

    // Ensure derived ollamaInstalled is not written to disk
    const onDisk = JSON.parse(fs.readFileSync(path.join(dir, 'config.json'), 'utf8'));
    assert.equal('ollamaInstalled' in onDisk, false);
    assert.equal(onDisk.ollamaIncluded, false);
    assert.equal(onDisk.manageOllama, false);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('configuredProviders skips local Ollama when ollamaIncluded is false', () => {
  const listNoKeys = configuredProviders({
    ollamaIncluded: false,
    api: { provider: 'local', routingMode: 'dynamic' }
  });
  assert.equal(listNoKeys.some((p) => p.id === 'local'), false);
  assert.equal(listNoKeys[0]?.id, 'pipcloud');

  const listWithCloud = configuredProviders({
    ollamaIncluded: false,
    api: {
      provider: 'local',
      routingMode: 'dynamic',
      openai: { apiKey: 'sk-live-example-key-1234', model: 'gpt-4o-mini' }
    }
  });
  assert.equal(listWithCloud.some((p) => p.id === 'local'), false);
  assert.equal(listWithCloud.some((p) => p.id === 'openai'), true);
});

test('bootstrapper UI exposes pre-download Ollama inclusion choice and wires includeOllama', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'src', 'bootstrapper', 'index.html'), 'utf8');
  const js = fs.readFileSync(path.join(__dirname, '..', 'src', 'bootstrapper', 'bootstrapper.js'), 'utf8');
  const main = fs.readFileSync(path.join(__dirname, '..', 'src', 'bootstrapper', 'main.js'), 'utf8');

  assert.match(html, /id="optNoOllama"/);
  assert.match(html, /id="optWithOllama"/);
  assert.match(html, /pip without Ollama/i);
  assert.match(html, /pip \+ Ollama included/i);
  assert.match(js, /runBootstrapAction\('install', \{ includeOllama \}\)/);
  assert.match(js, /runBootstrapAction\('repair', \{ includeOllama \}\)/);
  assert.match(main, /saveOllamaInstallChoice\(true\)/);
  assert.match(main, /saveOllamaInstallChoice\(false\)/);
  assert.match(main, /downloadAndInstallOllama/);
});

test('settings UI greys out Ollama and labels it (ollama not installed) when not installed', () => {
  const homeJs = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'home', 'home.js'), 'utf8');
  const css = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'home', 'settings.css'), 'utf8');

  assert.match(homeJs, /\(ollama not installed\)/);
  assert.match(homeJs, /b\.disabled = true/);
  assert.match(homeJs, /b\.className = 'prov-tile' \+ \(disabled \? ' is-disabled' : ''\)/);
  assert.match(css, /\.prov-tile\.is-disabled/);
  assert.match(css, /cursor:\s*not-allowed/);
});

test('bootstrapper uses PixelMascot and omits legacy local-only footer note', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'src', 'bootstrapper', 'index.html'), 'utf8');
  const js = fs.readFileSync(path.join(__dirname, '..', 'src', 'bootstrapper', 'bootstrapper.js'), 'utf8');

  assert.doesNotMatch(html, /Runs 100% locally on your PC/i);
  assert.doesNotMatch(html, /neutral\.svg/);
  assert.match(html, /\.\.\/renderer\/shared\/pixel-pet\.js/);
  assert.match(js, /window\.PixelMascot\?\.mount\(\$\('barMascot'\)/);
  assert.match(js, /window\.PixelMascot\?\.mount\(\$\('heroMascot'\)/);
});

test('cursor companion only shows during active tasks or replies and notch pet is not hidden by static agents', () => {
  const companionJs = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'companion', 'companion.js'), 'utf8');
  const runnerRs = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'src', 'agent_runner.rs'), 'utf8');
  const featuresJs = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'home', 'features.js'), 'utf8');
  const notchCss = fs.readFileSync(path.join(__dirname, '..', 'src', 'renderer', 'notch', 'notch.css'), 'utf8');

  assert.match(companionJs, /const mascot = \{\s*mode:\s*'docked'/);
  assert.match(companionJs, /function shouldShowByCursor\(/);
  assert.doesNotMatch(runnerRs, /"Synthesizes web data and documents"/);
  assert.match(runnerRs, /ACTIVE_TASKS\.lock\(\)/);
  assert.match(featuresJs, /activeTasks\.length\)\s*drawer\.append\(window\.PipBlobStage\(/);
  assert.doesNotMatch(notchCss, /\.roam-mascot\.busy\s*\{\s*opacity:\s*0;\s*\}/);
});
