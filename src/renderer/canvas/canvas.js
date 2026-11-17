'use strict';
(() => {
  const $ = (id) => document.getElementById(id), ns = 'http://www.w3.org/2000/svg';
  const api = window.pipCanvas;
  const svg = (tag, attrs, text) => {
    const element = document.createElementNS(ns, tag);
    for (const [key, value] of Object.entries(attrs || {})) element.setAttribute(key, value);
    if (text !== undefined) element.textContent = text;
    return element;
  };
  function lines(text, max) {
    const output = [];
    for (const paragraph of String(text || '').split('\n')) {
      let line = '';
      for (const word of paragraph.split(/\s+/)) {
        if (!word) continue;
        if (line && line.length + word.length + 1 > max) { output.push(line); line = ''; }
        if (word.length > max) {
          if (line) { output.push(line); line = ''; }
          for (let i = 0; i < word.length; i += max) { const part = word.slice(i, i + max); if (part.length === max) output.push(part); else line = part; }
        } else line += (line ? ' ' : '') + word;
      }
      if (line) output.push(line);
    }
    return output;
  }
  function multiline(parent, text, x, y, width, className, lineHeight, maxLines = 4, anchor = 'middle') {
    const wrapped = lines(text, Math.max(4, Math.floor(width / (className === 'node-label' ? 11 : 8))));
    const clipped = wrapped.slice(0, maxLines);
    if (wrapped.length > maxLines) clipped[maxLines - 1] = clipped[maxLines - 1].slice(0, -1) + '…';
    const el = svg('text', { x, y, class: className, 'text-anchor': anchor });
    clipped.forEach((line, index) => el.append(svg('tspan', { x, dy: index ? lineHeight : 0 }, line)));
    parent.append(el);
    return clipped.length;
  }
  function point(node, toward) {
    const cx = node.x + node.w / 2, cy = node.y + node.h / 2;
    const dx = toward.x + toward.w / 2 - cx, dy = toward.y + toward.h / 2 - cy;
    if (!dx && !dy) return { x: cx, y: cy };
    const scale = node.shape === 'ellipse'
      ? 1 / Math.sqrt((dx / (node.w / 2)) ** 2 + (dy / (node.h / 2)) ** 2)
      : Math.min(node.w / 2 / Math.abs(dx || 1e-9), node.h / 2 / Math.abs(dy || 1e-9));
    return { x: cx + dx * scale, y: cy + dy * scale };
  }
  function render(scene) {
    $('error').hidden = true;
    $('sceneTitle').textContent = scene.title;
    $('summary').textContent = scene.summary;
    $('summary').hidden = !scene.summary;
    const populated = scene.nodes.length + scene.marks.length > 0;
    $('empty').hidden = populated || Boolean(scene.summary);
    $('drawing').hidden = !populated;
    $('textView').hidden = !populated;
    $('diagramTitle').textContent = scene.title;
    const nodes = new Map(scene.nodes.map((node) => [node.id, { ...node, x: node.x * 800, y: node.y * 480, w: node.width * 800, h: node.height * 480 }]));
    for (const id of ['edges', 'nodes', 'marks', 'diagramText']) $(id).replaceChildren();
    const descriptions = [];
    for (const node of nodes.values()) {
      const group = svg('g');
      const attrs = node.shape === 'ellipse'
        ? { cx: node.x + node.w / 2, cy: node.y + node.h / 2, rx: node.w / 2, ry: node.h / 2 }
        : { x: node.x, y: node.y, width: node.w, height: node.h, rx: 10 };
      group.append(svg(node.shape === 'ellipse' ? 'ellipse' : 'rect', { ...attrs, class: 'node-shape' }));
      group.append(svg('title', {}, node.label + (node.detail ? ': ' + node.detail : '')));
      const count = multiline(group, node.label, node.x + node.w / 2, node.y + 28, node.w - 24, 'node-label', 23, Math.max(1, Math.min(3, Math.floor((node.h - 20) / 23))));
      if (node.detail && node.h > count * 23 + 32) multiline(group, node.detail, node.x + node.w / 2, node.y + count * 23 + 30, node.w - 24, 'node-detail', 19, Math.floor((node.h - count * 23 - 22) / 19));
      $('nodes').append(group);
      descriptions.push(node.label + (node.detail ? ': ' + node.detail : ''));
    }
    for (const edge of scene.edges) {
      const from = nodes.get(edge.from), to = nodes.get(edge.to);
      if (!from || !to) continue;
      const a = point(from, to), b = point(to, from);
      $('edges').append(svg('line', { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: 'connection', 'marker-end': 'url(#arrowhead)' }));
      if (edge.label) multiline($('edges'), edge.label, (a.x + b.x) / 2, (a.y + b.y) / 2 - 9, Math.max(140, Math.abs(b.x - a.x)), 'edge-label', 18, 2);
      descriptions.push(`${from.label} → ${to.label}${edge.label ? ': ' + edge.label : ''}`);
    }
    for (const mark of scene.marks) {
      const x = mark.x * 800, y = mark.y * 480;
      if (mark.type === 'text') multiline($('marks'), mark.text, x, y + 18, Math.max(80, 800 - x), 'mark-text', 22, 5, 'start');
      else if (['arrow', 'line'].includes(mark.type)) {
        const attrs = { x1: x, y1: y, x2: mark.x2 * 800, y2: mark.y2 * 480, class: 'draw-line' };
        if (mark.type === 'arrow') attrs['marker-end'] = 'url(#arrowhead)';
        $('marks').append(svg('line', attrs));
      } else {
        const w = mark.width * 800, h = mark.height * 480;
        $('marks').append(svg(mark.type, mark.type === 'rect' ? { x, y, width: w, height: h, rx: 8, class: 'mark-shape' } : { cx: x + w / 2, cy: y + h / 2, rx: w / 2, ry: h / 2, class: 'mark-shape' }));
      }
      if (mark.text) descriptions.push(mark.text);
    }
    $('diagramDescription').textContent = descriptions.join('. ');
    for (const line of descriptions) { const p = document.createElement('p'); p.textContent = line; $('diagramText').append(p); }
  }
  function showError(error) { $('error').textContent = error?.message || 'The drawing could not be loaded.'; $('error').hidden = false; }
  $('clear').addEventListener('click', () => api.command('clear'));
  $('close').addEventListener('click', () => api.command('close'));
  document.addEventListener('keydown', (event) => { if (event.key === 'Escape') { event.preventDefault(); api.command('close'); } });
  let received = false;
  api.onScene((scene) => { received = true; try { render(scene); } catch (error) { showError(error); } });
  api.get().then((scene) => { if (!received) render(scene); }).catch(showError);
})();
