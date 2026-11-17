'use strict';
const $ = (id) => document.getElementById(id);
chrome.storage.local.get(['endpoint', 'token', 'connectionStatus']).then((saved) => {
  if (saved.endpoint) $('endpoint').value = saved.endpoint;
  if (saved.token) $('token').value = saved.token;
  $('status').textContent = saved.connectionStatus || 'Not connected';
});
$('pair').addEventListener('submit', async (event) => {
  event.preventDefault();
  const endpoint = $('endpoint').value.trim().replace(/\/$/, ''), token = $('token').value.trim();
  try {
    const url = new URL(endpoint);
    if (url.protocol !== 'http:' || url.hostname !== '127.0.0.1' || !['', '/'].includes(url.pathname) || url.search || url.hash) throw new Error('Use the 127.0.0.1 address shown by Pip.');
    if (!/^[a-f0-9]{64}$/.test(token)) throw new Error('Paste the full 64-character pairing code.');
    await chrome.storage.local.set({ endpoint: url.origin, token });
    const answer = await chrome.runtime.sendMessage({ type: 'pip:connect' });
    $('status').textContent = answer?.message || 'Connecting…';
  } catch (err) { $('status').textContent = err.message; }
});
$('disconnect').addEventListener('click', async () => {
  await chrome.storage.local.remove('token'); await chrome.runtime.sendMessage({ type: 'pip:disconnect' });
  $('token').value = ''; $('status').textContent = 'Disconnected';
});
chrome.storage.onChanged.addListener((changes) => { if (changes.connectionStatus) $('status').textContent = changes.connectionStatus.newValue; });
