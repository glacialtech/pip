'use strict';
const $ = (id) => document.getElementById(id);
function showStatus(message) {
  $('status').textContent = message;
  $('status').classList.toggle('connected', message === 'Connected to Pip');
}
chrome.storage.local.get(['endpoint', 'token', 'connectionStatus']).then((saved) => {
  if (saved.endpoint) $('endpoint').value = saved.endpoint;
  if (saved.token) $('token').value = saved.token;
  showStatus(saved.token ? saved.connectionStatus || 'Connecting…' : 'Not connected');
});
$('pair').addEventListener('submit', async (event) => {
  event.preventDefault();
  const endpoint = $('endpoint').value.trim().replace(/\/$/, ''), token = $('token').value.trim();
  try {
    const url = new URL(endpoint);
    if (url.protocol !== 'http:' || url.hostname !== '127.0.0.1' || url.username || url.password || url.pathname !== '/' || url.search || url.hash) throw new Error('Use the 127.0.0.1 address shown by Pip.');
    if (!/^[a-f0-9]{64}$/.test(token)) throw new Error('Paste the full 64-character pairing code.');
    showStatus('Connecting…');
    await chrome.storage.local.set({ endpoint: url.origin, token });
    await chrome.runtime.sendMessage({ type: 'pip:connect' });
  } catch (err) { showStatus(err.message); }
});
$('disconnect').addEventListener('click', async () => {
  const submit = $('pair').querySelector('[type=submit]');
  submit.disabled = $('disconnect').disabled = true;
  try {
    const answer = await chrome.runtime.sendMessage({ type: 'pip:disconnect' });
    if (answer?.error) throw new Error(answer.error);
    $('token').value = '';
    showStatus('Disconnected');
  } catch (err) { showStatus(err.message); }
  finally { submit.disabled = $('disconnect').disabled = false; }
});
chrome.storage.onChanged.addListener((changes) => { if (changes.connectionStatus) showStatus(changes.connectionStatus.newValue); });
