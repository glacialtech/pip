'use strict';
const { app, BrowserWindow, nativeImage } = require('electron');
const fs = require('fs');

const [svg, out] = process.argv.slice(-2);
const SIZES = [256, 128, 64, 48, 32, 16];

function ico(pngs) {
  const header = Buffer.alloc(6); header.writeUInt16LE(0, 0); header.writeUInt16LE(1, 2); header.writeUInt16LE(pngs.length, 4);
  const dir = Buffer.alloc(16 * pngs.length); let offset = 6 + dir.length;
  pngs.forEach(({ size, data }, i) => {
    const e = i * 16;
    dir.writeUInt8(size >= 256 ? 0 : size, e); dir.writeUInt8(size >= 256 ? 0 : size, e + 1);
    dir.writeUInt16LE(1, e + 4); dir.writeUInt16LE(32, e + 6); dir.writeUInt32LE(data.length, e + 8); dir.writeUInt32LE(offset, e + 12);
    offset += data.length;
  });
  return Buffer.concat([header, dir, ...pngs.map((p) => p.data)]);
}

app.disableHardwareAcceleration();
app.whenReady().then(async () => {
  const win = new BrowserWindow({ width: 256, height: 256, show: false, transparent: true, frame: false, webPreferences: { offscreen: true } });
  const markup = `<html><body style="margin:0;background:transparent"><img src="data:image/svg+xml;base64,${fs.readFileSync(svg).toString('base64')}" style="width:256px;height:256px;object-fit:contain"></body></html>`;
  await win.loadURL('data:text/html;base64,' + Buffer.from(markup).toString('base64'));
  await new Promise((res) => setTimeout(res, 600));
  const big = await win.webContents.capturePage({ x: 0, y: 0, width: 256, height: 256 });
  const pngs = SIZES.map((size) => ({ size, data: (size === 256 ? big : nativeImage.createFromBuffer(big.toPNG()).resize({ width: size, height: size, quality: 'best' })).toPNG() }));
  fs.writeFileSync(out, ico(pngs));
  console.log('icon written:', out, pngs.map((p) => p.size).join(','));
  app.quit();
});
