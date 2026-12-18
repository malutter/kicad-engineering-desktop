// Seitenleiste: Leiterbahnen einer Platine im Hintergrund, schräg (45°) verlaufend, mit Durchkontaktierungen.
// In regelmäßigen Abständen schießt ein kurzer Lichtblitz durch eine Bahn (fließender Strom). Farbe = Farbe des
// aktuellen Programmbereichs (--accent), die Bahnen werden bei jeder Größenänderung der Seitenleiste neu gelegt.
const PcbBackdrop = {
  el: null,
  w: 0,
  h: 0,

  init() {
    const side = $('#sidebar');
    if (!side) return;
    this.el = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
    this.el.classList.add('side-pcb');
    this.el.setAttribute('aria-hidden', 'true');
    side.prepend(this.el);
    const ro = new ResizeObserver(() => this.layout());
    ro.observe(side);
    this.layout();
  },

  // fester Zufall, damit das Muster bei gleicher Größe gleich bleibt
  rng(seed) {
    let s = seed >>> 0;
    return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
  },

  layout() {
    const side = $('#sidebar');
    const w = Math.ceil(side.clientWidth), h = Math.ceil(side.clientHeight);
    if (!w || !h || (Math.abs(w - this.w) < 2 && Math.abs(h - this.h) < 40)) return;
    this.w = w; this.h = h;
    const r = this.rng(20251218);
    const svg = this.el;
    svg.setAttribute('viewBox', `0 0 ${w} ${h}`);
    svg.setAttribute('width', w);
    svg.setAttribute('height', h);
    const traces = [], pulses = [], vias = [];
    const gap = 9;
    // Bündel paralleler Bahnen: Grundform aus 45°-Abschnitten und senkrechten Stücken, von unten links nach oben rechts
    for (let y = h + 40, b = 0; y > -h * 0.2; y -= 150 + r() * 110, b++) {
      const n = 2 + Math.floor(r() * 3);
      const x0 = -30 - r() * 40;
      const pts = [[x0, y]];
      let x = x0, yy = y;
      while (x < w + 30 && yy > -60) {
        const d = 30 + r() * 70;
        x += d; yy -= d;                       // schräg nach oben rechts
        pts.push([x, yy]);
        if (r() < 0.6) { yy -= 20 + r() * 50; pts.push([x, yy]); }   // senkrechtes Stück
        else if (r() < 0.5) { x += 18 + r() * 30; pts.push([x, yy]); } // waagerechtes Stück
      }
      for (let k = 0; k < n; k++) {
        const dx = k * gap;
        // jede Bahn endet an einer anderen Stelle mit einer Durchkontaktierung
        const cut = Math.max(2, pts.length - Math.floor(r() * Math.min(3, pts.length - 2)));
        const p = pts.slice(0, cut).map(([a, c]) => [a + dx, c]);
        const d = 'M' + p.map(q => q[0].toFixed(1) + ' ' + q[1].toFixed(1)).join(' L');
        traces.push(d);
        const end = p[p.length - 1];
        if (end[0] > -10 && end[0] < w + 10 && end[1] > -10 && end[1] < h + 10) vias.push(end);
        // nicht jede Bahn bekommt einen Blitz; Dauer und Versatz zufällig, damit sie sich abwechseln
        if (r() < 0.55) {
          const dur = 7 + r() * 9;
          pulses.push({ d, dur, delay: -r() * dur + (b % 3) * 1.3 });
        }
      }
    }
    svg.innerHTML =
      `<g class="pcb-traces">${traces.map(d => `<path d="${d}"/>`).join('')}</g>`
      + `<g class="pcb-vias">${vias.map(v => `<circle cx="${v[0].toFixed(1)}" cy="${v[1].toFixed(1)}" r="3.2"/>`).join('')}</g>`
      + `<g class="pcb-pulses">${pulses.map(p => `<path d="${p.d}" pathLength="100" style="animation-duration:${p.dur.toFixed(2)}s;animation-delay:${p.delay.toFixed(2)}s"/>`).join('')}</g>`;
  },
};
