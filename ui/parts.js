// Bauteile: alle Symbole aller Bibliotheken, gruppiert, durchsuchbar, sortierbar
function prop(p, k) { const v = p.props[k]; return v == null ? '' : String(v); }
function propPrefix(p, prefix) {
  const lp = prefix.toLowerCase();
  for (const k in p.props) if (k.toLowerCase().startsWith(lp)) return String(p.props[k] || '');
  return '';
}
function parseNum(s) {
  if (!s) return NaN;
  const t = s.replace(/,/g, '.').replace(/[^0-9.]/g, '');
  return t ? parseFloat(t) : NaN;
}
// "25300 (29.11.2026)" -> 25300, "nicht gelistet (...)" -> -1
function parseStock(s) {
  const k = s.indexOf('(');
  const d = (k >= 0 ? s.slice(0, k) : s).replace(/\D/g, '');
  return d ? parseInt(d, 10) : -1;
}
function partDesc(p) { return prop(p, 'Description') || prop(p, 'ki_description'); }

// Bauteilstatus (Symbolfeld „Lifecycle“, Quelle in „Lifecycle Source“): Ampel
const LIFECYCLE = {
  'Mass Production': { rank: 0, cls: 'lc-ok', ic: 'dot', label: 'Mass Production', text: 'Serienproduktion, uneingeschränkt lieferbar' },
  NRND: { rank: 1, cls: 'lc-nrnd', ic: 'dot', label: 'NRND', text: 'nicht für Neuentwicklungen empfohlen' },
  EOL: { rank: 2, cls: 'lc-eol', ic: 'dot', label: 'EOL', text: 'abgekündigt / End of Life' },
  Gesperrt: { rank: 3, cls: 'lc-lock', ic: 'lock', label: 'Gesperrt', text: 'darf nicht verwendet werden' },
};
function lcNorm(v) {
  const t = String(v || '').trim().toLowerCase();
  if (!t) return '';
  if (/gesperrt|blocked|locked/.test(t)) return 'Gesperrt';
  if (/not recommended|nrnd/.test(t)) return 'NRND';
  if (/obsolete|end of life|^eol|last time buy|discontinu/.test(t)) return 'EOL';
  if (/production|active|aktiv/.test(t)) return 'Mass Production';
  return '';
}
function partSearch(p) {
  return [p.library, p.symbol, lcOf(p), prop(p, 'Value'), prop(p, 'Manufacturer'), prop(p, 'MPN'), prop(p, 'LCSC'), prop(p, 'Mouser'),
    prop(p, 'Package'), partDesc(p), prop(p, 'ki_keywords'), prop(p, 'Footprint')].join(' ').toLowerCase();
}
function lcOf(p) { return lcNorm(prop(p, 'Lifecycle')); }
function lcIcon(st, src) {
  const d = LIFECYCLE[st];
  if (!d) return `<span class="lc lc-none" title="Status unbekannt">${icon('dot')}</span>`;
  return `<span class="lc ${d.cls}" title="${esc(d.label + ' – ' + d.text + (src ? '\nQuelle: ' + src : ''))}">${icon(d.ic)}</span>`;
}

const PART_COLS = [
  { key: 'st', head: 'Status', menu: 'Status (Ampel)', w: 34, num: true, html: p => lcIcon(lcOf(p), prop(p, 'Lifecycle Source')), headHtml: () => icon('dot', 'lc-head'),
    get: p => { const d = LIFECYCLE[lcOf(p)]; return d ? d.rank : -1; }, text: p => lcOf(p) || 'unbekannt' },
  { key: 'lib', head: 'Bibliothek', w: 110, get: p => p.library, cls: 'lib', onlyFlat: true },
  { key: 'sym', head: 'Symbol', w: 210, get: p => p.symbol, cls: 'sym' },
  { key: 'val', head: 'Wert', w: 110, get: p => prop(p, 'Value') },
  { key: 'man', head: 'Hersteller', w: 120, get: p => prop(p, 'Manufacturer') },
  { key: 'mpn', head: 'MPN', w: 160, get: p => prop(p, 'MPN') },
  { key: 'lcsc', head: 'LCSC', w: 90, get: p => prop(p, 'LCSC') },
  { key: 'price', head: 'LCSC €', w: 90, num: true, get: p => p._price, fmt: v => isNaN(v) ? '' : nf4.format(v) },
  { key: 'stock', head: 'LCSC Lager', w: 95, num: true, get: p => p._stock, fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'mprice', head: 'Mouser €', w: 90, num: true, get: p => p._mprice, fmt: v => isNaN(v) ? '' : nf4.format(v) },
  { key: 'mstock', head: 'Mouser Lager', w: 105, num: true, get: p => p._mstock, fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'own', head: 'Eigenes Lager', w: 100, num: true, get: p => Lager.get(p), fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'pkg', head: 'Package', w: 100, get: p => prop(p, 'Package') },
  { key: 'desc', head: 'Beschreibung', w: 260, get: p => partDesc(p) },
];

const Parts = {
  all: [],
  libs: [],
  collapsed: new Set(),
  grouped: true,
  sortCol: null,
  sortDir: 1,
  search: '',
  libFilter: '',
  cur: null,           // markiertes Bauteil
  lastMenge: 500,
  rows: [],            // angezeigte Zeilen
  colW: {},            // Spaltenbreiten je Spalte (gespeichert)
  detail: false,       // Detailbereich rechts sichtbar
  detGen: 0,
  svgCache: {},

  async build() {
    const el = $('#page-parts');
    el.innerHTML = '';
    this.grouped = (await Settings.get('PartsGrouped')) !== '0';
    try { this.colW = JSON.parse((await Settings.get('TauriPartsCols3')) || '{}') || {}; } catch { this.colW = {}; }
    try { this.hidden = new Set(JSON.parse((await Settings.get('TauriPartsHidden')) || '[]')); } catch { this.hidden = new Set(); }
    el.appendChild(h(`<div class="card parts-card">
      <div class="parts-tools">
        <div>
          <div class="icon-bar" id="ptBar">
            <button class="btn icon-btn" id="ptDs" title="Datenblatt öffnen"><span data-icon="datasheet"></span></button>
            <button class="btn icon-btn" id="ptLcsc" title="LCSC-Seite öffnen"><span data-icon="shopL"></span></button>
            <button class="btn icon-btn" id="ptMouser" title="Mouser-Seite öffnen"><span data-icon="shopM"></span></button>
            <span class="sep"></span>
            <button class="btn icon-btn" id="ptToggle" title="Alle Kategorien auf-/zuklappen"><span data-icon="collapse"></span></button>
            <button class="btn icon-btn" id="ptGroup"><span data-icon="group"></span></button>
            <button class="btn icon-btn" id="ptCols" title="Spalten ein- und ausblenden (auch per Rechtsklick auf die Spaltenköpfe)"><span data-icon="columns"></span></button>
            <button class="btn icon-btn" id="ptDetail" title="Details: Vorschau, Lagerverlauf, eigenes Lager, Verwendung (Leertaste)"><span data-icon="info"></span></button>
          </div>
          <div class="icon-tip muted small" id="ptTip"></div>
        </div>
        <div class="row">
          <div class="search-field"><span data-icon="search"></span><input class="field" id="ptSearch" placeholder="Suchen in allen Feldern …" spellcheck="false"></div>
          <span class="muted">Bibliothek:</span>
          <select class="field" id="ptLib" style="width:200px"></select>
          <span class="spacer"></span>
          <span class="muted small" id="ptCount"></span>
        </div>
      </div>
      <div class="parts-main">
        <div class="table-wrap" id="ptWrap" tabindex="0">
          <table class="grid parts-table" id="ptTable"><colgroup></colgroup><thead></thead><tbody></tbody></table>
        </div>
        <div class="split-h" id="ptSplit" hidden></div>
        <div class="part-detail" id="ptDet" hidden></div>
      </div>
      <div class="parts-foot" id="ptState"></div>
    </div>`));
    // Infozeile unter den Symbol-Knöpfen: zeigt beim Überfahren, was der Knopf tut (Text = title, ggf. übersetzt)
    const tip = $('#ptTip');
    $('#ptBar').addEventListener('mouseover', e => { const b = e.target.closest('button'); tip.textContent = b ? b.title : ''; });
    $('#ptBar').addEventListener('mouseleave', () => { tip.textContent = ''; });
    $('#ptBar').addEventListener('focusin', e => { const b = e.target.closest('button'); if (b) tip.textContent = b.title; });
    $('#ptBar').addEventListener('focusout', () => { tip.textContent = ''; });
    $('#ptDs').onclick = () => this.openDatasheet(this.cur);
    $('#ptLcsc').onclick = () => this.openLcsc(this.cur);
    $('#ptMouser').onclick = () => this.openMouser(this.cur);
    $('#ptToggle').onclick = () => this.toggleAll();
    $('#ptGroup').onclick = () => { this.grouped = !this.grouped; Settings.set('PartsGrouped', this.grouped ? '1' : '0'); this.render(); };
    $('#ptSearch').oninput = e => { this.search = e.target.value.toLowerCase().trim(); this.render(); };
    $('#ptLib').onchange = e => { this.libFilter = e.target.value; this.render(); };
    $('#ptWrap').addEventListener('keydown', e => this.onKey(e));
    $('#ptDetail').onclick = () => this.setDetail(!this.detail);
    attachSplitter($('#ptSplit'), { host: $('.parts-main'), cssVar: '--det-w', setting: 'TauriDetailWidth', side: 'right', min: 260, max: 900, def: 400 });
    $('#ptCols').onclick = () => { const r = $('#ptCols').getBoundingClientRect(); this.colMenu(r.left, r.bottom + 4); };
    $('#ptTable thead').addEventListener('contextmenu', e => { e.preventDefault(); this.colMenu(e.clientX, e.clientY); });
    this.setDetail((await Settings.get('TauriPartsDetail')) === '1', true);
  },

  setDetail(on, quiet) {
    this.detail = on;
    if (!quiet) Settings.set('TauriPartsDetail', on ? '1' : '0');
    $('#ptDet').hidden = !on;
    $('#ptSplit').hidden = !on;
    $('#ptDetail').classList.toggle('on', on);
    if (on) this.renderDetail(this.cur);
  },

  load(scan) {
    this.all = scan.parts.filter(p => !p.power).map((p, i) => {
      p._i = i;
      p._price = parseNum(propPrefix(p, 'Price (EUR, '));
      p._mprice = parseNum(propPrefix(p, 'Price Mouser (EUR, '));
      p._stock = parseStock(prop(p, 'Stock (LCSC)'));
      p._mstock = parseStock(prop(p, 'Stock (Mouser)'));
      p._search = partSearch(p);
      return p;
    });
    this.libs = [...new Set(this.all.map(p => p.library))].sort(collator.compare);
    const sel = $('#ptLib');
    if (!this.libs.includes(this.libFilter)) this.libFilter = '';
    sel.innerHTML = '<option value="">(alle)</option>' + this.libs.map(l => `<option>${esc(l)}</option>`).join('');
    sel.value = this.libFilter;
    if (this.cur) this.cur = this.all.find(p => p.library === this.cur.library && p.symbol === this.cur.symbol) || null;
    this.updatePriceState();
    this.render();
  },

  lagerMin() { return (Tools.v && Tools.v.lagerMin != null) ? Tools.v.lagerMin : 1000; },

  // Stand der Preise in der Bibliothek (last_query.txt, sonst Datum in den Lagerfeldern)
  updatePriceState() {
    const st = (App.ov && App.ov.price_state) || {};
    const m = parseInt(st.Menge || '', 10);
    if (m > 0) this.lastMenge = m;
    const fmt = v => { const d = v ? new Date(v) : null; return d && !isNaN(d) ? fmtDate(d.getTime()) + ' Uhr' : null; };
    const newest = field => {
      let best = null;
      this.all.forEach(p => {
        const mm = prop(p, field).match(/\((\d{2})\.(\d{2})\.(\d{4})\)/);
        if (mm) { const d = new Date(+mm[3], +mm[2] - 1, +mm[1]); if (!best || d > best) best = d; }
      });
      return best ? `${pad2(best.getDate())}.${pad2(best.getMonth() + 1)}.${best.getFullYear()}` : null;
    };
    const lcsc = fmt(st.LCSC) || newest('Stock (LCSC)');
    const mouser = fmt(st.Mouser) || newest('Stock (Mouser)');
    $('#ptState').innerHTML = `<span>Preise und Lager in der Bibliothek</span><span>LCSC: <b>${esc(lcsc || 'noch nicht abgefragt')}</b></span>`
      + `<span>Mouser: <b>${esc(mouser || 'noch nicht abgefragt')}</b></span><span>Preisstaffel: <b>${nf0.format(this.lastMenge)} Stück</b></span>`;
  },

  stats() {
    if (!App.scan) return null;
    const min = this.lagerMin();
    const s = { parts: 0, libs: App.scan.libs.length, lcsc: 0, mouser: 0, low: 0, lowL: 0, lowM: 0, lowBoth: 0, noPrice: 0, min };
    this.all.forEach(p => {
      s.parts++;
      let l = false, m = false;
      const hasL = !!prop(p, 'LCSC'), hasM = !!prop(p, 'Mouser');
      if (hasL) { s.lcsc++; if (p._stock >= 0 && p._stock < min) { s.lowL++; l = true; } if (isNaN(p._price)) s.noPrice++; }
      if (hasM) { s.mouser++; if (p._mstock >= 0 && p._mstock < min) { s.lowM++; m = true; } }
      // effektiv knapp: kein Lieferant hat mindestens die Grenze auf Lager
      let best = -1;
      if (hasL && p._stock >= 0) best = Math.max(best, p._stock);
      if (hasM && p._mstock >= 0) best = Math.max(best, p._mstock);
      if (best >= 0 && best < min) s.low++;
      if (l && m) s.lowBoth++;
    });
    return s;
  },

  cols() { return PART_COLS.filter(c => (!c.onlyFlat || !this.grouped) && (c.key === 'sym' || !this.hidden || !this.hidden.has(c.key))); },

  // Spalten ein-/ausblenden (Symbol bleibt immer sichtbar)
  colMenu(x, y) {
    const items = [{ header: 'Spalten anzeigen' }];
    PART_COLS.forEach(c => {
      if (c.key === 'sym') return;
      let label = c.menu || c.head;
      if (c.key === 'price') label = 'LCSC €';
      if (c.onlyFlat) label += '   (nur ohne Kategorien)';
      items.push({ label, check: !this.hidden.has(c.key), keepOpen: true, action: () => this.toggleCol(c.key) });
    });
    items.push('-', { label: 'Alle Spalten anzeigen', icon: 'refresh', disabled: !this.hidden.size, action: () => { this.hidden.clear(); this.saveHidden(); } });
    contextMenu(x, y, items);
  },
  // liefert true, wenn die Spalte danach sichtbar ist
  toggleCol(key) {
    if (this.hidden.has(key)) this.hidden.delete(key); else this.hidden.add(key);
    this.saveHidden();
    return !this.hidden.has(key);
  },
  saveHidden() {
    Settings.set('TauriPartsHidden', JSON.stringify([...this.hidden]));
    this.render();
  },

  sorted(list) {
    if (!this.sortCol) return list.slice().sort((a, b) => a._i - b._i);
    const c = PART_COLS.find(x => x.key === this.sortCol);
    return list.slice().sort((a, b) => {
      let r;
      if (c.num) {
        const x = c.get(a), y = c.get(b);
        const bad = v => (typeof v === 'number' && (isNaN(v) || v < 0));
        if (bad(x) && bad(y)) r = 0; else if (bad(x)) return 1; else if (bad(y)) return -1; else r = x - y;
      } else r = collator.compare(c.get(a), c.get(b));
      return (r || a._i - b._i) * this.sortDir;
    });
  },

  render() {
    if (!$('#ptTable')) return;
    $('#ptGroup').title = this.grouped ? 'Kategorien aus: alle Bauteile als flache Liste' : 'Kategorien an: Bauteile nach Bibliothek gruppieren';
    $('#ptGroup').classList.toggle('on', this.grouped);
    $('#ptToggle').disabled = !this.grouped;
    const cols = this.cols();
    const menge = nf0.format(this.lastMenge);
    $('#ptTable colgroup').innerHTML = cols.map(() => '<col>').join('');
    $('#ptTable thead').innerHTML = '<tr>' + cols.map(c => {
      let head = c.head;
      if (c.key === 'price') head = `LCSC € (${menge})`;
      if (c.key === 'mprice') head = `Mouser € (${menge})`;
      const s = this.sortCol === c.key ? `<span class="sort">${this.sortDir > 0 ? '▲' : '▼'}</span>` : '';
      if (c.headHtml) return `<th class="sortable th-st" data-col="${c.key}" title="${esc(c.menu || c.head)} – sortieren">${c.headHtml()}${s}</th>`;
      return `<th class="sortable" data-col="${c.key}" style="${c.num ? 'text-align:right' : ''}">${esc(head)}${s}</th>`;
    }).join('') + '</tr>';
    // Spaltenbreiten per Ziehen am rechten Rand der Überschrift
    const widths = cols.map(c => this.colW[c.key] || (c.key === 'sym' ? 230 : c.w));
    attachColResize($('#ptTable'), widths, w => {
      cols.forEach((c, i) => { this.colW[c.key] = w[i]; });
      Settings.set('TauriPartsCols3', JSON.stringify(this.colW));
    });
    $$('#ptTable th').forEach(th => th.onclick = () => {
      if ($('#ptTable').dataset.justResized) return;
      const k = th.dataset.col;
      if (this.sortCol !== k) { this.sortCol = k; this.sortDir = 1; }
      else if (this.sortDir === 1) this.sortDir = -1;
      else this.sortCol = null;           // dritter Klick: Reihenfolge wie in der Bibliothek
      this.render();
    });

    const words = this.search.split(/\s+/).filter(Boolean);
    let list = this.all.filter(p => (!this.libFilter || p.library === this.libFilter) && words.every(w => p._search.includes(w)));
    const total = list.length;
    list = this.sorted(list);
    const min = this.lagerMin();
    const rows = [];
    this.rows = [];
    const partRow = p => {
      const i = this.rows.length;
      this.rows.push(p);
      const tds = cols.map(c => {
        const v = c.get(p);
        if (c.html) return `<td class="td-st">${c.html(p)}</td>`;
        let cls = c.cls || '';
        if (c.num) cls += ' num';
        if ((c.key === 'stock' || c.key === 'mstock') && v >= 0 && v < min) cls += ' low';
        if (c.key === 'mprice' && !isNaN(v) && !isNaN(p._price) && v < p._price) cls += ' cheaper';
        const text = c.fmt ? c.fmt(v) : v;
        return `<td class="${cls}" title="${esc(text)}">${esc(text)}</td>`;
      }).join('');
      rows.push(`<tr class="item${p === this.cur ? ' sel' : ''}" data-r="${i}">${tds}</tr>`);
    };
    if (this.grouped) {
      const by = new Map();
      list.forEach(p => { if (!by.has(p.library)) by.set(p.library, []); by.get(p.library).push(p); });
      [...by.keys()].sort(collator.compare).forEach(lib => {
        const items = by.get(lib);
        const open = !this.collapsed.has(lib);
        rows.push(`<tr class="group" data-lib="${esc(lib)}"><td colspan="${cols.length}" style="max-width:none"><div class="g">${icon(open ? 'chevDown' : 'chevRight')}<span>${esc(lib)}</span><span class="cnt">${items.length} Bauteile</span></div></td></tr>`);
        if (open) items.forEach(partRow);
      });
    } else list.forEach(partRow);
    $('#ptTable tbody').innerHTML = rows.join('') || `<tr><td class="empty" colspan="${cols.length}" style="max-width:none">Keine Bauteile gefunden</td></tr>`;
    $('#ptCount').textContent = total === this.all.length ? `${nf0.format(total)} Bauteile` : `${nf0.format(total)} von ${nf0.format(this.all.length)} Bauteilen`;
    $$('#ptTable tr.group').forEach(tr => tr.onclick = () => this.toggleGroup(tr.dataset.lib));
    $$('#ptTable tr.item').forEach(tr => {
      const p = this.rows[+tr.dataset.r];
      tr.onmousedown = () => this.select(p);
      tr.ondblclick = () => this.openDatasheet(p);
      tr.oncontextmenu = e => { e.preventDefault(); this.select(p); this.menu(e.clientX, e.clientY); };
    });
    this.updateButtons();
  },

  select(p, scroll) {
    this.cur = p;
    $$('#ptTable tr.item.sel').forEach(tr => tr.classList.remove('sel'));
    const i = this.rows.indexOf(p);
    const tr = $(`#ptTable tr.item[data-r="${i}"]`);
    if (tr) { tr.classList.add('sel'); if (scroll) tr.scrollIntoView({ block: 'nearest' }); }
    this.updateButtons();
    if (this.detail) {
      clearTimeout(this._detT);
      this._detT = setTimeout(() => this.renderDetail(this.cur), 120);
    }
  },

  // Bauteil im Reiter zeigen (Schnellsuche, neues Bauteil)
  reveal(p) {
    App.go('parts');
    const q = this.all.find(x => x.library === p.library && x.symbol === p.symbol) || p;
    if (!this.rows.includes(q)) {
      this.search = ''; this.libFilter = '';
      $('#ptSearch').value = ''; $('#ptLib').value = '';
      this.collapsed.delete(q.library);
      this.render();
    }
    this.select(q, true);
    $('#ptWrap').focus({ preventScroll: true });
  },
  showDetails(p) {
    if (!p) return;
    if (this.cur !== p) this.select(p, true);
    if (!this.detail) this.setDetail(true); else this.renderDetail(p);
  },

  // ------------------------------------------------------------ Detailbereich
  async svg(kind, key, fn) {
    const k = kind + '|' + key;
    if (!(k in this.svgCache)) this.svgCache[k] = fn().then(t => 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(t)).catch(e => { delete this.svgCache[k]; throw e; });
    return this.svgCache[k];
  },
  async renderDetail(p) {
    const el = $('#ptDet');
    if (!el || el.hidden) return;
    const gen = ++this.detGen;
    if (!p) { el.innerHTML = '<div class="empty">Bauteil in der Liste markieren</div>'; return; }
    const fp = prop(p, 'Footprint').trim();
    const own = Lager.get(p);
    const field = (k, v) => v ? `<div class="k">${esc(k)}</div><div class="v selectable">${esc(v)}</div>` : '';
    el.innerHTML = `<div class="pd-head"><div class="pd-t">${esc(p.symbol)}</div><div class="muted small">${esc(p.library)}</div></div>
      <div class="pd-prev"><div class="pd-img" id="pdSym"><span class="muted small">Symbol wird gezeichnet …</span></div>
        <div class="pd-img" id="pdFp">${fp ? '<span class="muted small">Footprint wird gezeichnet …</span>' : '<span class="muted small">kein Footprint</span>'}</div></div>
      <div class="pd-sec">Daten</div>
      <div class="d-info pd-info"><div class="k">Status</div><div class="v pd-lc">${lcIcon(lcOf(p), prop(p, 'Lifecycle Source'))}<span>${esc(lcOf(p) ? LIFECYCLE[lcOf(p)].label + ' – ' + LIFECYCLE[lcOf(p)].text : 'unbekannt')}</span>${prop(p, 'Lifecycle Source') ? `<span class="muted small">${esc(prop(p, 'Lifecycle Source'))}</span>` : ''}</div>${field('Wert', prop(p, 'Value'))}${field('Hersteller', prop(p, 'Manufacturer'))}${field('MPN', prop(p, 'MPN'))}${field('LCSC', prop(p, 'LCSC'))}${field('Mouser', prop(p, 'Mouser'))}${field('Gehäuse', prop(p, 'Package'))}${field('Footprint', fp)}${field('Beschreibung', partDesc(p))}</div>
      <div class="pd-sec">Lager <button class="btn ghost small-btn" id="pdOwn">${icon('edit')}Eigenen Bestand …</button></div>
      <div class="d-info pd-info"><div class="k">Eigenes Lager</div><div class="v">${own >= 0 ? nf0.format(own) : '<span class="muted">nicht erfasst</span>'}</div>
        <div class="k">LCSC</div><div class="v">${p._stock >= 0 ? nf0.format(p._stock) : '–'}</div><div class="k">Mouser</div><div class="v">${p._mstock >= 0 ? nf0.format(p._mstock) : '–'}</div></div>
      <div class="pd-sec">Lagerverlauf</div><div id="pdHist"><span class="muted small">wird aus den Berichten gelesen …</span></div>
      <div class="pd-sec">Wo verwendet</div><div id="pdUse"><span class="muted small">Projekte werden durchsucht …</span></div>
      <div class="pd-sec">Alternativen</div>
      <div class="row pd-alt"><button class="btn" id="pdAltL">${icon('external')}Bei LCSC suchen</button><button class="btn" id="pdAltM">${icon('external')}Bei Mouser suchen</button></div>
      <div class="muted small">Suche nach „${esc(altQuery(p))}“</div>`;
    $('#pdOwn', el).onclick = () => Lager.edit(p);
    $('#pdAltL', el).onclick = () => searchAlternatives(p, 'lcsc');
    $('#pdAltM', el).onclick = () => searchAlternatives(p, 'mouser');
    const put = (id, html) => { if (gen === this.detGen) { const x = $('#' + id, el); if (x) x.innerHTML = html; } };
    this.svg('sym', p.library + ':' + p.symbol, () => invoke('render_symbol', { lib: App.lib, library: p.library, symbol: p.symbol }))
      .then(u => { put('pdSym', `<img src="${u}" alt="Symbol" draggable="false">`); const b = $('#pdSym', el); if (gen === this.detGen && b && $('img', b)) makeZoomable(b, $('img', b)); }).catch(e => put('pdSym', `<span class="muted small">Keine Vorschau: ${esc(String(e)).slice(0, 160)}</span>`));
    if (fp) this.svg('fp', fp, () => invoke('render_footprint', { lib: App.lib, fp }))
      .then(u => { put('pdFp', `<img src="${u}" alt="Footprint" draggable="false">`); const b = $('#pdFp', el); if (gen === this.detGen && b && $('img', b)) makeZoomable(b, $('img', b)); }).catch(e => put('pdFp', `<span class="muted small">Keine Vorschau: ${esc(String(e)).slice(0, 160)}</span>`));
    Hist.load().then(m => {
      const pts = m[partKey(p)] || [];
      if (!pts.length) { put('pdHist', '<span class="muted small">Noch keine Preisberichte mit diesem Bauteil.</span>'); return; }
      const last = pts[pts.length - 1];
      // Mouser nur, wenn das Bauteil dort gefunden wurde (Lagerwert in mindestens einem Bericht)
      const lastM = [...pts].reverse().find(x => x.mstock >= 0);
      put('pdHist', `<div class="pd-spark"><span class="muted small">LCSC-Lager</span>${sparkline(pts, 'stock')}<b>${last.stock >= 0 ? nf0.format(last.stock) : '–'}</b></div>
        ${lastM ? `<div class="pd-spark mouser"><span class="muted small">Mouser-Lager</span>${sparkline(pts, 'mstock')}<b>${nf0.format(lastM.mstock)}</b></div>` : ''}
        <div class="muted small">${pts.length} Berichte, ${fmtDate(pts[0].t).slice(0, 10)} bis ${fmtDate(last.t).slice(0, 10)}</div>`);
    });
    Usage.of(p).then(us => {
      if (!us.length) { put('pdUse', '<span class="muted small">In keinem Projekt unter dem Projektordner.</span>'); return; }
      put('pdUse', '<div class="pd-use">' + us.map((u, i) => `<a href="#" data-u="${i}">${icon('project')}<span>${esc(u.project)}</span><span class="muted small">${u.count}×</span></a>`).join('') + '</div>');
      $$('#pdUse a', el).forEach(a => a.onclick = e => { e.preventDefault(); const u = us[+a.dataset.u]; App.go('overview'); Projects.navigateTo(P.dir(u.sch)); });
    }).catch(() => put('pdUse', '<span class="muted small">Projekte konnten nicht durchsucht werden.</span>'));
  },

  updateButtons() {
    const p = this.cur;
    $('#ptDs').disabled = !p;
    $('#ptLcsc').disabled = !p || !prop(p, 'LCSC');
    $('#ptMouser').disabled = !p || !(prop(p, 'Mouser') || prop(p, 'MPN'));
  },

  toggleGroup(lib) {
    if (this.collapsed.has(lib)) this.collapsed.delete(lib); else this.collapsed.add(lib);
    this.render();
  },
  toggleAll() {
    const anyOpen = this.libs.some(l => !this.collapsed.has(l));
    this.collapsed = new Set(anyOpen ? this.libs : []);
    this.render();
  },

  onKey(e) {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!this.rows.length) return;
      let i = this.rows.indexOf(this.cur);
      i = Math.max(0, Math.min(this.rows.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
      this.select(this.rows[i], true);
    } else if (e.key === 'Enter' && this.cur) { e.preventDefault(); this.openDatasheet(this.cur); }
    else if (e.key === ' ' && this.cur) { e.preventDefault(); this.setDetail(!this.detail); }
    else if ((e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) && this.cur) {
      e.preventDefault();
      const tr = $('#ptTable tr.item.sel');
      const r = tr ? tr.getBoundingClientRect() : { left: 100, bottom: 100 };
      this.menu(r.left + 40, r.bottom);
    } else if (e.ctrlKey && e.key.toLowerCase() === 'f') { e.preventDefault(); $('#ptSearch').focus(); }
  },

  // ------------------------------------------------------------ Aktionen
  datasheetFile(p) {
    const ds = prop(p, 'Datasheet');
    if (!ds || ds === '~' || /^https?:/i.test(ds)) return null;
    return P.win(ds.replace('${KICAD_LIBRARY}', App.lib));
  },
  datasheetUrl(p) {
    const ds = prop(p, 'Datasheet');
    if (/^https?:/i.test(ds)) return ds;
    const u = prop(p, 'Datasheet URL');
    return /^https?:/i.test(u) ? u : null;
  },
  async openDatasheet(p) {
    if (!p) return;
    const f = this.datasheetFile(p);
    if (f && (await invoke('path_info', { path: f })).exists) { openPath(f); return; }
    const u = this.datasheetUrl(p);
    if (u) { openPath(u); return; }
    msg.info('Für dieses Bauteil ist kein Datenblatt vorhanden.\n\nTipp: Werkzeuge → Entwicklungswerkzeuge → „Bibliothek laden“ lädt fehlende Datenblätter nach.');
  },
  openLcsc(p) {
    if (!p) return;
    const c = prop(p, 'LCSC').trim();
    if (!c) { msg.info('Dieses Bauteil hat keine LCSC-Nummer.'); return; }
    openPath('https://www.lcsc.com/product-detail/' + encodeURIComponent(c) + '.html');
  },
  openMouser(p) {
    if (!p) return;
    const nr = prop(p, 'Mouser').trim(), mpn = prop(p, 'MPN').trim();
    if (nr) openPath('https://www.mouser.de/ProductDetail/' + encodeURIComponent(nr));
    else if (mpn) openPath('https://www.mouser.de/c/?q=' + encodeURIComponent(mpn));
    else msg.info('Dieses Bauteil hat weder eine Mouser- noch eine Herstellernummer.');
  },
  // Status von Hand setzen (Quelle „Benutzer“, wird von „Preise prüfen“ nicht überschrieben);
  // leer = zurück auf automatisch (Feld leeren, beim nächsten „Preise prüfen“ von Mouser/LCSC)
  async setStatus(p, st) {
    if (!p) return;
    const d = new Date();
    const src = st ? `Benutzer (${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}.${d.getFullYear()})` : '';
    try {
      await invoke('set_symbol_props', { lib: App.lib, items: [[p.library, p.symbol]], props: [['Lifecycle', st], ['Lifecycle Source', src]] });
    } catch (e) { msg.warn('Der Status konnte nicht gespeichert werden:\n' + e); return; }
    p.props.Lifecycle = st; p.props['Lifecycle Source'] = src;
    p._search = partSearch(p);
    this.render();
    if (this.detail) this.renderDetail(p);
    const lbl = st ? LIFECYCLE[st].label : 'automatisch';
    status(`Status von ${p.symbol}: ${lbl}`); toast(`${p.symbol}: Status ${lbl}`);
  },
  async copy(text) { if (text && await copyText(text)) { status('Kopiert: ' + text); toast('Kopiert: ' + text); } },

  async menu(x, y) {
    const p = this.cur;
    if (!p) return;
    const lcsc = prop(p, 'LCSC'), mouser = prop(p, 'Mouser'), mpn = prop(p, 'MPN');
    const f = this.datasheetFile(p);
    const fExists = f ? (await invoke('path_info', { path: f })).exists : false;
    contextMenu(x, y, [
      { label: 'Datenblatt öffnen', icon: 'datasheet', bold: true, key: 'Eingabe', disabled: !fExists && !this.datasheetUrl(p), action: () => this.openDatasheet(p) },
      { label: 'Details anzeigen', icon: 'info', key: 'Leertaste', action: () => this.showDetails(p) },
      { label: 'Eigenen Bestand eintragen …' + (Lager.get(p) >= 0 ? '   (' + nf0.format(Lager.get(p)) + ')' : ''), icon: 'edit', action: () => Lager.edit(p) },
      '-',
      { header: 'Status setzen' + (prop(p, 'Lifecycle Source') ? '   (' + prop(p, 'Lifecycle Source') + ')' : '') },
      ...Object.keys(LIFECYCLE).map(k => ({ label: LIFECYCLE[k].label + '   – ' + LIFECYCLE[k].text, check: lcOf(p) === k, action: () => this.setStatus(p, k) })),
      { label: 'Automatisch (Mouser/LCSC bei „Preise prüfen“)', icon: 'refresh', disabled: !prop(p, 'Lifecycle') && !prop(p, 'Lifecycle Source'), action: () => this.setStatus(p, '') },
      '-',
      { header: 'Alternativen suchen' },
      { label: 'Bei LCSC   (' + altQuery(p) + ')', icon: 'search', action: () => searchAlternatives(p, 'lcsc') },
      { label: 'Bei Mouser', icon: 'search', action: () => searchAlternatives(p, 'mouser') },
      '-',
      { label: lcsc ? `LCSC-Seite öffnen   (${lcsc})` : 'LCSC-Seite öffnen   (keine LCSC-Nummer)', icon: 'external', disabled: !lcsc, action: () => this.openLcsc(p) },
      { label: mouser ? `Mouser-Seite öffnen   (${mouser})` : mpn ? `Bei Mouser suchen   (${mpn})` : 'Mouser-Seite öffnen   (keine Nummer)', icon: 'external', disabled: !mouser && !mpn, action: () => this.openMouser(p) },
      '-',
      { header: 'Kopieren' },
      { label: 'Herstellernummer' + (mpn ? '   ' + mpn : ''), icon: 'clipboard', disabled: !mpn, action: () => this.copy(mpn) },
      { label: 'LCSC-Nummer' + (lcsc ? '   ' + lcsc : ''), icon: 'clipboard', disabled: !lcsc, action: () => this.copy(lcsc) },
      { label: 'Mouser-Nummer' + (mouser ? '   ' + mouser : ''), icon: 'clipboard', disabled: !mouser, action: () => this.copy(mouser) },
      { label: 'Symbolname   ' + p.symbol, icon: 'clipboard', action: () => this.copy(p.symbol) },
      '-',
      { label: 'Datenblatt im Explorer zeigen', icon: 'folder', disabled: !fExists, action: () => showInExplorer(f) },
      { label: 'Symbolbibliothek im Explorer zeigen', icon: 'library', action: () => showInExplorer(P.join(App.lib, 'symbols', p.library + '.kicad_sym')) },
    ]);
  },
};
