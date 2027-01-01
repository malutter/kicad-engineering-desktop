// Erweiterungen: Einstellungen, Schnellsuche, Preisverlauf, eigenes Lager, Verwendung,
// Projekt prüfen mit Kosten, Fertigungspaket, Revision, Platinenbild,
// Update-Prüfung, automatische Preisprüfung

// ================================================================== kleine Hilfen
function deNum(s) {
  s = String(s || '').trim();
  if (!s || s === '-') return NaN;
  return parseFloat(s.replace(/[^\d.,-]/g, '').replace(/\./g, '').replace(',', '.'));
}
function deStock(s) { const d = String(s || '').replace(/\D/g, ''); return d ? parseInt(d, 10) : -1; }
function euro(v, d = 2) { return isNaN(v) ? '–' : v.toLocaleString('de-DE', { minimumFractionDigits: d, maximumFractionDigits: d }) + ' €'; }
function partKey(p) { return p.library + ':' + p.symbol; }
// knapp am Lager: kein Lieferant und auch nicht das eigene Lager hat mindestens min Stück;
// ohne Angaben der Lieferanten (alle < 0) gilt ein Bauteil nicht als knapp
function stockLow(dist, own, min) {
  const best = Math.max(-1, ...dist.filter(v => v >= 0));
  if (best < 0) return false;
  return Math.max(best, own >= 0 ? own : -1) < min;
}
function dot(level) { return `<span class="amp amp-${level}"></span>`; }

// Verlaufslinie als SVG (Werte über die Zeit)
function sparkline(points, key, opts = {}) {
  const pts = points.filter(p => !isNaN(p[key]) && p[key] >= 0);
  if (pts.length < 2) return `<div class="muted small">${pts.length ? 'erst ein Messpunkt' : 'keine Daten'}</div>`;
  const W = opts.w || 240, H = opts.h || 54, pad = 4;
  const xs = pts.map(p => p.t), ys = pts.map(p => p[key]);
  const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  const sx = t => pad + (x1 === x0 ? 0 : (t - x0) / (x1 - x0)) * (W - 2 * pad);
  const sy = v => H - pad - (y1 === y0 ? 0.5 : (v - y0) / (y1 - y0)) * (H - 2 * pad);
  const d = pts.map((p, i) => (i ? 'L' : 'M') + sx(p.t).toFixed(1) + ' ' + sy(p[key]).toFixed(1)).join(' ');
  const last = pts[pts.length - 1];
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}"><path d="${d}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/>`
    + `<circle cx="${sx(last.t).toFixed(1)}" cy="${sy(last[key]).toFixed(1)}" r="3" fill="currentColor"/></svg>`;
}

// Lagerverlauf mit Achsen: x = Datum der Preisberichte, y = Stück. Jeder Punkt zeigt beim Überfahren
// (bzw. angeheftet per Klick) Datum und Lagerbestand. Zeichnet in die Breite des Rahmens und passt sich an.
function compactNum(v) {
  const a = Math.abs(v);
  const f = (x, d) => x.toLocaleString('de-DE', { maximumFractionDigits: d });
  if (a >= 1e6) return f(v / 1e6, a >= 1e7 ? 0 : 1) + 'M';
  if (a >= 1e4) return f(v / 1e3, 0) + 'k';
  return f(v, 0);
}
function niceStep(raw) {
  if (!(raw > 0)) return 1;
  const p = Math.pow(10, Math.floor(Math.log10(raw)));
  const m = raw / p;
  return Math.max(1, (m <= 1 ? 1 : m <= 2 ? 2 : m <= 2.5 ? 2.5 : m <= 5 ? 5 : 10) * p);
}
// Lager einer Bezugsquelle (n = 1 Hauptquelle, 2/3 weitere Quelle) in einem Berichtspunkt je Lieferant, -1 = unbekannt
function histSource(x, n) {
  return n === 1 ? { L: x.stock, M: x.mstock } : { L: ((x.alt || {})[n] || { l: -1 }).l, M: ((x.alt || {})[n] || { m: -1 }).m };
}
// Lager eines Berichtspunkts: Summe der Quellen ns über alle Lieferanten, die nicht in off stehen („1L“ = Hauptquelle bei LCSC); -1 = unbekannt
function histStock(x, ns, off) {
  let t = -1;
  ns.forEach(n => {
    const s = histSource(x, n);
    ['L', 'M'].forEach(d => { if (s[d] >= 0 && !off.has(n + d)) t = (t < 0 ? 0 : t) + s[d]; });
  });
  return t;
}
// Aufschlüsselung eines Berichtspunkts nach Bauteil und Distributor (für den Tooltip des Lagerverlaufs);
// abgewählte Lieferanten stehen blass in der Tabelle
function histBreakdownHtml(x, srcs, off) {
  const cell = (n, d, v) => `<td class="num${off.has(n + d) ? ' off' : ''}">${v >= 0 ? nf0.format(v) : '–'}</td>`;
  const rows = srcs.map(s => {
    const a = histSource(x, s.n);
    return `<tr><td>${esc(s.label)}<div class="muted">${esc(s.part)}</div></td>${cell(s.n, 'L', a.L)}${cell(s.n, 'M', a.M)}</tr>`;
  }).join('');
  const live = x.live ? '<div class="muted">Aktueller Wert aus dem Bauteil (heute kein Preisbericht)</div>' : '';
  const old = srcs.some(s => s.n > 1) && !x.alt ? '<div class="muted">Bericht ohne Lager der weiteren Quellen (vor Version 0.2.3)</div>' : '';
  return `<table class="sc-tip-t"><thead><tr><th></th><th>LCSC</th><th>Mouser</th></tr></thead><tbody>${rows}</tbody></table>${old}${live}`;
}
// Gibt es für heute keinen Preisbericht mit diesem Bauteil, zeigt der Lagerverlauf unter dem heutigen Datum die Werte,
// die im Bauteil stehen (live = kein Bericht). Ohne Lagerwerte im Bauteil bleibt es bei den Berichten.
function withCurrentStock(srcs, points) {
  const now = Date.now(), midnight = new Date(now).setHours(0, 0, 0, 0);
  if (points.some(x => x.t >= midnight)) return points;
  const x = { t: now, live: true, stock: -1, mstock: -1, alt: {}, own: -1 };
  srcs.forEach(s => {
    // Werte aus einem früheren Preisbericht (Hist.fill) sind nicht der heutige Stand
    const o = s.old || {}, l = o.L ? -1 : s.stock, m = o.M ? -1 : s.mstock;
    if (s.n === 1) { x.stock = l; x.mstock = m; } else x.alt[s.n] = { l, m };
  });
  return histStock(x, srcs.map(s => s.n), new Set()) >= 0 ? [...points, x] : points;
}
// Ein Punkt pro Tag mit dem neuesten Stand. t = Tag (12 Uhr, damit derselbe Tag in allen Linien an derselben Stelle liegt),
// at = Zeitpunkt des neuesten Werts. Fragt ein späterer Bericht des Tages einen Lieferanten nicht ab, gilt dessen letzter
// bekannter Wert vom selben Tag weiter.
const dayOf = t => new Date(t).setHours(12, 0, 0, 0);
function dailyPoints(points) {
  const days = new Map();
  [...points].sort((a, b) => a.t - b.t).forEach(x => {
    const d = dayOf(x.t), o = days.get(d), n = Object.assign({}, x, { t: d, at: x.t });
    if (o) {
      if (!(n.stock >= 0)) n.stock = o.stock;
      if (!(n.mstock >= 0)) n.mstock = o.mstock;
      if (o.alt) {
        n.alt = Object.assign({}, n.alt);
        Object.keys(o.alt).forEach(k => {
          const a = n.alt[k] || { l: -1, m: -1 };
          n.alt[k] = { l: a.l >= 0 ? a.l : o.alt[k].l, m: a.m >= 0 ? a.m : o.alt[k].m };
        });
      }
    }
    days.set(d, n);
  });
  return [...days.values()];
}
// Verlauf des eigenen Lagers, ein Punkt pro Tag (reports: Punkte aus dailyPoints): Stand in den Preisberichten, Buchungen (stock_log.json) und heutiger Bestand.
// Nicht erfasst zählt als 0. Berichte ohne Spalte „Eigenes Lager“ nehmen den Stand der letzten Buchung davor (sonst 0).
// Für jeden Tag gilt der letzte Stand, für heute der aktuelle Bestand.
function ownHistory(p, reports) {
  const k = partKey(p), key = Lager.key(p);
  const booked = StockMeta.log.filter(e => e.part === k || e.key === key).map(e => ({ t: new Date(e.t).getTime(), v: Math.max(0, +e.n || 0) }))
    .filter(e => !isNaN(e.t)).sort((a, b) => a.t - b.t);
  const before = t => { let v = 0; booked.forEach(b => { if (b.t <= t) v = b.v; }); return v; };
  const days = new Map();
  [...reports.filter(x => !x.live).map(x => ({ t: x.at, v: x.own >= 0 ? x.own : before(x.at) })), ...booked]
    .sort((a, b) => a.t - b.t)
    .concat({ t: Date.now(), v: Math.max(0, Lager.get(p)) })
    .forEach(x => { const d = dayOf(x.t); days.set(d, { t: d, at: x.t, v: x.v }); });
  return [...days.values()].sort((a, b) => a.t - b.t);
}

// series: [{ label, cls (Farbe, siehe style.css), pts: [{ t, at, v, … }] }], ein Punkt pro Tag (t = dayOf, at = genauer Zeitpunkt),
// nach Zeit sortiert, eine gemeinsame y-Achse. Gibt es nur einen Tag, steht der Punkt in der Mitte.
// opts.tip(punkt) liefert bei einer einzelnen Linie zusätzliches HTML für den Tooltip (Aufschlüsselung), opts.xTitle die Achsenbeschriftung
function stockChart(box, series, opts) {
  opts = opts || {};
  series = series.filter(s => s.pts.length);
  if (!series.length) { box.innerHTML = '<div class="muted small">keine Daten</div>'; return; }
  const all = series.flatMap(s => s.pts);
  const times = [...new Set(all.map(p => p.t))].sort((a, b) => a - b);
  const single = series.length === 1;
  box.classList.add('stock-chart');
  const day = t => { const d = new Date(t); return `${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}.${String(d.getFullYear()).slice(2)}`; };
  let pinned = -1, ro = null;
  const draw = () => {
    if (!box.isConnected) { if (ro) ro.disconnect(); return; }
    const W = Math.max(220, Math.floor(box.clientWidth) || 300), H = 160;
    const L = 50, R = 12, T = 10, B = 40;
    const pw = W - L - R, ph = H - T - B;
    let x0 = times[0], x1 = times[times.length - 1];
    if (x1 === x0) { x0 -= 43200000; x1 += 43200000; }
    let y0 = Math.min(...all.map(p => p.v)), y1 = Math.max(...all.map(p => p.v));
    if (y1 === y0) { const d = Math.max(1, Math.round(y0 * 0.1)); y0 = Math.max(0, y0 - d); y1 += d; }
    const step = niceStep((y1 - y0) / 4);
    y0 = Math.floor(y0 / step) * step; y1 = Math.ceil(y1 / step) * step;
    const sx = t => L + (t - x0) / (x1 - x0) * pw;
    const sy = v => T + ph - (v - y0) / (y1 - y0) * ph;
    let g = '';
    for (let v = y0; v <= y1 + step / 2; v += step) {
      const y = sy(v).toFixed(1);
      g += `<line class="sc-grid" x1="${L}" x2="${L + pw}" y1="${y}" y2="${y}"/><text class="sc-lbl" x="${L - 6}" y="${y}" text-anchor="end" dominant-baseline="middle">${compactNum(v)}</text>`;
    }
    // Datumsbeschriftung: gleichmäßig über die Zeit, so viele, wie nebeneinander passen, jeder Tag höchstens einmal
    const one = times.length === 1, days = one ? 0 : Math.round((x1 - x0) / 86400000);
    const nx = one ? 1 : Math.min(days + 1, Math.max(2, Math.min(6, Math.floor(pw / 64))));
    for (let i = 0; i < nx; i++) {
      const t = one ? times[0] : new Date(x0).setDate(new Date(x0).getDate() + Math.round(days * i / (nx - 1))), x = sx(t).toFixed(1);
      const anchor = one ? 'middle' : i === 0 ? 'start' : i === nx - 1 ? 'end' : 'middle';
      g += `<line class="sc-tick" x1="${x}" x2="${x}" y1="${T + ph}" y2="${T + ph + 4}"/><text class="sc-lbl" x="${x}" y="${T + ph + 15}" text-anchor="${anchor}">${day(t)}</text>`;
    }
    g += `<line class="sc-axis" x1="${L}" x2="${L + pw}" y1="${T + ph}" y2="${T + ph}"/><line class="sc-axis" x1="${L}" x2="${L}" y1="${T}" y2="${T + ph}"/>`;
    g += `<text class="sc-title" x="${L + pw / 2}" y="${H - 4}" text-anchor="middle">${esc(opts.xTitle || 'Datum des Preisberichts')}</text>`;
    g += `<text class="sc-title" transform="translate(11 ${T + ph / 2}) rotate(-90)" text-anchor="middle">Lager (Stück)</text>`;
    const lines = series.map(s => {
      const d = s.pts.map((p, i) => (i ? 'L' : 'M') + sx(p.t).toFixed(1) + ' ' + sy(p.v).toFixed(1)).join(' ');
      return `<g class="sc-s ${s.cls}"><path class="sc-line" d="${d}"/>${s.pts.map(p => `<circle class="sc-dot" data-t="${p.t}" cx="${sx(p.t).toFixed(1)}" cy="${sy(p.v).toFixed(1)}" r="3.5"/>`).join('')}</g>`;
    }).join('');
    box.innerHTML = `<svg width="${W}" height="${H}" viewBox="0 0 ${W} ${H}">${g}<line class="sc-cross" x1="0" x2="0" y1="${T}" y2="${T + ph}" visibility="hidden"/>`
      + lines
      + `<rect class="sc-hit" x="${L - 8}" y="0" width="${pw + 16}" height="${T + ph + 6}" fill="transparent"/></svg><div class="sc-tip" hidden></div>`;
    const svg = $('svg', box), tip = $('.sc-tip', box), cross = $('.sc-cross', box), hit = $('.sc-hit', box);
    const show = i => {
      $$('.sc-dot.on', box).forEach(c => c.classList.remove('on'));
      if (i < 0) { tip.hidden = true; cross.setAttribute('visibility', 'hidden'); return; }
      const t = times[i], x = sx(t);
      $$(`.sc-dot[data-t="${t}"]`, box).forEach(c => c.classList.add('on'));
      cross.setAttribute('x1', x); cross.setAttribute('x2', x); cross.setAttribute('visibility', 'visible');
      // Stand je Linie zu diesem Zeitpunkt (ohne eigenen Punkt: der letzte davor)
      const at = series.map(s => { let k = -1; s.pts.forEach((p, j) => { if (p.t <= t) k = j; }); return k; });
      let body, y, when = Math.max(...series.map((s, j) => at[j] >= 0 && s.pts[at[j]].t === t ? s.pts[at[j]].at : 0));
      if (single) {
        const s = series[0], k = at[0], p = s.pts[k], prev = k > 0 ? p.v - s.pts[k - 1].v : null;
        y = sy(p.v);
        body = `<b>${nf0.format(p.v)} Stück</b>`
          + (prev != null ? `<div class="${prev < 0 ? 'down' : prev > 0 ? 'up' : 'muted'}">${prev > 0 ? '+' : ''}${nf0.format(prev)} ${esc(opts.prevText || 'seit dem Bericht davor')}</div>` : '')
          + (opts.tip ? opts.tip(p) : '');
      } else {
        const known = series.map((s, j) => at[j] >= 0 ? s.pts[at[j]].v : null);
        y = Math.min(...known.filter(v => v != null).map(sy));
        body = `<table class="sc-tip-t">${series.map((s, j) => `<tr><td><span class="sc-key ${s.cls}"></span>${esc(s.label)}</td><td class="num"><b>${known[j] != null ? nf0.format(known[j]) : '–'}</b></td></tr>`).join('')}</table>`;
      }
      tip.innerHTML = `<div class="muted">${esc(fmtDate(when))}</div>${body}`
        + (pinned === i ? '<div class="muted">festgehalten – erneut klicken zum Lösen</div>' : '');
      tip.hidden = false;
      const tw = tip.offsetWidth, th = tip.offsetHeight;
      tip.style.left = Math.max(0, Math.min(W - tw, x + 12 + tw > W ? x - tw - 12 : x + 12)) + 'px';
      tip.style.top = Math.max(0, y - th - 8 < 0 ? y + 10 : y - th - 8) + 'px';
    };
    const nearest = e => {
      const r = svg.getBoundingClientRect(), mx = e.clientX - r.left;
      let best = 0, bd = Infinity;
      times.forEach((t, i) => { const dd = Math.abs(sx(t) - mx); if (dd < bd) { bd = dd; best = i; } });
      return best;
    };
    hit.addEventListener('mousemove', e => { if (pinned < 0) show(nearest(e)); });
    hit.addEventListener('mouseleave', () => { if (pinned < 0) show(-1); });
    hit.addEventListener('click', e => { const i = nearest(e); pinned = pinned === i ? -1 : i; show(i); });
    if (pinned >= 0 && pinned < times.length) show(pinned);
  };
  draw();
  if (window.ResizeObserver) {
    let lw = box.clientWidth;
    ro = new ResizeObserver(() => { if (!box.isConnected) { ro.disconnect(); return; } if (Math.abs(box.clientWidth - lw) > 2) { lw = box.clientWidth; draw(); } });
    ro.observe(box);
  }
}

// ================================================================== Preisverlauf aus den gespeicherten Berichten
const Hist = {
  data: null,         // Bibliothek:Symbol -> Punkte der Berichte, älteste zuerst
  byKey: {},          // wie data, bleibt bis zum nächsten Einlesen gültig (data = null: Berichte neu lesen)
  byLcsc: new Map(),  // LCSC-Nummer -> Punkte
  byMouser: new Map(),
  byMpn: new Map(),
  files: new Map(),   // gelesene Berichte: Pfad -> { mtime, rep }, damit sie nur einmal ausgewertet werden
  loading: null,
  async load(force) {
    if (this.data && !force) return this.data;
    if (this.loading) return this.loading;
    this.loading = (async () => {
      const map = {}, times = [], files = new Map(), byLcsc = new Map(), byMouser = new Map(), byMpn = new Map();
      const put = (m, k, x) => { if (!k) return; const l = m.get(k); if (l) l.push(x); else m.set(k, [x]); };
      try {
        // die neuesten 60 vollständigen Berichte und dazu bis zu 100 Teilberichte (Abfrage einzelner Bauteile oder Gruppen)
        const RX = /^(?:prices|preise)_(\d{4})-(\d{2})-(\d{2})_(\d{2})(\d{2})(_partial(?:-(\d+))?)?\.html$/i;
        const found = (await invoke('reports', { lib: App.lib })).map(r => ({ r, m: RX.exec(r.name) })).filter(x => x.m)
          .map(({ r, m }) => ({ path: r.path, mtime: r.mtime, partial: !!m[6], t: new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]).getTime() + (m[7] ? +m[7] * 1000 : 0) }));
        const reps = [...found.filter(r => !r.partial).slice(0, 60), ...found.filter(r => r.partial).slice(0, 100)].sort((a, b) => a.t - b.t);
        for (const r of reps) {
          const known = this.files.get(r.path);
          let rep = known && known.mtime === r.mtime ? known.rep : null;
          if (!rep) {
            let html;
            try { html = await invoke('read_text', { path: r.path }); } catch { continue; }
            rep = this.parse(html, r);
          }
          files.set(r.path, { mtime: r.mtime, rep });
          if (!rep.ok) continue;
          if (!r.partial) times.push(r.t);
          rep.points.forEach(x => {
            (map[x.key] = map[x.key] || []).push(x);
            put(byLcsc, x.lcsc, x); put(byMouser, x.mouser, x); put(byMpn, x.mpn, x);
          });
        }
      } catch (e) { console.warn(e); }
      this.data = map;
      this.files = files;
      this.byKey = map; this.byLcsc = byLcsc; this.byMouser = byMouser; this.byMpn = byMpn;
      this.times = times;    // Zeitpunkte der gelesenen vollständigen Preisberichte, älteste zuerst
      this.loading = null;
      return map;
    })();
    return this.loading;
  },
  // Schreibweise der Nummern beim Vergleichen
  nr(v) { const t = String(v || '').trim().toUpperCase(); return t === '-' || t === '–' ? '' : t; },
  // einen Bericht auswerten: { ok, points }
  parse(html, r) {
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const ths = [...doc.querySelectorAll('thead th')].map(x => x.textContent.trim());
    const ix = re => ths.findIndex(x => re.test(x));
    const iB = ix(/^Bibliothek$/), iS = ix(/^Symbol$/), iP = ix(/^LCSC (EUR|€|USD)/i), iSt = ix(/^LCSC Lager/i),
      iMP = ix(/^Mouser (EUR|€)/i), iMS = ix(/^Mouser Lager/i), iO = ix(/^Eigenes Lager/i),
      iL = ix(/^LCSC(-Nr\.?)?$/i), iM = ix(/^MPN$/i), iMN = ix(/^Mouser-Nr/i);
    if (iS < 0) return { ok: false, points: [] };
    // Preisstaffel des Berichts, 0 = unbekannt
    const q = /Preisstaffel\s+für\s+([\d.]+)\s+Stück/.exec([...doc.querySelectorAll('.sub')].map(x => x.textContent).join(' '));
    const qty = q ? parseInt(q[1].replace(/\./g, ''), 10) : 0;
    const eur = iP < 0 || !/USD/i.test(ths[iP]);
    const points = [];
    doc.querySelectorAll('tbody tr').forEach(tr => {
      const td = [...tr.children].map(x => x.textContent.trim());
      if (!td[iS]) return;
      // Lager der weiteren Quellen (data-l2 / data-m2 / data-l3 / data-m3, ab Version 0.2.3)
      let alt = null;
      [2, 3].forEach(n => {
        const l = tr.getAttribute('data-l' + n), mm = tr.getAttribute('data-m' + n);
        if (l == null && mm == null) return;
        (alt = alt || {})[n] = { l: l != null ? +l : -1, m: mm != null ? +mm : -1 };
      });
      if (!alt && tr.hasAttribute('data-alt')) alt = {};
      points.push({
        key: (iB >= 0 ? td[iB] : '') + ':' + td[iS], file: r.path, qty, eur,
        lcsc: iL >= 0 ? this.nr(td[iL]) : '', mpn: iM >= 0 ? this.nr(td[iM]) : '', mouser: iMN >= 0 ? this.nr(td[iMN]) : '',
        t: r.t, price: iP >= 0 ? deNum(td[iP]) : NaN, stock: iSt >= 0 ? deStock(td[iSt]) : -1,
        mprice: iMP >= 0 ? deNum(td[iMP]) : NaN, mstock: iMS >= 0 ? deStock(td[iMS]) : -1, alt,
        own: iO >= 0 ? Math.max(0, deStock(td[iO])) : -1, partial: r.partial,
      });
    });
    return { ok: true, points };
  },
  // Zeilen der Berichte zu einer Bezugsquelle, auch wenn das Bauteil damals anders hieß oder in einer anderen Library lag.
  // Es zählt die LCSC-Nummer. Ohne sie passen nur die Mouser-Werte: über die Mouser-Nummer, sonst über die MPN
  // (dieselbe MPN gibt es bei LCSC von mehreren Herstellern mit eigenem Lager).
  rows(lcsc, mouser, mpn) {
    const L = this.nr(lcsc);
    if (L) return this.byLcsc.get(L) || [];
    const M = this.nr(mouser);
    return ((M ? this.byMouser.get(M) : this.byMpn.get(this.nr(mpn))) || []).map(x => Object.assign({}, x, { price: NaN, stock: -1 }));
  },
  // Punkte eines Bauteils aus allen Berichten, höchstens einer je Bericht, älteste zuerst (nach load)
  of(p) {
    const key = partKey(p), L = this.nr(prop(p, 'LCSC')), best = new Map();
    const add = (x, rank) => { const o = best.get(x.file); if (!o || rank > o.rank) best.set(x.file, { x, rank }); };
    (this.byKey[key] || []).forEach(x => add(x, !L || !x.lcsc || x.lcsc === L ? 3 : 1));
    // die weiteren Quellen einer fremden Zeile gehören zu dem Bauteil von damals
    this.rows(L, prop(p, 'Mouser'), prop(p, 'MPN')).forEach(x => { if (x.key !== key) add(Object.assign({}, x, { alt: {} }), 2); });
    const out = new Map([...best].map(([f, o]) => [f, o.x]));
    // 2. / 3. Quelle: Werte aus Berichten, in denen sie noch als eigenes Bauteil stand
    (p._alt || []).forEach(a => this.rows(a.lcsc, a.mouser, a.mpn).forEach(x => {
      const o = out.get(x.file) || { file: x.file, t: x.t, qty: x.qty, eur: x.eur, price: NaN, stock: -1, mprice: NaN, mstock: -1, alt: {}, own: -1, partial: x.partial };
      const v = (o.alt || {})[a.n] || { l: -1, m: -1 };
      out.set(x.file, Object.assign({}, o, { alt: Object.assign({}, o.alt, { [a.n]: { l: v.l >= 0 ? v.l : x.stock, m: v.m >= 0 ? v.m : x.mstock } }) }));
    }));
    return [...out.values()].sort((a, b) => a.t - b.t);
  },
  // Bezugsquellen ohne Preis und Lager in der Library bekommen die neuesten Werte aus den Berichten. Sie stehen nur in der Anzeige,
  // in das Symbol schreibt erst „Preise & Lager prüfen“. old = { L, M, Lp, Mp }: Zeitpunkt des Berichts je Lieferant für Lager und Preis (p).
  // Preise gelten nur für ihre Preisstaffel. Liefert true, wenn sich etwas geändert hat.
  missing(p) {
    if (p._np) return [];
    const none = (n, d) => !prop(p, `Stock ${n}(${d})`) && !propPrefix(p, `Price ${d} ${n}(EUR, `);
    const src = (o, n, lcsc, mouser, mpn) => ({ o, lcsc, mouser, mpn, L: !!lcsc && none(n, 'LCSC'), M: !!(lcsc || mouser || mpn) && none(n, 'Mouser') });
    return [src(p, '', prop(p, 'LCSC'), prop(p, 'Mouser'), prop(p, 'MPN')), ...p._alt.map(a => src(a, a.n + ' ', a.lcsc, a.mouser, a.mpn))].filter(s => s.L || s.M);
  },
  fill(p) {
    let hit = false;
    this.missing(p).forEach(s => {
      const main = s.o === p, k = main ? { stock: '_stock', price: '_price', mstock: '_mstock', mprice: '_mprice' } : { stock: 'stock', price: 'price', mstock: 'mstock', mprice: 'mprice' };
      let own = this.rows(s.lcsc, s.mouser, s.mpn);
      if (!own.length && main) own = (this.byKey[partKey(p)] || []).filter(x => !s.lcsc || !x.lcsc);   // Berichte ohne Spalte „LCSC“
      const take = (d, st, pr) => {
        const last = (key, at, ok) => {
          for (let i = own.length - 1; i >= 0; i--) {
            if (!ok(own[i])) continue;
            s.o[k[key]] = own[i][key];
            (s.o.old = s.o.old || {})[at] = own[i].t;
            hit = true;
            return;
          }
        };
        last(st, d, x => x[st] >= 0);
        last(pr, d + 'p', x => x.eur && !isNaN(x[pr]) && (!x.qty || x.qty === Parts.lastMenge));
      };
      if (s.L) take('L', 'stock', 'price');
      if (s.M) take('M', 'mstock', 'mprice');
    });
    return hit;
  },
  // Änderungen zwischen den beiden letzten vollständigen Berichten
  changes() {
    const out = [];
    for (const [key, all] of Object.entries(this.data || {})) {
      const pts = all.filter(x => !x.partial);
      if (pts.length < 2) continue;
      const a = pts[pts.length - 2], b = pts[pts.length - 1];
      const dp = !isNaN(a.price) && !isNaN(b.price) && a.price > 0 ? (b.price - a.price) / a.price : 0;
      const ds = a.stock >= 0 && b.stock >= 0 ? b.stock - a.stock : 0;
      if (Math.abs(dp) >= 0.005 || (a.stock > 0 && Math.abs(ds) / a.stock >= 0.25)) out.push({ key, a, b, dp, ds });
    }
    return out.sort((x, y) => Math.abs(y.dp) - Math.abs(x.dp));
  },
};

// ================================================================== eigenes Lager (%APPDATA%\KiCadEngineeringDesktop\stock.json, LCSC-Nummer -> Stück)
// liegt neben settings.txt; fehlt die Datei, legt lager_path sie an (einmalig mit dem Inhalt der früheren
// Ablagen <Bibliothek>\.misc\app-tauri\lager.json bzw. <Bibliothek>\.misc\lager.json, die unverändert liegen bleiben)
const Lager = {
  data: {},
  path: '',
  file() { return this.path; },
  async load() {
    try { this.path = (await invoke('lager_path')).path; } catch { this.path = ''; }
    try { this.data = this.path ? JSON.parse(await invoke('read_text', { path: this.path })) || {} : {}; } catch { this.data = {}; }
  },
  key(p) { return prop(p, 'LCSC').trim() || partKey(p); },
  get(p) { if (p._np) return -1; const v = this.data[this.key(p)]; return v == null ? -1 : +v; },
  async set(p, n) {
    const k = this.key(p);
    if (n == null || n < 0) delete this.data[k]; else this.data[k] = Math.round(n);
    await invoke('write_text', { path: this.file(), text: JSON.stringify(this.data, null, 2) + '\n' });
  },
  async edit(p) {
    const cur = this.get(p);
    const v = await formDialog({
      title: 'Eigener Bestand', text: p.symbol + (prop(p, 'LCSC') ? '  ·  ' + prop(p, 'LCSC') : ''), ok: 'Speichern', kind: 'info',
      fields: [{ id: 'n', label: 'Stück im eigenen Lager (leer = nicht erfasst)', type: 'number', value: cur >= 0 ? String(cur) : '' },
        { id: 'note', type: 'note', label: 'Gespeichert in %APPDATA%\\KiCadEngineeringDesktop\\stock.json (neben settings.txt). „BOM erzeugen“ und „Projekt prüfen“ ziehen den Bestand auf Wunsch von der Bestellmenge ab.' }],
      validate: v => v.n === '' || /^\d+$/.test(v.n.trim()) ? null : 'Bitte eine ganze Zahl eingeben.',
    });
    if (!v) return;
    await this.set(p, v.n.trim() === '' ? -1 : parseInt(v.n, 10));
    Parts.render();
    Parts.showDetails(p);
    toast('Eigener Bestand gespeichert');
  },
};

// ================================================================== Verwendung in Projekten
const Usage = {
  map: null,
  loading: null,
  async load(force) {
    if (this.map && !force) return this.map;
    if (this.loading) return this.loading;
    this.loading = invoke('symbol_usage', { root: App.projectsRoot }).then(m => { this.map = m || {}; this.loading = null; return this.map; });
    return this.loading;
  },
  async of(p) { const m = await this.load(); return m[partKey(p)] || []; },
};

// Alternativen bei LCSC und JLCPCB suchen (Wert + Gehäuse)
function altQuery(p) { return [prop(p, 'Value'), prop(p, 'Package')].filter(Boolean).join(' ').trim() || p.symbol; }
function searchAlternatives(p, where) {
  const q = encodeURIComponent(altQuery(p));
  if (where === 'mouser') openPath('https://www.mouser.de/c/?q=' + q);
  else openPath('https://www.lcsc.com/search?q=' + q);
}

// ================================================================== Schnellsuche (Strg+F)
const Palette = {
  open() {
    if ($('.palette')) return;
    const back = h(`<div class="backdrop pal-back"><div class="palette">
      <div class="pal-in">${icon('search')}<input class="pal-q" placeholder="Bauteile, Projekte, Werkzeuge, Berichte, Seiten …" spellcheck="false"></div>
      <div class="pal-list"></div><div class="pal-foot muted small">↑ ↓ wählen · Eingabe öffnen · Esc schließen</div></div></div>`);
    $('#modalLayer').appendChild(back);
    const q = $('.pal-q', back), list = $('.pal-list', back);
    let items = [], sel = 0;
    const close = () => back.remove();
    back.addEventListener('mousedown', e => { if (e.target === back) close(); });
    const projects = invoke('find_projects', { root: App.projectsRoot }).catch(() => []);
    const render = async () => {
      const s = q.value.toLowerCase().trim();
      const words = s.split(/\s+/).filter(Boolean);
      const hit = t => words.every(w => t.toLowerCase().includes(w));
      const res = [];
      const pages = [['overview', 'Übersicht', 'home'], ['tools', 'Werkzeuge', 'wrench'], ['parts', 'Bauteile', 'chip'], ['reports', 'Berichte', 'chart'], ['docs', 'Dokumentation', 'book'], ['settings', 'Einstellungen', 'gear'],
        ['libhome', 'Bibliothek', 'library'], ['libparts', 'Bauteile verwalten', 'chip'], ['libstock', 'Lager', 'archive'], ['libstatus', 'Bauteilstatus', 'dot'], ['libcheck', 'Bibliothek prüfen', 'check']];
      pages.forEach(([k, t, ic]) => { if (!s || hit(t)) res.push({ ic, t, sub: 'Seite', run: () => App.go(k) }); });
      TOOL_ORDER.forEach(t => { if (!s || hit(t + ' werkzeug')) res.push({ ic: TOOL_ICONS[t], t, sub: 'Werkzeug', run: () => { App.go('tools'); Tools.show(t); } }); });
      if (s) {
        (await projects).forEach(pr => { if (hit(pr.name + ' ' + pr.dir)) res.push({ ic: 'project', t: pr.name, sub: 'Projekt · ' + pr.dir, run: () => { App.go('overview'); Projects.navigateTo(pr.dir); } }); });
        let n = 0;
        for (const p of Parts.all) {
          if (n >= 30) break;
          if (!p._np && hit(p._search)) { n++; res.push({ ic: 'chip', t: p.symbol, sub: [p.library, prop(p, 'Value'), prop(p, 'MPN'), prop(p, 'LCSC')].filter(Boolean).join(' · '), run: () => Parts.reveal(p) }); }
        }
        (App.reports || []).forEach(r => { if (hit(r.name)) res.push({ ic: 'chart', t: r.name, sub: 'Bericht · ' + fmtDate(r.mtime), run: () => openPath(r.path) }); });
      }
      items = res.slice(0, 60);
      sel = 0;
      list.innerHTML = items.map((it, i) => `<div class="pal-it${i === sel ? ' on' : ''}" data-i="${i}">${icon(it.ic)}<div><div class="pt">${esc(it.t)}</div><div class="ps">${esc(it.sub)}</div></div></div>`).join('')
        || '<div class="empty">nichts gefunden</div>';
      $$('.pal-it', list).forEach(el => { el.onmousemove = () => mark(+el.dataset.i); el.onclick = () => go(+el.dataset.i); });
    };
    const mark = i => { sel = i; $$('.pal-it', list).forEach((el, k) => el.classList.toggle('on', k === i)); const el = $(`.pal-it[data-i="${i}"]`, list); if (el) el.scrollIntoView({ block: 'nearest' }); };
    const go = i => { const it = items[i]; close(); if (it) it.run(); };
    q.addEventListener('input', render);
    q.addEventListener('keydown', e => {
      if (e.key === 'Escape') { e.preventDefault(); close(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); mark(Math.min(items.length - 1, sel + 1)); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); mark(Math.max(0, sel - 1)); }
      else if (e.key === 'Enter') { e.preventDefault(); go(sel); }
    });
    render();
    q.focus();
  },
};

// ================================================================== Einstellungen
const SettingsPage = {
  gen: 0,
  // Die Seite wird im Hintergrund fertig aufgebaut und dann in einem Schritt eingesetzt. Sonst wäre sie während der
  // Abfragen kurz leer, das Fenster flackert und die Scrollstellung geht verloren.
  async build() {
    const gen = ++this.gen;
    const el = document.createDocumentFragment();
    // old: vorhandene Karte, die ersetzt wird
    const sec = (title, sub, body, old) => {
      const c = h(`<div class="card set-card"><div class="card-head"><h2>${esc(title)}</h2><span class="sub">${esc(sub || '')}</span></div><div class="card-body set-body"></div></div>`);
      $('.set-body', c).append(...body);
      if (old) old.replaceWith(c); else el.appendChild(c);
      return c;
    };
    const btn = (ic, t, fn, cls) => { const b = h(`<button class="btn${cls ? ' ' + cls : ''}">${icon(ic)}<span>${esc(t)}</span></button>`); b.onclick = fn; return b; };
    const chk = (t, val, fn) => { const c = h(`<label class="check"><input type="checkbox" ${val ? 'checked' : ''}><span>${esc(t)}</span></label>`); c.querySelector('input').onchange = e => fn(e.target.checked); return c; };
    // Pfade: Umbruch nur nach einem „\“, damit ganze Ordnernamen in die nächste Zeile rutschen
    const txt = v => h(`<span class="selectable mono small path-wrap" data-no-i18n>${esc(v || '–').replace(/\\/g, '\\<wbr>')}</span>`);
    // gleichmäßige Zeile: Beschriftung | Inhalt | Knopf rechts (gleich breit)
    const srow = (label, main, right) => {
      const r = h(`<div class="srow"><label>${esc(label)}</label><div class="s-main"></div><div class="s-right"></div></div>`);
      [].concat(main || []).forEach(x => $('.s-main', r).appendChild(x));
      if (right) $('.s-right', r).appendChild(right);
      return r;
    };

    const wide = r => { r.classList.add('s-wide'); return r; };   // ohne Knopf rechts: ganze Breite
    const say = t => h(`<span class="muted small">${esc(t)}</span>`);
    // Zeilen, die zusammengehören
    const group = (...rows) => { const g = h('<div class="set-grp"></div>'); g.append(...rows); return g; };

    // Ordner
    sec('Ordner', 'Bibliothek und Projekte', [group(
      srow('Bibliothek:', txt(App.lib), btn('library', 'Wechseln …', () => App.changeLibRoot())),
      srow('Projekte:', txt(App.projectsRoot), btn('folder', 'Wechseln …', () => App.changeProjRoot())),
    )]);

    // Library von GitHub laden, auf GitHub hochladen (ui/github.js)
    await GitHubLib.settings({ sec, srow, wide, say, group, btn });

    // Darstellung
    const th = h(`<div class="seg theme-seg">${[['Light', 'Hell'], ['Auto', 'Automatisch'], ['Dark', 'Dunkel']].map(([k, t]) => `<button data-k="${k}" class="${App.themeMode === k ? 'on' : ''}">${t}</button>`).join('')}</div>`);
    $$('button', th).forEach(b => b.onclick = () => App.setTheme(b.dataset.k));
    sec('Darstellung', 'Farben, Größe, Animation', [
      group(wide(srow('Farben:', th)), wide(srow('Skalierung:', Zoom.control()))),
      group(wide(srow('Animation:', SideAnim.control())), SideAnim.hint(), wide(srow('Weichzeichnung:', SideAnim.blurControl()))),
      h('<div class="hint-text">„Automatisch“ übernimmt die Windows-Einstellung (Einstellungen → Personalisierung → Farben → Hell/Dunkel) und wechselt mit ihr.</div>'),
    ]);

    // Preise und Lager
    // Kritischer Lagerbestand: erst mit „Übernehmen“ gültig (Knopf rechts,
    // ausgegraut, solange kein neuer Wert eingetragen ist)
    const lm = h(`<input class="field s-in" type="number" min="0" step="1" value="${Tools.v.lagerMin}">`);
    const lmVal = () => { const n = parseInt(lm.value, 10); return isNaN(n) || n < 0 ? null : n; };
    const lmBtn = btn('check', 'Übernehmen', () => applyLagerMin(), 'primary');
    const lmUpd = () => { const n = lmVal(); lmBtn.disabled = n == null || n === Tools.v.lagerMin; };
    const applyLagerMin = async () => {
      const n = lmVal();
      if (n == null || n === Tools.v.lagerMin) return;
      lmBtn.disabled = true;
      await setLagerMin(n);
      lm.value = String(Tools.v.lagerMin);
      lmUpd();
    };
    lm.addEventListener('input', lmUpd);
    lm.addEventListener('change', lmUpd);
    lm.addEventListener('keydown', e => { if (e.key === 'Enter' && !lmBtn.disabled) applyLagerMin(); });
    lmUpd();
    // Preisstaffel: Stückzahl, für die „Preise & Lager prüfen“ die Preise einträgt (ebenfalls erst mit „Übernehmen“)
    const pq = h(`<input class="field s-in" type="number" min="1" step="1" value="${Tools.pendingQty || Tools.priceQty()}">`);
    const pqVal = () => { const n = parseInt(pq.value, 10); return isNaN(n) || n < 1 ? null : n; };
    const pqBtn = btn('check', 'Übernehmen', () => applyPq(), 'primary');
    const pqTxt = say('');
    const pqHint = wide(srow('', pqTxt));
    const pqUpd = () => {
      const n = pqVal();
      pq.disabled = !!Tools.running;       // eine neue Staffel startet die Prüfung aller Bauteile
      pq.title = Tools.running ? 'Gesperrt, solange ein Werkzeug läuft' : '';
      pqBtn.disabled = n == null || n === Tools.priceQty() || !!Tools.running;
      pqHint.hidden = !Tools.pendingQty && !Tools.mengeChanged();
      pqTxt.textContent = Tools.pendingQty ? `Alle Bauteile werden gerade für ${nf0.format(Tools.pendingQty)} Stück aktualisiert.` : `In der Bibliothek stehen noch Preise für ${nf0.format(Parts.lastMenge)} Stück. Bei der nächsten Prüfung aller Bauteile werden sie für ${nf0.format(Tools.priceQty())} Stück neu eingetragen.`;
    };
    const applyPq = async () => {
      const n = pqVal();
      if (n == null || n === Tools.priceQty()) return;
      pqBtn.disabled = true;
      await Tools.changePriceQty(n);       // fragt nach; beim Abbrechen gilt weiter die bisherige Staffel
      pq.value = String(Tools.priceQty());
      pqUpd();
    };
    Tools.onQty = () => { if (!pq.isConnected) return; if (Tools.running || document.activeElement !== pq) pq.value = String(Tools.pendingQty || Tools.priceQty()); pqUpd(); };
    pq.addEventListener('input', pqUpd);
    pq.addEventListener('change', pqUpd);
    pq.addEventListener('keydown', e => { if (e.key === 'Enter' && !pqBtn.disabled) applyPq(); });
    pqUpd();
    const keyBtn = btn('key', 'Mouser-API-Key …', () => Tools.editMouserKey());
    sec('Preise und Lager', 'Preisstaffel, Grenzwerte, Lieferanten', [
      group(
        srow('Preisstaffel:', [pq, say('Stück')], pqBtn),
        pqHint,
        srow('Kritischer Lagerbestand:', [lm, say('Stück')], lmBtn),
      ),
      group(srow('Mouser:', chk('Mouser-Datensätze bei „Preise & Lager prüfen“ abfragen', Tools.v.mouser, v => { Tools.v.mouser = v; Settings.set('UseMouser', v ? '1' : '0'); App.useMouser = v; }), keyBtn)),
    ]);

    // automatische Preisprüfung (im Programm)
    const autoPrices = async old => {
      const cfg = await AutoPrices.config();
      const day = h(`<select class="field">${AutoPrices.DAYS.map(([k, t]) => `<option value="${k}">${t}</option>`).join('')}</select>`);
      day.value = cfg.day;
      const time = h(`<input class="field" type="time" value="${esc(cfg.time)}">`);
      let daily = cfg.daily;
      const freq = h(`<div class="seg"><button data-k="daily">täglich</button><button data-k="weekly">wöchentlich</button></div>`);
      const setFreq = d => {
        daily = d;
        $$('button', freq).forEach(b => b.classList.toggle('on', (b.dataset.k === 'daily') === d));
        day.disabled = d;                 // täglich: Wochentag nur anzeigen
        day.title = d ? 'Bei „täglich“ ohne Bedeutung' : '';
      };
      $$('button', freq).forEach(b => b.onclick = () => { setFreq(b.dataset.k === 'daily'); updBtns(); });
      setFreq(daily);
      const next = cfg.on ? AutoPrices.nextDue(cfg) : null;
      const state = h(`<span class="pill ${cfg.on ? 'ok' : ''}">${cfg.on ? 'eingeschaltet' : 'aus'}</span>`);
      // farbig ist immer nur der Knopf, der gerade etwas bewirkt: „Einschalten“ bei ausgeschalteter und „Ausschalten“ bei
      // eingeschalteter Prüfung, „Zeit übernehmen“ nur bei einer anderen als der gespeicherten Zeit
      const onOff = cfg.on ? btn('x', 'Ausschalten', () => apply(false), 'primary') : btn('check', 'Einschalten', () => apply(true), 'primary');
      const timeBtn = btn('check', 'Zeit übernehmen', () => apply(true));
      const changed = () => daily !== !!cfg.daily || (time.value || '07:30') !== cfg.time || (!daily && day.value !== cfg.day);
      const updBtns = () => {
        const act = cfg.on && changed();
        timeBtn.classList.toggle('primary', act);
        timeBtn.disabled = !act;
      };
      day.addEventListener('change', updBtns);
      time.addEventListener('input', updBtns);
      time.addEventListener('change', updBtns);
      updBtns();
      const apply = async on => {
        await AutoPrices.save({ on, daily, day: day.value, time: time.value || '07:30' });
        toast(on ? 'Automatische Preisprüfung eingeschaltet' : 'Automatische Preisprüfung ausgeschaltet');
        await autoPrices(card);             // nur diese Karte neu zeichnen
      };
      const hint = h('<div class="hint-text">Eine fällige oder verpasste Prüfung startet ohne Nachfrage und ohne Fenster. Am Ende erscheint nur eine kurze Meldung. Ist KiCad geöffnet, werden die Preise trotzdem eingetragen, danach in KiCad die Bibliotheken neu laden. Solange die Prüfung läuft, lassen sich keine Bauteile speichern. Wird das Fenster vorher geschlossen, wird sie verworfen.</div>');
      const hintAsk = h('<div class="hint-text">Ist das Programm zur geplanten Zeit geöffnet, startet die Prüfung von selbst im Reiter Werkzeuge. War es geschlossen, fragt es beim nächsten Start, ob die Preise jetzt aktualisiert werden sollen. Wird das Fenster während der Prüfung geschlossen, wird sie verworfen – in der Bibliothek ändert sich dann nichts.</div>');
      const bgHint = () => { hint.hidden = !cfg.bg; hintAsk.hidden = cfg.bg; };
      bgHint();
      const card = sec('Preise automatisch prüfen', 'im Programm, wie „Werkzeuge → Preise & Lager prüfen“', [
        group(srow('Status:', next ? [state, say('nächste Prüfung: ' + AutoPrices.fmt(next))] : state, onOff)),
        group(wide(srow('Häufigkeit:', freq)), srow('Wann:', [day, time], timeBtn),
          srow('Hintergrund:', chk('Im Hintergrund automatisch starten', cfg.bg, v => { cfg.bg = v; Settings.set('TauriAutoBackground', v ? '1' : '0'); bgHint(); }))),
        hint,
        hintAsk,
      ], old);
    };
    await autoPrices();

    // Zugang zur KI (ui/ai.js)
    await AiPart.settings({ sec, srow, wide, say, group, btn });

    // Version und Updates
    const auto = (await Settings.get('TauriUpdateCheck')) === '1';
    const upd = h('<div class="upd-state"><span class="muted small">wird geprüft …</span></div>');
    const updBtn = h('<div class="upd-btn"></div>');       // „Update installieren …“, wenn eine neuere Version da ist
    // „Nach Updates suchen“: beide Sprachen übereinander, die jeweils andere unsichtbar -> gleiche Breite in DE und EN
    const checkBtn = h(`<button class="btn btn-fit">${icon('refresh')}<span class="lbl-both" data-no-i18n><span lang="de">Nach Updates suchen</span><span lang="en">Check for updates</span></span></button>`);
    checkBtn.onclick = () => this.fillUpdate(upd, updBtn, true);
    sec('Version', 'Updates', [
      group(
        srow('Diese Version:', h(`<span class="pill info">${esc(App.version)}</span>`), updBtn),
        srow('Auf GitHub:', upd, checkBtn),
      ),
      group(wide(srow('Updates:', chk('beim Start auf GitHub nach einer neueren Version suchen', auto, v => Settings.set('TauriUpdateCheck', v ? '1' : '0'))))),
      h('<div class="hint-text">Ist eine neuere Version da und wird sie hier nicht gleich installiert, erscheint nach dem Verlassen der Einstellungen unten links „Update bereit“. Das Programm wird dann aktualisiert und neu gestartet; Bibliothek, Einstellungen und Lager bleiben erhalten.</div>'),
    ]);
    if (gen !== this.gen) return;         // inzwischen erneut aufgerufen
    const page = $('#page-settings'), top = page.scrollTop;
    page.replaceChildren(el);
    page.scrollTop = top;
    this.fillUpdate(upd, updBtn, false);
  },

  // Stand auf GitHub anzeigen; ist eine neuere Version da, Knopf „Update installieren“
  async fillUpdate(el, slot, manual) {
    el.innerHTML = '<span class="muted small">wird geprüft …</span>';
    slot.innerHTML = '';
    try {
      const r = await Updates.info(manual);
      Updates.seen(r);
      if (r.newer) {
        el.innerHTML = `<span class="pill warn">Version ${esc(r.remote_version)} verfügbar</span>`;
        const b = h(`<button class="btn primary">${icon('download')}Update installieren …</button>`);
        b.onclick = () => installUpdate(r);
        slot.appendChild(b);
      } else {
        el.innerHTML = `<span class="pill ok">aktuell</span><span class="muted small">${r.remote_version ? 'Neueste Version: ' + esc(r.remote_version) : 'keine Version auf GitHub gefunden'}</span>`;
      }
    } catch (e) {
      el.innerHTML = `<span class="muted small">Prüfung nicht möglich: ${esc(String(e)).slice(0, 160)}</span>`;
      if (manual) msg.warn('Die Update-Prüfung ist fehlgeschlagen:\n' + e);
    }
  },
};

// ================================================================== Kritischer Lagerbestand
// neuen Grenzwert übernehmen: speichern, alle Anzeigen neu zeichnen und die gespeicherten Preisberichte neu einfärben
async function setLagerMin(n) {
  Tools.v.lagerMin = n;
  await Settings.set('TauriLagerMin', String(n));
  Parts.render();
  Overview.render();
  if (Tools.current === 'Preise & Lager prüfen' && !Tools.running) Tools.show(Tools.current);
  const r = await ReportColors.all(n);
  await App.fillReports();
  toast(r.changed ? `Kritischer Lagerbestand: ${nf0.format(n)} Stück – Anzeigen und ${r.changed} Preisberichte aktualisiert`
    : `Kritischer Lagerbestand: ${nf0.format(n)} Stück – Anzeigen aktualisiert`);
  if (r.failed.length) msg.warn('Diese Preisberichte konnten nicht angepasst werden:\n' + r.failed.join('\n'));
}

// Preisberichte (%APPDATA%\KiCadEngineeringDesktop\log\Prices_*.html) an den Grenzwert anpassen:
// Zeile rot, wenn weder ein Lieferant noch das eigene Lager mindestens min Stück hat; einzelne Lieferanten-
// Lagerzahlen unter min als roter Text. Ältere Berichte ohne Spalte „Eigenes Lager“ nehmen den heutigen
// eigenen Bestand. Die Änderungszeit der Dateien bleibt erhalten.
const ReportColors = {
  async all(min) {
    const res = { changed: 0, failed: [] };
    let reps = [];
    try { reps = (await invoke('reports', { lib: App.lib })).filter(r => /^(prices|preise)_.*\.html$/i.test(r.name)); }
    catch { return res; }
    for (const r of reps) {
      try {
        const out = this.recolor(await invoke('read_text', { path: r.path }), min);
        if (out) { await invoke('rewrite_text_keep_time', { path: r.path, text: out }); res.changed++; }
      } catch { res.failed.push(r.name); }
    }
    return res;
  },
  // liefert das geänderte HTML oder null, wenn sich nichts ändert
  recolor(html, min) {
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const t = doc.querySelector('#t') || doc.querySelector('table');
    if (!t) return null;
    const ths = [...t.querySelectorAll('thead th')].map(x => x.textContent.trim());
    const ix = re => ths.findIndex(x => re.test(x));
    const iL = ix(/^LCSC Lager/i), iM = ix(/^Mouser Lager/i), iA = ix(/^Weitere Quellen Lager/i), iO = ix(/^Eigenes Lager/i), iC = ix(/^LCSC$/i), iB = ix(/^Bibliothek$/), iS = ix(/^Symbol$/);
    if (iL < 0 && iM < 0) return null;
    let dirty = false, low = 0;
    const toggle = (el, cls, on) => { if (el && el.classList.contains(cls) !== on) { el.classList.toggle(cls, on); dirty = true; } };
    t.querySelectorAll('tbody tr').forEach(tr => {
      const td = [...tr.children];
      const num = i => (i >= 0 && td[i] ? deStock(td[i].textContent) : -1);   // „-“ und „nicht gelistet“ -> -1
      const l = num(iL), m = num(iM);
      let own = -1;
      if (iO >= 0) own = num(iO);
      else {
        const k1 = iC >= 0 && td[iC] ? td[iC].textContent.trim() : '';
        const k2 = iB >= 0 && iS >= 0 && td[iB] && td[iS] ? td[iB].textContent.trim() + ':' + td[iS].textContent.trim() : '';
        const v = (k1 && Lager.data[k1] != null) ? Lager.data[k1] : (k2 && Lager.data[k2] != null ? Lager.data[k2] : null);
        if (v != null && !isNaN(+v)) own = +v;
      }
      if (iL >= 0) toggle(td[iL], 'lowc', l >= 0 && l < min);
      if (iM >= 0) toggle(td[iM], 'lowc', m >= 0 && m < min);
      const isLow = stockLow([l, m, num(iA)], own, min);
      if (isLow) low++;
      toggle(tr, 'low', isLow);
    });
    const sub = doc.querySelector('.sub');
    if (sub) {
      const nx = sub.innerHTML.replace(/rot: .*$/, `rot: weder bei einem Lieferanten noch im eigenen Lager mindestens ${min} Stück`);
      if (nx !== sub.innerHTML) { sub.innerHTML = nx; dirty = true; }
    }
    const span = [...doc.querySelectorAll('.sum span')].find(x => /^Lager knapp/.test(x.textContent.trim()));
    if (span) {
      const nx = `Lager knapp (weder Lieferant noch eigenes Lager ≥ ${min}): ${low}`;
      if (span.textContent !== nx) { span.textContent = nx; dirty = true; }
    }
    return dirty ? '<!DOCTYPE html>\n' + doc.documentElement.outerHTML : null;
  },
};

// ================================================================== Neu bauen / Update installieren
// Bau im laufenden Programm (Ausgabe unter Werkzeuge); danach Neustart anbieten.
// Klappt das nicht, Ausweichweg: Programm schließen und in einem eigenen Fenster bauen.
async function buildInApp(noAsk) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (!noAsk && !await msg.ask('Das Programm wird jetzt mit build\\build.cmd neu gebaut. Es bleibt dabei geöffnet; die Ausgabe erscheint unter Werkzeuge. Danach kann die neue Version gestartet werden.\n\nFortfahren?', { yes: 'Neu bauen' })) return;
  const code = await Tools.runWait('Programm neu bauen', 'Build.ps1', [['-LibraryRoot', App.lib]]);
  if (code === 0) {
    const r = await dialog({
      kind: 'success', title: 'Neue Version gebaut',
      text: 'Die neue Version ist fertig. Sie wird beim nächsten Start benutzt.\n\nJetzt neu starten?',
      buttons: [{ label: 'Jetzt neu starten', value: true, primary: true }, { label: 'Später', value: false }],
    });
    if (r) restartApp();
  } else if (code !== -2) {
    const r = await dialog({
      kind: 'warning', title: 'Bauen im laufenden Programm fehlgeschlagen',
      text: 'Die Meldungen stehen unter Werkzeuge.\n\nAlternativ das Programm schließen und in einem eigenen Fenster bauen lassen (danach startet die neue Version von selbst)?',
      buttons: [{ label: 'Schließen und im eigenen Fenster bauen', value: true }, { label: 'Abbrechen', value: false, primary: true }],
    });
    if (r) rebuild(true);
  }
}

// neue Version starten (wartet, bis diese Instanz beendet ist: nur eine Instanz erlaubt) und diese beenden
async function restartApp() {
  try { await invoke('restart_app'); } catch (e) { msg.warn('Die neue Version konnte nicht gestartet werden:\n' + e); }
}

// Update: ein einziges Fenster zum Bestätigen oder Abbrechen. Danach wird das Setup des neuesten Releases von
// GitHub geladen und installiert. Beides zeigt ein einziges Fenster, das des Setups (gleicher Aufbau wie bei der Installation);
// das Programm schließt sich, sobald es zu sehen ist, und wird nach dem Update von selbst wieder gestartet. Bibliothek, Einstellungen, Lager und Berichte
// bleiben unverändert.
async function installUpdate(r, confirmed) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (Updates.installing) return;      // das Fenster des Setups öffnet sich gerade
  if (!r.asset) { openPath(r.url); return; }
  if (!confirmed && !await confirmUpdate(r)) return;
  // bis sich das Programm schließt, erscheint der Knopf unten links nicht neu (auch nicht bei einem Seitenwechsel)
  Updates.installing = true;
  status('Update wird geladen …');
  try {
    await invoke('install_release', { url: r.asset, name: r.name, version: r.remote_version, repo: await Updates.repo(), lang: I18N.lang });
  } catch (e) {
    Updates.installing = false;
    Updates.reveal();
    status('Bereit');
    msg.warn('Das Update konnte nicht geladen werden:\n' + e);
    return;
  }
  status('Update wird installiert …');
  setTimeout(() => invoke('quit_app'), 400);
  return true;
}
function confirmUpdate(r) {
  return dialog({
    kind: 'question', title: 'Update installieren?', wide: true,
    html: `<div>Neue Version auf GitHub: <b>${esc(r.remote_version)}</b></div><div>Installierte Version: <b>${esc(App.version)}</b></div><div class="muted" style="margin-top:8px">Das Programm wird geschlossen, aktualisiert und danach automatisch wieder geöffnet. Bibliothek, Einstellungen, Lager und Berichte bleiben erhalten.</div>`,
    buttons: [{ label: 'Installieren', value: true, primary: true }, { label: 'Abbrechen', value: false }],
  });
}

// Programm schließen, build.cmd in einem eigenen Fenster bauen lassen und die neue Version starten
async function rebuild(noAsk) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (!noAsk && !await msg.ask('Das Programm wird jetzt geschlossen und neu gebaut (Fenster „KiCad Engineering Desktop bauen“). Nach einem erfolgreichen Bau startet die neue Version von selbst.\n\nFortfahren?', { yes: 'Neu bauen' })) return;
  try { await invoke('start_build', { restart: true }); }
  catch (e) { msg.warn('build.cmd konnte nicht gestartet werden:\n' + e); }
}

// ================================================================== Preise automatisch prüfen (im Programm)
const AutoPrices = {
  DAYS: [['MON', 'Montag'], ['TUE', 'Dienstag'], ['WED', 'Mittwoch'], ['THU', 'Donnerstag'], ['FRI', 'Freitag'], ['SAT', 'Samstag'], ['SUN', 'Sonntag']],
  timer: null,
  asking: false,
  async config() {
    const g = async (k, d) => { const v = await Settings.get(k); return v == null || v === '' ? d : v; };
    return {
      on: (await g('TauriAutoOn', '0')) === '1',
      daily: (await g('TauriAutoFreq', 'weekly')) === 'daily',
      day: await g('TauriAutoDay', 'MON'),
      time: await g('TauriAutoTime', '07:30'),
      bg: (await g('TauriAutoBackground', '0')) === '1',     // ohne Nachfrage und ohne Fenster
      handled: +(await g('TauriAutoHandled', '0')) || 0,     // letzter geplanter Zeitpunkt, der erledigt/abgelehnt ist
    };
  },
  async save(c) {
    await Settings.set('TauriAutoOn', c.on ? '1' : '0');
    await Settings.set('TauriAutoFreq', c.daily ? 'daily' : 'weekly');
    await Settings.set('TauriAutoDay', c.day);
    await Settings.set('TauriAutoTime', c.time);
    // ab jetzt zählen (vergangene Termine nicht nachholen)
    if (c.on) await Settings.set('TauriAutoHandled', String(this.lastDue({ ...c }, Date.now()) || Date.now()));
    // frühere Windows-Aufgabe entfernen
    invoke('schedule_prices', { enable: false, day: 'MON', time: '07:30', lib: App.lib, daily: false }).catch(() => {});
  },
  // letzter geplanter Zeitpunkt <= now
  lastDue(c, now) {
    const [hh, mm] = String(c.time || '07:30').split(':').map(x => +x || 0);
    const d = new Date(now);
    d.setHours(hh, mm, 0, 0);
    if (c.daily) { if (d.getTime() > now) d.setDate(d.getDate() - 1); return d.getTime(); }
    const want = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'].indexOf(c.day);
    let back = (d.getDay() - (want < 0 ? 1 : want) + 7) % 7;
    d.setDate(d.getDate() - back);
    if (d.getTime() > now) d.setDate(d.getDate() - 7);
    return d.getTime();
  },
  nextDue(c) {
    const last = this.lastDue(c, Date.now());
    const d = new Date(last);
    d.setDate(d.getDate() + (c.daily ? 1 : 7));
    return d.getTime();
  },
  fmt(t) {
    const d = new Date(t);
    return ['So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa'][d.getDay()] + ', ' + fmtDate(t) + ' Uhr';
  },
  // letzte Preisprüfung (neuester Bericht) – eine manuelle Prüfung zählt auch
  lastRun() { return (App.ov && App.ov.last_report && App.ov.last_report.mtime) || 0; },
  async start() {
    // früher lief die Prüfung über die Windows-Aufgabenplanung: Aufgabe entfernen, Einstellung übernehmen
    if (await invoke('schedule_exists').catch(() => false)) {
      await invoke('schedule_prices', { enable: false, day: 'MON', time: '07:30', lib: App.lib, daily: false }).catch(() => {});
      if ((await Settings.get('TauriAutoOn')) == null || (await Settings.get('TauriAutoOn')) === '') {
        const c = await this.config();
        await this.save({ ...c, on: true });
      }
    }
    await this.check(true);
    clearInterval(this.timer);
    this.timer = setInterval(() => this.check(false), 30000);
  },
  async check(atStart) {
    if (this.asking || !App.lib) return;
    const c = await this.config();
    if (!c.on) return;
    const due = this.lastDue(c, Date.now());
    if (due <= c.handled || this.lastRun() >= due) return;
    if (Tools.running) return;                // später noch einmal
    // leere Bibliothek: nichts zu prüfen, also weder nachfragen noch einen Bericht anlegen
    if (!Parts.all.some(priceable)) { await Settings.set('TauriAutoHandled', String(due)); return; }
    if (c.bg) {
      // im Hintergrund: geplante und verpasste Prüfungen gleich starten
      await Settings.set('TauriAutoHandled', String(due));
      toast('Automatische Preisprüfung startet im Hintergrund');
      Tools.autoPrices(true);
      return;
    }
    if (!atStart) {
      // Programm ist offen: Prüfung zur geplanten Zeit selbst starten
      await Settings.set('TauriAutoHandled', String(due));
      toast('Automatische Preisprüfung startet');
      Tools.autoPrices();
      return;
    }
    // Programm war zur geplanten Zeit geschlossen: nachfragen
    this.asking = true;
    const r = await dialog({
      kind: 'question', title: 'Preise aktualisieren?',
      text: `Für ${this.fmt(due)} war die automatische Preisprüfung geplant – das Programm war da nicht geöffnet.\n\nSollen die Preise und Lagerbestände jetzt aktualisiert werden? (läuft unter Werkzeuge, wie „Preise & Lager prüfen“)`,
      buttons: [{ label: 'Jetzt aktualisieren', value: true, primary: true }, { label: 'Nicht jetzt', value: false }],
    });
    this.asking = false;
    await Settings.set('TauriAutoHandled', String(due));
    if (r) Tools.autoPrices();
  },
};

// ================================================================== Skalierung der Oberfläche (wie der Zoom im Browser)
// Strg + / Strg − / Strg 0 und Strg + Mausrad, Schieberegler unter Einstellungen → Darstellung. Gespeichert als UiZoom (Prozent).
const Zoom = {
  MIN: 75, MAX: 150,
  STEP: 5,          // wie der Schieberegler in den Einstellungen
  value: 100,
  async init() {
    const v = parseInt(await Settings.get('UiZoom').catch(() => null), 10);
    this.value = isNaN(v) ? 100 : this.clamp(v);
    if (this.value !== 100) this.apply();
    document.addEventListener('keydown', e => {
      if (!e.ctrlKey || e.altKey) return;
      if (e.key === '+' || e.key === '=' || e.code === 'NumpadAdd') { e.preventDefault(); this.step(1); }
      else if (e.key === '-' || e.code === 'NumpadSubtract') { e.preventDefault(); this.step(-1); }
      else if (e.key === '0' || e.code === 'Numpad0') { e.preventDefault(); this.set(100); }
    });
    let last = 0;
    document.addEventListener('wheel', e => {
      if (!e.ctrlKey || e.defaultPrevented) return;
      e.preventDefault();
      const now = Date.now();
      if (now - last < 120 || !e.deltaY) return;
      last = now;
      this.step(e.deltaY < 0 ? 1 : -1);
    }, { passive: false });
  },
  clamp(v) { return Math.max(this.MIN, Math.min(this.MAX, Math.round(v))); },
  step(dir) {
    const v = this.value, S = this.STEP;
    this.set(dir > 0 ? Math.floor(v / S) * S + S : Math.ceil(v / S) * S - S);
  },
  set(v) {
    v = this.clamp(v);
    if (v === this.value) { this.sync(); return; }
    this.value = v;
    this.apply();
    Settings.set('UiZoom', v);
    this.sync();
    status('Skalierung: ' + v + ' %');
  },
  apply() { invoke('set_zoom', { factor: this.value / 100 }).catch(e => console.warn(e)); },
  // Schieberegler in den Einstellungen anpassen
  sync() {
    $$('.zoom-ctl:not(.blur-ctl)').forEach(c => { $('input', c).value = this.value; $('.zoom-val', c).textContent = this.value + ' %'; this.fill(c); });
  },
  fill(c) {
    const i = $('input', c);
    i.style.setProperty('--p', ((i.value - this.MIN) / (this.MAX - this.MIN) * 100) + '%');
    c.classList.toggle('at100', +i.value === 100);
  },
  // Regler 75 … 150 %, Markierung bei 100 %; übernommen wird beim Loslassen
  control() {
    const c = h(`<div class="zoom-ctl" data-no-i18n style="--m:${((100 - this.MIN) / (this.MAX - this.MIN)).toFixed(4)}">
        <div class="zoom-track">
          <input type="range" min="${this.MIN}" max="${this.MAX}" step="5" value="${this.value}" aria-label="Skalierung">
          <div class="zoom-marks"><span class="zm-l">${this.MIN} %</span><span class="zm-mid">100 %</span><span class="zm-r">${this.MAX} %</span></div>
        </div>
        <span class="pill info zoom-val">${this.value} %</span>
        <button class="btn small-btn zoom-reset"><span class="lbl-both"><span lang="de">Zurücksetzen</span><span lang="en">Reset</span></span></button>
      </div>`);
    const i = $('input', c);
    $('.zoom-reset', c).onclick = () => this.set(100);
    i.addEventListener('input', () => {
      // in der Nähe von 100 % einrasten
      if (Math.abs(i.value - 100) <= 3) i.value = 100;
      $('.zoom-val', c).textContent = i.value + ' %';
      this.fill(c);
    });
    i.addEventListener('change', () => this.set(+i.value));
    this.fill(c);
    return c;
  },
};

// ================================================================== Über das Programm
// Fenster mit den Programminformationen (Klick auf Logo oder Programmnamen oben links)
const About = {
  AUTHOR: 'Markus Luttermann',
  YEAR: 2026,
  async open() {
    if ($('.dialog.about')) return;
    const repo = await Updates.repo().catch(() => Updates.DEFAULT_REPO);
    const y = new Date().getFullYear();
    const years = y > this.YEAR ? `${this.YEAR}–${y}` : String(this.YEAR);
    const lib = App.mode === 'lib';
    const link = (url, t) => `<a href="#" data-href="${esc(url)}">${esc(t)}</a>`;
    const row = (k, v) => `<div class="ab-k">${esc(k)}</div><div class="ab-v">${v}</div>`;
    const html = `<div class="ab-head">
        <div class="ab-logo${lib ? ' lib' : ''}">${icon(lib ? 'library' : 'chip')}</div>
        <div><div class="ab-name">KiCad Engineering Desktop</div>
          <div class="ab-ver"><span class="pill info">Version ${esc(App.version)}</span><span class="muted small">Windows 10/11 · 64 Bit</span></div></div>
      </div>
      <div class="ab-grid">
        ${row('Copyright:', `© ${esc(years)} ${esc(this.AUTHOR)}`)}
        ${row('Lizenz:', 'MIT-Lizenz')}
        ${row('Quellcode:', link(repo, repo.replace(/^https?:\/\//i, '')))}
        ${row('Versionen:', link(repo.replace(/\/+$/, '') + '/releases', 'Versionshinweise auf GitHub'))}
        ${row('Technik:', 'Tauri 2 · Rust · WebView2')}
      </div>
      <div class="ab-note muted small">KiCad ist eine eigenständige Software des KiCad-Projekts. Dieses Programm ist ein unabhängiges Zusatzwerkzeug und steht in keiner Verbindung zum KiCad-Projekt.</div>`;
    await dialog({ title: 'Über KiCad Engineering Desktop', html, cls: 'about', wide: true, buttons: [{ label: 'Schließen', value: true, primary: true }] });
  },
};

// ================================================================== Updates über GitHub
const Updates = {
  DEFAULT_REPO: 'https://github.com/malutter/kicad-engineering-desktop',
  async repo() { return ((await Settings.get('UpdateRepo')) || '').trim() || this.DEFAULT_REPO; },
  cmp(a, b) {
    const x = String(a || '0').split('.').map(Number), y = String(b || '0').split('.').map(Number);
    for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) - (y[i] || 0); }
    return 0;
  },
  // force = false: Ergebnis der letzten Abfrage wiederverwenden (10 min), damit das Neuaufbauen der
  // Einstellungsseite (z. B. nach „Einschalten“) nicht jedes Mal GitHub abfragt
  async info(force) {
    if (!force && this.cache && Date.now() - this.cache.t < 600000) return this.cache.r;
    // die Verbindung zu GitHub bricht gelegentlich ab („connection was reset“): bis zu dreimal versuchen
    // neuestes Release auf GitHub (Tag v<Version>, Setup-.exe als Download)
    let r, err;
    for (let i = 0; i < 3; i++) {
      try { r = JSON.parse(await invoke('latest_release', { repo: await this.repo() })); err = null; break; }
      catch (e) { err = e; await new Promise(ok => setTimeout(ok, 1500 * (i + 1))); }
    }
    if (err) throw err;
    r.remote_version = String(r.tag || '').replace(/^v/i, '') || null;
    r.newer = !!r.remote_version && this.cmp(r.remote_version, App.version) > 0;
    this.cache = { t: Date.now(), r };
    return r;
  },
  // Knopf nur, wenn die Frage „Update installieren?“ für diese Version schon weggeklickt ist (oder die Prüfung
  // beim Start aus ist und die Frage daher nicht kommt); während die Frage offen ist, erscheint er nicht
  async maybeBadge(r) {
    if (this.asking) return;
    if (!r.newer) { if (this.found) this.forget(); return; }
    const auto = (await Settings.get('TauriUpdateCheck')) === '1';
    const asked = (await Settings.get('UpdatePromptVersion')) === r.remote_version;
    if ((!auto || asked) && !this.asking) this.showBadge(r);
  },
  // Stand in den Einstellungen angezeigt (Suche dort oder Seite geöffnet): die neuere Version hat der Nutzer
  // damit gesehen, also gilt sie wie eine weggeklickte Frage. Der Knopf „Update bereit“ erscheint unten links
  // und bleibt beim Wechsel auf einen anderen Reiter stehen; beim Start wird für diese Version nicht mehr gefragt.
  async seen(r) {
    if (!r.newer) return this.maybeBadge(r);
    if (this.asking) return;
    await Settings.set('UpdatePromptVersion', r.remote_version);
    if (!this.asking) this.showBadge(r);
  },
  // beim Start: wurde die Frage für eine neuere Version schon einmal gestellt (und weggeklickt), erscheint der
  // Knopf sofort wieder mit der Überblendung, ohne erneute Frage und ohne auf GitHub zu warten. Die Prüfung beim
  // Start (falls eingeschaltet) aktualisiert ihn danach oder blendet ihn aus, wenn die Version schon installiert ist.
  async restore() {
    let r = null;
    try { r = JSON.parse((await Settings.get('UpdateFound')) || 'null'); } catch { r = null; }
    if (!r || !r.remote_version) return;
    if (this.cmp(r.remote_version, App.version) <= 0) { this.forget(); return; }
    if ((await Settings.get('UpdatePromptVersion')) !== r.remote_version) return;
    r.newer = true;
    if (!this.asking) this.showBadge(r);
  },
  forget() {
    this.hideBadge();
    Settings.set('UpdateFound', '');
  },
  hideBadge() {
    const b = $('#updSwitch');
    if (b) { b.hidden = true; b.classList.remove('in'); }
    this.found = null;
  },
  // Knopf „Update bereit“ über dem Umschalter Engineering / Library Desktop; erscheint mit einer sanften Überblendung
  showBadge(r) {
    const b = $('#updSwitch');
    if (!b) return;
    this.found = r;
    // merken, damit der Knopf beim nächsten Start sofort wieder erscheint
    const keep = { tag: r.tag, name: r.name, url: r.url, asset: r.asset, remote_version: r.remote_version };
    Settings.set('UpdateFound', JSON.stringify(keep));
    $('#updName').textContent = 'Version ' + r.remote_version;
    b.onclick = () => installUpdate(this.found);
    this.reveal();
  },
  // In den Einstellungen steht „Update installieren …“ schon unter Version: wird die neue Version dort gefunden,
  // erscheint der Knopf unten links erst beim Wechsel auf einen anderen Reiter (App.go ruft Updates.onPage auf).
  // War er schon zu sehen, bleibt er auch beim Öffnen der Einstellungen stehen, bis das Update installiert ist.
  onPage(page) {
    if (page !== 'settings') this.reveal();
  },
  reveal() {
    const b = $('#updSwitch');
    if (!b || !this.found || App.page === 'settings' || this.installing) return;
    if (!b.hidden) return;
    b.hidden = false;
    b.classList.remove('in');
    void b.offsetWidth;
    b.classList.add('in');
  },
  async check(manual) {
    if (manual) status('Suche nach Updates …');
    try {
      this.asking = true;
      let r;
      try {
        r = await this.info(manual);
        if (r.newer) {
          // die Frage „Update installieren?“ kommt nur einmal je neuer Version. Wird das Update gleich
          // installiert, erscheint der Knopf unten links nicht; erst nach „Abbrechen“ wird er eingeblendet.
          const asked = await Settings.get('UpdatePromptVersion');
          if (manual || asked !== r.remote_version) {
            // während die Frage offen ist, steht der Knopf nicht da (auch nicht der einer älteren Version)
            if (this.found && this.found.remote_version !== r.remote_version) this.hideBadge();
            Settings.set('UpdatePromptVersion', r.remote_version);
            if (await confirmUpdate(r) && await installUpdate(r, true)) return;
          }
        }
      } finally { this.asking = false; }
      if (r.newer) {
        this.showBadge(r);
      } else {
        this.forget();
        if (manual) msg.info(`Kein Update: Version ${App.version} ist aktuell.`);
      }
      status('Update-Prüfung: ' + (r.remote_version || 'keine Version auf GitHub gefunden'));
    } catch (e) {
      if (manual) msg.warn('Die Update-Prüfung ist fehlgeschlagen:\n' + e);
    }
  },
};

// ================================================================== Projekt prüfen: Ampel und Kosten
// Bauteil der Bibliothek zu einer Position der Stückliste: LCSC-Nummer, sonst MPN mit Hersteller, sonst eine eindeutige MPN
function bomLookup() {
  const L = new Map(), M = new Map(), nr = v => String(v || '').replace(/[\s-]+/g, '').toUpperCase(), man = v => String(v || '').trim().toLowerCase().split(/[^\p{L}\p{N}]+/u)[0];
  Parts.all.forEach(p => {
    if (p._np) return;
    const l = nr(prop(p, 'LCSC')), m = isMpn(prop(p, 'MPN')) ? nr(prop(p, 'MPN')) : '';
    if (l) L.set(l, p);
    if (m) M.set(m, [...(M.get(m) || []), p]);
  });
  return b => {
    const l = nr(b.lcsc);
    if (l && L.has(l)) return L.get(l);
    const hits = isMpn(b.mpn) ? (M.get(nr(b.mpn)) || []).filter(p => !l || !prop(p, 'LCSC').trim()) : [];
    return hits.find(p => man(b.manufacturer) && man(prop(p, 'Manufacturer')) === man(b.manufacturer)) || (hits.length === 1 && (!man(b.manufacturer) || !man(prop(hits[0], 'Manufacturer'))) ? hits[0] : undefined);
  };
}
function evaluateCheck(j, opts) {
  const rows = [];
  const lvl = (bad, warn) => bad ? 'red' : warn ? 'yellow' : 'green';
  if (j.erc.ran) rows.push([lvl(j.erc.errors, j.erc.warnings), 'Schaltplan (ERC)', `${j.erc.errors} Fehler, ${j.erc.warnings} Warnungen`]);
  else rows.push(['grey', 'Schaltplan (ERC)', 'nicht geprüft']);
  if (j.drc.ran) {
    rows.push([lvl(j.drc.errors || j.drc.unconnected, j.drc.warnings), 'Leiterplatte (DRC)', `${j.drc.errors} Fehler, ${j.drc.warnings} Warnungen, ${j.drc.unconnected} nicht verbunden`]);
    rows.push([lvl(0, j.drc.parity), 'Abgleich Schaltplan ↔ Layout', j.drc.parity ? j.drc.parity + ' Abweichungen' : 'stimmt überein']);
  } else rows.push(['grey', 'Leiterplatte (DRC)', j.pcb ? 'nicht geprüft' : 'noch keine Leiterplatte']);
  const find = bomLookup();
  const n = opts.platinen;
  let short = [], total = 0, ownUsed = 0;
  const missL = [], missP = [], unl = [], noSup = [], viaMouser = [];
  const lines = (j.bom || []).map(b => {
    const p = find(b);
    const need = b.qty * n;
    const own = opts.useOwn && p ? Math.max(0, Lager.get(p)) : 0;
    const order = Math.max(0, need - own);
    if (own) ownUsed++;
    // ohne Preis von LCSC gilt der von Mouser
    const mouser = !!p && isNaN(p._price) && !isNaN(p._mprice);
    const price = p ? (mouser ? p._mprice : p._price) : NaN;
    const stock = p ? Math.max(p._stock, p._mstock) : -1;
    if (!b.lcsc) missL.push(b);
    else if (p && unlisted(p, '', 'LCSC')) unl.push(b);
    if (isNaN(price)) missP.push(b);
    else if (mouser) viaMouser.push(b);
    if (order > 0 && stock >= 0 && stock < order) short.push(`${b.ref} (${b.lcsc || b.mpn || b.value}): braucht ${order}, Lager ${nf0.format(stock)}`);
    if (order > 0 && stock < 0) noSup.push({ b, own, order });
    const sum = isNaN(price) ? NaN : price * order;
    if (!isNaN(sum)) total += sum;
    return { b, need, own, order, price, sum };
  });
  const noPrice = missP.length;
  const refs = (l, max = 6) => l.slice(0, max).map(b => b.ref).join(', ') + (l.length > max ? ', …' : '');
  const pos = c => c === 1 ? '1 Position' : c + ' Positionen';
  // LCSC ist nicht Pflicht: Solche Teile kommen von Mouser oder aus dem eigenen Lager
  const lNote = [missL.length ? `${pos(missL.length)} ohne LCSC-Nummer: ${refs(missL)}` : '', unl.length ? `bei LCSC nicht gelistet: ${refs(unl)}` : ''].filter(Boolean).join(' · ');
  rows.push([lvl(0, lNote), 'LCSC-Nummern', lNote || 'alle Positionen haben eine']);
  const nowhere = noPrice && missP.every(b => { const p = find(b); return p && (!b.lcsc || unl.includes(b)) && unlisted(p, '', 'Mouser'); });
  rows.push([lvl(0, noPrice), 'Preise', noPrice ? `${pos(noPrice)} ohne Preis: ${refs(missP)}${nowhere ? ' (weder bei LCSC noch bei Mouser)' : ''}` : 'für alle vorhanden']);
  const lack = x => x.own ? `${x.b.ref} (eigenes Lager ${x.own}, es fehlen ${x.order})` : `${x.b.ref} (es fehlen ${x.order})`;
  const sNote = noSup.length ? `${pos(noSup.length)} ohne Lieferantenlager: ${noSup.slice(0, 4).map(lack).join(', ')}${noSup.length > 4 ? ', …' : ''}` : '';
  rows.push([lvl(short.length, noSup.length), `Lager für ${n} Platine${n === 1 ? '' : 'n'}`, short.length || sNote ? [short.length ? (short.length === 1 ? '1 Position reicht nicht' : short.length + ' Positionen reichen nicht') : '', sNote].filter(Boolean).join(' · ') : 'reicht bei allen Positionen' + (ownUsed ? ` (eigenes Lager bei ${ownUsed} berücksichtigt)` : '')]);
  rows.push([j.gerber.exists && !j.gerber.outdated ? 'green' : 'yellow', 'Gerber-Daten', !j.gerber.exists ? 'noch nicht erzeugt' : j.gerber.outdated ? 'älter als die Leiterplatte – neu erzeugen' : 'aktuell']);
  // Bauteilstatus: aus der Prüfung (Bibliothek + Schaltplan), bei älteren Ergebnissen aus der Stückliste
  let st = Array.isArray(j.status) ? j.status.map(x => ({ ref: x.ref, status: lcNorm(x.status) })) : null;
  if (!st) {
    st = [];
    (j.bom || []).forEach(b => { const p = find(b); const s = p && lcOf(p); if (s && s !== 'Mass Production') String(b.ref).split(/,\s*/).forEach(r => st.push({ ref: r, status: s })); });
  }
  st = st.filter(x => x.status && x.status !== 'Mass Production');
  if (st.length) {
    const parts = ['Gesperrt', 'EOL', 'NRND'].map(k => { const r = st.filter(x => x.status === k).map(x => x.ref); return r.length ? `${r.length} ${k} (${r.slice(0, 8).join(', ')}${r.length > 8 ? ', …' : ''})` : ''; }).filter(Boolean);
    rows.push([st.some(x => x.status !== 'NRND') ? 'red' : 'yellow', 'Bauteilstatus', parts.join(' · ')]);
  } else rows.push(['green', 'Bauteilstatus', 'keine Bauteile mit EOL, NRND oder Gesperrt']);
  const worst = rows.some(r => r[0] === 'red') ? 'red' : rows.some(r => r[0] === 'yellow') ? 'yellow' : 'green';
  const pcb = opts.pcbCost || 0, asm = opts.asmCost || 0;
  const all = total + pcb + asm;
  const notes = [viaMouser.length ? `${refs(viaMouser)} mit Mouser-Preis gerechnet.` : '',
    noPrice ? (noPrice === 1 && !/,/.test(missP[0].ref) ? `${missP[0].ref} hat keinen Preis und ist nicht enthalten.` : `${refs(missP)} haben keinen Preis und sind nicht enthalten.`) : ''].filter(Boolean);
  const html = `<div class="ampel-head">${dot(worst)}<b>${worst === 'green' ? 'Bereit für die Fertigung' : worst === 'yellow' ? 'Fertigung möglich – Hinweise beachten' : 'Noch nicht fertigungsbereit'}</b></div>
    <div class="ampel">${rows.map(r => `<div class="ar">${dot(r[0])}<span class="k">${esc(r[1])}</span><span class="v">${esc(r[2])}</span></div>`).join('')}</div>
    <div class="cost"><div class="ch">Kosten für ${n} Platine${n === 1 ? '' : 'n'}</div>
      <div class="cr"><span>Bauteile (Preise laut Bibliothek)</span><b>${euro(total)}</b></div>
      ${pcb ? `<div class="cr"><span>Leiterplatten</span><b>${euro(pcb)}</b></div>` : ''}${asm ? `<div class="cr"><span>Bestückung / Sonstiges</span><b>${euro(asm)}</b></div>` : ''}
      <div class="cr sum"><span>Gesamt</span><b>${euro(all)}</b></div><div class="cr"><span>pro Platine</span><b>${euro(all / n)}</b></div>
      ${notes.map(t => `<div class="muted small">${esc(t)}</div>`).join('')}</div>`;
  return { worst, rows, lines, short, total, all, html, missL, missP, unl, noSup, lack, notes, st, n, pcb, asm, noPrice };
}

// Prüfbericht als eigenständige HTML-Datei: was ist noch fehlerhaft, mit allen Einzelheiten
function checkReportHtml(j, r, info) {
  const t = s => I18N.tr(s);
  const e = s => esc(t(s));
  const col = { red: '#c62828', yellow: '#b26a00', green: '#17803d', grey: '#8a919e' };
  const dotH = l => `<span class="d" style="background:${col[l] || col.grey}"></span>`;
  const head = r.worst === 'green' ? 'Bereit für die Fertigung' : r.worst === 'yellow' ? 'Fertigung möglich – Hinweise beachten' : 'Noch nicht fertigungsbereit';
  const sevT = s => s === 'error' ? 'Fehler' : s ? 'Warnung' : 'Hinweis';
  const pos = it => it.x != null ? ` <span class="m">@ (${String(it.x).replace('.', ',')} mm, ${String(it.y).replace('.', ',')} mm)</span>` : '';
  const findings = (list, withSheet) => `<table><thead><tr><th style="width:90px">${e('Schwere')}</th><th>${e('Beschreibung')}</th><th>${e('Betroffene Elemente')}</th>${withSheet ? `<th style="width:140px">${e('Blatt')}</th>` : ''}</tr></thead><tbody>`
    + list.map(v => `<tr class="${v.sev === 'error' ? 'err' : 'warn'}"><td><b>${e(sevT(v.sev))}</b>${v.type ? `<div class="m">${esc(v.type)}</div>` : ''}</td><td>${esc(v.desc)}</td>`
      + `<td>${(v.items || []).map(it => `<div>${esc(it.d)}${pos(it)}</div>`).join('') || '–'}</td>${withSheet ? `<td>${esc(v.sheet || '')}</td>` : ''}</tr>`).join('') + '</tbody></table>';
  const sec = (level, title, body, count) => `<section class="${level}"><h2>${dotH(level)}${e(title)}${count != null ? ` <span class="cnt">${count}</span>` : ''}</h2>${body}</section>`;
  const open = [];
  const ercList = (j.erc && j.erc.list) || [], drcList = (j.drc && j.drc.list) || [];
  if (j.erc && j.erc.ran && ercList.length) open.push(sec(j.erc.errors ? 'red' : 'yellow', 'Schaltplan (ERC)', findings(ercList, true), ercList.length));
  else if (j.erc && !j.erc.ran) open.push(sec('grey', 'Schaltplan (ERC)', `<p>${e('nicht geprüft')}</p>`));
  if (j.drc && j.drc.ran) {
    const groups = [...new Set(drcList.map(v => v.group || 'Designregeln'))];
    groups.forEach(g => {
      const l = drcList.filter(v => (v.group || 'Designregeln') === g);
      const bad = g === 'Nicht verbunden' || l.some(v => v.sev === 'error');
      open.push(sec(g === 'Abgleich mit dem Schaltplan' ? 'yellow' : bad ? 'red' : 'yellow', 'Leiterplatte (DRC): ' + g, findings(l, false), l.length));
    });
  } else if (j.drc) open.push(sec('grey', 'Leiterplatte (DRC)', `<p>${e(j.pcb ? 'nicht geprüft' : 'noch keine Leiterplatte')}</p>`));
  const bomT = (list, extra) => `<table><thead><tr><th>${e('Referenzen')}</th><th>${e('Wert')}</th><th>${e('Footprint')}</th><th>MPN</th>${extra ? `<th>LCSC</th>` : ''}</tr></thead><tbody>`
    + list.map(b => `<tr><td>${esc(b.ref)}</td><td>${esc(b.value)}</td><td>${esc(String(b.footprint || '').replace(/^[^:]*:/, ''))}</td><td>${esc(b.mpn || '')}</td>${extra ? `<td>${esc(b.lcsc)}</td>` : ''}</tr>`).join('') + '</tbody></table>';
  if (r.missL.length) open.push(sec('yellow', 'Positionen ohne LCSC-Nummer', bomT(r.missL, false), r.missL.length));
  if (r.unl.length) open.push(sec('yellow', 'Bei LCSC nicht gelistet', bomT(r.unl, true), r.unl.length));
  if (r.missP.length) open.push(sec('yellow', 'Positionen ohne Preis in der Bibliothek', `<p class="m">${e('„Preise & Lager prüfen“ ausführen, damit die Preise eingetragen werden.')}</p>` + bomT(r.missP, true), r.missP.length));
  if (r.short.length) open.push(sec('red', `Lager reicht nicht für ${r.n} Platine${r.n === 1 ? '' : 'n'}`, '<ul>' + r.short.map(s => `<li>${e(s)}</li>`).join('') + '</ul>', r.short.length));
  if (r.noSup.length) open.push(sec('yellow', 'Positionen ohne Lieferantenlager', '<ul>' + r.noSup.map(x => `<li>${e(r.lack(x))}</li>`).join('') + '</ul>', r.noSup.length));
  if (r.st.length) {
    const lvl = r.st.some(x => x.status !== 'NRND') ? 'red' : 'yellow';
    open.push(sec(lvl, 'Bauteilstatus', `<table><thead><tr><th>${e('Referenz')}</th><th>${e('Status')}</th><th>${e('Bedeutung')}</th></tr></thead><tbody>`
      + r.st.map(x => `<tr><td>${esc(x.ref)}</td><td><b>${esc(x.status)}</b></td><td>${e(LIFECYCLE[x.status] ? LIFECYCLE[x.status].text : '')}</td></tr>`).join('') + '</tbody></table>', r.st.length));
  }
  if (j.gerber && (!j.gerber.exists || j.gerber.outdated)) open.push(sec('yellow', 'Gerber-Daten', `<p>${e(!j.gerber.exists ? 'noch nicht erzeugt' : 'älter als die Leiterplatte – neu erzeugen')}</p>`));
  const lines = r.lines.map(l => `<tr><td>${esc(l.b.ref)}</td><td>${esc(l.b.value)}</td><td>${esc(l.b.lcsc || '–')}</td><td class="r">${l.need}</td><td class="r">${l.own ? l.own : ''}</td><td class="r">${l.order}</td><td class="r">${isNaN(l.price) ? '–' : nf4.format(l.price) + ' €'}</td><td class="r">${isNaN(l.sum) ? '–' : esc(euro(l.sum))}</td></tr>`).join('');
  const d = new Date();
  return `<!DOCTYPE html><html lang="${I18N.lang}"><head><meta charset="utf-8"><title>${e('Prüfbericht')} – ${esc(info.name)}</title><style>
body{font:14px/1.5 "Segoe UI",system-ui,sans-serif;color:#191c23;background:#f3f4f7;margin:0;padding:28px}
.wrap{max-width:1100px;margin:0 auto}
header{background:#fff;border:1px solid #e1e4eb;border-radius:12px;padding:20px 24px;margin-bottom:16px}
h1{font-size:22px;margin:0 0 4px}.m{color:#687080;font-size:12.5px}
.big{display:flex;align-items:center;gap:12px;font-size:18px;font-weight:650;margin-top:14px}
.big .d{width:16px;height:16px}
.d{display:inline-block;width:11px;height:11px;border-radius:50%;margin-right:9px;vertical-align:0}
.sum{display:grid;grid-template-columns:auto 1fr;gap:6px 18px;margin-top:14px}
.sum div:nth-child(odd){font-weight:600}
section{background:#fff;border:1px solid #e1e4eb;border-left:4px solid #8a919e;border-radius:12px;padding:16px 20px;margin-bottom:14px}
section.red{border-left-color:#c62828}section.yellow{border-left-color:#e0a106}section.green{border-left-color:#17803d}
h2{font-size:16px;margin:0 0 10px}.cnt{font-size:12px;font-weight:600;background:#eef0f5;border-radius:10px;padding:2px 8px;margin-left:6px;color:#4b5563}
table{border-collapse:collapse;width:100%;font-size:13px}th{text-align:left;color:#687080;font-weight:600;border-bottom:1px solid #e1e4eb;padding:6px 8px}
td{border-bottom:1px solid #f0f1f5;padding:6px 8px;vertical-align:top}td.r,th.r{text-align:right;white-space:nowrap}
tr.err td:first-child b{color:#c62828}tr.warn td:first-child b{color:#b26a00}
.ok{background:#e4f5ea;border:1px solid #b8e0c6;border-radius:12px;padding:16px 20px;margin-bottom:14px;color:#116330;font-weight:600}
ul{margin:0;padding-left:20px}.cost td{border:0;padding:3px 8px}.cost tr.t td{font-weight:700;border-top:1px solid #e1e4eb}
details summary{cursor:pointer;font-weight:600;margin-bottom:8px}
@media print{body{background:#fff;padding:0}section,header{break-inside:avoid}}
</style></head><body><div class="wrap">
<header><h1>${e('Prüfbericht')}: ${esc(info.name)}${info.rev ? ` · ${e('Revision')} ${esc(info.rev)}` : ''}</h1>
<div class="m">${esc(info.dir)} · ${e('erstellt')} ${esc(fmtDate(d.getTime()))} · KiCad Engineering Desktop</div>
<div class="big">${dotH(r.worst)}${e(head)}</div>
<div class="sum">${r.rows.map(x => `<div>${dotH(x[0])}${e(x[1])}</div><div>${e(x[2])}</div>`).join('')}</div></header>
${open.length ? `<h2 style="margin:22px 4px 10px">${e('Was noch zu tun ist')}</h2>` + open.join('') : `<div class="ok">${e('Keine offenen Punkte – alles in Ordnung.')}</div>`}
<section class="green"><h2>${e(`Kosten für ${r.n} Platine${r.n === 1 ? '' : 'n'}`)}</h2><table class="cost">
<tr><td>${e('Bauteile (Preise laut Bibliothek)')}</td><td class="r">${esc(euro(r.total))}</td></tr>
${r.pcb ? `<tr><td>${e('Leiterplatten')}</td><td class="r">${esc(euro(r.pcb))}</td></tr>` : ''}${r.asm ? `<tr><td>${e('Bestückung / Sonstiges')}</td><td class="r">${esc(euro(r.asm))}</td></tr>` : ''}
<tr class="t"><td>${e('Gesamt')}</td><td class="r">${esc(euro(r.all))}</td></tr><tr><td>${e('pro Platine')}</td><td class="r">${esc(euro(r.all / r.n))}</td></tr></table>
${r.notes.map(x => `<p class="m">${e(x)}</p>`).join('')}
<details><summary>${e('Stückliste')} (${r.lines.length})</summary><table><thead><tr><th>${e('Referenzen')}</th><th>${e('Wert')}</th><th>LCSC</th><th class="r">${e('Bedarf')}</th><th class="r">${e('Eigenes Lager')}</th><th class="r">${e('Bestellen')}</th><th class="r">${e('Preis')}</th><th class="r">${e('Summe')}</th></tr></thead><tbody>${lines}</tbody></table></details></section>
</div></body></html>`;
}

// ================================================================== Projektaktionen: Revision, Platinenbild
// Bild (SVG/PNG) in einem Rahmen zoomen: Mausrad = zoomen um den Mauszeiger, ziehen = verschieben,
// Doppelklick = wieder einpassen. Die Größe wird über width/height gesetzt, damit SVGs scharf bleiben.
function makeZoomable(box, img) {
  box.classList.add('zoombox');
  box.title = 'Mausrad: zoomen · Ziehen: verschieben · Doppelklick: einpassen';
  let s = 1, x = 0, y = 0, base = null;
  const apply = () => {
    if (!base) return;
    img.style.width = base.w * s + 'px';
    img.style.height = base.h * s + 'px';
    img.style.left = x + 'px';
    img.style.top = y + 'px';
    box.classList.toggle('zoomed', s > 1.001);
  };
  const fit = () => {
    const bw = box.clientWidth, bh = box.clientHeight;
    if (!bw || !bh) return;
    const iw = img.naturalWidth || bw, ih = img.naturalHeight || bh;
    const r = Math.min((bw - 8) / iw, (bh - 8) / ih);
    base = { w: iw * r, h: ih * r };
    s = 1; x = (bw - base.w) / 2; y = (bh - base.h) / 2;
    apply();
  };
  box.addEventListener('wheel', e => {
    if (!base) return;
    e.preventDefault();
    const r = box.getBoundingClientRect();
    const mx = e.clientX - r.left, my = e.clientY - r.top;
    const ns = Math.min(40, Math.max(1, s * (e.deltaY < 0 ? 1.25 : 0.8)));
    if (ns === 1) { fit(); return; }
    const k = ns / s;
    x = mx - (mx - x) * k; y = my - (my - y) * k; s = ns;
    apply();
  }, { passive: false });
  box.addEventListener('mousedown', e => {
    if (e.button !== 0 || !base) return;
    e.preventDefault();
    const x0 = e.clientX - x, y0 = e.clientY - y;
    box.classList.add('dragging');
    const mv = ev => { x = ev.clientX - x0; y = ev.clientY - y0; apply(); };
    const up = () => { box.classList.remove('dragging'); document.removeEventListener('mousemove', mv); document.removeEventListener('mouseup', up); };
    document.addEventListener('mousemove', mv);
    document.addEventListener('mouseup', up);
  });
  box.addEventListener('dblclick', fit);
  // Rahmen ändert die Größe (z. B. Detailbereich breiter gezogen): nicht gezoomt -> neu einpassen
  if (window.ResizeObserver) new ResizeObserver(() => { if (s <= 1.001) fit(); }).observe(box);
  if (img.complete && img.naturalWidth) requestAnimationFrame(fit); else img.addEventListener('load', fit, { once: true });
  return { fit };
}

async function showBoard(pcbPath) {
  const box = h(`<div class="board-view"><div class="board-tabs"><button class="btn on" data-s="top" data-no-i18n>Top</button><button class="btn" data-s="bottom" data-no-i18n>Bottom</button><span class="muted small" style="margin-left:auto;align-self:center">Mausrad: zoomen · ziehen: verschieben · Doppelklick: einpassen</span></div><div class="board-img"><div class="muted">Bild wird berechnet …</div></div></div>`);
  const load = async side => {
    $$('.board-tabs .btn', box).forEach(b => b.classList.toggle('on', b.dataset.s === side));
    $('.board-img', box).innerHTML = '<div class="muted">Bild wird berechnet …</div>';
    try {
      const url = await invoke('render_board', { pcb: pcbPath, side });
      $('.board-img', box).innerHTML = `<img src="${url}" alt="" draggable="false">`;
      makeZoomable($('.board-img', box), $('.board-img img', box));
    }
    catch (e) { $('.board-img', box).innerHTML = `<div class="warn-text">${esc(String(e))}</div>`; }
  };
  $$('.board-tabs .btn', box).forEach(b => b.onclick = () => load(b.dataset.s));
  load('top');
  dialog({ kind: 'info', title: 'Platinenbild – ' + P.stem(pcbPath), html: '', extra: box, wide: true });
}

// ================================================================== Ersteinrichtung (erster Start)
// Pflichtfenster: Bibliotheks- und Projektordner festlegen. Lässt sich nur mit gültigen Pfaden schließen;
// fehlende Ordner legt das Programm an.
const FirstRun = {
  async needed() { return (await Settings.get('FirstRunDone')) !== '1'; },
  // Startwerte einer Neuinstallation: Preisstaffel und kritischer Lagerbestand. Schon gespeicherte Werte bleiben.
  async defaults() {
    for (const k of ['TauriPriceQty', 'TauriLagerMin']) {
      if (!await Settings.get(k)) await Settings.set(k, '100');
    }
  },

  show(info) {
    const docs = (App.paths && App.paths.documents) || '';
    const libDef = info.library_root || (docs ? P.join(docs, 'KiCad', 'LIBRARY') : '');
    const prjDef = info.projects_root || (docs ? P.join(docs, 'KiCad', 'Projekte') : '');
    return new Promise(resolve => {
      const back = h(`<div class="backdrop"><div class="dialog wide" role="dialog">
        <div class="d-body"><div class="d-icon info">${icon('folderOpen')}</div>
        <div style="flex:1;min-width:0"><div class="d-title">Willkommen bei KiCad Engineering Desktop</div>
        <div class="d-text">Bitte lege fest, wo deine Bauteilbibliothek und deine KiCad-Projekte liegen.
        Ordner, die es noch nicht gibt, werden angelegt.</div>
        <div class="fr-row"><label>Bibliotheksordner <span class="muted small">(mit „symbols“ und „footprints“)</span></label>
          <div class="fr-ctl"><input class="field" id="frLib" spellcheck="false"><button class="btn" id="frLibB">${icon('folderOpen')}<span class="lbl">Durchsuchen …</span></button></div></div>
        <div class="fr-row"><label>Projektordner</label>
          <div class="fr-ctl"><input class="field" id="frPrj" spellcheck="false"><button class="btn" id="frPrjB">${icon('folderOpen')}<span class="lbl">Durchsuchen …</span></button></div></div>
        <div class="fr-err" id="frErr"></div>
        </div></div>
        <div class="d-buttons"><button class="btn primary" id="frOk">Übernehmen</button></div></div></div>`);
      const q = s => back.querySelector(s);
      const lib = q('#frLib'), prj = q('#frPrj'), ok = q('#frOk'), err = q('#frErr');
      lib.value = libDef; prj.value = prjDef;
      const abs = v => /^[A-Za-z]:\\/.test(v.trim()) || /^\\\\[^\\]+\\[^\\]+/.test(v.trim());
      const check = () => { ok.disabled = !(abs(lib.value) && abs(prj.value)); };
      lib.oninput = prj.oninput = () => { err.textContent = ''; check(); };
      q('#frLibB').onclick = async () => { const d = await pickDialog('pick_folder', { title: 'Bibliotheksordner wählen', start: lib.value }); if (d) { lib.value = d; err.textContent = ''; check(); } };
      q('#frPrjB').onclick = async () => { const d = await pickDialog('pick_folder', { title: 'Projektordner wählen', start: prj.value }); if (d) { prj.value = d; err.textContent = ''; check(); } };
      // kein Schließen mit Escape: das Fenster lässt sich nur mit gültigen Pfaden beenden
      const onKey = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); } };
      document.addEventListener('keydown', onKey, true);
      ok.onclick = async () => {
        ok.disabled = true;
        try {
          const r = await invoke('first_run_setup', { lib: lib.value.trim(), projects: prj.value.trim() });
          document.removeEventListener('keydown', onKey, true);
          back.remove();
          resolve(r);
        } catch (e) { err.textContent = String(e); check(); }
      };
      check();
      $('#modalLayer').appendChild(back);
      lib.focus();
    });
  },

  // Fenster so groß machen, dass die Seite ohne Scrollbalken passt (nur beim ersten Start)
  async fit() {
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    let dw = 0, dh = 0;
    for (const el of [document.querySelector('.page.active'), document.documentElement, document.querySelector('#app')]) {
      if (!el) continue;
      dw = Math.max(dw, el.scrollWidth - el.clientWidth);
      dh = Math.max(dh, el.scrollHeight - el.clientHeight);
    }
    if (dw > 0 || dh > 0) await invoke('fit_window', { dw, dh }).catch(() => {});
  },
};

// ================================================================== KiCad beim Start einrichten
// Ist KiCad installiert, die Bibliothek dort aber noch nicht eingetragen (KICAD_LIBRARY fehlt, z. B. frisch installiertes
// KiCad), startet beim Programmstart „KiCad einrichten“ in einem Fenster mit Fortschritt. Es schließt sich danach von selbst.
// Zeigt KICAD_LIBRARY schon auf einen anderen Ordner, bleibt es beim Hinweis in der Übersicht.
const SetupPopup = {
  STEPS: [['Pfadvariablen', /\[OK\] Pfadvariablen/], ['Symbolbibliotheken', /\[OK\] \d+ Symbolbibliotheken/], ['Footprintbibliotheken', /\[OK\] \d+ Footprintbibliotheken/]],
  MIN_MS: 2000,             // so lange ist der Fortschritt mindestens zu sehen
  POLL_MS: 1500,            // Abstand der Prüfung, ob KiCad inzwischen geschlossen ist

  needed() {
    const ov = App.ov;
    return !!(App.lib && App.scriptsDir && !Tools.running && ov && ov.kicads.length && !ov.kicad_library_var);
  },

  async run() {
    if (!this.needed()) return;
    const ver = App.ov.cfg_version, old = App.ov.older_cfg;
    const inst = Tools.kicadVersions().find(x => x.v === ver);
    const back = h(`<div class="backdrop"><div class="dialog setup-pop" role="dialog">
      <div class="d-body"><div class="d-icon info">${icon('kicad')}</div>
      <div class="sp-main"><div class="d-title">KiCad wird eingerichtet</div><div class="d-text"></div>
        <div class="sp-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100"><i></i></div>
        <div class="sp-steps">${this.STEPS.map(([t]) => `<div class="sp-step"><span class="sp-ic">${icon('check')}</span><span>${esc(t)}</span></div>`).join('')}</div>
      </div></div><div class="d-buttons"></div></div></div>`);
    const text = $('.d-text', back), bar = $('.sp-bar', back), steps = $$('.sp-step', back), btns = $('.d-buttons', back);
    const wait = ms => new Promise(r => setTimeout(r, ms));
    const progress = n => {                       // n = erledigte Schritte
      const pc = Math.round(10 + 90 * n / steps.length);
      bar.firstElementChild.style.width = pc + '%';
      bar.setAttribute('aria-valuenow', pc);
      steps.forEach((s, i) => { s.classList.toggle('done', i < n); s.classList.toggle('now', i === n); });
    };
    // Text und Knöpfe; ohne Knöpfe läuft die Einrichtung. Liefert ein Promise mit dem Wert des geklickten Knopfs
    const view = (cls, t, buttons = []) => {
      back.firstElementChild.className = 'dialog setup-pop ' + cls;
      text.textContent = t;
      btns.innerHTML = '';
      btns.hidden = !buttons.length;
      return new Promise(r => buttons.forEach(([label, value, primary]) => {
        const b = h(`<button class="btn${primary ? ' primary' : ''}">${esc(label)}</button>`);
        b.onclick = () => r(value);
        btns.appendChild(b);
        if (primary) b.focus();
      }));
    };
    // die Oberfläche dahinter ist noch nicht fertig geladen: Tasten nur für die Knöpfe des Fensters
    const onKey = e => { if (!['Tab', 'Enter', ' '].includes(e.key)) { e.preventDefault(); e.stopPropagation(); } };
    document.addEventListener('keydown', onKey, true);
    $('#modalLayer').appendChild(back);
    try {
      // KiCad übernimmt die Einstellungen einer älteren Version nur beim allerersten Start; danach wäre es zu spät
      if (old && !await view('ask', `KiCad ${ver} wurde noch nie gestartet, es gibt aber Einstellungen von KiCad ${old}. KiCad bietet nur beim ersten Start an, sie zu übernehmen.\n\nSollen sie übernommen werden, wähle „Später“, starte zuerst KiCad und danach dieses Programm neu.`,
        [['Jetzt einrichten', true, true], ['Später', false]])) return;
      for (;;) {
        // KiCad überschreibt die Einstellungen beim Beenden: warten, bis es geschlossen ist
        if ((await invoke('running_kicad')).length) {
          let later = false;
          view('ask', 'KiCad ist geöffnet. Bitte KiCad vollständig schließen, die Einrichtung startet dann von selbst.', [['Später', true]]).then(() => { later = true; });
          while (!later && (await invoke('running_kicad')).length) await wait(this.POLL_MS);
          if (later) return;
        }
        view('busy', `Die Bibliothek wird in KiCad ${ver} eingetragen.`);
        progress(0);
        const t0 = Date.now();
        Tools.watch = () => progress(this.STEPS.filter(([, re]) => re.test(Tools.plain)).length);
        const code = await Tools.runWait('KiCad einrichten', 'Setup_KiCad.ps1', Tools.setupArgs(ver, inst && inst.dir), null, 'KiCad');
        Tools.watch = null;
        if (code === 0) {
          await wait(Math.max(0, this.MIN_MS - (Date.now() - t0)));
          progress(steps.length);
          text.textContent = `KiCad ${ver} ist eingerichtet.`;
          await wait(700);
          return;
        }
        if ((await invoke('running_kicad')).length) continue;      // KiCad wurde inzwischen gestartet
        if (!await view('fail', 'Die Einrichtung ist fehlgeschlagen. Die Details stehen im Protokoll unter Werkzeuge.', [['Erneut versuchen', true, true], ['Später', false]])) return;
      }
    } finally {
      Tools.watch = null;
      document.removeEventListener('keydown', onKey, true);
      back.remove();
    }
  },
};

// ================================================================== Bibliotheken, die KiCad noch nicht kennt
// Vergleicht die Library mit den Bibliothekstabellen von KiCad. Fehlt dort etwas, steht auf jeder Seite ein Hinweis.
// Für eine im Programm neu angelegte Bibliothek startet „KiCad einrichten“ von selbst im Hintergrund. KiCad überschreibt
// seine Einstellungen beim Beenden: ist es geöffnet, wartet die Einrichtung, bis es geschlossen ist.
const KiCadLibs = {
  POLL_MS: 5000,
  missing: [],
  auto: false,             // Einrichtung steht an und startet, sobald es geht
  failed: false,
  busy: false,
  timer: null,

  // created: nach dem Anlegen im Programm; kommt dadurch etwas hinzu, wird es gleich eingebunden
  async check(created) {
    const ov = App.ov;
    if (!App.lib || !ov) return;
    const before = new Set(this.missing);
    this.missing = ov.kicads.length ? await invoke('libraries_not_in_kicad', { lib: App.lib, version: ov.cfg_version }).catch(() => []) : [];
    if (!this.missing.length) this.auto = this.failed = false;
    // zeigt KiCad auf einen anderen Bibliotheksordner oder wurde es nie gestartet, entscheidet der Nutzer
    else if (created && ov.kicad_library_var && P.same(P.win(ov.kicad_library_var), App.lib) && this.missing.some(l => !before.has(l))) this.auto = true;
    this.render();
    if (this.auto) this.setup();
  },

  render(open) {
    const el = $('#libNotice');
    el.hidden = !this.missing.length;
    if (el.hidden) { el.innerHTML = ''; return; }
    const names = this.missing.length > 8 ? this.missing.slice(0, 8).join(', ') + ' …' : this.missing.join(', ');
    const state = this.busy ? 'Wird gerade in KiCad eingebunden …'
      : this.auto && open ? 'KiCad ist geöffnet. Die Einbindung startet von selbst, sobald KiCad geschlossen ist.'
        : this.auto ? 'Die Einbindung startet von selbst, sobald das laufende Werkzeug fertig ist.'
          : this.failed ? 'Die Einrichtung ist fehlgeschlagen. Die Details stehen im Protokoll unter Werkzeuge.'
            : 'Ihre Bauteile sind in KiCad noch nicht sichtbar und nicht verfügbar.';
    el.innerHTML = `${icon('alert')}<div class="ln-text"><b><span>${this.missing.length === 1 ? 'Diese Bibliothek ist in KiCad noch nicht eingebunden:' : 'Diese Bibliotheken sind in KiCad noch nicht eingebunden:'}</span> <span data-no-i18n>${esc(names)}</span></b><span>${esc(state)}</span></div>${this.auto || this.busy ? '' : '<button class="btn small primary">Jetzt einbinden</button>'}`;
    const b = $('button', el);
    if (b) b.onclick = () => this.start();
  },

  async start() {
    await App.refreshOverview().catch(() => {});
    if (!this.missing.length) return;
    if (!App.ov.kicad_library_var) { await SetupPopup.run(); await App.refreshOverview(); return; }
    this.auto = true;
    await this.setup();
  },

  async setup() {
    if (this.busy) return;
    clearTimeout(this.timer);
    this.busy = true;
    let open = false;
    try {
      open = (await invoke('running_kicad').catch(() => [])).length > 0;
      if (open || Tools.running) return;
      const ver = App.ov.cfg_version, inst = Tools.kicadVersions().find(x => x.v === ver), names = this.missing.join(', ');
      this.render();
      const code = await Tools.runWait('KiCad einrichten', 'Setup_KiCad.ps1', Tools.setupArgs(ver, inst && inst.dir), null, 'KiCad');
      if (code !== 0) {
        if ((await invoke('running_kicad').catch(() => [])).length) { open = true; return; }     // KiCad wurde inzwischen gestartet
        this.auto = false;
        this.failed = true;
        return;
      }
      this.auto = this.failed = false;
      this.missing = await invoke('libraries_not_in_kicad', { lib: App.lib, version: ver }).catch(() => []);
      if (!this.missing.length) toast(`In KiCad eingebunden: ${names}`);
      else this.failed = true;
    } finally {
      this.busy = false;
      this.render(open);
      if (this.auto) this.timer = setTimeout(() => this.setup(), this.POLL_MS);
    }
  },
};
