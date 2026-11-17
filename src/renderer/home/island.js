'use strict';
(() => {
  const isl = document.getElementById('island');
  const PILL = { w: 236, h: 40 }, PANEL = { w: 660, h: 196 };
  let open = false, closing = false, pinned = false, hit = null, frame = 0, fold = null, generation = 0;

  function size(w, h) {
    const W = Math.round(Math.min(w, window.innerWidth)), H = Math.round(Math.min(h, window.innerHeight));
    if (Math.abs(isl.offsetWidth - W) > 1 || isl.style.width !== W + 'px') isl.style.width = W + 'px';
    if (isl.style.height !== H + 'px') isl.style.height = H + 'px';
  }
  function transcriptContent() {
    const t = document.getElementById('transcript'), first = t.firstElementChild, last = t.lastElementChild;
    const cs = getComputedStyle(t), pad = parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom);
    if (!first) return pad;
    return pad + (last.offsetTop + last.offsetHeight - first.offsetTop);
  }
  function layout() {
    frame = 0;
    if (!open || closing) return;
    const historyOpen = isl.classList.contains('history-open');
    if (settingsOpen()) return size(880, Math.min(window.innerHeight, 640));
    const bar = 44, bodyGap = 8, composer = document.querySelector('.composer').offsetHeight;
    const drawer = document.getElementById('capDrawer');
    const tools = drawer && !drawer.hidden ? drawer.offsetHeight : 0;
    const needed = bar + transcriptContent() + composer + bodyGap + tools;
    const maxH = Math.max(460, window.innerHeight - 270);
    size(historyOpen ? 916 : 680, Math.min(maxH, Math.max(historyOpen ? 460 : 300, needed)));
  }
  window.islandLayout = () => { if (!frame) frame = requestAnimationFrame(layout); };

  window.toggleHistory = (force) => {
    const on = isl.classList.toggle('history-open', force);
    document.getElementById('toggleSidebar').setAttribute('aria-expanded', String(on));
    islandLayout();
  };

  function setHit(inside) { if (inside !== hit) { hit = inside; g.islandHit(inside); } }
  function hitTest(x, y) {
    if (!open || closing) return;
    if (window.__pipTourActive) return setHit(true); // whole window stays interactive during the walkthrough
    if (document.getElementById('deleteDialog').open) return setHit(true);
    const r = isl.getBoundingClientRect();
    let inside = x >= r.left && x <= r.right && y >= r.top && y <= r.bottom;
    const modeMenu = document.getElementById('modeMenu');
    if (!inside && modeMenu && !modeMenu.hidden) {
      const mr = modeMenu.getBoundingClientRect();
      inside = x >= mr.left - 8 && x <= mr.right + 8 && y >= mr.top - 8 && y <= mr.bottom + 8;
    }
    setHit(inside);
  }
  window.addEventListener('mousemove', (e) => hitTest(e.clientX, e.clientY));
  g.onCursorPos?.(({ x, y }) => hitTest(x, y));

  function islandOpen({ from } = {}) {
    const turn = ++generation;
    fold?.cancel(); fold = null;
    closing = false; open = true; hit = null; setHit(true);
    const start = from === 'panel' ? PANEL : PILL;
    isl.classList.add('no-anim', 'closed');
    isl.style.width = start.w + 'px'; isl.style.height = start.h + 'px';
    void isl.offsetWidth;
    isl.classList.remove('no-anim');
    requestAnimationFrame(() => {
      if (generation !== turn || closing) return;
      isl.classList.remove('closed'); layout();
      setTimeout(() => { if (generation === turn && !closing && !settingsOpen()) document.getElementById('input').focus(); }, 180);
    });
  }
  window.islandClose = () => {
    if (!open || closing) return;
    closing = true;
    const turn = ++generation;
    setHit(false);
    g.islandCollapsing?.();
    document.querySelectorAll('.thread-menu').forEach((m) => m.remove());
    const mm = document.getElementById('modeMenu'); if (mm) mm.hidden = true;
    const mb = document.getElementById('modeBadge'); if (mb) mb.setAttribute('aria-expanded', 'false');
    // Freeze the layout at its current size. Only the clipping boundary shrinks,
    // so Settings and the transcript don't reflow through dozens of tiny widths.
    const { width, height } = isl.getBoundingClientRect();
    isl.classList.add('no-anim');
    size(width, height);
    void isl.offsetWidth;
    isl.classList.remove('no-anim');
    isl.classList.add('closed');
    const side = Math.max(0, (width - PILL.w) / 2);
    const bottom = Math.max(0, height - PILL.h);
    const done = () => {
      if (generation !== turn || !closing) return;
      closing = false; open = false; hit = null;
      document.getElementById('settingsView').classList.add('hidden'); document.getElementById('openSettings').classList.remove('on');
      g.islandCollapsed();
    };
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return done();
    const pillClip = `inset(0 ${side}px ${bottom}px ${side}px round 0 0 20px 20px)`;
    fold = isl.animate([
      { clipPath: 'inset(0 0 0 0 round 0 0 26px 26px)', opacity: 1, easing: 'cubic-bezier(.22,.75,.24,1)' },
      { clipPath: pillClip, opacity: 1, offset: 0.8 },
      { clipPath: pillClip, opacity: 0 }
    ], { duration: 320, fill: 'forwards' });
    fold.finished.then(done, () => {});
  };

  g.onIslandBlurred(() => {
    if (open && !closing && !pinned && !document.getElementById('deleteDialog').open) islandClose();
  });
  function setPinned(on) {
    pinned = Boolean(on);
    const b = document.getElementById('pinBtn'); b.setAttribute('aria-pressed', String(pinned));
    b.title = pinned ? 'Pinned open — click to let it fold away' : 'Keep open when I click away';
  }
  window.islandSetPinned = setPinned;
  document.getElementById('pinBtn').onclick = () => setPinned(!pinned);
  document.getElementById('collapseBtn').onclick = () => islandClose();

  new MutationObserver(islandLayout).observe(document.getElementById('transcript'), { childList: true, subtree: true, characterData: true });
  new ResizeObserver(islandLayout).observe(document.querySelector('.composer'));
  window.addEventListener('resize', islandLayout);

  g.onIslandOpen(islandOpen);
  g.onIslandClose(() => islandClose());
  // The first open, Settings click, or voice event may be waiting for both scripts.
  homeInitialized.finally(() => g.homeReady?.());
})();
