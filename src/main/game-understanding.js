'use strict';
const { setTimeout: delay } = require('node:timers/promises');
const gameKnowledge = require('./game-knowledge');

const FRAME_NOTE = 'Frames are ordered oldest to newest; timestamps and foreground context are in the tool receipt. Identify game/genre and confidence, mode, legible HUD, objective and visible changes. Distinguish observed facts, inferences and unknowns. Do not invent controls, motion from one frame, or hidden state. Answer the user with a useful next step.';

function options({ frames = 2, intervalMs = 600 } = {}) {
  if (!Number.isInteger(frames) || frames < 1 || frames > 3 || !Number.isInteger(intervalMs) || intervalMs < 250 || intervalMs > 1500) {
    throw new Error('Use 1–3 frames and intervalMs between 250 and 1500.');
  }
  return { frames, intervalMs };
}
function identity(fg) { return JSON.stringify([fg?.pid, fg?.process, fg?.title]); }
async function observeGame(args, { captureScreen, foreground, signal, wait = (ms) => delay(ms, undefined, { signal }), now = Date.now } = {}) {
  const { frames: count, intervalMs } = options(args);
  if (typeof captureScreen !== 'function') throw new Error('Screen capture is unavailable.');
  const started = now(), frames = [], images = [];
  let previous, latestForeground;
  for (let i = 0; i < count; i++) {
    signal?.throwIfAborted();
    if (i) await wait(intervalMs);
    signal?.throwIfAborted();
    const before = foreground ? await foreground() : null;
    const image = await captureScreen();
    signal?.throwIfAborted();
    const after = foreground ? await foreground() : null;
    if (identity(before) !== identity(after) || (previous !== undefined && previous !== identity(after))) {
      throw new Error('Foreground window changed during observation. No sequence attached; focus the game and try again.');
    }
    if (typeof image !== 'string' || !image.startsWith('data:image/')) throw new Error('Screen capture returned no usable image.');
    previous = identity(after);
    latestForeground = after;
    const timestampMs = now();
    frames.push({ frame: i + 1, timestampMs, elapsedMs: timestampMs - started, foreground: after });
    images.push(image);
  }
  return { result: { frames, note: FRAME_NOTE, continuousRecording: false, knowledgeHints: gameKnowledge.hints(latestForeground) }, images };
}
function frameContent(images, note = '') {
  return [{ type: 'text', text: `${note}\nImages are ordered oldest to newest. See the tool receipts for timestamps and context.` }, ...images.slice(0, 3).flatMap((url, i) => [
    { type: 'text', text: `Frame ${i + 1}` }, { type: 'image_url', image_url: { url } }
  ])];
}
function pruneFrameImages(messages) {
  for (const message of messages) {
    if (Array.isArray(message.content)) message.content = message.content.map((part) => part.type === 'image_url'
      ? { type: 'text', text: '[earlier screenshot removed]' } : part);
  }
}
async function describeFrames(eyes, cfg, images, question, signal) {
  const notes = [];
  for (const [i, image] of images.slice(0, 3).entries()) {
    signal?.throwIfAborted();
    const seen = await eyes.describe({ cfg, image, signal, question: `Frame ${i + 1}/${images.length}, oldest to newest. ${question}\nRead the game's HUD, objective and scene. Separate visible evidence from uncertainty.` });
    notes.push(`Frame ${i + 1}: ${seen}`);
  }
  return `${FRAME_NOTE}\n${notes.join('\n\n')}`;
}
module.exports = { options, observeGame, frameContent, describeFrames, pruneFrameImages, FRAME_NOTE };
