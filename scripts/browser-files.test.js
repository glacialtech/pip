'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { BrowserBridge } = require('../src/main/browser-bridge');
const { Attachments, MAX_FILE } = require('../src/main/attachments');
function temporary(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pip-files-test-'));
  t.after(() => { const relative = path.relative(os.tmpdir(), dir); assert.ok(!relative.startsWith('..') && path.basename(dir).startsWith('pip-files-test-')); fs.rmSync(dir, { recursive: true, force: true }); });
  return dir;
}
async function bridge(t, timeoutMs = 1000) {
  const dir = temporary(t), manager = new BrowserBridge({ userDataDir: dir, port: 0, timeoutMs });
  await manager.start(); t.after(() => manager.stop()); const pair = manager.pairing();
  const headers = { Authorization: 'Bearer ' + pair.token, 'Content-Type': 'application/json', 'X-Pip-Client': 'testclient123' };
  const request = (route, body, extra = {}) => fetch(pair.endpoint + route, { method: body === undefined ? 'GET' : 'POST', headers: { ...headers, ...extra }, body: body === undefined ? undefined : JSON.stringify(body) });
  await request('/hello', { clientId: 'testclient123', browser: 'Test Chromium' });
  return { manager, request, pair, dir };
}
test('browser bridge authenticates, refuses page origins and keeps pairing stable across restarts', async (t) => {
  const { manager, request, pair, dir } = await bridge(t);
  assert.equal((await request('/status', undefined, { Authorization: 'Bearer wrong' })).status, 401);
  assert.equal((await request('/status', undefined, { Origin: 'https://untrusted.example' })).status, 403);
  assert.equal((await request('/status')).status, 200);
  assert.equal(manager.status().connected, true); assert.equal(manager.status().token, undefined);
  assert.equal(new BrowserBridge({ userDataDir: dir }).pairing().token, pair.token);
});
test('browser commands route through authenticated extension polling with their task identity', async (t) => {
  const { manager, request } = await bridge(t);
  const output = manager.execute({ action: 'open', url: 'https://example.com' }, { taskId: 'task-42' });
  const command = await (await request('/poll')).json(); assert.equal(command.taskId, 'task-42'); assert.equal(command.call.action, 'open');
  assert.equal((await request('/result', { id: command.id, ok: true, result: { tabId: 42, opened: true } })).status, 200);
  assert.deepEqual((await output).result, { tabId: 42, opened: true }); assert.equal(manager.status().pending, 0);
  assert.equal((await manager.execute({ action: 'open', url: 'file:///private' })).ok, false);
});
test('browser timeouts, cancellation and shutdown never leave queued work waiting', async (t) => {
  const { manager, request } = await bridge(t, 50);
  assert.match((await manager.execute({ action: 'tabs' })).error, /time/i);
  const controller = new AbortController(), work = manager.execute({ action: 'tabs' }, { signal: controller.signal }); controller.abort();
  await assert.rejects(work, { name: 'AbortError' }); assert.equal(manager.status().pending, 0);
  const last = manager.execute({ action: 'tabs' }); const command = await (await request('/poll')).json();
  await manager.stop(); assert.equal((await last).ok, false); assert.equal(manager.status().connected, false); assert.ok(command.id);
});
test('browser disconnected/unknown commands return useful failures without executing anything', async (t) => {
  const manager = new BrowserBridge({ userDataDir: temporary(t), port: 0 });
  assert.match((await manager.execute({ action: 'tabs' })).error, /not running/);
  await manager.start(); t.after(() => manager.stop());
  assert.match((await manager.execute({ action: 'tabs' })).error, /disconnected/);
});
test('attachment drafts bind to their accepted conversation, survive reopen and expose IDs instead of paths', async (t) => {
  const dir = temporary(t), source = path.join(dir, 'notes with spaces.txt'); fs.writeFileSync(source, 'A project decision.');
  const files = new Attachments({ userDataDir: dir }), [item] = await files.importFiles([source]);
  assert.equal(item.threadId, null); assert.equal(item.path, undefined); assert.equal(item.file, undefined); assert.equal(item.textAvailable, true);
  files.bind([item.id], { threadId: 'thread-1', messageId: 'message-1' });
  assert.equal(files.list({ threadId: 'thread-1' }).length, 1);
  assert.throws(() => files.bind([item.id], { threadId: 'other' }), /another conversation/);
  const reopened = new Attachments({ userDataDir: dir }); assert.match(reopened.context([item.id]).text, /A project decision/);
  fs.writeFileSync(source, 'Changed later.'); assert.match(reopened.context([item.id]).text, /A project decision/);
  assert.equal(reopened.remove(item.id), true); assert.throws(() => reopened.resolve(item.id), /no longer/);
});
test('attachment files are bounded, extraction cannot overwrite original names and outputs are registered copies', async (t) => {
  const dir = temporary(t), source = path.join(dir, 'extracted.txt'); fs.writeFileSync(source, 'x'.repeat(60000));
  const files = new Attachments({ userDataDir: dir }), [item] = await files.importFiles([source]);
  assert.equal(fs.statSync(files.resolve(item.id)).size, 60000); assert.ok(files.context([item.id], { maxChars: 50 }).text.includes('truncated'));
  const artifact = await files.registerOutput(source, { taskId: 'job-1', threadId: 'thread-1' }); assert.equal(artifact.kind, 'artifact'); assert.equal(files.list({ taskId: 'job-1' }).length, 1);
  const exe = path.join(dir, 'do-not-execute.exe'); fs.writeFileSync(exe, 'bytes'); await assert.rejects(files.importFiles([exe]), /Unsupported/);
  const big = path.join(dir, 'huge.txt'), fd = fs.openSync(big, 'w'); fs.ftruncateSync(fd, MAX_FILE + 1); fs.closeSync(fd);
  await assert.rejects(files.importFiles([big]), /25 MB/); await assert.rejects(files.importFiles([dir]), /Folders/);
});
function pdf(text) {
  const stream = `BT /F1 12 Tf 72 720 Td (${text}) Tj ET`;
  const objects = ['<< /Type /Catalog /Pages 2 0 R >>', '<< /Type /Pages /Kids [3 0 R] /Count 1 >>', '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>', '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>', `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`];
  let output = '%PDF-1.4\n', offsets = [0];
  objects.forEach((obj, i) => { offsets.push(Buffer.byteLength(output)); output += `${i + 1} 0 obj\n${obj}\nendobj\n`; });
  const xref = Buffer.byteLength(output); output += `xref\n0 6\n0000000000 65535 f \n${offsets.slice(1).map((n) => String(n).padStart(10, '0') + ' 00000 n \n').join('')}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF`;
  return output;
}
test('PDF text and raster attachments produce useful model context', async (t) => {
  const dir = temporary(t), file = path.join(dir, 'sample.pdf'), png = path.join(dir, 'pixel.png'); fs.writeFileSync(file, pdf('Pip PDF fixture'));
  fs.writeFileSync(png, Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=', 'base64'));
  const files = new Attachments({ userDataDir: dir }), items = await files.importFiles([file, png], { threadId: 't1' });
  assert.equal(items[0].error, undefined); const context = files.context(items.map((i) => i.id)); assert.match(context.text, /Pip PDF fixture/); assert.equal(context.images.length, 1); assert.match(context.images[0].dataUrl, /^data:image\/png;base64,/);
});
test('DOCX raw text is extracted without inserting document HTML', async (t) => {
  const JSZip = require('jszip'), dir = temporary(t), file = path.join(dir, 'sample.docx'); const zip = new JSZip();
  zip.file('[Content_Types].xml', '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>');
  zip.file('_rels/.rels', '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>');
  zip.file('word/document.xml', '<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>Pip DOCX fixture</w:t></w:r></w:p></w:body></w:document>');
  fs.writeFileSync(file, await zip.generateAsync({ type: 'nodebuffer' })); const files = new Attachments({ userDataDir: dir }), [item] = await files.importFiles([file]);
  assert.equal(item.error, undefined); assert.match(files.context([item.id]).text, /Pip DOCX fixture/);
});
