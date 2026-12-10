'use strict';

(() => {
  const KEY = 'pipPet.v2';
  const now = () => performance.now();
  const clamp01 = (v) => (v < 0 ? 0 : v > 1 ? 1 : v);
  const rnd = (a, b) => a + Math.random() * (b - a);
  const need = (lvl) => 40 + (lvl - 1) * 35;
  const PET_CD = 240000, FEED_CD = 300000;

  const PAL = { B: '#4c8dff', S: '#8fb6ff', D: '#2b5fd1', W: '#eef4ff', K: '#17213b', P: '#ff9ec4' };
  const CLOUD_A = ['....SSS...SS....', '..SSBBSS.SBBBS..', '.SBBBBBBBBBBBBB.', 'SBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBD', 'DBBBBBBBBBBBBBDD', '.DBBBBBBBBBBBBD.', '..DDDDDDDDDDDD..', '....DDDDDDDD....'];
  const CLOUD_B = ['.....SS..SSS....', '..SBBSS.SSBBBS..', '.SBBBBBBBBBBBBB.', 'SBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'BBBBBBBBBBBBBBBB', 'DBBBBBBBBBBBBBBB', 'DDBBBBBBBBBBBBBD', '.DBBBBBBBBBBBBD.', '..DDDDDDDDDDDD..', '.....DDDDDDD....'];
  const CW = 16, CH = 11;
  const FOODS = [
    {
      name: 'Kibble Bowl',
      crumbs: ['#9a6327', '#73491a', '#cfd4db'],
      pal: { k: '#9a6327', K: '#73491a', g: '#7d848e', G: '#aeb4bd', w: '#cfd4db' },
      rows: [
        '............',
        '...kk..kk...',
        '..kKkkkKk...',
        '.gggggggggg.',
        'gGwwwwwwwwGg',
        'gGGGGGGGGGGg',
        '.gGGGGGGGGg.',
        '..gg.gg.gg..'
      ]
    },
    {
      name: 'Burger',
      crumbs: ['#e6a247', '#5ad18b', '#7c4223', '#ffd34e'],
      pal: { b: '#e6a247', s: '#fff0c2', l: '#5ad18b', c: '#ffd34e', m: '#7c4223', d: '#b87628' },
      rows: [
        '..bbbbbbbb..',
        '.bbsbbbbbsb.',
        'bbbbbbbbbbbb',
        '.llllllllll.',
        '.cccccccccc.',
        '.mmmmmmmmmm.',
        '.dddddddddd.',
        '..dddddddd..'
      ]
    },
    {
      name: 'Pizza Slice',
      crumbs: ['#ffd34e', '#e85a4f', '#d48d3b'],
      pal: { r: '#d48d3b', c: '#ffd34e', p: '#e85a4f', h: '#fff0a6' },
      rows: [
        '.rrrrrrrrrr.',
        '.rccccccccr.',
        '..ccppccch..',
        '...ccchcc...',
        '...cpccpc...',
        '....cccc....',
        '.....cc.....',
        '.....c......'
      ]
    },
    {
      name: 'Strawberry Cake',
      crumbs: ['#fff5f8', '#ff7bac', '#ff4d6d'],
      pal: { s: '#ff4d6d', g: '#5ad18b', w: '#fff5f8', p: '#ff7bac', b: '#f2c078' },
      rows: [
        '.....gs.....',
        '....sss.....',
        '..wwwwwwww..',
        '.wwwwwwwwww.',
        '.pppppppppp.',
        '.bbbbbbbbbb.',
        '.pppppppppp.',
        '.bbbbbbbbbb.'
      ]
    },
    {
      name: 'Onigiri',
      crumbs: ['#f5f7fb', '#2a303c', '#ff8c7a'],
      pal: { w: '#f5f7fb', s: '#d7dfec', n: '#2a303c', f: '#ff8c7a' },
      rows: [
        '.....ww.....',
        '....wwww....',
        '...wwffww...',
        '..wwwwwwww..',
        '.wwwnnnnwww.',
        '.wwwnnnnwww.',
        'sswwnnnnwwss',
        '.sssnnnnsss.'
      ]
    },
    {
      name: 'Watermelon',
      crumbs: ['#ff5c6c', '#5ad18b', '#263238'],
      pal: { r: '#ff5c6c', k: '#263238', w: '#e8f5e9', g: '#38d26b', d: '#1f8a4c' },
      rows: [
        '.....rr.....',
        '....rrrr....',
        '...rrkrrr...',
        '..rrrrrkrr..',
        '.rrkrrrrrrr.',
        '.wwwwwwwwww.',
        'gggggggggggg',
        '.dddddddddd.'
      ]
    },
    {
      name: 'Glazed Donut',
      crumbs: ['#ff7bac', '#e6a247', '#5ac8fa', '#ffd34e'],
      pal: { p: '#ff7bac', b: '#e6a247', y: '#ffd34e', c: '#5ac8fa', w: '#ffffff' },
      rows: [
        '...pppppp...',
        '..ppwppcpp..',
        '.ppyppppppp.',
        '.pppb..bppp.',
        '.pbbb..bbpp.',
        '.bbbbbbbbbb.',
        '..bbbbbbbb..',
        '...bbbbbb...'
      ]
    },
    {
      name: 'Ramen Bowl',
      crumbs: ['#ffd34e', '#e85a4f', '#5ad18b', '#fff5d6'],
      pal: { n: '#ffd34e', e: '#fff5d6', y: '#ff9f43', g: '#5ad18b', r: '#e85a4f', d: '#b03a32' },
      rows: [
        '..n.n..g.n..',
        '.nnnn.eenng.',
        '.nnnyeeennn.',
        'rrrrrrrrrrrr',
        'rdddddddddd.',
        '.rrrrrrrrrr.',
        '..rrrrrrrr..',
        '...dddddd...'
      ]
    }
  ];
  const FPAL = FOODS[0].pal;
  const HEART = ['.PP.PP.', 'PPPPPPP', 'PPPPPPP', '.PPPPP.', '..PPP..', '...P...'];
  const HPAL = { P: '#ff7bac' };
  const HEART_SM = ['.P.P.', 'PPPPP', '.PPP.', '..P..'];
  const STAR_PX = ['..Y..', '.YYY.', 'YYYYY', '.YYY.', '..Y..'];
  const SWIRL_PX = ['.CCC.', 'C...C', 'C.CC.', 'C....', '.CCC.'];

  const BOLT_ICON = [
    '..11.',
    '.11..',
    '11111',
    '..11.',
    '.11..',
    '.1...',
    '1....'
  ];
  const BPAL = { '1': '#8fb6ff' };
  const BOWL_ICON = [
    '.kk.kk.',
    'ggggggg',
    'gwwwwwg',
    'gGGGGGg',
    '.gGGGg.',
    '..ggg..'
  ];

  const FONT = {
    '0': ['111', '101', '101', '101', '111'], '1': ['010', '110', '010', '010', '111'],
    '2': ['111', '001', '111', '100', '111'], '3': ['111', '001', '111', '001', '111'],
    '4': ['101', '101', '111', '001', '001'], '5': ['111', '100', '111', '001', '111'],
    '6': ['111', '100', '111', '101', '111'], '7': ['111', '001', '010', '010', '010'],
    '8': ['111', '101', '111', '101', '111'], '9': ['111', '101', '111', '001', '111'],
    'L': ['100', '100', '100', '100', '111'], 'V': ['101', '101', '101', '101', '010'],
    '+': ['000', '010', '111', '010', '000'], ' ': ['000', '000', '000', '000', '000']
  };

  function paint(ctx, rows, pal) {
    if (!ctx) return;
    for (let y = 0; y < rows.length; y++) for (let x = 0; x < rows[y].length; x++) {
      const c = pal[rows[y][x]]; if (!c) continue; ctx.fillStyle = c; ctx.fillRect(x, y, 1, 1);
    }
  }
  function text(ctx, str, color) {
    if (!ctx) return;
    ctx.fillStyle = color; let ox = 0;
    for (const ch of str) { const g = FONT[ch] || FONT[' ']; for (let y = 0; y < 5; y++) for (let x = 0; x < 3; x++) if (g[y][x] === '1') ctx.fillRect(ox + x, y, 1, 1); ox += 4; }
  }

  function getDayNight(d = new Date()) {
    const mins = d.getHours() * 60 + d.getMinutes();
    return (mins >= 360 && mins < 1080) ? 'day' : 'night';
  }

  function mount(o) {
    const home = o.home, host = o.pet, foodEl = o.food, fx = o.fx;
    const feedBtn = o.feedBtn, petBtn = o.petBtn, feedCdEl = o.feedCd, petCdEl = o.petCd, lvlCv = o.levelCv;
    const xpEl = o.xpFill, hungerEl = o.hunger, happyEl = o.happy;
    const rowXp = o.rowXp || home?.querySelector('#rowXp');
    const rowHunger = o.rowHunger || home?.querySelector('#rowHunger');
    const rowHappy = o.rowHappy || home?.querySelector('#rowHappy');
    const xpSegs = o.xpSegs || home?.querySelector('#petXpSegs');
    const hungerSegs = o.hungerSegs || home?.querySelector('#petHungerSegs');
    const happySegs = o.happySegs || home?.querySelector('#petHappySegs');

    const saved = (() => { try { return JSON.parse(localStorage.getItem(KEY)) || {}; } catch { return {}; } })();
    const st = { level: saved.level || 1, xp: saved.xp || 0, hunger: saved.hunger != null ? saved.hunger : 1, happy: saved.happy != null ? saved.happy : 1, ts: saved.ts || Date.now() };
    const mins = Math.max(0, (Date.now() - st.ts) / 60000);
    st.hunger = clamp01(st.hunger - mins * 0.012); st.happy = clamp01(st.happy - mins * 0.008);

    function applyTheme(targetMode, instant = false) {
      if (!home) return;
      const mode = targetMode || getDayNight();
      const current = home.classList.contains('is-day') ? 'day' : home.classList.contains('is-night') ? 'night' : null;
      if (current === mode && !instant) return;
      const reducedMotion = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      if (instant || reducedMotion) home.classList.add('instant-theme');
      home.classList.toggle('is-day', mode === 'day');
      home.classList.toggle('is-night', mode === 'night');
      if (instant || reducedMotion) {
        void home.offsetWidth;
        home.classList.remove('instant-theme');
      }
    }
    applyTheme(getDayNight(), true);
    const themeTimer = setInterval(() => applyTheme(getDayNight()), 10000);
    const onFocus = () => applyTheme(getDayNight());
    const onVisibility = () => { if (!document.hidden) applyTheme(getDayNight()); };
    window.addEventListener('focus', onFocus);
    document.addEventListener('visibilitychange', onVisibility);

    function makeSegments(el) {
      if (!el) return [];
      el.innerHTML = '';
      const list = [];
      for (let i = 0; i < 8; i++) {
        const s = document.createElement('i');
        s.className = 'g-seg';
        el.appendChild(s);
        list.push(s);
      }
      return list;
    }
    const xpSegList = makeSegments(xpSegs);
    const hungerSegList = makeSegments(hungerSegs);
    const happySegList = makeSegments(happySegs);

    if (home) {
      const xi = home.querySelector('.xp-icon canvas');
      if (xi) paint(xi.getContext('2d'), BOLT_ICON, BPAL);
      const hi = home.querySelector('.hunger-icon canvas');
      if (hi) paint(hi.getContext('2d'), BOWL_ICON, FPAL);
      const pi = home.querySelector('.happy-icon canvas');
      if (pi) paint(pi.getContext('2d'), HEART, HPAL);
    }

    const cv = document.createElement('canvas'); cv.width = CW; cv.height = CH; cv.className = 'pet-canvas'; host.appendChild(cv);
    const ctx = cv.getContext('2d');
    let foodIdx = Math.floor(Math.random() * FOODS.length);
    let activeFood = FOODS[foodIdx];
    let foodCv = null, feedBtnCv = null;
    function drawFoodOn(canvas, item) {
      if (!canvas || !item) return;
      const fctx = canvas.getContext('2d');
      fctx.clearRect(0, 0, canvas.width, canvas.height);
      paint(fctx, item.rows, item.pal);
    }
    function syncFeedIcon() {
      const next = FOODS[foodIdx];
      drawFoodOn(feedBtnCv, next);
      if (feedBtn && next) {
        feedBtn.title = `Feed (${next.name})`;
        feedBtn.setAttribute('aria-label', `Feed ${next.name}`);
      }
    }
    function nextFoodIndex() {
      if (FOODS.length <= 1) return 0;
      let n = Math.floor(Math.random() * (FOODS.length - 1));
      if (n >= foodIdx) n += 1;
      return n;
    }
    if (foodEl) { foodCv = document.createElement('canvas'); foodCv.width = 12; foodCv.height = 8; foodCv.className = 'pet-canvas'; foodEl.appendChild(foodCv); drawFoodOn(foodCv, activeFood); }
    if (feedBtn) { feedBtnCv = document.createElement('canvas'); feedBtnCv.width = 12; feedBtnCv.height = 8; feedBtnCv.className = 'pet-canvas'; feedBtn.insertBefore(feedBtnCv, feedBtn.firstChild); syncFeedIcon(); }
    if (petBtn) { const hc = document.createElement('canvas'); hc.width = 7; hc.height = 6; hc.className = 'pet-canvas'; petBtn.insertBefore(hc, petBtn.firstChild); paint(hc.getContext('2d'), HEART, HPAL); }
    const lctx = lvlCv ? (lvlCv.width = 16, lvlCv.height = 5, lvlCv.getContext('2d')) : null;

    let W = 320, H = 120, pw = 64, ph = 44, ground = 60;
    let x = 28, y = 60, tx = 28, ty = 60, look = 0, tilt = 0;
    let floatT = Math.random() * 6.28, squish = 0, face = 1;
    let phase = 'walk', pauseUntil = 0, busy = false, active = false;
    let food = null, raf = 0, last = 0, fcount = 0, petCd = 0, feedCd = 0;
    let staticTimer = 0;
    const reducedMotion = () => Boolean(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    let mood = 'ok', moodUntil = 0, blinkAt = now() + rnd(1500, 4000), blink = false, idleAt = now() + rnd(4000, 9000);
    let grabbed = false, dragMoved = false, gsx = 0, gsy = 0, dizzyUntil = 0;

    function measure() {
      const cw = home?.clientWidth || 0;
      const ch = home?.clientHeight || 0;
      W = cw >= 200 ? cw : 436;
      H = ch >= 80 ? ch : 124;
      pw = host.offsetWidth || 64;
      ph = host.offsetHeight || 44;
      ground = Math.max(18, H - ph - 6);
    }

    function pick() { tx = rnd(14, Math.min(115, W * 0.28)); ty = ground - rnd(0, Math.min(22, ground * 0.5)); }
    function persist() { st.ts = Date.now(); try { localStorage.setItem(KEY, JSON.stringify(st)); } catch {  } }
    function drawLevel() { if (!lctx) return; lctx.clearRect(0, 0, 16, 5); text(lctx, 'LV' + st.level, '#8fb6ff'); }

    function hud() {
      const maxExp = need(st.level);
      const xpRatio = clamp01(st.xp / maxExp);
      const xpCount = Math.min(8, Math.max(0, Math.round(xpRatio * 8)));
      for (let i = 0; i < 8; i++) {
        if (xpSegList[i]) xpSegList[i].classList.toggle('filled', i < xpCount);
      }
      if (rowXp) {
        rowXp.setAttribute('aria-valuenow', String(st.xp));
        rowXp.setAttribute('aria-valuemax', String(maxExp));
        rowXp.setAttribute('aria-valuetext', `${st.xp} of ${maxExp} XP`);
        rowXp.title = `Energy: ${st.xp} / ${maxExp} XP (Level ${st.level})`;
      }

      const hungerRatio = clamp01(st.hunger);
      const hungerCount = Math.min(8, Math.max(0, Math.round(hungerRatio * 8)));
      for (let i = 0; i < 8; i++) {
        if (hungerSegList[i]) hungerSegList[i].classList.toggle('filled', i < hungerCount);
      }
      if (rowHunger) {
        const hpct = Math.round(hungerRatio * 100);
        rowHunger.setAttribute('aria-valuenow', String(hpct));
        rowHunger.setAttribute('aria-valuetext', `${hpct}%`);
        rowHunger.title = `Hunger: ${hpct}%`;
      }

      const happyRatio = clamp01(st.happy);
      const happyCount = Math.min(8, Math.max(0, Math.round(happyRatio * 8)));
      for (let i = 0; i < 8; i++) {
        if (happySegList[i]) happySegList[i].classList.toggle('filled', i < happyCount);
      }
      if (rowHappy) {
        const spct = Math.round(happyRatio * 100);
        rowHappy.setAttribute('aria-valuenow', String(spct));
        rowHappy.setAttribute('aria-valuetext', `${spct}%`);
        rowHappy.title = `Happiness: ${spct}%`;
      }

      if (xpEl) xpEl.style.height = Math.round(100 * xpRatio) + '%';
      if (hungerEl) hungerEl.style.height = Math.round(hungerRatio * 100) + '%';
      if (happyEl) happyEl.style.height = Math.round(happyRatio * 100) + '%';
    }

    function spawnPixelSprite(rows, pal, scale, ox, oy, delayMs = 0) {
      if (!fx || reducedMotion()) return;
      const h = rows.length, w = rows[0].length;
      const c = document.createElement('canvas');
      c.width = w; c.height = h;
      c.className = 'pet-canvas pet-px';
      c.style.width = (w * scale) + 'px';
      c.style.height = (h * scale) + 'px';
      c.style.left = (x + pw / 2 + ox) + 'px';
      c.style.top = (y + 4 + oy) + 'px';
      c.style.setProperty('--dx', Math.round(rnd(-14, 14)) + 'px');
      c.style.setProperty('--dy', Math.round(rnd(-28, -16)) + 'px');
      if (delayMs) c.style.animationDelay = delayMs + 'ms';
      paint(c.getContext('2d'), rows, pal);
      fx.appendChild(c);
      setTimeout(() => c.remove(), 980 + delayMs);
    }
    function spawnPixelText(str, color, ox = 0, oy = -4) {
      if (!fx || reducedMotion()) return;
      const up = String(str || '').toUpperCase();
      const w = Math.max(4, up.length * 4 - 1), h = 5;
      const c = document.createElement('canvas');
      c.width = w; c.height = h;
      c.className = 'pet-canvas pet-px';
      c.style.width = (w * 2) + 'px';
      c.style.height = (h * 2) + 'px';
      c.style.left = (x + pw / 2 + ox) + 'px';
      c.style.top = (y + oy) + 'px';
      c.style.setProperty('--dx', '0px');
      c.style.setProperty('--dy', '-24px');
      text(c.getContext('2d'), up, color);
      fx.appendChild(c);
      setTimeout(() => c.remove(), 980);
    }
    function spawnPixelDots(colors, count = 6, ox = 0, oy = 4) {
      if (!fx || !colors.length || reducedMotion()) return;
      for (let i = 0; i < count; i++) {
        const col = colors[i % colors.length];
        const sz = Math.random() < 0.5 ? 2 : 3;
        const c = document.createElement('canvas');
        c.width = 1; c.height = 1;
        c.className = 'pet-canvas pet-px';
        c.style.width = sz + 'px';
        c.style.height = sz + 'px';
        c.style.left = (x + pw / 2 + ox + rnd(-10, 10)) + 'px';
        c.style.top = (y + oy + rnd(-4, 8)) + 'px';
        c.style.setProperty('--dx', Math.round(rnd(-22, 22)) + 'px');
        c.style.setProperty('--dy', Math.round(rnd(-26, -10)) + 'px');
        c.style.animationDelay = (i * 35) + 'ms';
        const dctx = c.getContext('2d');
        dctx.fillStyle = col;
        dctx.fillRect(0, 0, 1, 1);
        fx.appendChild(c);
        setTimeout(() => c.remove(), 980 + i * 35);
      }
    }
    function burstPetPixels() {
      spawnPixelSprite(HEART_SM, { P: '#ff7bac' }, 2, -8, -2, 0);
      spawnPixelSprite(HEART_SM, { P: '#ffb3d1' }, 2, 8, -6, 70);
      spawnPixelSprite(STAR_PX, { Y: '#ffe08a' }, 2, 0, -10, 120);
      spawnPixelDots(['#ff7bac', '#ffb3d1', '#eef4ff', '#ffe08a'], 6, 0, 2);
    }
    function burstFeedPixels(item) {
      const cols = item?.crumbs || ['#ffd34e', '#5ad18b', '#ff7bac'];
      spawnPixelText('+8', '#5ad18b', 0, -6);
      spawnPixelSprite(STAR_PX, { Y: '#ffe08a' }, 2, -10, -2, 40);
      spawnPixelSprite(STAR_PX, { Y: '#5ad18b' }, 2, 10, -4, 90);
      spawnPixelDots(cols, 8, 0, 6);
    }
    function gain(n) { st.xp += n; let up = false; while (st.xp >= need(st.level)) { st.xp -= need(st.level); st.level++; up = true; } persist(); hud(); if (up) { drawLevel(); if (lvlCv) { lvlCv.classList.remove('pop'); void lvlCv.offsetWidth; lvlCv.classList.add('pop'); } spawnPixelText('LV ' + st.level, '#ffd34e', 0, -10); spawnPixelSprite(STAR_PX, { Y: '#ffd34e' }, 2, -14, -4, 50); spawnPixelSprite(STAR_PX, { Y: '#8fb6ff' }, 2, 14, -4, 110); } }
    function setMood(m, ms) { mood = m; moodUntil = now() + (ms || 1000); }
    function doPet() { if (busy || grabbed) return; if (now() < petCd) { squish = 0.5; return; } petCd = now() + PET_CD; st.happy = clamp01(st.happy + 0.25); setMood(Math.random() < 0.4 ? 'love' : 'happy', 1200); squish = 1; burstPetPixels(); gain(3); pauseUntil = now() + 400; }
    function feed() {
      if (busy || food || now() < feedCd) return;
      feedCd = now() + FEED_CD;
      activeFood = FOODS[foodIdx];
      drawFoodOn(foodCv, activeFood);
      foodIdx = nextFoodIndex();
      syncFeedIcon();
      const fxp = rnd(28, Math.min(95, W * 0.24));
      food = { x: fxp, item: activeFood };
      if (foodEl) { foodEl.hidden = false; foodEl.classList.remove('eaten'); foodEl.style.left = fxp + 'px'; foodEl.style.top = (ground + ph - 16) + 'px'; }
      phase = 'toFood';
      if (staticTimer) { eat(); staticFrame(); }
    }
    function eat() {
      const eatenItem = food?.item || activeFood;
      phase = 'walk'; food = null;
      st.hunger = clamp01(st.hunger + 0.45); st.happy = clamp01(st.happy + 0.1);
      if (foodEl) { foodEl.classList.add('eaten'); setTimeout(() => { foodEl.hidden = true; }, 280); }
      setMood('happy', 1200); squish = 1; burstFeedPixels(eatenItem); gain(8); pauseUntil = now() + 650;
    }

    function eyes(bx, ey, kind) {
      if (kind === 'shock') { ctx.fillStyle = PAL.W; ctx.fillRect(bx - 1, ey - 1, 3, 3); ctx.fillStyle = PAL.K; ctx.fillRect(bx, ey, 1, 1); }
      else if (kind === 'dizzy') { ctx.fillStyle = PAL.K; ctx.fillRect(bx, ey, 1, 1); ctx.fillRect(bx + 1, ey + 1, 1, 1); ctx.fillRect(bx + 1, ey, 1, 1); ctx.fillRect(bx, ey + 1, 1, 1); }
      else { ctx.fillStyle = PAL.W; ctx.fillRect(bx, ey, 2, 2); ctx.fillStyle = PAL.K; ctx.fillRect(bx + (look > 0 ? 1 : 0), ey + (mood === 'happy' ? 0 : 1), 1, 1); }
    }
    function draw(body) {
      ctx.clearRect(0, 0, CW, CH);
      paint(ctx, body || CLOUD_A, PAL);
      const hungry = st.hunger < 0.3, sad = st.happy < 0.3;
      let kind = grabbed ? 'shock' : mood;
      if (kind === 'ok') kind = 'normal';
      const ey = 4, my = 7;
      if (blink && (kind === 'normal' || kind === 'happy' || kind === 'curious')) { ctx.fillStyle = PAL.K; ctx.fillRect(4, ey + 1, 2, 1); ctx.fillRect(10, ey + 1, 2, 1); ctx.fillRect(7, my, 1, 1); return; }
      switch (kind) {
        case 'shock': eyes(4, ey, 'shock'); eyes(10, ey, 'shock'); ctx.fillStyle = PAL.K; ctx.fillRect(7, my, 2, 2); break;
        case 'dizzy': eyes(4, ey, 'dizzy'); eyes(10, ey, 'dizzy'); ctx.fillStyle = PAL.K; ctx.fillRect(6, my, 3, 1); break;
        case 'love': for (const bx of [3, 9]) { ctx.fillStyle = PAL.P; ctx.fillRect(bx, ey, 2, 1); ctx.fillRect(bx + 2, ey, 2, 1); ctx.fillRect(bx, ey + 1, 4, 1); ctx.fillRect(bx + 1, ey + 2, 2, 1); } ctx.fillStyle = PAL.K; ctx.fillRect(6, my, 4, 1); break;
        case 'sleepy': ctx.fillStyle = PAL.K; ctx.fillRect(4, ey + 1, 2, 1); ctx.fillRect(10, ey + 1, 2, 1); ctx.fillStyle = PAL.W; ctx.fillRect(13, 1, 1, 1); ctx.fillRect(14, 0, 1, 1); ctx.fillRect(14, 2, 1, 1); break;
        case 'wink': ctx.fillStyle = PAL.K; ctx.fillRect(4, ey + 1, 2, 1); eyes(10, ey, 'normal'); ctx.fillStyle = PAL.K; ctx.fillRect(6, my, 4, 1); break;
        case 'curious': ctx.fillStyle = PAL.S; ctx.fillRect(4, ey - 1, 2, 1); eyes(4, ey, 'normal'); eyes(10, ey, 'normal'); ctx.fillStyle = PAL.K; ctx.fillRect(8, my, 1, 1); break;
        case 'happy': eyes(4, ey, 'normal'); eyes(10, ey, 'normal'); ctx.fillStyle = PAL.P; ctx.fillRect(2, 6, 1, 1); ctx.fillRect(13, 6, 1, 1); ctx.fillStyle = PAL.K; ctx.fillRect(6, my, 4, 1); break;
        default: eyes(4, ey, 'normal'); eyes(10, ey, 'normal'); if (hungry || sad) { ctx.fillStyle = PAL.D; ctx.fillRect(4, ey - 1, 2, 1); ctx.fillRect(10, ey - 1, 2, 1); } ctx.fillStyle = PAL.K; ctx.fillRect(7, my, 1, 1);
      }
    }
    function apply() {
      const fy = Math.sin(floatT) * 3;
      const breath = 1 + Math.sin(floatT * 0.7) * 0.035;
      let sx = (1 + squish * 0.14) * face * breath, sy = (1 - squish * 0.16) * breath;
      if (grabbed) { sy *= 1.12; sx *= 0.92; }
      host.style.transform = `translate3d(${x.toFixed(1)}px, ${((grabbed ? y : y + fy)).toFixed(1)}px, 0) rotate(${tilt.toFixed(1)}deg) scale(${sx.toFixed(3)}, ${sy.toFixed(3)})`;
    }
    function frame(t) {
      const dt = Math.min(48, t - (last || t)); last = t;
      floatT += dt * 0.004; squish *= 0.9;
      st.hunger = clamp01(st.hunger - dt * 0.0000025); st.happy = clamp01(st.happy - dt * 0.0000018);
      if (mood !== 'ok' && mood !== 'dizzy' && t > moodUntil) mood = 'ok';
      if (mood === 'ok' && !grabbed && t > idleAt) { const picks = ['wink', 'curious']; if (st.happy > 0.7 && st.hunger > 0.7) picks.push('sleepy'); setMood(picks[Math.floor(Math.random() * picks.length)], 1000); idleAt = t + rnd(5000, 11000); }
      if (t > blinkAt) { blink = !blink; blinkAt = t + (blink ? 120 : rnd(1800, 4500)); }
      if (feedCdEl) feedCdEl.style.height = Math.max(0, Math.min(100, (feedCd - t) / FEED_CD * 100)) + '%';
      if (petCdEl) petCdEl.style.height = Math.max(0, Math.min(100, (petCd - t) / PET_CD * 100)) + '%';
      const anim = (Math.floor(t / 430) % 2) ? CLOUD_B : CLOUD_A;

      if (grabbed) { tilt = Math.sin(t * 0.02) * 6; apply(); draw(anim); raf = requestAnimationFrame(frame); return; }
      if (t < dizzyUntil) { tilt = Math.sin(t * 0.03) * 11; y += (ground - y) * 0.1; apply(); draw(anim); if (++fcount % 20 === 0) hud(); raf = requestAnimationFrame(frame); return; }
      if (mood === 'dizzy') mood = 'ok';
      tilt *= 0.8;

      let gx = tx, gy = ty;
      if (phase === 'toFood' && food) { gx = food.x - pw / 2; gy = ground; if (Math.abs(x - gx) < 10) eat(); }
      else if (t > pauseUntil && Math.abs(x - tx) < 6 && Math.abs(y - ty) < 6) { if (Math.random() < 0.45) pauseUntil = t + rnd(600, 1900); else pick(); }
      const dx = gx - x;
      if (dx > 0.4) face = 1; else if (dx < -0.4) face = -1;
      look = dx; x += dx * 0.05; y += (gy - y) * 0.07;
      apply(); draw(anim);
      if (++fcount % 20 === 0) { hud(); persist(); }
      raf = requestAnimationFrame(frame);
    }

    // Reduced motion: no roaming, bobbing or frame swaps. Redraw one still frame on
    // interaction and once a second so mood and cooldown overlays stay current.
    function staticFrame() {
      const t = now();
      floatT = 0; squish = 0; tilt = 0; blink = false;
      if (mood !== 'ok' && !grabbed && t > moodUntil) mood = 'ok';
      if (!grabbed) y = ground;
      if (feedCdEl) feedCdEl.style.height = Math.max(0, Math.min(100, (feedCd - t) / FEED_CD * 100)) + '%';
      if (petCdEl) petCdEl.style.height = Math.max(0, Math.min(100, (petCd - t) / PET_CD * 100)) + '%';
      apply(); draw(CLOUD_A);
    }
    function startStatic() {
      staticFrame(); hud();
      staticTimer = setInterval(() => { staticFrame(); hud(); persist(); }, 1000);
    }
    function stopStatic() { clearInterval(staticTimer); staticTimer = 0; }

    function down(e) {
      if (busy) return;
      measure();
      e.preventDefault(); grabbed = true; dragMoved = false; gsx = e.clientX; gsy = e.clientY;
      setMood('shock', 99999); try { host.setPointerCapture(e.pointerId); } catch {  }
      if (staticTimer) staticFrame();
    }
    function move(e) {
      if (!grabbed) return;
      const r = home.getBoundingClientRect();
      if (Math.abs(e.clientX - gsx) + Math.abs(e.clientY - gsy) > 4) dragMoved = true;
      W = r.width; H = r.height; ground = Math.max(0, H - ph - 6);
      x = Math.max(0, Math.min(r.width - pw, e.clientX - r.left - pw / 2));
      y = Math.max(0, Math.min(Math.max(0, r.height - ph), e.clientY - r.top - ph / 2));
      if (staticTimer) staticFrame();
    }
    function up(e) {
      if (!grabbed) return; grabbed = false;
      try { host.releasePointerCapture(e.pointerId); } catch {  }
      if (dragMoved) { mood = 'dizzy'; dizzyUntil = now() + 1600; phase = 'walk'; tx = x; ty = Math.min(ground, y); pauseUntil = now() + 3200; spawnPixelSprite(SWIRL_PX, { C: '#ffd34e' }, 2, 0, -6, 0); spawnPixelDots(['#ffd34e', '#8fb6ff'], 5, 0, 0); }
      else doPet();
      if (staticTimer) { if (mood === 'dizzy') { mood = 'ok'; dizzyUntil = 0; } staticFrame(); }
    }

    measure(); x = tx = 28; y = ty = ground; hud(); drawLevel(); pick(); draw(CLOUD_A); apply();
    host.style.cursor = 'grab';
    host.addEventListener('pointerdown', down);
    host.addEventListener('pointermove', move);
    host.addEventListener('pointerup', up);
    host.addEventListener('pointercancel', up);
    if (feedBtn) feedBtn.addEventListener('click', (e) => { e.stopPropagation(); feed(); });
    if (petBtn) petBtn.addEventListener('click', (e) => { e.stopPropagation(); doPet(); });
    window.addEventListener('resize', measure);
    const resizeObs = (typeof ResizeObserver === 'function' && home)
      ? new ResizeObserver(() => { measure(); apply(); })
      : null;
    if (resizeObs) resizeObs.observe(home);

    return {
      setBusy(b) { busy = !!b; host.classList.toggle('busy', busy); if (busy && foodEl) { foodEl.hidden = true; food = null; phase = 'walk'; } },
      setActive(a) { a = !!a; if (a === active) return; active = a; if (a) { applyTheme(getDayNight()); measure(); apply(); setTimeout(() => { if (active) { measure(); apply(); } }, 500); last = 0; if (reducedMotion()) startStatic(); else raf = (window.requestAnimationFrame || requestAnimationFrame)(frame); } else { stopStatic(); if (window.cancelAnimationFrame) window.cancelAnimationFrame(raf); raf = 0; persist(); } },
      applyTheme(mode, instant) { applyTheme(mode, instant); },
      getStats() { return { ...st }; },
      destroy() {
        clearInterval(themeTimer);
        stopStatic();
        window.removeEventListener('focus', onFocus);
        document.removeEventListener('visibilitychange', onVisibility);
        if (window.cancelAnimationFrame) window.cancelAnimationFrame(raf);
        window.removeEventListener('resize', measure);
        if (resizeObs) resizeObs.disconnect();
      }
    };
  }
  window.PipPet = { mount, getDayNight };
})();
