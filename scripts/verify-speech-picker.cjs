'use strict';
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs'), path = require('node:path'), os = require('node:os');
const { pathToFileURL } = require('node:url');
const assert = require('node:assert/strict');
app.disableHardwareAcceleration();
const root = path.resolve(__dirname, '..'), temp = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-speech-picker-'));
app.setPath('userData', temp);
const preload = path.join(temp, 'preload.cjs');
fs.writeFileSync(preload, `const {contextBridge}=require('electron'); contextBridge.exposeInMainWorld('pip',{
 listSpeechModels:async(kind,slot)=>{if(slot.baseUrl==='error')throw Error('Catalogue unavailable');return [{id:kind==='stt'?'small.en':'kokoro',label:'Installed model'},{id:'tiny.en',label:'Tiny English'}]},
 listSpeechVoices:async()=>[{id:'af_heart',label:'Heart',language:'English (US)'},{id:'am_michael',label:'Michael',language:'English (US)'}]
});`);
let html = fs.readFileSync(path.join(root, 'src/renderer/home/index.html'), 'utf8');
html = html.replace(/<script[^>]*src="([^"]+)"[^>]*><\/script>/g, (_all, src) => src === 'speech-settings.js' ? '<script src="' + pathToFileURL(path.join(root, 'src/renderer/home', src)).href + '"></script>' : '');
html = html.replace(/href="([^"]+\.css)"/g, (_all, src) => 'href="' + pathToFileURL(path.resolve(root, 'src/renderer/home', src)).href + '"');
fs.writeFileSync(path.join(temp, 'index.html'), html);
async function run() {
  await app.whenReady();
  const win = new BrowserWindow({ show: false, width: 1000, height: 780, webPreferences: { preload, offscreen: true, backgroundThrottling: false } });
  const errors = []; win.webContents.on('console-message', (_event, level, message) => { if (level >= 3) errors.push(message); });
  await win.loadFile(path.join(temp, 'index.html'));
  const evaluate = (code) => win.webContents.executeJavaScript(code);
  await evaluate("document.querySelector('#fetchWhisperModels').click()");
  assert.equal(await evaluate("document.querySelectorAll('#whisperModels option').length"), 2);
  await evaluate("document.querySelector('#whisperChoices .chip:last-child').click()");
  assert.equal(await evaluate("document.querySelector('#stt_model').value"), 'tiny.en');
  await evaluate("document.querySelector('#fetchVoices').click()");
  assert.equal(await evaluate("document.querySelectorAll('#speechVoices option').length"), 2);
  await evaluate("document.querySelector('#voiceChoices .chip:last-child').click()");
  assert.equal(await evaluate("document.querySelector('#tts_voice').value"), 'am_michael');
  await evaluate("document.querySelector('#stt_base').value='error'; document.querySelector('#fetchWhisperModels').click()");
  assert.match(await evaluate("document.querySelector('#whisperCatalogueStatus').textContent"), /Catalogue unavailable/);
  assert.equal(await evaluate("document.querySelector('#fetchWhisperModels').disabled"), false);
  await evaluate("document.querySelector('#island').classList.add('no-anim'); document.querySelector('#island').classList.remove('closed'); document.querySelector('#island').style.cssText='width:960px;height:740px;opacity:1;transform:translateX(-50%)'; document.querySelector('#settingsView').classList.remove('hidden'); document.querySelector('[data-cat=voice].sv-panel').classList.remove('hidden'); document.querySelector('#tts_voice').value='am_michael'");
  await evaluate('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
  await evaluate("for(const panel of document.querySelectorAll('.sv-panel'))panel.classList.toggle('hidden',panel.dataset.cat!=='voice');for(const button of document.querySelectorAll('.sv-nav-btn'))button.classList.toggle('active',button.dataset.cat==='voice');document.querySelector('#svCatTitle').textContent='Voice';document.querySelector('#brandMascot').src='" + pathToFileURL(path.join(root, 'assets/mascot/expr/neutral.svg')).href + "'");
  await evaluate('new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))');
  const image = await win.webContents.capturePage(); fs.mkdirSync(path.join(root, 'artifacts'), { recursive: true }); fs.writeFileSync(path.join(root, 'artifacts/speech-picker.png'), image.toPNG());
  assert.deepEqual(errors, []); console.log('Speech picker UI passed: Fetch, choices, selection, errors, retry, rendering.'); win.destroy();
}
run().then(()=>app.quit()).catch((error)=>{console.error(error.stack);app.exit(1);});
