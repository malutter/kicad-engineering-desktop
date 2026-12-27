// Seitenleiste: schematische Platine im Hintergrund. Bausteine (ICs mit Pins an den Seiten, kleine Zweipol-Bauteile,
// eine Stiftleiste) werden auf einem Raster platziert und mit einem einfachen Router verbunden: Bahnen laufen
// waagerecht, senkrecht und unter 45° in alle Richtungen, verlassen die Pads senkrecht zur Gehäusekante, kreuzen
// sich auf derselben Lage nie und wechseln über Durchkontaktierungen auf die Unterseite (blasser dargestellt).
// Ab und zu läuft langsam ein Lichtpunkt eine Verbindung entlang (fließender Strom). Farbe = Farbe des aktuellen
// Programmbereichs (--accent). Das Muster gilt für die volle Höhe des Bildschirms (SideAnim.area)
// und wird nur neu gelegt, wenn sich die Breite der Seitenleiste ändert.
const PcbBackdrop = {
  el: null,
  w: 0,
  h: 0,
  G: 10,            // Rasterabstand in px
  SPEED: 38,        // Geschwindigkeit des Lichtpunkts in px/s
  timer: 0,

  init() {
    const side = $('#sidebar');
    if (!side) return;
    this.el = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    this.el.classList.add('side-pcb');
    this.el.setAttribute('aria-hidden', 'true');
    side.prepend(this.el);
    const ro = new ResizeObserver(() => { clearTimeout(this.timer); this.timer = setTimeout(() => this.layout(), 120); });
    ro.observe(side);
    this.layout();
  },

  // ein- und ausblenden (Auswahl unter Einstellungen → Darstellung → Animation)
  show(on) {
    if (!this.el) return;
    this.el.style.display = on ? '' : 'none';
    if (on) { this.w = 0; this.layout(); }
  },

  // fester Zufall, damit das Muster bei gleicher Größe gleich bleibt
  rng(seed) {
    let s = seed >>> 0;
    return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  },

  // 8 Richtungen, im Uhrzeigersinn ab „rechts“
  DIRS: [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]],

  layout() {
    const side = $('#sidebar');
    if (!side || !this.el) return;
    const { w, h } = SideAnim.area(this.h);
    if (this.el.style.display === 'none') return;
    if (!w || !h || (Math.abs(w - this.w) < 2 && h === this.h)) return;
    this.w = w; this.h = h;
    const svg = this.el;
    svg.setAttribute('viewBox', `0 0 ${w} ${h}`);
    svg.setAttribute('width', w);
    svg.setAttribute('height', h);
    svg.innerHTML = this.build(w, h);
  },

  build(w, h) {
    const r = this.rng(20261218), G = this.G, D = this.DIRS;
    const ri = (a, b) => a + Math.floor(r() * (b - a + 1));
    // Raster reicht zwei Felder über den Rand hinaus, damit Bahnen die Seitenleiste verlassen können
    const M = 2, NX = Math.floor(w / G) + 2 * M + 1, NY = Math.floor(h / G) + 2 * M + 1;
    const X = i => (i - M) * G + (w % G) / 2, Y = j => (j - M) * G + (h % G) / 2;
    const idx = (i, j) => j * NX + i;
    const inGrid = (i, j) => i >= 0 && j >= 0 && i < NX && j < NY;
    // Belegung je Lage: 0 frei, -1 Gehäuse/Sperrfläche, sonst Netz-Nr. + 1; diagonale Schritte belegen ihr Feld
    const occ = [new Int32Array(NX * NY), new Int32Array(NX * NY)];
    const diag = [new Int32Array(NX * NY), new Int32Array(NX * NY)];
    const keep = new Uint8Array(NX * NY);        // Platzierung: belegte Felder inkl. Abstand

    // ---------------------------------------------------------------- Bauteile platzieren
    const parts = [], pads = [];
    const free = (i0, j0, i1, j1) => {
      if (i0 < M + 1 || j0 < M + 1 || i1 > NX - M - 2 || j1 > NY - M - 2) return false;
      for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) if (keep[idx(i, j)]) return false;
      return true;
    };
    const reserve = (i0, j0, i1, j1, pad) => {
      for (let j = j0 - pad; j <= j1 + pad; j++) for (let i = i0 - pad; i <= i1 + pad; i++) if (inGrid(i, j)) keep[idx(i, j)] = 1;
    };
    const addPad = (part, i, j, dir, shape) => {
      const p = { i, j, dir, shape, part, net: 0 };
      pads.push(p); part.pads.push(p);
      occ[0][idx(i, j)] = -2;                    // Pad: nur für das eigene Netz erreichbar
      return p;
    };
    const tryPlace = (bw, bh, ring, sides, kind) => {
      for (let t = 0; t < 60; t++) {
        const i0 = ri(M + 1, NX - M - 2 - bw), j0 = ri(M + 1, NY - M - 2 - bh);
        const i1 = i0 + bw, j1 = j0 + bh;
        if (!free(i0 - ring, j0 - ring, i1 + ring, j1 + ring)) continue;
        reserve(i0, j0, i1, j1, ring + 2);
        const part = { kind, i0, j0, i1, j1, pads: [] };
        parts.push(part);
        // Gehäuse sperrt die Oberseite
        for (let j = j0; j <= j1; j++) for (let i = i0; i <= i1; i++) occ[0][idx(i, j)] = -1;
        if (kind === 'ic') {
          // Pins eine Rasterreihe außerhalb des Gehäuses, Ecken frei
          if (sides.includes('l')) for (let j = j0 + 1; j < j1; j++) addPad(part, i0 - 1, j, 4, 'h');
          if (sides.includes('r')) for (let j = j0 + 1; j < j1; j++) addPad(part, i1 + 1, j, 0, 'h');
          if (sides.includes('t')) for (let i = i0 + 1; i < i1; i++) addPad(part, i, j0 - 1, 6, 'v');
          if (sides.includes('b')) for (let i = i0 + 1; i < i1; i++) addPad(part, i, j1 + 1, 2, 'v');
        } else if (kind === 'rc') {
          if (bw >= bh) { addPad(part, i0 - 1, j0, 4, 'h'); addPad(part, i1 + 1, j0, 0, 'h'); }
          else { addPad(part, i0, j0 - 1, 6, 'v'); addPad(part, i0, j1 + 1, 2, 'v'); }
        } else if (kind === 'hdr') {
          // Stiftleiste: runde Pads auf dem Raster, Bahnen gehen nach rechts oder links ab
          for (let j = j0; j <= j1; j += 2) addPad(part, i0 - 1, j, 4, 'o');
        }
        return part;
      }
      return null;
    };

    const area = w * h, narrow = w < 140;
    const nIc = narrow ? Math.max(1, Math.round(h / 700)) : Math.max(1, Math.round(area / 70000));
    for (let k = 0; k < nIc; k++) {
      const quad = !narrow && r() < 0.45;
      const s = quad ? ri(5, 7) : ri(4, 7);
      const bw = quad ? s : ri(3, 4), bh = s;
      tryPlace(bw, bh, 2, quad ? 'lrtb' : 'lr', 'ic');
    }
    if (!narrow && h > 700) tryPlace(0, ri(3, 5) * 2, 2, '', 'hdr');
    const nRc = Math.max(2, Math.round(area / 20000));
    for (let k = 0; k < nRc; k++) {
      const horiz = r() < 0.6;
      tryPlace(horiz ? 1 : 0, horiz ? 0 : 1, 1, '', 'rc');
    }

    // ---------------------------------------------------------------- Router (A* auf dem Raster, 8 Richtungen)
    // Kosten: gerade 1, diagonal √2, 45°-Knick +0,6, 90°-Knick +2,5; schärfere Knicke sind verboten.
    const N = NX * NY;
    const route = (layer, net, start, sdir, goals, maxExp) => {
      const o = occ[layer], dg = diag[layer];
      const g = new Float32Array(N * 8).fill(Infinity);
      const from = new Int32Array(N * 8).fill(-1);
      const heap = [];
      const push = (f, s) => {
        heap.push([f, s]); let c = heap.length - 1;
        while (c > 0) { const p = (c - 1) >> 1; if (heap[p][0] <= heap[c][0]) break; [heap[p], heap[c]] = [heap[c], heap[p]]; c = p; }
      };
      const pop = () => {
        const top = heap[0], last = heap.pop();
        if (heap.length) {
          heap[0] = last; let c = 0;
          for (;;) {
            const a = 2 * c + 1, b = a + 1; let m = c;
            if (a < heap.length && heap[a][0] < heap[m][0]) m = a;
            if (b < heap.length && heap[b][0] < heap[m][0]) m = b;
            if (m === c) break; [heap[m], heap[c]] = [heap[c], heap[m]]; c = m;
          }
        }
        return top;
      };
      const gmap = new Map(goals.map(q => [idx(q.i, q.j), q]));
      const gx = goals.map(q => q.i), gy = goals.map(q => q.j);
      const hcost = (i, j) => {
        if (goals.length > 8) return Math.min(i, j, NX - 1 - i, NY - 1 - j);   // Ziel: irgendwo am Rand
        let best = Infinity;
        for (let k = 0; k < gx.length; k++) {
          const dx = Math.abs(i - gx[k]), dy = Math.abs(j - gy[k]);
          best = Math.min(best, Math.max(dx, dy) + 0.414 * Math.min(dx, dy));
        }
        return best;
      };
      const isGoal = (c, d) => { const q = gmap.get(c); return q && (q.dir == null || q.dir === d) ? q : null; };
      // vom Pad aus nur in Richtung sdir, von einer Durchkontaktierung aus in alle Richtungen
      for (let d = 0; d < 8; d++) {
        if (start.pad && d !== sdir) continue;
        const s = idx(start.i, start.j) * 8 + d;
        g[s] = 0; push(hcost(start.i, start.j), s);
      }
      let exp = 0;
      while (heap.length && exp++ < maxExp) {
        const [, s] = pop();
        const c = s >> 3, d = s & 7, ci = c % NX, cj = (c / NX) | 0;
        const goal = c !== idx(start.i, start.j) && isGoal(c, d);
        if (goal) {
          const path = [];
          for (let t = s; t >= 0; t = from[t]) path.push(t >> 3);
          return { cells: path.reverse(), goal };
        }
        // vom Startpad nur senkrecht zur Gehäusekante weg
        const turns = g[s] === 0 && start.pad ? [0] : [0, 1, -1, 2, -2];
        for (const tn of turns) {
          const nd = (d + tn + 8) & 7, [dx, dy] = D[nd];
          const ni = ci + dx, nj = cj + dy;
          if (!inGrid(ni, nj)) continue;
          const nc = idx(ni, nj), v = o[nc];
          const tgt = gmap.get(nc);
          if (tgt) { if (tgt.dir != null && tgt.dir !== nd) continue; }
          else if (v !== 0 && v !== net + 1 && v !== -3 - net) continue;
          if (dx && dy) {
            // diagonale Schritte dürfen sich im selben Feld nicht kreuzen
            const sq = idx(Math.min(ci, ni), Math.min(cj, nj));
            if (dg[sq] && dg[sq] !== net + 1) continue;
            if (o[idx(ni, cj)] === -1 || o[idx(ci, nj)] === -1) continue;   // nicht über Gehäuseecken schneiden
          }
          const cost = g[s] + (dx && dy ? 1.414 : 1) + (Math.abs(tn) === 1 ? 0.6 : tn ? 2.5 : 0);
          const ns = nc * 8 + nd;
          if (cost < g[ns]) { g[ns] = cost; from[ns] = s; push(cost + hcost(ni, nj), ns); }
        }
      }
      return null;
    };
    const commit = (layer, net, cells) => {
      for (let k = 0; k < cells.length; k++) {
        const c = cells[k];
        if (occ[layer][c] === 0) occ[layer][c] = net + 1;
        if (k) {
          const a = cells[k - 1], ai = a % NX, aj = (a / NX) | 0, bi = c % NX, bj = (c / NX) | 0;
          if (ai !== bi && aj !== bj) diag[layer][idx(Math.min(ai, bi), Math.min(aj, bj))] = net + 1;
        }
      }
    };
    // Abstand zu fremden Durchkontaktierungen: Nachbarfelder sperren
    const placeVia = (i, j, net) => {
      for (const L of [0, 1]) {
        occ[L][idx(i, j)] = net + 1;
        for (const [dx, dy] of D) { const c = idx(i + dx, j + dy); if (inGrid(i + dx, j + dy) && occ[L][c] === 0) occ[L][c] = -3 - net; }
      }
    };

    const segs = [], vias = [];
    let net = 0;
    const toPts = cells => cells.map(c => [X(c % NX), Y((c / NX) | 0)]);
    const padGoal = p => ({ i: p.i, j: p.j, dir: (p.dir + 4) & 7, pad: p });
    const viaSpot = (p, len) => {
      const [dx, dy] = D[p.dir];
      return { i: p.i + dx * len, j: p.j + dy * len };
    };
    const okVia = q => {
      if (!inGrid(q.i, q.j) || q.i < 1 || q.j < 1 || q.i > NX - 2 || q.j > NY - 2) return false;
      for (const L of [0, 1]) for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if (occ[L][idx(q.i + dx, q.j + dy)]) return false;
      return true;
    };
    const edgeGoals = () => {
      const g = [];
      for (let i = 0; i < NX; i += 1) { g.push({ i, j: 0 }); g.push({ i, j: NY - 1 }); }
      for (let j = 0; j < NY; j += 1) { g.push({ i: 0, j }); g.push({ i: NX - 1, j }); }
      return g;
    };

    // ---------------------------------------------------------------- Netze
    const distP = (a, b) => Math.hypot(a.i - b.i, a.j - b.j);
    const order = pads.slice().sort(() => r() - 0.5);
    for (const a of order) {
      if (a.net) continue;
      const roll = r();
      net++;
      a.net = net;
      if (roll < 0.42) {
        // Pad zu Pad auf der Oberseite: Ziel ist ein freies Pad eines nahen anderen Bauteils
        const cands = pads.filter(b => !b.net && b.part !== a.part).sort((x, y) => distP(a, x) - distP(a, y)).slice(0, 4);
        if (!cands.length) { a.net = 0; continue; }
        const b = cands[Math.floor(r() * cands.length)];
        const res = route(0, net, { i: a.i, j: a.j, pad: true }, a.dir, [padGoal(b)], 9000);
        if (!res) { a.net = 0; continue; }
        b.net = net;
        commit(0, net, res.cells);
        segs.push({ L: 0, pts: toPts(res.cells), net });
      } else if (roll < 0.84) {
        // Fanout: kurzes Stück zur Durchkontaktierung, auf der Unterseite weiter zu einem anderen Pad oder vom Rand weg
        const spot = viaSpot(a, ri(2, 3));
        if (!okVia(spot)) { a.net = 0; continue; }
        const res = route(0, net, { i: a.i, j: a.j, pad: true }, a.dir, [spot], 400);
        if (!res) { a.net = 0; continue; }
        commit(0, net, res.cells);
        placeVia(spot.i, spot.j, net);
        vias.push(spot);
        segs.push({ L: 0, pts: toPts(res.cells), net });
        // Unterseite: zu einem anderen Fanout eines weiter entfernten Bauteils oder hinaus aus der Seitenleiste
        const far = pads.filter(b => !b.net && b.part !== a.part && distP(a, b) > 8).sort(() => r() - 0.5)[0];
        let goals, bPad = null, bSpot = null;
        if (far && r() < 0.6) {
          bSpot = viaSpot(far, ri(2, 3));
          if (okVia(bSpot)) { goals = [bSpot]; bPad = far; }
        }
        if (!goals) goals = edgeGoals();
        const res2 = route(1, net, spot, 0, goals, 12000);
        if (!res2) continue;
        commit(1, net, res2.cells);
        segs.push({ L: 1, pts: toPts(res2.cells), net });
        if (bPad) {
          placeVia(bSpot.i, bSpot.j, net);
          vias.push(bSpot);
          const res3 = route(0, net, { i: bPad.i, j: bPad.j, pad: true }, bPad.dir, [bSpot], 400);
          if (res3) {
            bPad.net = net;
            commit(0, net, res3.cells);
            segs.push({ L: 0, pts: toPts(res3.cells).reverse(), net });
          }
        }
      } else if (roll < 0.93) {
        // auf der Oberseite aus der Seitenleiste hinaus
        const res = route(0, net, { i: a.i, j: a.j, pad: true }, a.dir, edgeGoals(), 6000);
        if (!res) { a.net = 0; continue; }
        commit(0, net, res.cells);
        segs.push({ L: 0, pts: toPts(res.cells), net });
      } else {
        a.net = 0;   // ein paar Pins bleiben frei
      }
    }
    // einzelne Durchkontaktierungen (Masse-Stitching) in freien Bereichen
    const nStitch = Math.round(area / 22000);
    for (let k = 0, t = 0; k < nStitch && t < 200; t++) {
      const q = { i: ri(M + 1, NX - M - 2), j: ri(M + 1, NY - M - 2) };
      if (!okVia(q) || keep[idx(q.i, q.j)]) continue;
      placeVia(q.i, q.j, 9999); vias.push(q); k++;
    }

    // ---------------------------------------------------------------- Zeichnen
    // Pfad aus Rasterpunkten -> nur die Eckpunkte
    const pathD = pts => {
      const c = [pts[0]];
      for (let k = 1; k < pts.length - 1; k++) {
        const [ax, ay] = pts[k - 1], [bx, by] = pts[k], [cx, cy] = pts[k + 1];
        if ((bx - ax) * (cy - by) - (by - ay) * (cx - bx) !== 0) c.push(pts[k]);
      }
      if (pts.length > 1) c.push(pts[pts.length - 1]);
      return 'M' + c.map(q => q[0].toFixed(1) + ' ' + q[1].toFixed(1)).join(' L');
    };
    const len = pts => { let s = 0; for (let k = 1; k < pts.length; k++) s += Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]); return s; };

    const top = [], bot = [];
    for (const s of segs) (s.L ? bot : top).push(`<path d="${pathD(s.pts)}"/>`);

    // Lichtpunkte: nur wenige Netze, langsam, mit langer Pause; Richtung je Netz zufällig
    const nets = {};
    for (const s of segs) (nets[s.net] = nets[s.net] || []).push(s);
    const pulseNets = Object.values(nets).filter(v => len(v.flatMap(s => s.pts)) > 80).sort(() => r() - 0.5);
    const nPulse = Math.max(2, Math.round(h / 180));
    const pulses = [];
    pulseNets.slice(0, nPulse).forEach((v, k) => {
      // Netz als ein durchgehender Pfad (Abschnitte sind in Reihenfolge Pad → Via → Unterseite → Via → Pad)
      let pts = v.flatMap((s, n) => n ? s.pts.slice(1) : s.pts);
      if (r() < 0.5) pts = pts.slice().reverse();
      const L = len(pts), travel = L / this.SPEED;
      const dur = travel / 0.35 + 8 + r() * 10;     // Lichtpunkt läuft in den ersten 35 %, dann Pause
      const delay = -(k * dur / nPulse) - r() * 3;
      pulses.push(`<path d="${pathD(pts)}" style="--l:${Math.ceil(L)}px;animation-duration:${dur.toFixed(2)}s;animation-delay:${delay.toFixed(2)}s"/>`);
    });

    const bodies = parts.map(p => {
      const x0 = X(p.i0) - G * 0.45, y0 = Y(p.j0) - G * 0.45, x1 = X(p.i1) + G * 0.45, y1 = Y(p.j1) + G * 0.45;
      if (p.kind === 'ic') {
        return `<rect class="pcb-ic" x="${x0.toFixed(1)}" y="${y0.toFixed(1)}" width="${(x1 - x0).toFixed(1)}" height="${(y1 - y0).toFixed(1)}" rx="2"/>`
          + `<circle class="pcb-pin1" cx="${(x0 + 5).toFixed(1)}" cy="${(y0 + 5).toFixed(1)}" r="1.6"/>`;
      }
      if (p.kind === 'hdr') {
        return `<rect class="pcb-silk" x="${(X(p.i0 - 1) - G * 0.6).toFixed(1)}" y="${(Y(p.j0) - G * 0.6).toFixed(1)}" width="${(G * 1.2).toFixed(1)}" height="${(Y(p.j1) - Y(p.j0) + G * 1.2).toFixed(1)}" rx="1.5"/>`;
      }
      return `<rect class="pcb-rc" x="${x0.toFixed(1)}" y="${y0.toFixed(1)}" width="${(x1 - x0).toFixed(1)}" height="${(y1 - y0).toFixed(1)}" rx="1"/>`;
    }).join('');
    const padSvg = pads.map(p => {
      const x = X(p.i), y = Y(p.j);
      if (p.shape === 'o') return `<circle class="pcb-thpad" cx="${x}" cy="${y}" r="3.6"/>`;
      const pw = p.shape === 'h' ? 6 : 3.6, ph = p.shape === 'h' ? 3.6 : 6;
      return `<rect x="${(x - pw / 2).toFixed(1)}" y="${(y - ph / 2).toFixed(1)}" width="${pw}" height="${ph}" rx=".8"/>`;
    }).join('');

    return `<g class="pcb-traces bot">${bot.join('')}</g>`
      + `<g class="pcb-parts">${bodies}</g>`
      + `<g class="pcb-traces">${top.join('')}</g>`
      + `<g class="pcb-pads">${padSvg}</g>`
      + `<g class="pcb-vias">${vias.map(v => `<circle cx="${X(v.i)}" cy="${Y(v.j)}" r="3"/>`).join('')}</g>`
      + `<g class="pcb-pulses">${pulses.join('')}</g>`;
  },
};
