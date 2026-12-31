// Hintergrund-Animation der Seitenleiste: Auswahl unter Einstellungen → Darstellung → Animation.
//   pcb    Platine (pcb.js, SVG mit CSS-Animation)
//   scope  Oszilloskop: Messraster, mehrere Kanäle laufen langsam durch, der Strahl hinterlässt eine Nachleuchtspur
//   net    Netzwerk: Knoten treiben langsam, nahe Knoten sind verbunden, ab und zu läuft ein Signal über eine Kante
//   rain   Datenregen: Spalten aus Hex-Zeichen fallen langsam, das vorderste Zeichen leuchtet
//   off    keine Animation
// Gezeichnet wird immer für die volle Höhe des Bildschirms (Fläche siehe area()), die Seitenleiste zeigt den oberen Teil davon.
// So ändert sich beim Ziehen am Fensterrand nichts an Bild und Muster, sonst würde die Animation dabei flackern.
// Die Canvas-Animationen zeichnen mit ca. 30 Bildern/s, pausieren bei verdecktem Fenster und zeigen bei
// „Bewegung reduzieren“ (Windows) nur ein ruhendes Bild. Bleibt die Meldung „Fenster wieder sichtbar“ aus, zum Beispiel nach
// Bildschirmsperre oder Standby, startet check() die stehende Animation neu. Farbe = Farbe des Programmbereichs (--accent),
// beim Wechsel des Bereichs gleitet sie weich über. Beim Wechsel der Animation blendet die alte aus und die neue ein.
// Alle Bewegungen laufen mit dem Faktor SLOW etwas langsamer als in Echtzeit.
const SideAnim = {
  MODES: ['pcb', 'scope', 'net', 'rain', 'off'],
  NAMES: { pcb: 'Platine', scope: 'Oszilloskop', net: 'Netzwerk', rain: 'Datenregen', off: 'Aus' },
  mode: 'off',          // Standard (Erstinstallation): keine Animation
  drawn: 'off',         // gerade gezeichnete Animation (beim Überblenden noch die alte)
  SLOW: 0.7,          // Tempo der Canvas-Animationen (1 = ursprüngliches Tempo)
  FADE: 450,          // Dauer der Überblendung beim Wechsel in ms
  fadeTimer: 0,
  cv: null, g: null, w: 0, h: 0, dpr: 1,
  PAD: 16,              // so weit ragt die Fläche über die Seitenleiste hinaus, damit die Weichzeichnung am Rand gleichmäßig bleibt
  raf: 0, last: 0, t: 0, st: null,
  col: null,          // aktuelle Farbe [r, g, b] (gleitet zur Zielfarbe)
  reduce: false,
  CHECK: 3000,        // so oft prüft check() in ms, ob die Animation noch läuft
  drawnAt: 0,         // Zeitpunkt des letzten Bilds
  awake: false,       // Der Nutzer bedient das Fenster, obwohl es noch als verdeckt gilt
  pcbTime: null,      // Stand der Platinen-Animation bei der letzten Prüfung
  // Weichzeichnung der Animation in der Seitenleiste: 0 … 100 %, 100 % = BLUR_MAX px (etwas stärker als früher fest 4 px)
  BLUR_MAX: 5,
  BLUR_DEF: 80,         // Standard = bisherige Stärke (4 px)
  blur: 80,

  async init() {
    const side = $('#sidebar');
    if (!side) return;
    PcbBackdrop.init();
    this.cv = document.createElement('canvas');
    this.cv.className = 'side-anim';
    this.cv.setAttribute('aria-hidden', 'true');
    side.prepend(this.cv);
    this.g = this.cv.getContext('2d');
    const mq = matchMedia('(prefers-reduced-motion: reduce)');
    this.reduce = mq.matches;
    this.mq = mq;
    mq.addEventListener('change', () => this.check());
    new ResizeObserver(() => this.resize()).observe(side);
    document.addEventListener('visibilitychange', () => { this.awake = false; this.pcbTime = null; this.restart(); });
    setInterval(() => this.check(), this.CHECK);
    const used = () => { if (document.hidden) this.awake = true; this.check(); };
    window.addEventListener('focus', used);
    window.addEventListener('pointerdown', used, true);
    window.addEventListener('blur', () => { this.awake = false; });
    const b = parseInt(await Settings.get('SideBlur').catch(() => null), 10);
    this.setBlur(isNaN(b) ? this.BLUR_DEF : b, false);
    const v = await Settings.get('SideAnimation').catch(() => null);
    this.set(this.MODES.includes(v) ? v : 'off', false);
  },

  set(mode, save = true) {
    if (!this.MODES.includes(mode)) mode = 'off';
    if (save) Settings.set('SideAnimation', mode);
    const prev = this.mode;
    this.mode = mode;
    clearTimeout(this.fadeTimer);
    // beim ersten Aufruf (Start) oder bei „Bewegung reduzieren“ ohne Überblendung
    if (!save || prev === mode || this.reduce) { this.apply(mode, false); return; }
    // alte Animation ausblenden, dann umschalten und die neue einblenden
    const old = this.elOf(prev);
    if (old) old.style.opacity = '0';
    this.fadeTimer = setTimeout(() => this.apply(mode, true), old ? this.FADE : 0);
  },
  // Müsste die Animation laufen, steht aber? Dann neu starten
  check() {
    if (this.reduce !== this.mq.matches) {
      this.reduce = this.mq.matches;
      this.pcbTime = null;
      this.restart();
    }
    $$('.anim-hint').forEach(n => { n.hidden = !this.reduce; });
    if (this.reduce || document.hidden && !this.awake) { this.pcbTime = null; return; }
    if (this.drawn === 'pcb') this.checkPcb();
    else if (this.drawn !== 'off' && performance.now() - this.drawnAt > 1000) this.restart();
  },
  // Platine: Die Lichtpunkte bewegt der Browser selbst, hier zählt nur, ob ihre Zeit weiterläuft
  checkPcb() {
    const g = $('.pcb-pulses', PcbBackdrop.el), a = g && g.firstElementChild && g.firstElementChild.getAnimations()[0];
    const now = performance.now(), time = a ? a.currentTime : null, old = this.pcbTime;
    if (old && now - old.now < 1000) return;
    this.pcbTime = { now, time };
    if (!g || !old || time !== old.time) return;
    g.replaceWith(g.cloneNode(true));   // neu eingesetzt beginnen die Animationen von vorn
    this.pcbTime = null;
  },
  // Hinweis für die Einstellungen, nur sichtbar, wenn Windows die Animationseffekte abgeschaltet hat
  hint() {
    const n = h('<div class="hint-text warn anim-hint">In Windows sind die Animationseffekte ausgeschaltet, deshalb steht die Animation still. Einschalten: Windows-Einstellungen → Barrierefreiheit → Visuelle Effekte → Animationseffekte. Auch eine Remotedesktop-Verbindung kann sie ausschalten.</div>');
    n.hidden = !this.reduce;
    return n;
  },
  // Fläche der Animation: ändert sich mit der Breite der Seitenleiste, aber nicht mit der Höhe des Fensters
  area(old) {
    const side = $('#sidebar');
    if (!side.clientWidth || !side.clientHeight) return { w: 0, h: 0 };
    // bei der kleinsten Skalierung (75 %) passt entsprechend mehr auf den Bildschirm
    const h = Math.max(old || 0, Math.ceil(screen.height / 0.75), side.clientHeight);
    return { w: Math.ceil(side.clientWidth) + 2 * this.PAD, h: h + (h === old ? 0 : 2 * this.PAD) };
  },
  elOf(mode) {
    if (mode === 'pcb') return PcbBackdrop.el;
    if (mode === 'off') return null;
    return this.cv;
  },
  apply(mode, fadeIn) {
    this.drawn = mode;
    PcbBackdrop.show(mode === 'pcb');
    const canvas = mode !== 'pcb' && mode !== 'off';
    if (this.cv) this.cv.style.display = canvas ? '' : 'none';
    this.st = null;
    this.resize(true);
    const el = this.elOf(mode);
    if (!el) return;
    if (!fadeIn) { el.style.opacity = ''; return; }
    el.style.opacity = '0';
    void el.getBoundingClientRect();
    requestAnimationFrame(() => { el.style.opacity = ''; });
  },

  // Auswahl für die Einstellungen
  control() {
    const c = h(`<div class="seg anim-seg">${this.MODES.map(k => `<button data-k="${k}" class="${this.mode === k ? 'on' : ''}">${this.NAMES[k]}</button>`).join('')}</div>`);
    $$('button', c).forEach(b => b.onclick = () => { this.set(b.dataset.k); $$('button', c).forEach(x => x.classList.toggle('on', x === b)); });
    return c;
  },

  // Weichzeichnung setzen (live über die CSS-Variable --side-blur), gespeichert wird nur mit save
  setBlur(v, save = true) {
    v = Math.max(0, Math.min(100, Math.round(+v || 0)));
    this.blur = v;
    document.documentElement.style.setProperty('--side-blur', (v / 100 * this.BLUR_MAX).toFixed(2) + 'px');
    if (save) Settings.set('SideBlur', v);
    $$('.blur-ctl').forEach(c => { $('input', c).value = v; this.blurFill(c); });
  },
  blurFill(c) {
    const i = $('input', c);
    i.style.setProperty('--p', i.value + '%');
    $('.zoom-val', c).textContent = i.value + ' %';
    c.classList.toggle('at100', +i.value === this.BLUR_DEF);
  },
  // Schieberegler für die Einstellungen: 0 % (keine Weichzeichnung) … 100 % (stark), Markierung beim Standard.
  // Die Seitenleiste ändert sich schon beim Ziehen, gespeichert wird beim Loslassen.
  blurControl() {
    const c = h(`<div class="zoom-ctl blur-ctl" data-no-i18n style="--m:${(this.BLUR_DEF / 100).toFixed(4)}">
        <div class="zoom-track">
          <input type="range" min="0" max="100" step="5" value="${this.blur}" aria-label="Weichzeichnung">
          <div class="zoom-marks"><span class="zm-l"><span class="lbl-both"><span lang="de">Aus</span><span lang="en">Off</span></span></span><span class="zm-mid"><span class="lbl-both"><span lang="de">Standard</span><span lang="en">Default</span></span></span><span class="zm-r"><span class="lbl-both"><span lang="de">Stark</span><span lang="en">Strong</span></span></span></div>
        </div>
        <span class="pill info zoom-val">${this.blur} %</span>
        <button class="btn small-btn zoom-reset"><span class="lbl-both"><span lang="de">Zurücksetzen</span><span lang="en">Reset</span></span></button>
      </div>`);
    const i = $('input', c);
    $('.zoom-reset', c).onclick = () => this.setBlur(this.BLUR_DEF);
    i.addEventListener('input', () => {
      // in der Nähe des Standards einrasten
      if (Math.abs(i.value - this.BLUR_DEF) <= 3) i.value = this.BLUR_DEF;
      this.setBlur(i.value, false);
    });
    i.addEventListener('change', () => this.setBlur(i.value));
    this.blurFill(c);
    return c;
  },

  resize(force) {
    if (!this.cv) return;
    const { w, h } = this.area(this.h), dpr = window.devicePixelRatio || 1;
    if (!force && w === this.w && h === this.h && dpr === this.dpr) return;
    if (h !== this.h) this.st = null;
    this.w = w; this.h = h; this.dpr = dpr;
    this.cv.width = Math.max(1, Math.round(w * dpr));
    this.cv.height = Math.max(1, Math.round(h * dpr));
    this.cv.style.width = w + 'px';
    this.cv.style.height = h + 'px';
    this.restart();
    // Die neue Größe leert die Fläche: gleich neu zeichnen, sonst bliebe sie für ein Bild leer
    if (this.raf) this.frame(0, false);
  },

  restart() {
    cancelAnimationFrame(this.raf);
    clearTimeout(this.raf);
    this.raf = 0;
    if (!this.cv || this.cv.style.display === 'none' || !this.w || !this.h) return;
    this.last = 0;
    if (this.reduce || document.hidden && !this.awake) { this.frame(0, true); return; }
    // Solange der Browser das Fenster für verdeckt hält, ruft er requestAnimationFrame nicht auf
    const next = f => document.hidden ? setTimeout(() => f(performance.now()), 33) : requestAnimationFrame(f);
    this.drawnAt = performance.now();
    const loop = now => {
      if (document.hidden && !this.awake) { this.raf = 0; return; }
      this.raf = next(loop);
      if (now - this.last < 32) return;            // ca. 30 Bilder/s reichen für ruhige Bewegung
      const dt = this.last ? Math.min(0.1, (now - this.last) / 1000) : 0;
      this.last = now;
      this.drawnAt = performance.now();
      this.frame(dt, false);
    };
    this.raf = next(loop);
  },

  // Farbe des Programmbereichs als [r, g, b]
  accent() {
    const s = getComputedStyle($('#sidebar')).getPropertyValue('--accent').trim();
    const m = /^#([0-9a-f]{6})$/i.exec(s);
    if (m) { const n = parseInt(m[1], 16); return [n >> 16, (n >> 8) & 255, n & 255]; }
    const r = /rgba?\(\s*([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)/.exec(s);
    return r ? [+r[1], +r[2], +r[3]] : [91, 140, 255];
  },
  rgba(a, mix = 0) {
    const [r, g, b] = this.col.map(v => v + (255 - v) * mix);
    return `rgba(${r | 0},${g | 0},${b | 0},${a.toFixed(3)})`;
  },

  frame(dt, still) {
    const tgt = this.accent();
    if (!this.col) this.col = tgt.slice();
    const k = still ? 1 : Math.min(1, dt * 3);
    this.col = this.col.map((v, i) => v + (tgt[i] - v) * k);
    dt *= this.SLOW;
    this.t += dt;
    const g = this.g, dark = document.documentElement.dataset.theme === 'dark';
    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    g.clearRect(0, 0, this.w, this.h);
    const f = this[this.drawn];
    if (typeof f === 'function') f.call(this, g, this.w, this.h, dt, dark ? 1.4 : 1);
  },

  rnd(seed) {
    let s = seed >>> 0;
    return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  },

  // ---------------------------------------------------------------- Oszilloskop
  scope(g, w, h, dt, L) {
    if (!this.st) {
      const r = this.rnd(7);
      // Kanäle gleichmäßig über die Höhe; jeder hat eine eigene Signalform
      const kinds = ['sine', 'square', 'am', 'saw'];
      const n = Math.max(2, Math.round(h / 220));
      this.st = {
        ch: Array.from({ length: n }, (_, i) => ({ kind: kinds[i % kinds.length], y: h * (i + 0.5) / n, amp: Math.min(26, h / n * 0.28), f: 0.018 + r() * 0.02, ph: r() * 6 })),
        sweep: 0,
      };
    }
    const S = this.st, div = 36;
    // Messraster mit feinen Teilstrichen auf den Mittellinien
    g.lineWidth = 1;
    g.strokeStyle = this.rgba(0.05 * L);
    g.beginPath();
    for (let x = (w % div) / 2; x <= w; x += div) { g.moveTo(x + 0.5, 0); g.lineTo(x + 0.5, h); }
    for (let y = (h % div) / 2; y <= h; y += div) { g.moveTo(0, y + 0.5); g.lineTo(w, y + 0.5); }
    g.stroke();
    g.strokeStyle = this.rgba(0.07 * L);
    g.beginPath();
    for (const c of S.ch) for (let x = 0; x <= w; x += div / 5) { g.moveTo(x + 0.5, c.y - 2); g.lineTo(x + 0.5, c.y + 2); }
    g.stroke();

    // Strahl läuft von links nach rechts; hinter ihm verblasst die Spur
    const period = 7;
    S.sweep = (S.sweep + dt / period) % 1;
    const sx = S.sweep * (w + 40) - 20;
    const val = (c, x) => {
      const p = x * c.f + c.ph + this.t * 0.25;
      switch (c.kind) {
        case 'square': { const s = Math.sin(p); return Math.tanh(s * 6); }
        case 'am': return Math.sin(p * 2.2) * (0.35 + 0.65 * Math.abs(Math.sin(p * 0.18)));
        case 'saw': { const q = (p / (Math.PI * 2)) % 1; return q < 0.85 ? q / 0.85 * 2 - 1 : 1 - (q - 0.85) / 0.15 * 2; }
        default: return Math.sin(p) * 0.8 + Math.sin(p * 3.1) * 0.15;
      }
    };
    g.lineWidth = 1.6;
    g.lineJoin = 'round';
    const step = 3, seg = 18;
    for (const c of S.ch) {
      // in kurzen Abschnitten zeichnen, damit die Helligkeit mit dem Abstand zum Strahl abnimmt
      for (let x0 = 0; x0 < w; x0 += seg) {
        let age = (sx - x0) / (w + 40);
        if (age < 0) age += 1;
        const a = (0.07 + 0.15 * Math.pow(1 - age, 2)) * L;
        g.strokeStyle = this.rgba(a);
        g.beginPath();
        for (let x = x0; x <= Math.min(w, x0 + seg); x += step) {
          const y = c.y - val(c, x) * c.amp;
          x === x0 ? g.moveTo(x, y) : g.lineTo(x, y);
        }
        g.stroke();
      }
      // Leuchtpunkt am Strahl
      if (sx >= 0 && sx <= w) {
        const y = c.y - val(c, sx) * c.amp;
        const gr = g.createRadialGradient(sx, y, 0, sx, y, 9);
        gr.addColorStop(0, this.rgba(0.45 * L, 0.4));
        gr.addColorStop(1, this.rgba(0));
        g.fillStyle = gr;
        g.fillRect(sx - 9, y - 9, 18, 18);
      }
    }
  },

  // ---------------------------------------------------------------- Netzwerk
  net(g, w, h, dt, L) {
    if (!this.st) {
      const r = this.rnd(11);
      const n = Math.max(10, Math.round(w * h / 5200));
      this.st = {
        nodes: Array.from({ length: n }, () => {
          const a = r() * Math.PI * 2, v = 4 + r() * 7;
          return { x: r() * w, y: r() * h, vx: Math.cos(a) * v, vy: Math.sin(a) * v, s: 1.2 + r() * 1.6 };
        }),
        sig: [], next: 1.5, r,
      };
    }
    const S = this.st, R = Math.min(110, Math.max(70, w * 0.5));
    for (const p of S.nodes) {
      p.x += p.vx * dt; p.y += p.vy * dt;
      if (p.x < -10) p.x = w + 10; else if (p.x > w + 10) p.x = -10;
      if (p.y < -10) p.y = h + 10; else if (p.y > h + 10) p.y = -10;
    }
    // Kanten
    g.lineWidth = 1;
    const N = S.nodes, edges = [];
    for (let i = 0; i < N.length; i++) for (let j = i + 1; j < N.length; j++) {
      const d = Math.hypot(N[i].x - N[j].x, N[i].y - N[j].y);
      if (d > R) continue;
      edges.push([i, j]);
      g.strokeStyle = this.rgba(0.13 * L * (1 - d / R));
      g.beginPath(); g.moveTo(N[i].x, N[i].y); g.lineTo(N[j].x, N[j].y); g.stroke();
    }
    // Knoten
    g.fillStyle = this.rgba(0.2 * L);
    for (const p of N) { g.beginPath(); g.arc(p.x, p.y, p.s, 0, Math.PI * 2); g.fill(); }
    // ab und zu ein Signal, das über eine Kante läuft
    S.next -= dt;
    if (S.next <= 0 && edges.length) {
      const [a, b] = edges[Math.floor(S.r() * edges.length)];
      S.sig.push(S.r() < 0.5 ? { a, b, t: 0 } : { a: b, b: a, t: 0 });
      S.next = 1.2 + S.r() * 2.5;
    }
    S.sig = S.sig.filter(s => (s.t += dt / 1.6) < 1);
    for (const s of S.sig) {
      const A = N[s.a], B = N[s.b];
      if (Math.hypot(A.x - B.x, A.y - B.y) > R * 1.2) continue;
      const x = A.x + (B.x - A.x) * s.t, y = A.y + (B.y - A.y) * s.t;
      const al = Math.sin(s.t * Math.PI) * 0.55 * L;
      const gr = g.createRadialGradient(x, y, 0, x, y, 7);
      gr.addColorStop(0, this.rgba(al, 0.4));
      gr.addColorStop(1, this.rgba(0));
      g.fillStyle = gr;
      g.fillRect(x - 7, y - 7, 14, 14);
    }
  },

  // ---------------------------------------------------------------- Datenregen
  rain(g, w, h, dt, L) {
    const CW = 16, CH = 17, CHARS = '0123456789ABCDEF';
    if (!this.st) {
      this.st = { r: this.rnd(23), cols: [] };
    }
    const S = this.st;
    // eine breitere Seitenleiste bekommt weitere Spalten, die vorhandenen laufen weiter
    while (S.cols.length < Math.ceil(w / CW)) {
      S.cols.push({
        y: S.r() * (h + 300) - 150, v: 14 + S.r() * 22, len: 6 + Math.floor(S.r() * 10),
        ch: Array.from({ length: Math.ceil(h / CH) + 20 }, () => CHARS[Math.floor(S.r() * 16)]),
      });
    }
    S.font = S.font || `500 12px ${getComputedStyle(document.body).getPropertyValue('--mono').trim() || 'Consolas, monospace'}`;
    g.font = S.font;
    g.textAlign = 'center';
    g.textBaseline = 'middle';
    S.cols.forEach((c, i) => {
      c.y += c.v * dt;
      if (c.y - c.len * CH > h) { c.y = -S.r() * 200; c.v = 14 + S.r() * 22; c.len = 6 + Math.floor(S.r() * 10); }
      // ab und zu wechselt ein Zeichen
      if (S.r() < dt * 1.5) c.ch[Math.floor(S.r() * c.ch.length)] = CHARS[Math.floor(S.r() * 16)];
      const x = i * CW + CW / 2 + (w % CW) / 2 - CW / 2;
      const head = Math.floor(c.y / CH);
      for (let k = 0; k < c.len; k++) {
        const row = head - k;
        const y = row * CH + CH / 2;
        if (y < -CH || y > h + CH) continue;
        const a = (k === 0 ? 0.34 : 0.16 * (1 - k / c.len)) * L;
        g.fillStyle = this.rgba(a, k === 0 ? 0.35 : 0);
        g.fillText(c.ch[((row % c.ch.length) + c.ch.length) % c.ch.length], x, y);
      }
    });
  },
};
