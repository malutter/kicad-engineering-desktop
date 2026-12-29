// Library Desktop: Pflege der Bauteilbibliothek (eigener Programmbereich in Rot)
// Bauteile anlegen, bearbeiten, umbenennen, kopieren, verschieben und löschen (mit Papierkorb),
// 2./3. Quelle, eigenes Lager mit Lagerort, Meldebestand und Buchungen, Bauteilstatus abfragen oder
// von Hand setzen, Bibliothek prüfen. Daten: Symbolfelder in symbols\*.kicad_sym; Lager, Papierkorb
// und Buchungen in %APPDATA%\KiCadEngineeringDesktop.

const LIB_PAGES = ['libhome', 'libparts', 'libstock', 'libstatus', 'libcheck'];
const LH_MIN = 420, LH_ALL = 99999;      // Höhe der Bibliotheksliste auf der Startseite: Standard (wie .lh-libs in style.css), alles
const LC_ORDER = ['Mass Production', 'NRND', 'EOL', 'Gesperrt'];
// Herkunft des Status: steht nicht im Symbol, sondern in den Daten des Programms (src-tauri/src/lifecycle.rs)
const LC_PRIVATE = ['Lifecycle Source', 'Lifecycle Auto', 'Lifecycle Auto Source', 'Lifecycle 2 Source', 'Lifecycle 3 Source'];
// Pflichtfelder eines KiCad-Symbols: werden nie entfernt, nur geleert
const KI_REQUIRED = ['Reference', 'Value', 'Footprint', 'Datasheet', 'Description'];
// Felder mit eigenem Eingabefeld im Editor
const ED_GENERAL = [['Value', 'Wert'], ['Description', 'Beschreibung'], ['ki_keywords', 'Stichwörter'], ['Package', 'Gehäuse (Package)'], ['Footprint', 'Footprint'], ['Datasheet', 'Datenblatt'], ['Reference', 'Referenz-Präfix']];
const ED_MAIN = [['Manufacturer', 'Hersteller'], ['MPN', 'Herstellernummer (MPN)'], ['LCSC', 'LCSC-Nummer'], ['Mouser', 'Mouser-Nummer']];
// von „Preise & Lager prüfen“ geschriebene Felder (nur Anzeige)
function isAutoField(k) {
  return /^(Price|Stock)\b/.test(k) || /^Price Mouser\b/.test(k) || /^Lifecycle( [23]| Auto)?( Source)?$/.test(k) || k === 'Part Status' || k === 'Created' || k === 'Modified' || /^Datasheet URL( [23])?$/.test(k);
}
function isEditorField(k) {
  return ED_GENERAL.some(x => x[0] === k) || ED_MAIN.some(x => x[0] === k) || ALT_N.some(n => ALT_FIELDS.some(a => k === a + ' ' + n)) || k === 'ki_fp_filters' || k === 'ki_description';
}
// „Weitere Felder“ eines Bauteils: technische Merkmale ohne eigenes Eingabefeld (Editor und Details im Engineering Desktop)
function otherFields(p) {
  return Object.keys(p.props).filter(k => !isEditorField(k) && !isAutoField(k) && !k.startsWith('ki_')).sort(collator.compare);
}
function lcLabel(st) { return st ? LIFECYCLE[st].label : 'unbekannt'; }
function todayStr() { return today(); }
function nowIso() { return new Date().toISOString(); }
// Dialogtext aus Absätzen: jeder Absatz ist ein eigener Textknoten und wird so einzeln übersetzt
function paras(...list) { return list.filter(Boolean).map(s => `<div class="d-p">${esc(s)}</div>`).join(''); }
function askHtml(html, { title, yes = 'Ja', no = 'Abbrechen', danger, kind = 'question', defaultNo } = {}) {
  return dialog({ title, html, kind, defaultValue: defaultNo ? false : true, buttons: [{ label: yes, value: true, primary: !defaultNo, danger }, { label: no, value: false, primary: !!defaultNo }] });
}

// ================================================================== Daten neben settings.txt
const LibStore = {
  async file(name) {
    if (!App.paths || !App.paths.data_dir) App.paths = await invoke('app_paths').catch(() => ({}));
    return App.paths.data_dir ? P.join(App.paths.data_dir, name) : '';
  },
  async read(name, def) {
    const f = await this.file(name);
    if (!f) return def;
    try { const v = JSON.parse(await invoke('read_text', { path: f })); return v == null ? def : v; } catch { return def; }
  },
  async write(name, data) {
    const f = await this.file(name);
    if (!f) throw new Error('Datenordner nicht gefunden');
    await invoke('write_text', { path: f, text: JSON.stringify(data, null, 2) + '\n' });
  },
};

// Lagerort, Meldebestand, Notiz je Bauteil (Schlüssel wie stock.json) und Buchungen
const StockMeta = {
  meta: {},
  log: [],
  async load() {
    this.meta = await LibStore.read('stock_meta.json', {});
    this.log = await LibStore.read('stock_log.json', []);
    if (!Array.isArray(this.log)) this.log = [];
  },
  get(p) { return this.meta[Lager.key(p)] || {}; },
  async set(p, m) {
    const k = Lager.key(p);
    const v = Object.assign({}, this.meta[k] || {}, m);
    Object.keys(v).forEach(x => { if (v[x] === '' || v[x] == null || (typeof v[x] === 'number' && isNaN(v[x]))) delete v[x]; });
    if (Object.keys(v).length) this.meta[k] = v; else delete this.meta[k];
    await LibStore.write('stock_meta.json', this.meta);
  },
  // Bestand buchen: delta (Zugang/Entnahme) oder absolut (Inventur); schreibt stock.json und den Verlauf
  async book(p, { delta, abs, note }) {
    const old = Lager.get(p);
    let n = abs != null ? abs : Math.max(0, (old < 0 ? 0 : old) + delta);
    if (abs === -1) n = -1;
    await Lager.set(p, n);
    this.log.unshift({ t: nowIso(), key: Lager.key(p), part: partKey(p), old, n, d: n < 0 ? null : n - (old < 0 ? 0 : old), note: note || '' });
    if (this.log.length > 5000) this.log.length = 5000;
    // geöffnete Details desselben Bauteils (Bestand, Lagerverlauf) sofort nachziehen, nicht erst nach dem Einlesen
    if (Parts.detail && Parts.cur && Lager.key(Parts.cur) === Lager.key(p)) Parts.renderDetail(Parts.cur);
    await LibStore.write('stock_log.json', this.log);
    return n;
  },
  // Schlüssel umziehen, wenn sich die LCSC-Nummer eines Bauteils ändert
  async rekey(oldKey, newKey) {
    if (!oldKey || oldKey === newKey) return;
    if (Lager.data[oldKey] != null && Lager.data[newKey] == null) {
      Lager.data[newKey] = Lager.data[oldKey]; delete Lager.data[oldKey];
      await invoke('write_text', { path: Lager.file(), text: JSON.stringify(Lager.data, null, 2) + '\n' });
    }
    if (this.meta[oldKey] && !this.meta[newKey]) { this.meta[newKey] = this.meta[oldKey]; delete this.meta[oldKey]; await LibStore.write('stock_meta.json', this.meta); }
  },
  low(p) {
    if (p._np) return false;
    const m = this.get(p), own = Lager.get(p);
    return m.min > 0 && own >= 0 && own < m.min;
  },
};

// Papierkorb für gelöschte Symbole
const LibTrash = {
  items: [],
  async load() { this.items = await LibStore.read('deleted_parts.json', []); if (!Array.isArray(this.items)) this.items = []; },
  async save() { await LibStore.write('deleted_parts.json', this.items); },
};

// ================================================================== Hauptobjekt
const LibDesk = {
  built: false,
  cur: null,              // Bauteil im Editor
  sel: new Set(),         // markierte Bauteile (partKey)
  anchor: null,
  rows: [],
  search: '', libFilter: '', stFilter: '',
  stock: { search: '', onlyKnown: true, onlyLow: false, sel: null },
  status: { search: '', filter: '', results: {}, sel: new Set(), running: false, stop: false },
  check: { issues: null, sev: '' },
  dirty: false,
  edGen: 0,
  expanded: new Set(),    // aufgeklappte Bauteile (weitere Quellen) in „Bauteile verwalten“

  // ------------------------------------------------------------ Rahmen
  async build() {
    if (this.built) return;
    this.built = true;
    this.grids = this.makeGrids();
    this.lhH = parseInt(await Settings.get('TauriLibHomeHeight'), 10) || 0;
    this.pvH = parseInt(await Settings.get('TauriEditorPreviewHeight'), 10) || 0;
    await Promise.all([StockMeta.load(), LibTrash.load(), ...Object.values(this.grids).map(g => g.load())]);
    this.buildHome();
    this.buildParts();
    this.buildStock();
    this.buildStatus();
    this.buildCheck();
    AiPart.loadDrafts();
  },

  // Tabellen des Library Desktop: Spalten wie in der Bauteiltabelle des Engineering Desktop
  makeGrids() {
    const tdTxt = v => `<td title="${esc(v)}">${esc(v)}</td>`;
    const st = { key: 'st', head: 'Status', menu: 'Status (Ampel)', w: 34, num: true, headHtml: () => icon('dot', 'lc-head'),
      get: p => { const d = LIFECYCLE[lcOf(p)]; return d ? d.rank : -1; }, td: p => `<td class="td-st">${lcIcon(lcOf(p), lcSrc(p))}</td>` };
    const sym = { key: 'sym', head: 'Symbol', w: 220, fixed: true, get: p => p.symbol, td: p => `<td class="sym" title="${esc(p.symbol)}">${esc(p.symbol)}</td>` };
    const lib = { key: 'lib', head: 'Bibliothek', w: 110, onlyFlat: true, get: p => p.library, td: p => `<td class="lib">${esc(p.library)}</td>` };
    const pc = (key, head, w, field) => ({ key, head, w, get: p => prop(p, field), td: p => tdTxt(prop(p, field)) });
    const g = o => new GridTable(o);
    return {
      // „Bauteile verwalten“: dieselben Spalten wie die Bauteiltabelle des Engineering Desktop, samt Breite, Reihenfolge und
      // Auswahl; nur „Erstellt am“ und „Geändert am“ lassen sich hier getrennt ein- und ausblenden
      lp: g({ id: 'lp', setting: 'TauriGridLibParts', shared: Parts, own: PART_DATE_COLS, onChange: () => this.renderList(),
        cols: PART_COLS.map(c => Object.assign({}, c, { fixed: c.key === 'sym', td: (p, i) => Parts.cellHtml(c, p, i, p._alt.length && this.expanded.has(partKey(p))) })) }),
      ls: g({ id: 'ls', setting: 'TauriGridLibStock', onChange: () => this.renderStock(), hide: ['val', 'man'], cols: [
        st, sym, lib, pc('val', 'Wert', 100, 'Value'), pc('man', 'Hersteller', 120, 'Manufacturer'), pc('mpn', 'MPN', 150, 'MPN'), pc('lcsc', 'LCSC', 90, 'LCSC'),
        { key: 'loc', head: 'Lagerort', w: 150, get: p => StockMeta.get(p).loc || '', td: p => { const m = StockMeta.get(p); return `<td title="${esc(m.note || '')}">${esc(m.loc || '')}</td>`; } },
        { key: 'min', head: 'Meldebestand', w: 95, num: true, get: p => StockMeta.get(p).min > 0 ? StockMeta.get(p).min : -1, td: p => { const m = StockMeta.get(p); return `<td class="num">${m.min > 0 ? nf0.format(m.min) : ''}</td>`; } },
        { key: 'own', head: 'Bestand', w: 95, num: true, get: p => Lager.get(p),
          td: p => { const own = Lager.get(p); return `<td class="num ls-own${StockMeta.low(p) ? ' low' : ''}" title="Doppelklick: Bestand ändern">${own >= 0 ? nf0.format(own) : '<span class="muted">–</span>'}</td>`; } },
        { key: 'act', head: '', menu: 'Buchen', w: 76, fixed: true,
          td: () => `<td class="ls-act"><button class="icon-btn" data-a="in" title="Zugang buchen …">${icon('plus')}</button><button class="icon-btn" data-a="out" title="Entnahme buchen …">${icon('up')}</button></td>` },
      ] }),
      st: g({ id: 'st', setting: 'TauriGridLibStatus', onChange: () => this.renderStatus(), hide: ['val'], cols: [
        st, sym, lib, pc('val', 'Wert', 100, 'Value'), pc('mpn', 'MPN', 150, 'MPN'), pc('lcsc', 'LCSC', 90, 'LCSC'),
        { key: 'status', head: 'Status', w: 165, get: p => lcLabel(lcOf(p)), td: p => `<td>${esc(lcLabel(lcOf(p)))}${p._np ? ' <span class="muted small" title="Fiducials, Testpunkte und Programmierports sind keine Bauteile zum Bestücken und haben immer diesen Status">(fest)</span>' : ''}</td>` },
        { key: 'src', head: 'Quelle', w: 170, get: p => lcSrc(p), td: p => `<td class="muted" title="${esc(lcInfo(p).n > 1 ? 'gilt für ' + altLabel(lcInfo(p).n) + ': ' + lcAltPart(p, lcInfo(p).n) : '')}">${esc(lcSrc(p))}</td>` },
        { key: 'res', head: 'Abfrage (LCSC / Mouser)', w: 330, td: p => { const r = this.status.results[partKey(p)]; return `<td class="st-res">${r ? this.resultHtml(r, lcMain(p)) : ''}</td>`; } },
      ] }),
      // Startseite: Bibliotheken (ohne Kategorien)
      lh: g({ id: 'lh', setting: 'TauriGridLibHome', flat: true, onChange: () => this.renderHome(), empty: 'Keine Symbolbibliotheken gefunden', cols: [
        { key: 'name', head: 'Bibliothek', w: 150, fixed: true, get: x => x.name, td: x => `<td title="${esc(x.name)}"><span class="fname">${icon('library')}<span>${esc(x.name)}</span></span></td>` },
        { key: 'parts', head: 'Bauteile', w: 70, num: true, get: x => x.parts, td: x => `<td class="num">${nf0.format(x.parts)}</td>` },
        { key: 'fp', head: 'Footprints', w: 80, num: true, get: x => x.fp, td: x => `<td class="num">${nf0.format(x.fp)}</td>` },
        { key: 'models', head: '3D-Modelle', w: 80, num: true, get: x => x.models, td: x => `<td class="num">${nf0.format(x.models)}</td>` },
        { key: 'ds', head: 'Datenblätter', w: 90, num: true, get: x => x.ds, td: x => `<td class="num">${nf0.format(x.ds)}</td>` },
        { key: 'nrnd', head: 'NRND / EOL / Gesperrt', w: 165, num: true, get: x => x.bad, td: x => `<td class="num${x.bad ? ' warn-text' : ''}"${x.bad ? ` title="${esc(`NRND ${x.st.NRND} · EOL ${x.st.EOL} · Gesperrt ${x.st.Gesperrt}`)}"` : ''}>${x.bad || ''}</td>` },
        { key: 'acts', head: '', menu: 'Aktionen', w: 132,
          td: () => `<td class="lh-act"><button class="icon-btn" data-a="show" title="Bauteile dieser Bibliothek zeigen">${icon('chip')}</button><button class="icon-btn" data-a="new" title="Neues Bauteil in dieser Bibliothek …">${icon('plus')}</button><button class="icon-btn" data-a="ai" title="Bauteil mit KI in dieser Bibliothek anlegen …">${icon('ai')}</button><button class="icon-btn" data-a="file" title="Symbolbibliothek im Explorer zeigen">${icon('folder')}</button></td>` },
      ] }),
      lc: g({ id: 'lc', setting: 'TauriGridLibCheck', onChange: () => this.renderCheck(), group: x => x.key.split(':')[0], unit: n => `${n} Befunde`, empty: 'Keine Befunde – alles in Ordnung.', cols: [
        { key: 'sev', head: 'Schwere', menu: 'Schwere (Symbol)', w: 34, num: true, headHtml: () => '', get: x => ({ err: 0, warn: 1, info: 2 })[x.sev],
          td: x => `<td class="td-st">${({ err: `<span class="sev sev-err" title="Fehler">${icon('x')}</span>`, warn: `<span class="sev sev-warn" title="Warnung">${icon('alert')}</span>`, info: `<span class="sev sev-info" title="Hinweis">${icon('info')}</span>` })[x.sev]}</td>` },
        { key: 'sym', head: 'Symbol', w: 220, fixed: true, get: x => x.key.split(':').slice(1).join(':'), td: x => { const s = x.key.split(':').slice(1).join(':'); return `<td class="sym" title="${esc(s)}">${esc(s)}</td>`; } },
        { key: 'lib', head: 'Bibliothek', w: 110, onlyFlat: true, get: x => x.key.split(':')[0], td: x => `<td class="lib">${esc(x.key.split(':')[0])}</td>` },
        { key: 'cat', head: 'Prüfung', w: 200, get: x => x.cat, td: x => tdTxt(x.cat) },
        { key: 'text', head: 'Befund', w: 420, get: x => x.text, td: x => tdTxt(x.text) },
      ] }),
    };
  },

  async show(page) {
    await this.build();
    await this.refresh(page, true);
  },

  async refresh(page, quiet) {
    if (!quiet) await this.rescan();
    if (page === 'libhome') this.renderHome();
    else if (page === 'libparts') { this.renderList(); if (this.cur) this.renderEditor(); }
    else if (page === 'libstock') this.renderStock();
    else if (page === 'libstatus') this.renderStatus();
    else if (page === 'libcheck') this.renderCheck();
  },

  // Bibliothek neu einlesen und alle Ansichten nachziehen (Auswahl bleibt erhalten)
  async rescan() {
    if (!App.lib) return;
    const keep = this.cur ? partKey(this.cur) : null;
    await Lager.load();
    App.scan = await invoke('scan_library', { lib: App.lib, now: dateNow() });
    Parts.load(App.scan);
    Overview.render();
    Usage.map = null; Hist.data = null;
    this.cur = keep ? this.find(keep) : null;
    const all = new Set(Parts.all.map(partKey));
    this.sel = new Set([...this.sel].filter(k => all.has(k)));
    this.check.issues = null;
  },

  find(key) { return Parts.all.find(p => partKey(p) === key) || null; },
  symLibs() {
    // Symbolbibliotheken = Dateien in symbols (auch leere)
    const s = new Set((App.scan ? App.scan.parts : []).map(p => p.library));
    (App.scan ? App.scan.libs : []).forEach(l => { if (l.sym_file) s.add(l.name); });
    (this.extraLibs || []).forEach(x => s.add(x));
    return [...s].sort(collator.compare);
  },

  async afterChange(text, focusKey) {
    await this.rescan();
    if (focusKey) { this.cur = this.find(focusKey); this.sel = new Set(this.cur ? [focusKey] : []); }
    this.dirty = false;
    this.refresh(App.page, true);
    if (Parts.detail) Parts.renderDetail(Parts.cur);
    if (text) { status(text); toast(text); }
  },

  // Wechsel in den Engineering Desktop oder zurück, wenn ungespeicherte Änderungen offen sind
  async confirmLeave() {
    if (!this.dirty) return true;
    const r = await dialog({
      kind: 'warning', title: 'Ungespeicherte Änderungen', text: `Die Änderungen an „${this.cur ? this.cur.symbol : ''}“ sind noch nicht gespeichert.`,
      buttons: [{ label: 'Speichern', value: 'save', primary: true }, { label: 'Verwerfen', value: 'drop', danger: true }, { label: 'Abbrechen', value: null }],
    });
    if (r === 'save') return await this.save();
    if (r === 'drop') { this.dirty = false; return true; }
    return false;
  },

  // ================================================================== Seite: Bibliothek (Übersicht)
  buildHome() {
    const el = $('#page-libhome');
    el.innerHTML = '';
    el.appendChild(h('<div class="stats lib-stats" id="lhStats"></div>'));
    el.appendChild(h(`<div class="ov-grid">
      <div class="card">
        <div class="card-head"><h2>Bibliotheken</h2><span class="sub" id="lhLibSub"></span><span class="spacer"></span>${this.grids.lh.barHtml()}</div>
        <div class="card-body lh-libs" id="lhBox"><div class="table-wrap lh-wrap">${this.grids.lh.tableHtml('lh-table', 'lhLibs')}</div></div>
        <div class="pd-grip lh-grip" id="lhGrip"></div>
      </div>
      <div class="card quick">
        <button class="btn primary" id="lhAi"><span data-icon="ai"></span>Bauteil mit KI anlegen …</button>
        <button class="btn" data-ai-drafts hidden><span data-icon="edit"></span><span></span></button>
        <button class="btn" id="lhNew"><span data-icon="plus"></span>Neues Bauteil …</button>
        <button class="btn" id="lhNewLib"><span data-icon="library"></span>Neue Bibliothek …</button>
        <button class="btn" id="lhStatus"><span data-icon="dot"></span>Bauteilstatus abfragen</button>
        <button class="btn" id="lhStock"><span data-icon="archive"></span>Eigenes Lager</button>
        <button class="btn" id="lhCheck"><span data-icon="check"></span>Bibliothek prüfen</button>
        <button class="btn" id="lhOpen"><span data-icon="folder"></span>Bibliotheksordner öffnen</button>
      </div>
    </div>`));
    el.appendChild(h(`<div class="ov-grid lh-grid2">
      <div class="card">
        <div class="card-head"><h2>Zuletzt gebucht</h2><span class="sub">eigenes Lager</span></div>
        <div class="card-body" id="lhLog"></div>
      </div>
      <div class="card">
        <div class="card-head"><h2>Papierkorb</h2><span class="sub" id="lhTrashSub"></span></div>
        <div class="card-body" id="lhTrash"></div>
      </div>
    </div>`));
    applyIcons(el);
    this.grids.lh.bind();
    // Höhe der Bibliotheksliste ziehen: von der Standardhöhe (LH_MIN) bis alle Bibliotheken zu sehen sind.
    // Ganz aufgezogen (LH_ALL) bleibt sie auch mit weiteren Bibliotheken vollständig.
    const box = $('#lhBox');
    if (this.lhH) box.style.maxHeight = this.lhH + 'px';
    attachHeightGrip($('#lhGrip'), box, hgt => {
      this.lhH = hgt && hgt >= box.scrollHeight ? LH_ALL : hgt;
      if (this.lhH) box.style.maxHeight = this.lhH + 'px';
      Settings.set('TauriLibHomeHeight', String(this.lhH));
    }, { prop: 'maxHeight', min: LH_MIN, max: () => box.scrollHeight, scroller: $('#page-libhome') });
    $('#lhNew').onclick = () => this.newPart();
    $('#lhAi').onclick = () => AiPart.open();
    $('[data-ai-drafts]', el).onclick = () => AiPart.openDrafts();
    $('#lhNewLib').onclick = () => this.newLibrary();
    $('#lhStatus').onclick = () => App.go('libstatus');
    $('#lhStock').onclick = () => App.go('libstock');
    $('#lhCheck').onclick = () => { App.go('libcheck'); this.runCheck(); };
    $('#lhOpen').onclick = () => App.lib && showInExplorer(App.lib);
  },

  renderHome() {
    if (!$('#lhStats')) return;
    const parts = Parts.all;
    const cnt = { '': 0 };
    LC_ORDER.forEach(s => { cnt[s] = 0; });
    parts.forEach(p => { cnt[lcOf(p)]++; });
    const known = parts.filter(p => !p._np && Lager.get(p) >= 0).length;
    const low = parts.filter(p => StockMeta.low(p)).length;
    const alt = parts.filter(p => p._alt.length).length;
    const stat = (n, l, cls, page, filter) => `<div class="card stat lh-stat ${cls || ''}" data-go="${page || ''}" data-f="${filter == null ? '' : esc(filter)}"><div class="n">${n}</div><div class="l">${l}</div></div>`;
    $('#lhStats').innerHTML = [
      stat(nf0.format(parts.length), esc(`Bauteile in ${this.symLibs().length} Bibliotheken`), '', 'libparts'),
      stat(nf0.format(cnt['Mass Production']), 'Status Mass Production', 'ok', 'libstatus', 'Mass Production'),
      stat(nf0.format(cnt.NRND + cnt.EOL + cnt.Gesperrt), esc(`NRND ${cnt.NRND} · EOL ${cnt.EOL} · Gesperrt ${cnt.Gesperrt}`), cnt.EOL + cnt.Gesperrt ? 'warn' : '', 'libstatus', 'bad'),
      stat(nf0.format(cnt['']), 'Status unbekannt', '', 'libstatus', 'none'),
      stat(nf0.format(known), esc(!parts.some(p => !p._np) ? 'im Lager · keine Bauteile vorhanden' : low ? `im eigenen Lager · ${low} unter Meldebestand` : 'im eigenen Lager erfasst'), low ? 'warn' : '', 'libstock'),
      stat(nf0.format(alt), 'mit 2. / 3. Quelle', '', 'libparts'),
    ].join('');
    $$('#lhStats .lh-stat').forEach(c => c.onclick = () => {
      const pg = c.dataset.go;
      if (!pg) return;
      if (pg === 'libstatus') this.status.filter = c.dataset.f;
      if (pg === 'libstock') { this.stock.onlyKnown = true; this.stock.onlyLow = c.classList.contains('warn'); }
      App.go(pg);
    });
    // Bibliotheken
    const stats = new Map((App.scan ? App.scan.libs : []).map(l => [l.name.toLowerCase(), l]));
    const libs = this.symLibs();
    $('#lhLibSub').textContent = `${libs.length} Symbolbibliotheken`;
    const rows = libs.map(l => {
      const s = stats.get(l.toLowerCase()) || {};
      const ps = parts.filter(p => p.library === l);
      const st = { NRND: 0, EOL: 0, Gesperrt: 0 };
      ps.forEach(p => { const x = lcOf(p); if (x in st) st[x]++; });
      return { name: l, parts: ps.length, fp: s.footprints || 0, models: s.models || 0, ds: s.datasheets || 0, st, bad: st.NRND + st.EOL + st.Gesperrt };
    });
    const shown = this.grids.lh.render(rows, (x, i, tds) => `<tr class="item" data-r="${i}">${tds}</tr>`);
    $('#lhGrip').hidden = App.page === 'libhome' && $('#lhBox').scrollHeight <= LH_MIN;     // alles schon zu sehen
    $$('#lhLibs tr.item').forEach(tr => {
      const l = shown[+tr.dataset.r].name;
      tr.ondblclick = () => this.showLib(l);
      tr.oncontextmenu = e => { e.preventDefault(); this.libMenu(e.clientX, e.clientY, shown[+tr.dataset.r]); };
      $$('button', tr).forEach(b => b.onclick = e => {
        e.stopPropagation();
        if (b.dataset.a === 'show') this.showLib(l);
        else if (b.dataset.a === 'new') this.newPart(l);
        else if (b.dataset.a === 'ai') AiPart.open(null, l);
        else showInExplorer(P.join(App.lib, 'symbols', l + '.kicad_sym'));
      });
    });
    // Buchungen
    const log = StockMeta.log.slice(0, 8);
    $('#lhLog').innerHTML = log.length ? `<div class="lh-log lh-log-jump">${log.map((e, i) => this.logLine(e, i)).join('')}</div>` : '<div class="muted small">Noch keine Buchungen. Bestände bucht man unter „Lager“.</div>';
    // Doppelklick auf eine Buchung: in den Reiter Lager springen und das Bauteil markieren
    $$('#lhLog .lh-lg[data-i]').forEach(x => { x.ondblclick = () => this.jumpToStock(log[+x.dataset.i]); });
    // Papierkorb
    const tr = LibTrash.items;
    $('#lhTrashSub').textContent = tr.length ? `${tr.length} gelöschte Bauteile` : '';
    $('#lhTrash').innerHTML = tr.length ? `<div class="lh-trash">${tr.slice(0, 50).map((x, i) => `<div class="lh-tr"><div class="lh-tr-t"><b>${esc(x.symbol)}</b><span class="muted small">${esc(x.library)} · gelöscht ${esc(fmtDate(new Date(x.t).getTime()))}</span></div>
      <button class="btn small" data-i="${i}" data-a="restore">${icon('refresh')}Wiederherstellen</button><button class="icon-btn danger" data-i="${i}" data-a="drop" title="Endgültig entfernen">${icon('x')}</button></div>`).join('')}</div>
      <div class="row" style="margin-top:10px"><button class="btn ghost" id="lhTrashClear">${icon('trash')}Papierkorb leeren</button></div>`
      : '<div class="muted small">Leer. Gelöschte Bauteile landen hier und lassen sich wiederherstellen.</div>';
    $$('#lhTrash [data-a]').forEach(b => b.onclick = () => b.dataset.a === 'restore' ? this.restore(+b.dataset.i) : this.dropTrash(+b.dataset.i));
    const clr = $('#lhTrashClear');
    if (clr) clr.onclick = async () => {
      if (!await msg.ask(`Alle ${LibTrash.items.length} Bauteile im Papierkorb endgültig entfernen?`, { danger: true, yes: 'Endgültig entfernen', defaultNo: true })) return;
      LibTrash.items = []; await LibTrash.save(); this.renderHome();
    };
  },

  // Buchung aus „Zuletzt gebucht“ im Reiter Lager zeigen – nur, wenn das Bauteil noch existiert und noch erfasst ist
  jumpToStock(e) {
    if (!e) return;
    const p = this.find(e.part);
    if (!p || p._np) { toast('Dieses Bauteil gibt es nicht mehr in der Bibliothek.'); return; }
    if (Lager.get(p) < 0) { toast(`${p.symbol} wird nicht mehr im Lager erfasst.`); return; }
    this.stock.sel = partKey(p);
    this.stock.search = '';
    this.stock.onlyLow = false;
    App.go('libstock');
    // Tabelle wird beim Öffnen des Reiters neu aufgebaut: danach die markierte Zeile sichtbar machen
    let tries = 0;
    const show = () => {
      const tr = App.page === 'libstock' ? rowAt($('#lsTable'), (this.stockRows || []).findIndex(x => partKey(x) === this.stock.sel)) : null;
      if (tr && App.page === 'libstock') { tr.scrollIntoView({ block: 'center' }); $('#lsWrap').focus({ preventScroll: true }); return; }
      if (++tries < 40) setTimeout(show, 50);
    };
    setTimeout(show, 30);
  },

  logLine(e, idx) {
    const p = this.find(e.part);
    const name = p ? p.symbol : e.part;
    const d = e.d == null ? 'nicht mehr erfasst' : (e.d > 0 ? '+' + nf0.format(e.d) : e.d < 0 ? '−' + nf0.format(-e.d) : '±0');
    const jump = idx != null && p && !p._np && Lager.get(p) >= 0;
    return `<div class="lh-lg${jump ? ' jump' : ''}"${idx != null ? ` data-i="${idx}"` : ''}${jump ? ' title="Doppelklick: im Reiter Lager zeigen"' : ''}><span class="muted small">${esc(fmtDate(new Date(e.t).getTime()))}</span><span class="lh-lg-n">${esc(name)}</span><span class="lh-lg-d ${e.d > 0 ? 'ok-text' : e.d < 0 ? 'warn-text' : 'muted'}">${esc(d)}</span><span class="muted small">→ ${e.n < 0 ? '–' : nf0.format(e.n)}</span>${e.note ? `<span class="muted small lh-lg-note">${esc(e.note)}</span>` : ''}</div>`;
  },

  // Kontextmenü einer Bibliothek; row: Zeile der Übersicht
  libMenu(x, y, row) {
    const l = row.name;
    const list = Parts.all.filter(p => p.library === l && !p._np);
    const busy = !!Tools.running;
    contextMenu(x, y, [
      { header: l },
      { label: 'Bauteile zeigen', icon: 'chip', bold: true, action: () => this.showLib(l) },
      { label: 'Bauteil mit KI anlegen …', icon: 'ai', action: () => AiPart.open(null, l) },
      { label: 'Neues Bauteil …', icon: 'plus', action: () => this.newPart(l) },
      '-',
      { label: 'Bauteilstatus abfragen (LCSC / Mouser)', icon: 'refresh', disabled: !list.length || Tools.querying(), action: () => this.jumpToStatus(list) },
      { label: 'Bibliothek prüfen', icon: 'check', disabled: !row.parts, action: () => this.checkLib(l) },
      '-',
      { label: 'Symbolbibliothek im Explorer zeigen', icon: 'folder', action: () => showInExplorer(P.join(App.lib, 'symbols', l + '.kicad_sym')) },
      { label: 'Footprints öffnen', icon: 'folder', disabled: !row.fp, action: () => openPath(P.join(App.lib, 'footprints', l + '.pretty')) },
      { label: '3D-Modelle öffnen', icon: 'folder', disabled: !row.models, action: () => openPath(P.join(App.lib, '3dmodels', l + '.3dshapes')) },
      { label: 'Datenblätter öffnen', icon: 'folder', disabled: !row.ds, action: () => openPath(P.join(App.lib, 'datasheets', l)) },
      '-',
      { label: 'Neue Bibliothek …', icon: 'library', action: () => this.newLibrary() },
      { label: 'Bibliothek löschen …', icon: 'trash', danger: true, disabled: busy, action: () => this.deleteLibrary(l) },
    ]);
  },
  // Befunde nur dieser Bibliothek aufklappen
  async checkLib(l) {
    await App.go('libcheck');
    if (App.page !== 'libcheck') return;
    this.symLibs().forEach(x => this.grids.lc.collapsed[x === l ? 'delete' : 'add'](x));
    await this.runCheck();
  },
  // Bibliothek mit allen Symbolen löschen, auf Wunsch samt Footprints, 3D-Modellen und Datenblättern; alles in den Papierkorb von Windows
  async deleteLibrary(l) {
    if (!await this.confirmLeave()) return;
    const list = Parts.all.filter(p => p.library === l);
    const m = await Usage.load().catch(() => ({}));
    const used = list.filter(p => (m[partKey(p)] || []).length);
    const others = Parts.all.filter(p => p.library !== l && (prop(p, 'Footprint').startsWith(l + ':') || ['Datasheet', ...ALT_N.map(n => 'Datasheet ' + n)].some(k => prop(p, k).startsWith('${KICAD_LIBRARY}/datasheets/' + l + '/'))));
    const files = [];
    for (const [k, f] of [['sym', P.join(App.lib, 'symbols', l + '.kicad_sym')], ['fp', P.join(App.lib, 'footprints', l + '.pretty')], ['3d', P.join(App.lib, '3dmodels', l + '.3dshapes')], ['ds', P.join(App.lib, 'datasheets', l)]]) {
      if ((await invoke('path_info', { path: f }).catch(() => ({}))).exists) files.push([k, f]);
    }
    const more = files.some(x => x[0] !== 'sym');
    const box = h(`<label class="check"><input type="checkbox"${others.length ? '' : ' checked'}><span>Footprints, 3D-Modelle und Datenblätter dieser Bibliothek ebenfalls löschen</span></label>`);
    const r = await dialog({
      kind: 'warning', title: 'Bibliothek löschen?', extra: more ? box : null, defaultValue: false,
      html: `<div class="d-p mono" data-no-i18n>${esc(l)}</div>` + paras(
        list.length === 1 ? 'Die Bibliothek enthält ein Bauteil. Es wird mit gelöscht.' : list.length ? `Die Bibliothek enthält ${list.length} Bauteile. Sie werden mit gelöscht.` : 'Die Bibliothek enthält keine Bauteile.',
        used.length ? `Achtung: In Projekten verwendete Bauteile: ${used.length}. Die Schaltpläne behalten ihre Kopie der Symbole.` : '',
        others.length ? `Achtung: Bauteile anderer Bibliotheken, die Dateien daraus verwenden: ${others.length}` : '',
        'Die Dateien kommen in den Papierkorb von Windows und lassen sich von dort wiederherstellen. Danach bitte „KiCad einrichten“ im Reiter Werkzeuge ausführen, damit KiCad die Bibliothek nicht mehr sucht.'),
      buttons: [{ label: 'Bibliothek löschen', value: true, danger: true }, { label: 'Abbrechen', value: false, primary: true }],
    });
    if (!r) return;
    const all = $('input', box).checked;
    const errs = await invoke('delete_paths', { paths: files.filter(x => all || x[0] === 'sym').map(x => x[1]) }).catch(e => [String(e)]);
    if (errs.length) msg.warn('Nicht alles konnte gelöscht werden:\n' + errs.join('\n'));
    this.extraLibs = (this.extraLibs || []).filter(x => x !== l);
    if (this.libFilter === l) this.libFilter = '';
    Parts.svgCache = {}; this.libFiles = null;
    const gone = !(await invoke('path_info', { path: P.join(App.lib, 'symbols', l + '.kicad_sym') }).catch(() => ({}))).exists;
    await this.afterChange(gone ? `Bibliothek ${l} gelöscht` : '');
    await KiCadLibs.check();
  },

  showLib(l) { this.libFilter = l; this.search = ''; App.go('libparts'); const s = $('#lpSearch'); if (s) s.value = ''; },

  // ================================================================== Seite: Bauteile verwalten
  buildParts() {
    const el = $('#page-libparts');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card parts-card lp-card">
      <div class="parts-tools">
        <div class="icon-bar">
          <button class="btn primary" id="lpAi"><span data-icon="ai"></span>Mit KI anlegen</button>
          <button class="btn" id="lpNew"><span data-icon="plus"></span>Neues Bauteil</button>
          <button class="btn" id="lpNewLib"><span data-icon="library"></span>Neue Bibliothek</button>
          <button class="btn" data-ai-drafts hidden><span data-icon="edit"></span><span></span></button>
          <span class="sep"></span>
          <button class="btn icon-btn" id="lpDup" title="Duplizieren (als neues Bauteil kopieren)"><span data-icon="duplicate"></span></button>
          <button class="btn icon-btn" id="lpRen" title="Umbenennen (F2)"><span data-icon="pencil"></span></button>
          <button class="btn icon-btn" id="lpMove" title="In eine andere Bibliothek verschieben"><span data-icon="library"></span></button>
          <button class="btn icon-btn" id="lpDel" title="Löschen (Entf) – in den Papierkorb des Library Desktop"><span data-icon="trash"></span></button>
          <span class="sep"></span>
          <button class="btn icon-btn" id="lpStatus" title="Bauteilstatus der markierten Bauteile abfragen"><span data-icon="dot"></span></button>
          <button class="btn icon-btn" id="lpDs" title="Datenblatt öffnen"><span data-icon="datasheet"></span></button>
          <button class="btn icon-btn" id="lpKicad" title="Symbol in KiCad bearbeiten (Symbol-Editor)"><span data-icon="kicad"></span></button>
          <span class="sep"></span>
          ${this.grids.lp.barHtml()}
        </div>
        <div class="row">
          <div class="search-field"><span data-icon="search"></span><input class="field" id="lpSearch" placeholder="Suchen in allen Feldern …" spellcheck="false"></div>
          <span class="muted">Bibliothek:</span><select class="field" id="lpLib" style="width:180px"></select>
          <span class="muted">Status:</span><select class="field" id="lpSt" style="width:160px"></select>
          <span class="spacer"></span><span class="muted small" id="lpCount"></span>
        </div>
      </div>
      <div class="parts-main">
        <div class="table-wrap" id="lpWrap" tabindex="0">${this.grids.lp.tableHtml('lp-table', 'lpBody')}</div>
        <div class="split-h" id="lpSplit"></div>
        <div class="part-detail lp-editor" id="lpEd"></div>
      </div>
    </div>`));
    applyIcons(el);
    this.grids.lp.bind();
    $('#lpNew').onclick = () => this.newPart(this.libFilter || (this.cur && this.cur.library));
    $('#lpAi').onclick = () => AiPart.open(this.cur);
    $('#lpNewLib').onclick = () => this.newLibrary();
    $('[data-ai-drafts]', el).onclick = () => AiPart.openDrafts();
    $('#lpDup').onclick = () => this.cur && this.duplicate(this.cur);
    $('#lpRen').onclick = () => this.cur && this.rename(this.cur);
    $('#lpMove').onclick = () => this.moveSel();
    $('#lpDel').onclick = () => this.deleteSel();
    $('#lpStatus').onclick = async () => {
      if (await partsAvailable()) this.jumpToStatus([...this.sel].map(k => this.find(k)).filter(Boolean)); };
    $('#lpDs').onclick = () => this.cur && Parts.openDatasheet(this.cur);
    $('#lpKicad').onclick = () => this.cur ? this.openEditor('symbol', this.cur) : this.startKicad();
    $('#lpSearch').oninput = e => { this.search = e.target.value.toLowerCase().trim(); this.renderList(); };
    $('#lpLib').onchange = e => { this.libFilter = e.target.value; this.renderList(); };
    $('#lpSt').onchange = e => { this.stFilter = e.target.value; this.renderList(); };
    $('#lpWrap').addEventListener('keydown', e => this.onKey(e));
    attachSplitter($('#lpSplit'), { host: $('.lp-card .parts-main'), cssVar: '--det-w', setting: 'TauriLibEditorWidth', side: 'right', min: 360, max: 1000, def: 520 });
    document.addEventListener('keydown', e => {
      if (App.page !== 'libparts' || $('#modalLayer').children.length) return;
      if (e.ctrlKey && e.key.toLowerCase() === 's') { e.preventDefault(); if (this.dirty) this.save(); }
    });
  },

  listFiltered() {
    const words = this.search.split(/\s+/).filter(Boolean);
    return Parts.all.filter(p => (!this.libFilter || p.library === this.libFilter)
      && (!this.stFilter || (this.stFilter === 'none' ? !lcOf(p) : lcOf(p) === this.stFilter))
      && words.every(w => p._search.includes(w)))
      .sort((a, b) => collator.compare(a.library, b.library) || a._i - b._i);
  },

  renderList() {
    if (!$('#lpBody')) return;
    const libs = this.symLibs();
    if (this.libFilter && !libs.includes(this.libFilter)) this.libFilter = '';
    $('#lpLib').innerHTML = '<option value="">(alle)</option>' + libs.map(l => `<option>${esc(l)}</option>`).join('');
    $('#lpLib').value = this.libFilter;
    $('#lpSt').innerHTML = [['', '(alle)'], ...LC_ORDER.map(s => [s, LIFECYCLE[s].label]), ['none', 'unbekannt']].map(([v, t]) => `<option value="${esc(v)}">${esc(t)}</option>`).join('');
    $('#lpSt').value = this.stFilter;
    $('#lpSearch').value = this.search;
    const list = this.listFiltered();
    const cols = this.grids.lp.visible();
    this.rows = this.grids.lp.render(list, (p, i, tds) => {
      const open = p._alt.length && this.expanded.has(partKey(p));
      let r = `<tr class="item${this.sel.has(partKey(p)) ? ' sel' : ''}${p === this.cur ? ' cur' : ''}${open ? ' alt-open' : ''}" data-r="${i}">${tds}</tr>`;
      if (open) p._alt.forEach(a => { r += Parts.altRow(p, a, i, cols, this.sel.has(partKey(p))); });
      return r;
    });
    $('#lpCount').textContent = list.length === Parts.all.length ? `${nf0.format(list.length)} Bauteile` : `${nf0.format(list.length)} von ${nf0.format(Parts.all.length)} Bauteilen`;
    const table = $('#lpTable');
    eachRow(table, 'tr.item', tr => {
      const p = this.rows[+tr.dataset.r];
      tr.classList.toggle('sel', this.sel.has(partKey(p)));
      tr.onmousedown = e => this.click(p, e);
      tr.oncontextmenu = e => { e.preventDefault(); if (!this.sel.has(partKey(p))) this.click(p, {}); this.menu(e.clientX, e.clientY); };
    });
    eachRow(table, '.alt-tog[data-r]', x => {
      x.onmousedown = e => e.stopPropagation();
      x.onclick = e => { e.stopPropagation(); this.toggleAlt(this.rows[+x.dataset.r]); };
    });
    eachRow(table, 'tr.alt', tr => {
      const p = this.rows[+tr.dataset.p];
      tr.onmousedown = e => this.click(p, e);
      tr.oncontextmenu = e => { e.preventDefault(); if (!this.sel.has(partKey(p))) this.click(p, {}); this.menu(e.clientX, e.clientY); };
    });
    this.updateButtons();
    if (!this.cur || !$('#lpEd').childElementCount) this.renderEditor();
  },

  toggleAlt(p, on) {
    if (!p || !p._alt.length) return;
    const k = partKey(p);
    if (on === undefined) on = !this.expanded.has(k);
    if (on) this.expanded.add(k); else this.expanded.delete(k);
    this.renderList();
  },
  collapseAll() { this.expanded.clear(); this.renderList(); },

  updateButtons() {
    const one = !!this.cur, any = this.sel.size > 0;
    ['#lpDup', '#lpRen', '#lpDs'].forEach(id => { $(id).disabled = !one || this.sel.size > 1; });
    ['#lpMove', '#lpDel'].forEach(id => { $(id).disabled = !any; });
    $('#lpKicad').disabled = !KiCad.ok(); KiCad.hint($('#lpKicad'));
    $('#lpStatus').disabled = !any && !!Parts.all.length;     // leere Bibliothek: Knopf zeigt den Hinweis
  },

  async click(p, e) {
    const k = partKey(p);
    if (e.button === 2 && this.sel.has(k)) return;
    if (e.ctrlKey) {
      if (this.sel.has(k)) this.sel.delete(k); else this.sel.add(k);
      this.anchor = k;
    } else if (e.shiftKey && this.anchor) {
      const a = this.rows.findIndex(x => partKey(x) === this.anchor), b = this.rows.indexOf(p);
      if (a >= 0 && b >= 0) { this.sel = new Set(this.rows.slice(Math.min(a, b), Math.max(a, b) + 1).map(partKey)); }
    } else {
      this.sel = new Set([k]); this.anchor = k;
    }
    const single = this.sel.size === 1 ? this.find([...this.sel][0]) : null;
    if (single !== this.cur) {
      if (!await this.confirmLeave()) { this.sel = new Set(this.cur ? [partKey(this.cur)] : []); this.markRows(); return; }
      this.cur = single;
      this.renderEditor();
    } else if (this.sel.size > 1) { this.cur = null; this.renderEditor(); }
    this.markRows();
  },

  markRows() {
    $$('#lpBody tr.item').forEach(tr => {
      const p = this.rows[+tr.dataset.r];
      tr.classList.toggle('sel', this.sel.has(partKey(p)));
    });
    $$('#lpBody tr.alt').forEach(tr => tr.classList.toggle('sel-alt', this.sel.has(partKey(this.rows[+tr.dataset.p]))));
    this.updateButtons();
  },

  // scroll: 'top' = Zeile weit oben in der Tabelle zeigen, sonst nur so weit rollen, dass sie sichtbar ist
  async select(p, scroll) {
    if (p !== this.cur && !await this.confirmLeave()) return;
    this.cur = p;
    this.sel = new Set(p ? [partKey(p)] : []);
    this.anchor = p ? partKey(p) : null;
    if (p && !this.rows.includes(p)) { this.search = ''; this.libFilter = ''; this.stFilter = ''; this.grids.lp.collapsed.delete(p.library); this.renderList(); }
    const g = this.grids.lp;
    if (scroll === 'top' && p && g.grouped && this.rows.indexOf(p) > 3000) { g.collapsed = new Set(g.groups.filter(l => l !== p.library)); this.renderList(); }
    this.markRows();
    this.renderEditor();
    if (scroll && p) {
      const i = this.rows.indexOf(p);
      const tr = rowAt($('#lpTable'), i);
      if (tr && scroll === 'top') scrollRowTop($('#lpWrap'), tr);
      else if (tr) tr.scrollIntoView({ block: 'nearest' });
    }
  },

  // Bauteil im Library Desktop bearbeiten (auch aus dem Engineering Desktop)
  async edit(p) {
    if (App.mode !== 'lib') await App.setMode('lib', 'libparts'); else await App.go('libparts');
    await this.build();
    const q = this.find(partKey(p)) || p;
    await this.select(q, 'top');
    $('#lpWrap').focus({ preventScroll: true });
  },
  // Bauteil in der Bauteiltabelle des Engineering Desktop zeigen
  async showInEng(p) {
    await App.setMode('eng', 'parts');
    if (App.mode === 'eng') Parts.reveal(p);      // sonst blieben ungespeicherte Änderungen offen
  },

  onKey(e) {
    if (e.target.closest('input, select, textarea')) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!this.rows.length) return;
      let i = this.rows.indexOf(this.cur);
      i = Math.max(0, Math.min(this.rows.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
      this.select(this.rows[i], true);
    } else if ((e.key === 'ArrowRight' || e.key === 'ArrowLeft') && this.cur && this.cur._alt.length) {
      e.preventDefault();
      this.toggleAlt(this.cur, e.key === 'ArrowRight');
    } else if (e.key === 'Delete' && this.sel.size) { e.preventDefault(); this.deleteSel(); }
    else if (e.key === 'F2' && this.cur) { e.preventDefault(); this.rename(this.cur); }
    else if (e.ctrlKey && e.key.toLowerCase() === 'a') { e.preventDefault(); this.sel = new Set(this.rows.map(partKey)); this.cur = null; this.renderEditor(); this.markRows(); }
    else if (e.ctrlKey && e.key.toLowerCase() === 'd' && this.cur) { e.preventDefault(); this.duplicate(this.cur); }
  },

  menu(x, y) {
    const list = [...this.sel].map(k => this.find(k)).filter(Boolean);
    const p = list.length === 1 ? list[0] : null;
    const n = list.length;
    contextMenu(x, y, [
      ...(p ? [
        { label: 'Duplizieren …', icon: 'duplicate', key: 'Strg+D', action: () => this.duplicate(p) },
        { label: 'Umbenennen …', icon: 'pencil', key: 'F2', action: () => this.rename(p) },
      ] : [{ header: `${n} Bauteile markiert` }]),
      { label: 'In andere Bibliothek verschieben …', icon: 'library', action: () => this.moveSel() },
      { label: n > 1 ? `${n} Bauteile löschen …` : 'Löschen …', icon: 'trash', key: 'Entf', danger: true, action: () => this.deleteSel() },
      '-',
      { header: 'Bauteilstatus' },
      { label: 'Jetzt abfragen (LCSC / Mouser)', icon: 'refresh', disabled: Tools.querying(), action: () => this.jumpToStatus(list) },
      ...LC_ORDER.map(s => ({ label: 'Setzen: ' + LIFECYCLE[s].label, icon: LIFECYCLE[s].ic, action: () => this.setStatus(list, s) })),
      { label: 'Zurück auf automatisch', icon: 'auto', action: () => this.setStatus(list, '') },
      '-',
      { label: 'Feld für alle markierten setzen …', icon: 'edit', action: () => this.bulkField(list) },
      '-',
      { label: 'Alle Bauteile einklappen', icon: 'chevRight', disabled: !this.rows.some(x => x._alt.length && this.expanded.has(partKey(x))), action: () => this.collapseAll() },
      ...(p ? [
        '-',
        ...this.kicadItems(p),
        { label: 'Im Engineering Desktop zeigen', icon: 'chip', disabled: p._np, action: () => this.showInEng(p) },
        { label: 'Symbolbibliothek im Explorer zeigen', icon: 'folder', action: () => showInExplorer(P.join(App.lib, 'symbols', p.library + '.kicad_sym')) },
      ] : []),
    ]);
  },

  // ------------------------------------------------------------ Editor
  renderEditor() {
    const el = $('#lpEd');
    if (!el) return;
    this.dirty = false;
    this.edLc = null;
    const p = this.cur;
    const sc = $('#edScroll', el);
    const keepTop = sc && p && this._edKey === partKey(p) ? sc.scrollTop : 0;
    this._edKey = p ? partKey(p) : null;
    if (!p) {
      const n = this.sel.size;
      el.innerHTML = n > 1 ? `<div class="ed-scroll"><div class="lp-multi"><div class="pd-t">${n} Bauteile markiert</div>
        <div class="muted small">Aktionen für alle markierten Bauteile:</div>
        <div class="lp-multi-btns">
          <button class="btn" data-a="status">${icon('refresh')}Status abfragen</button>
          <button class="btn" data-a="set">${icon('dot')}Status setzen …</button>
          <button class="btn" data-a="field">${icon('edit')}Feld setzen …</button>
          <button class="btn" data-a="move">${icon('library')}Verschieben …</button>
          <button class="btn danger" data-a="del">${icon('trash')}Löschen …</button>
        </div></div></div>` : '<div class="ed-scroll"><div class="empty">Bauteil in der Liste markieren, um es zu bearbeiten.<br><br>Strg- und Umschalt-Klick markieren mehrere Bauteile.</div></div>';
      $$('[data-a]', el).forEach(b => b.onclick = e => {
        const list = [...this.sel].map(k => this.find(k)).filter(Boolean);
        const a = b.dataset.a;
        if (a === 'status') this.jumpToStatus(list);
        else if (a === 'set') { const r = b.getBoundingClientRect(); contextMenu(r.left, r.bottom + 4, [...LC_ORDER.map(s => ({ label: LIFECYCLE[s].label, icon: LIFECYCLE[s].ic, action: () => this.setStatus(list, s) })), { label: 'automatisch', icon: 'auto', action: () => this.setStatus(list, '') }]); e.stopPropagation(); }
        else if (a === 'field') this.bulkField(list);
        else if (a === 'move') this.moveSel();
        else if (a === 'del') this.deleteSel();
      });
      return;
    }
    const meta = StockMeta.get(p);
    const own = Lager.get(p);
    const st = lcOf(p);
    const inp = (k, label, opts = {}) => `<label class="ed-f${opts.wide ? ' wide' : ''}"><span>${esc(label)}</span><span class="ed-in"><input class="field" data-k="${esc(k)}" value="${esc(prop(p, k))}" spellcheck="false" autocomplete="off"${opts.list ? ` list="${opts.list}"` : ''}${opts.ph ? ` placeholder="${esc(opts.ph)}"` : ''}>${opts.btn || ''}</span></label>`;
    const others = otherFields(p);
    const autos = Object.keys(p.props).filter(k => isAutoField(k) && !/^Lifecycle/.test(k) && k !== 'Part Status').sort(collator.compare);
    const fp0 = prop(p, 'Footprint').trim();
    el.innerHTML = `<div class="ed-scroll" id="edScroll"><div class="ed-head">
        <div class="ed-title"><div class="pd-t">${esc(p.symbol)}</div><div class="muted small">${esc(p.library)}${Usage.map ? '' : ''}</div><div class="muted small" id="edUse"></div>
          <div class="row ed-head-btns"><button class="btn small" data-act="ren">${icon('pencil')}Umbenennen</button><button class="btn small" data-act="dup">${icon('duplicate')}Duplizieren</button><button class="btn small" data-act="move">${icon('library')}Verschieben</button><button class="btn small" data-act="ai" title="Symbol und Footprint mit KI ändern">${icon('ai')}Mit KI ändern</button><button class="btn small" data-act="check" title="Alle Merkmale mit Datenblatt, LCSC, Mouser und Web vergleichen">${icon('check')}Bauteil prüfen</button><button class="btn small danger" data-act="del">${icon('trash')}Löschen</button></div></div>
      </div>
      <div class="ed-pv" id="edPv"${this.pvH ? ` style="height:${this.pvH}px"` : ''}>
        <div class="ed-pv-c"><div class="ed-pv-l">Symbol</div><div class="pd-img" id="edPrev"><span class="muted small">Symbol wird gezeichnet …</span></div></div>
        <div class="ed-pv-c"><div class="ed-pv-l">Footprint<span class="muted" id="edFpName">${esc(fp0)}</span></div><div class="pd-img" id="edFpPrev">${fp0 ? '<span class="muted small">Footprint wird gezeichnet …</span>' : '<span class="muted small">kein Footprint</span>'}</div></div>
      </div>
      <div class="pd-grip" id="edPvGrip"></div>
      <div class="ed-sec">Allgemein</div>
      <div class="ed-grid">
        ${inp('Value', 'Wert')}${inp('Reference', 'Referenz-Präfix', { ph: 'z. B. R, C, U' })}
        ${inp('Description', 'Beschreibung', { wide: true })}
        ${inp('ki_keywords', 'Stichwörter (für die Suche in KiCad)', { wide: true })}
        ${inp('Package', 'Gehäuse (Package)')}${inp('Footprint', 'Footprint', { list: 'edFpList', btn: `<button class="icon-btn" data-act="fp" title="Footprint-Vorschau">${icon('photo')}</button>` })}
        ${inp('Datasheet', 'Datenblatt (Datei oder Webadresse)', { wide: true, btn: `<button class="icon-btn" data-act="dsPick" title="PDF aus dem Datenblattordner wählen …">${icon('folderOpen')}</button><button class="icon-btn" data-act="ds" title="Datenblatt öffnen">${icon('datasheet')}</button>` })}
      </div>
      <datalist id="edFpList"></datalist>
      <div class="ed-sec">Hauptquelle</div>
      <div class="ed-grid">
        ${inp('Manufacturer', 'Hersteller')}${inp('MPN', 'Herstellernummer (MPN)')}
        ${inp('LCSC', 'LCSC-Nummer', { ph: 'z. B. C25744', btn: `<button class="icon-btn" data-act="lcsc" data-n="" title="Hersteller, MPN, Beschreibung, Gehäuse und Datenblatt von LCSC übernehmen">${icon('download')}</button>` })}${inp('Mouser', 'Mouser-Nummer', { btn: `<button class="icon-btn" data-act="mouser" data-n="" title="Hersteller, MPN, Beschreibung, Datenblatt und Status von Mouser übernehmen (Mouser-Nummer)">${icon('download')}</button>` })}
      </div>
      ${ALT_N.map(n => `<div class="ed-sec">${esc(altLabel(n))}${ALT_KEYS.some(k => prop(p, k + ' ' + n)) ? `<button class="btn small ghost" data-act="clearAlt" data-n="${n}">${icon('x')}Leeren</button>` : ''}</div>
      <div class="ed-grid">${inp('Manufacturer ' + n, 'Hersteller')}${inp('MPN ' + n, 'Herstellernummer (MPN)')}${inp('LCSC ' + n, 'LCSC-Nummer', { ph: 'z. B. C25744', btn: `<button class="icon-btn" data-act="lcsc" data-n="${n}" title="Hersteller und MPN von LCSC übernehmen">${icon('download')}</button>` })}${inp('Mouser ' + n, 'Mouser-Nummer', { btn: `<button class="icon-btn" data-act="mouser" data-n="${n}" title="Hersteller, MPN und Status von Mouser übernehmen (Mouser-Nummer)">${icon('download')}</button>` })}
        ${inp('Datasheet ' + n, 'Datenblatt (Datei oder Webadresse, leer = über die LCSC-Nummer)', { wide: true, btn: `<button class="icon-btn" data-act="dsPick" data-n="${n}" title="PDF aus dem Datenblattordner wählen …">${icon('folderOpen')}</button><button class="icon-btn" data-act="ds" data-n="${n}" title="Datenblatt öffnen">${icon('datasheet')}</button>` })}</div>`).join('')}
      <div class="ed-sec">Bauteilstatus</div>
      <div class="ed-grid">
        <label class="ed-f"><span>Status</span><select class="field" id="edSt"${p._np ? ' disabled title="Fiducials, Testpunkte und Programmierports sind keine Bauteile zum Bestücken und haben immer den Status Mass Production"' : ''}>${(p._np ? [['', 'Mass Production (fest)']] : [['', 'automatisch (aus „Preise & Lager prüfen“)'], ...LC_ORDER.map(s => [s, LIFECYCLE[s].label + ' – ' + LIFECYCLE[s].text])]).map(([v, t]) => `<option value="${esc(v)}"${(lcUser(p) ? st : '') === v ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select></label>
        <div class="ed-f"><span>Aktuell</span><div class="ed-st">${lcIcon(st, lcSrc(p))}<b>${esc(lcLabel(st))}</b><span class="muted small">${esc(lcSrc(p))}</span></div></div>
        ${this.lcSourcesHtml(p)}
        ${p._np ? '<div class="ed-f wide"><div class="info-box">Fiducial, Testpunkt oder Programmierport: kein Bauteil zum Bestücken. Der Status ist fest Mass Production, es taucht in keiner Stückliste und in keinem Lager auf, nur in den Bestückungsdaten.</div></div>'
          : `<div class="ed-f wide"><div class="row"><button class="btn small" data-act="query">${icon('refresh')}Jetzt bei LCSC / Mouser abfragen</button><span class="muted small" id="edQuery"></span></div></div>`}
      </div>
      <div class="ed-sec"${p._np ? ' hidden' : ''}>Eigenes Lager</div>
      <div class="ed-grid"${p._np ? ' hidden' : ''}>
        <label class="ed-f"><span>Bestand (Stück, leer = nicht erfasst)</span><span class="ed-in"><input class="field" id="edOwn" type="number" min="0" value="${own >= 0 ? own : ''}"><button class="icon-btn" data-act="in" title="Zugang buchen …">${icon('plus')}</button><button class="icon-btn" data-act="out" title="Entnahme buchen …">${icon('up')}</button></span></label>
        <label class="ed-f"><span>Meldebestand (Warnung darunter)</span><input class="field" id="edMin" type="number" min="0" value="${meta.min > 0 ? meta.min : ''}"></label>
        <label class="ed-f"><span>Lagerort</span><input class="field" id="edLoc" value="${esc(meta.loc || '')}" placeholder="z. B. Schrank A, Fach 3"></label>
        <label class="ed-f"><span>Notiz</span><input class="field" id="edNote" value="${esc(meta.note || '')}"></label>
      </div>
      <div class="ed-sec">Weitere Felder<button class="btn small ghost" data-act="addField">${icon('plus')}Feld hinzufügen</button></div>
      <div class="ed-grid ed-other" id="edOther">${others.map(k => this.otherRow(k, prop(p, k))).join('') || '<div class="muted small wide">Keine weiteren Felder.</div>'}</div>
      ${autos.length ? `<details class="ed-auto"><summary>Preise und Lager der Lieferanten (${autos.length} Felder, trägt „Preise & Lager prüfen“ ein)</summary><div class="d-info pd-info">${autos.map(k => `<div class="k">${esc(k)}</div><div class="v selectable">${esc(prop(p, k))}</div>`).join('')}</div></details>` : ''}
      </div><div class="ed-foot"><span class="muted small" id="edDirty"></span><span class="spacer"></span><button class="btn" id="edUndo" disabled>Verwerfen</button><button class="btn primary" id="edSave" disabled>${icon('save')}Speichern</button></div>`;
    // Eingaben verfolgen
    el.oninput = () => this.markDirty();
    el.onchange = () => this.markDirty();
    $('#edSave', el).onclick = () => this.save();
    $('#edUndo', el).onclick = () => this.renderEditor();
    $$('[data-act]', el).forEach(b => b.onclick = e => { e.preventDefault(); this.editorAction(b.dataset.act, b); });
    this.syncQueryLock();
    $$('.ed-other [data-del]', el).forEach(b => b.onclick = () => { b.closest('.ed-orow').classList.toggle('removed'); this.markDirty(); });
    // Vorschau Symbol und Footprint (Mausrad: zoomen, ziehen: verschieben, Doppelklick: einpassen; Höhe am Griff ziehen)
    const gen = ++this.edGen;
    attachHeightGrip($('#edPvGrip', el), $('#edPv', el), hgt => { this.pvH = hgt; Settings.set('TauriEditorPreviewHeight', String(hgt || '')); }, { min: 140, max: 900 });
    const show = (id, u, e) => {
      if (gen !== this.edGen) return;
      const b = $('#' + id, el);
      if (!b) return;
      if (u) { b.innerHTML = `<img src="${u}" alt="" draggable="false">`; makeZoomable(b, $('img', b)); }
      else b.innerHTML = `<span class="muted small">${e ? 'Keine Vorschau: ' + esc(String(e)).slice(0, 120) : 'kein Footprint'}</span>`;
    };
    Parts.svg('sym', p.library + ':' + p.symbol, () => invoke('render_symbol', { lib: App.lib, library: p.library, symbol: p.symbol }))
      .then(u => show('edPrev', u)).catch(e => show('edPrev', null, e));
    const fpPrev = fp => {
      $('#edFpName', el).textContent = fp;
      if (!fp) { show('edFpPrev', null); return; }
      Parts.svg('fp', fp, () => invoke('render_footprint', { lib: App.lib, fp })).then(u => { if ($('#edFpName', el).textContent === fp) show('edFpPrev', u); }).catch(e => show('edFpPrev', null, e));
    };
    fpPrev(fp0);
    const fpIn = $('input[data-k="Footprint"]', el);
    if (fpIn) fpIn.addEventListener('change', () => { const v = fpIn.value.trim(); if (v !== $('#edFpName', el).textContent) fpPrev(v); });
    Usage.of(p).then(us => {
      if (gen !== this.edGen) return;
      const u = $('#edUse', el);
      if (u) u.textContent = us.length ? `verwendet in ${us.length} Projekt${us.length === 1 ? '' : 'en'}: ${us.map(x => x.project).slice(0, 4).join(', ')}${us.length > 4 ? ' …' : ''}` : 'in keinem Projekt verwendet';
    }).catch(() => {});
    this.fillFootprints();
    if (keepTop) $('#edScroll', el).scrollTop = keepTop;
  },

  otherRow(k, v, isNew) {
    return `<div class="ed-orow wide${isNew ? ' new' : ''}"><input class="field ed-ok" value="${esc(k)}" placeholder="Feldname"${isNew ? '' : ' readonly'}><input class="field ed-ov" value="${esc(v)}" placeholder="Wert"><button class="icon-btn danger" data-del title="Feld entfernen">${icon('x')}</button></div>`;
  },

  async fillFootprints() {
    if (!this.libFiles) this.libFiles = await invoke('library_files', { lib: App.lib }).catch(() => null);
    const dl = $('#edFpList');
    if (dl && this.libFiles) dl.innerHTML = this.libFiles.footprints.map(f => `<option value="${esc(f)}">`).join('');
  },

  markDirty() {
    this.dirty = true;
    const s = $('#edSave'), u = $('#edUndo'), d = $('#edDirty');
    if (s) s.disabled = false;
    if (u) u.disabled = false;
    if (d) d.textContent = 'Ungespeicherte Änderungen (Strg+S speichert)';
  },

  async editorAction(a, b) {
    const p = this.cur;
    if (!p) return;
    const el = $('#lpEd');
    const val = k => { const i = $(`input[data-k="${CSS.escape(k)}"]`, el); return i ? i.value.trim() : ''; };
    const put = (k, v) => { const i = $(`input[data-k="${CSS.escape(k)}"]`, el); if (i && v) { i.value = v; } };
    if (a === 'ren') return this.rename(p);
    if (a === 'dup') return this.duplicate(p);
    if (a === 'ai') return AiPart.openChange(p);
    if (a === 'check') return AiPart.openCheck(p);
    if (a === 'move') return this.moveSel([p]);
    if (a === 'del') return this.deleteSel([p]);
    if (a === 'ds') {
      const ds = val('Datasheet' + (b.dataset.n ? ' ' + b.dataset.n : ''));
      if (/^https?:/i.test(ds)) openPath(ds);
      else if (ds && ds !== '~') openPath(P.win(ds.replace('${KICAD_LIBRARY}', App.lib)));
      else msg.info('Kein Datenblatt eingetragen.');
      return;
    }
    if (a === 'dsPick') {
      const f = await pickDialog('pick_file', { title: 'Datenblatt wählen', filter: 'PDF', exts: ['pdf'], start: P.join(App.lib, 'datasheets') });
      if (!f) return;
      const rel = P.win(f).toLowerCase().startsWith(P.win(App.lib).toLowerCase() + '\\') ? '${KICAD_LIBRARY}/' + P.win(f).slice(P.win(App.lib).length + 1).replace(/\\/g, '/') : f;
      $(`input[data-k="${CSS.escape('Datasheet' + (b.dataset.n ? ' ' + b.dataset.n : ''))}"]`, el).value = rel;
      if (!rel.startsWith('${KICAD_LIBRARY}')) toast('Hinweis: Die Datei liegt außerhalb der Bibliothek', true);
      this.markDirty();
      return;
    }
    if (a === 'fp') {
      const fp = val('Footprint');
      if (!fp) { msg.info('Kein Footprint eingetragen.'); return; }
      try {
        const svg = await invoke('render_footprint', { lib: App.lib, fp });
        const u = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
        const box = h(`<div class="ed-fp-big"><img src="${u}" alt="Footprint" draggable="false"></div>`);
        dialog({ title: fp, html: '', extra: box, wide: true, onShow: () => makeZoomable(box, $('img', box)) });
      } catch (e) { msg.warn('Der Footprint konnte nicht gezeichnet werden:\n' + e); }
      return;
    }
    if (a === 'lcsc') {
      const n = b.dataset.n;
      const sfx = n ? ' ' + n : '';
      const code = val('LCSC' + sfx).toUpperCase();
      if (!/^C\d+$/.test(code)) { msg.info('Bitte zuerst eine LCSC-Nummer wie C25744 eintragen.'); return; }
      b.disabled = true;
      status(`LCSC ${code} wird abgefragt …`);
      try {
        const r = JSON.parse(await invoke('lcsc_lookup', { code }));
        const setv = (k, v) => { const i = $(`input[data-k="${CSS.escape(k)}"]`, el); if (i && v != null && String(v).trim()) i.value = String(v).trim(); };
        setv('Manufacturer' + sfx, r.brandNameEn);
        setv('MPN' + sfx, r.productModel);
        if (!n) {
          if (!val('Description')) setv('Description', r.productIntroEn || r.productDescEn);
          if (!val('Package')) setv('Package', r.encapStandard);
          const pdf = r.pdfUrl || r.dataManualUrl;
          if (pdf && (!val('Datasheet') || val('Datasheet') === '~')) setv('Datasheet', pdf);
        } else {
          const pdf = r.pdfUrl || r.dataManualUrl;
          if (pdf && !val('Datasheet' + sfx)) setv('Datasheet' + sfx, pdf);
        }
        this.markDirty();
        status(`LCSC ${code}: ${r.productModel || ''} übernommen`);
      } catch (e) { msg.warn('LCSC-Abfrage fehlgeschlagen:\n' + e); }
      finally { this.syncQueryLock(b); }
      return;
    }
    if (a === 'mouser') {
      const n = b.dataset.n;
      const sfx = n ? ' ' + n : '';
      const nr = val('Mouser' + sfx);
      if (!nr) { msg.info('Bitte zuerst eine Mouser-Nummer eintragen.'); return; }
      b.disabled = true;
      status(`Mouser ${nr} wird abgefragt …`);
      try {
        const r = JSON.parse(await invoke('mouser_lookup', { number: nr }));
        const setv = (k, v) => { const i = $(`input[data-k="${CSS.escape(k)}"]`, el); if (i && v != null && String(v).trim()) i.value = String(v).trim(); };
        setv('Mouser' + sfx, r.number);
        setv('Manufacturer' + sfx, r.maker);
        setv('MPN' + sfx, r.model);
        if (!n) {
          if (!val('Description')) setv('Description', r.description);
          if (r.datasheet && (!val('Datasheet') || val('Datasheet') === '~')) setv('Datasheet', r.datasheet);
        } else if (r.datasheet && !val('Datasheet' + sfx)) setv('Datasheet' + sfx, r.datasheet);
        // Status der Quelle gleich mit merken (wird beim Speichern eingetragen)
        if (r.status) this.edLc = Object.assign(this.edLc || {}, { [n || '1']: { st: r.status, src: `Mouser (${todayStr()})` } });
        this.markDirty();
        status(`Mouser ${r.number || nr}: ${[r.maker, r.model].filter(Boolean).join(' ')} übernommen${r.status ? ' – Status ' + lcLabel(r.status) : ''}`);
      } catch (e) { msg.warn('Mouser-Abfrage fehlgeschlagen:\n' + e); }
      finally { this.syncQueryLock(b); }
      return;
    }
    if (a === 'clearAlt') {
      ALT_FIELDS.forEach(k => { const i = $(`input[data-k="${CSS.escape(k + ' ' + b.dataset.n)}"]`, el); if (i) i.value = ''; });
      this.markDirty();
      return;
    }
    if (a === 'query') {
      const out = $('#edQuery', el);
      b.disabled = true; out.textContent = 'wird abgefragt …';
      // andere Nummern eingetragen: der bisherige Status gehört nicht zu diesem Bauteil
      const fresh = val('LCSC') !== prop(p, 'LCSC') || val('MPN') !== prop(p, 'MPN') ? { 'Lifecycle': '', 'Lifecycle Auto': '' } : {};
      const r = await this.queryOne({ props: Object.assign({}, p.props, fresh, { LCSC: val('LCSC'), MPN: val('MPN'), Manufacturer: val('Manufacturer'), Mouser: val('Mouser') }) });
      this.syncQueryLock(b);
      out.innerHTML = this.resultHtml(r);
      if (r.status) {
        const ap = h(`<button class="btn small primary">${icon('check')}Übernehmen</button>`);
        ap.onclick = async () => { await this.applyQueried(p, r); };
        out.appendChild(ap);
      }
      return;
    }
    if (a === 'in' || a === 'out') {
      if (this.dirty && !await this.confirmLeave()) return;
      return this.bookDialog(this.cur, a === 'in' ? 1 : -1);
    }
    if (a === 'addField') {
      const box = $('#edOther', el);
      const empty = $('.muted', box);
      if (empty) empty.remove();
      box.insertAdjacentHTML('beforeend', this.otherRow('', '', true));
      const row = box.lastElementChild;
      $('[data-del]', row).onclick = () => { row.remove(); this.markDirty(); };
      $('.ed-ok', row).focus();
      this.markDirty();
    }
  },

  // Änderungen des Editors in das Symbol schreiben
  async save() {
    const p = this.cur;
    const el = $('#lpEd');
    if (!p || !el) return true;
    const props = [], remove = [];
    const old = k => prop(p, k);
    const val = k => { const i = $(`input[data-k="${CSS.escape(k)}"]`, el); return i ? i.value.trim().replace(/"/g, '\'') : old(k); };
    const keys = [...ED_GENERAL.map(x => x[0]), ...ED_MAIN.map(x => x[0]), ...ALT_N.flatMap(n => ALT_FIELDS.map(k => k + ' ' + n))];
    const nv = {};
    keys.forEach(k => { nv[k] = val(k); });
    nv.LCSC = nv.LCSC.toUpperCase();
    ALT_N.forEach(n => { nv['LCSC ' + n] = nv['LCSC ' + n].toUpperCase(); });
    // Prüfen
    for (const k of ['LCSC', ...ALT_N.map(n => 'LCSC ' + n)]) {
      if (nv[k] && !/^C\d+$/.test(nv[k])) { msg.warn(`${k}: Die LCSC-Nummer hat die Form C12345.`); return false; }
    }
    keys.forEach(k => {
      if (nv[k] === old(k)) return;
      // ein geleertes Datenblatt einer Quelle muss als leeres Feld ankommen, im Symbol steht es nicht (arrange.rs)
      if (nv[k] || KI_REQUIRED.includes(k) || /^Datasheet [23]$/.test(k)) props.push([k, nv[k]]); else remove.push(k);
    });
    // geänderte Nummern: alte Preis- und Lagerfelder der Quelle entfernen
    if (nv.LCSC !== old('LCSC')) remove.push('Price LCSC (EUR, ', 'Stock (LCSC)');
    if (nv.MPN !== old('MPN') || nv.Mouser !== old('Mouser')) remove.push('Price Mouser (EUR, ', 'Stock (Mouser)');
    ALT_N.forEach(n => {
      if (nv['LCSC ' + n] !== old('LCSC ' + n)) remove.push(`Price LCSC ${n} (EUR, `, `Stock ${n} (LCSC)`);
      if (nv['MPN ' + n] !== old('MPN ' + n) || nv['Mouser ' + n] !== old('Mouser ' + n)) remove.push(`Price Mouser ${n} (EUR, `, `Stock ${n} (Mouser)`);
    });
    // anderes Datenblatt: der Link wird aus der Quelle neu gebildet (arrange.rs)
    ALT_N.forEach(n => { if (['LCSC', 'MPN', 'Datasheet'].some(k => nv[k + ' ' + n] !== old(k + ' ' + n))) remove.push('Datasheet URL ' + n); });
    // weitere Felder
    for (const row of $$('#edOther .ed-orow', el)) {
      const k = $('.ed-ok', row).value.trim().replace(/"/g, ''), v = $('.ed-ov', row).value.trim().replace(/"/g, '\'');
      if (row.classList.contains('new')) {
        if (!k) continue;
        if (row.classList.contains('removed')) continue;
        if (p.props[k] != null || keys.includes(k)) { msg.warn(`Das Feld „${k}“ gibt es schon.`); return false; }
        props.push([k, v]);
      } else if (row.classList.contains('removed')) remove.push(k);
      else if (v !== old(k)) props.push([k, v]);
    }
    // Status von Hand
    const stSel = $('#edSt', el).value;
    const userSt = lcUser(p) ? lcMain(p) : '';
    if (!p._np && stSel !== userSt) {
      let lp = lcProps(p, stSel);
      if (lp === null) lp = await this.autoProps(p);
      props.push(...lp);
    }
    // geänderte weitere Quelle: deren Status gilt nicht mehr (bis zur nächsten Abfrage), außer er kam gerade von Mouser
    const edLc = this.edLc || {};
    ALT_N.forEach(n => {
      if (edLc[n]) props.push(['Lifecycle ' + n, edLc[n].st], [`Lifecycle ${n} Source`, edLc[n].src]);
      else if (ALT_KEYS.some(k => nv[k + ' ' + n] !== old(k + ' ' + n)) && old('Lifecycle ' + n)) remove.push('Lifecycle ' + n, `Lifecycle ${n} Source`);
    });
    if (edLc['1'] && !p._np) {
      props.push(['Lifecycle Auto', edLc['1'].st], ['Lifecycle Auto Source', edLc['1'].src]);
      if (!lcUser(p) && !props.some(x => x[0] === 'Lifecycle')) props.push(['Lifecycle', edLc['1'].st], ['Lifecycle Source', edLc['1'].src]);
    }
    // andere Hauptquelle: ihr bisheriger Status gilt nicht mehr (bis zur nächsten Abfrage), von Hand gesetzter bleibt
    if (!edLc['1'] && !p._np && (nv.LCSC !== old('LCSC') || nv.MPN !== old('MPN'))) {
      remove.push('Lifecycle Auto', 'Lifecycle Auto Source');
      if (!lcUser(p) && !props.some(x => x[0] === 'Lifecycle')) remove.push('Lifecycle', 'Lifecycle Source');
    }
    const oldKey = Lager.key(p);
    try {
      await ActionHistory.batch(`${p.symbol} gespeichert`, async () => {
      if (props.length || remove.length) await invoke('set_symbol_props', { lib: App.lib, items: [[p.library, p.symbol]], props, remove });
      // eigenes Lager (Schlüssel folgt der LCSC-Nummer)
      const newKey = nv.LCSC || partKey(p);
      if (newKey !== oldKey) await StockMeta.rekey(oldKey, newKey);
      const q = Object.assign({}, p, { props: Object.assign({}, p.props, { LCSC: nv.LCSC }) });
      const ownIn = $('#edOwn', el).value.trim();
      const own = ownIn === '' ? -1 : Math.max(0, parseInt(ownIn, 10));
      if (own !== Lager.get(q)) await StockMeta.book(q, { abs: own, note: 'im Editor geändert' });
      const minIn = $('#edMin', el).value.trim();
      await StockMeta.set(q, { min: minIn === '' ? null : Math.max(0, parseInt(minIn, 10)), loc: $('#edLoc', el).value.trim(), note: $('#edNote', el).value.trim() });
      });
    } catch (e) { msg.warn('Das Bauteil konnte nicht gespeichert werden:\n' + e); return false; }
    delete Parts.svgCache['sym|' + partKey(p)];
    this.dirty = false;
    await this.afterChange(`${p.symbol} gespeichert`, partKey(p));
    return true;
  },

  // ------------------------------------------------------------ Anlegen, Kopieren, Umbenennen, Verschieben, Löschen
  async newLibrary() {
    const v = await formDialog({
      title: 'Neue Bibliothek', text: 'Legt symbols\\<Name>.kicad_sym und footprints\\<Name>.pretty an.', ok: 'Anlegen', ic: 'library',
      fields: [{ id: 'name', label: 'Name der Bibliothek', placeholder: 'z. B. Sensoren' },
        { id: 'n', type: 'note', label: 'Die neue Bibliothek wird danach von selbst in KiCad eingebunden. Ist KiCad geöffnet, geschieht das, sobald es geschlossen ist.' }],
      validate: v => !v.name.trim() ? 'Bitte einen Namen eingeben.' : /[\s":/\\]/.test(v.name.trim()) ? 'Bitte keine Leerzeichen und keine " : / \\ verwenden.' : this.symLibs().some(l => l.toLowerCase() === v.name.trim().toLowerCase()) ? 'Diese Bibliothek gibt es schon.' : null,
    });
    if (!v) return;
    try { await invoke('create_library', { lib: App.lib, name: v.name.trim() }); }
    catch (e) { msg.warn('Die Bibliothek konnte nicht angelegt werden:\n' + e); return; }
    this.extraLibs = [...(this.extraLibs || []), v.name.trim()];
    await this.afterChange(`Bibliothek ${v.name.trim()} angelegt`);
    await KiCadLibs.check(true);
  },

  // neues Bauteil: Vorlage (Symbolgrafik und Pins) aus einer Bibliothek, Daten optional von LCSC
  async newPart(library) {
    if (!await this.confirmLeave()) return;
    const libs = this.symLibs();
    if (!libs.length) { msg.warn('Es gibt noch keine Symbolbibliothek. Bitte zuerst eine anlegen.'); return; }
    library = libs.includes(library) ? library : libs[0];
    const tplOptions = lib => Parts.all.filter(p => p.library === lib).map(p => [partKey(p), p.symbol + (prop(p, 'Value') && prop(p, 'Value') !== p.symbol ? '  (' + prop(p, 'Value') + ')' : '')]);
    const allTpl = Parts.all.slice().sort((a, b) => collator.compare(a.library, b.library) || a._i - b._i);
    const v = await formDialog({
      title: 'Neues Bauteil', text: 'Das neue Symbol übernimmt Grafik, Pins und Footprint der Vorlage. Mit der LCSC-Nummer werden Hersteller, MPN, Beschreibung, Gehäuse und Datenblatt geholt.', ok: 'Anlegen', ic: 'plus', cols: 2,
      fields: [
        { id: 'lib', label: 'Bibliothek', type: 'select', value: library, options: libs.map(l => [l, l]) },
        { id: 'tpl', label: 'Vorlage (Symbol mit passender Grafik)', type: 'select', value: (this.cur && this.cur.library === library) ? partKey(this.cur) : (tplOptions(library)[0] || [''])[0], options: allTpl.map(p => [partKey(p), p.library + ' · ' + p.symbol]) },
        { id: 'lcsc', label: 'LCSC-Nummer (optional)', placeholder: 'z. B. C25744' },
        { id: 'name', label: 'Symbolname', placeholder: 'leer = MPN von LCSC' },
        { id: 'value', label: 'Wert (Value)', placeholder: 'leer = wie Symbolname' },
        { id: 'mpn', label: 'Herstellernummer (MPN, optional)' },
        { id: 'note', type: 'note', label: 'Preise und Lager trägt danach „Preise & Lager prüfen“ ein. Symbolgrafik und Pins bearbeitet man in KiCad im Symbol-Editor.' },
      ],
      validate: v => {
        if (!v.tpl) return 'Bitte eine Vorlage wählen.';
        if (v.lcsc.trim() && !/^C\d+$/i.test(v.lcsc.trim())) return 'Die LCSC-Nummer hat die Form C12345.';
        if (!v.name.trim() && !v.lcsc.trim()) return 'Bitte einen Symbolnamen oder eine LCSC-Nummer eingeben.';
        if (/[":/\\]/.test(v.name)) return 'Der Symbolname darf keine " : / \\ enthalten.';
        return null;
      },
    });
    if (!v) return;
    const tpl = this.find(v.tpl);
    if (!tpl) return;
    const props = [];
    let name = v.name.trim(), value = v.value.trim(), mpn = v.mpn.trim();
    const code = v.lcsc.trim().toUpperCase();
    if (code) {
      status(`LCSC ${code} wird abgefragt …`);
      try {
        const r = JSON.parse(await invoke('lcsc_lookup', { code }));
        if (!mpn) mpn = String(r.productModel || '').trim();
        if (!name) name = mpn.replace(/[":/\\]/g, '_');
        if (r.brandNameEn) props.push(['Manufacturer', String(r.brandNameEn).trim()]);
        if (r.productIntroEn || r.productDescEn) props.push(['Description', String(r.productIntroEn || r.productDescEn).trim().replace(/"/g, '\'')]);
        if (r.encapStandard) props.push(['Package', String(r.encapStandard).trim()]);
        if (r.pdfUrl) props.push(['Datasheet', String(r.pdfUrl).trim()]);
      } catch (e) {
        if (!name) { msg.warn('LCSC-Abfrage fehlgeschlagen und kein Symbolname angegeben:\n' + e); return; }
        toast('LCSC-Abfrage fehlgeschlagen – Bauteil wird ohne LCSC-Daten angelegt', true);
      }
      props.push(['LCSC', code]);
    }
    if (!name) { msg.warn('Kein Symbolname.'); return; }
    props.push(['Value', value || name]);
    if (mpn) props.push(['MPN', mpn]);
    // Daten der Vorlage, die nicht zum neuen Bauteil gehören
    const remove = ['Price LCSC (EUR, ', 'Stock (LCSC)', 'Price Mouser (EUR, ', 'Stock (Mouser)', 'Lifecycle', ...LC_PRIVATE, 'Datasheet URL'];
    if (!code) remove.push('LCSC');
    if (!mpn) remove.push('MPN');
    if (!props.some(x => x[0] === 'Manufacturer')) remove.push('Manufacturer');
    remove.push('Mouser');
    ALT_N.forEach(n => { ALT_FIELDS.forEach(k => remove.push(k + ' ' + n)); remove.push('Lifecycle ' + n, 'Datasheet URL ' + n, `Price LCSC ${n} (EUR, `, `Stock ${n} (LCSC)`, `Price Mouser ${n} (EUR, `, `Stock ${n} (Mouser)`); });
    try {
      await invoke('copy_symbol', { lib: App.lib, fromLibrary: tpl.library, symbol: tpl.symbol, toLibrary: v.lib, newName: name, props, remove, mv: false });
    } catch (e) { msg.warn('Das Bauteil konnte nicht angelegt werden:\n' + e); return; }
    if (App.page !== 'libparts') App.go('libparts');
    await this.afterChange(`Bauteil ${name} angelegt`, v.lib + ':' + name);
    this.select(this.cur, true);
  },

  async duplicate(p) {
    if (!await this.confirmLeave()) return;
    const libs = this.symLibs();
    let n = 2; while (Parts.all.some(x => x.library === p.library && x.symbol === `${p.symbol}_${n}`)) n++;
    const v = await formDialog({
      title: 'Bauteil duplizieren', text: p.library + ' · ' + p.symbol, ok: 'Duplizieren', ic: 'duplicate',
      fields: [{ id: 'name', label: 'Name der Kopie', value: `${p.symbol}_${n}` },
        { id: 'lib', label: 'Bibliothek', type: 'select', value: p.library, options: libs.map(l => [l, l]) },
        { id: 'keep', type: 'check', label: 'Bezugsquellen, Preise und Status mit übernehmen', value: false }],
      validate: v => !v.name.trim() ? 'Bitte einen Namen eingeben.' : Parts.all.some(x => x.library === v.lib && x.symbol === v.name.trim()) ? 'Diesen Namen gibt es in der Bibliothek schon.' : null,
    });
    if (!v) return;
    const remove = v.keep ? [] : ['LCSC', 'MPN', 'Mouser', 'Price LCSC (EUR, ', 'Stock (LCSC)', 'Price Mouser (EUR, ', 'Stock (Mouser)', 'Lifecycle', ...LC_PRIVATE,
      ...ALT_N.flatMap(m => ['Lifecycle ' + m, 'Datasheet URL ' + m, ...ALT_FIELDS.map(k => k + ' ' + m), `Price LCSC ${m} (EUR, `, `Stock ${m} (LCSC)`, `Price Mouser ${m} (EUR, `, `Stock ${m} (Mouser)`])];
    try { await invoke('copy_symbol', { lib: App.lib, fromLibrary: p.library, symbol: p.symbol, toLibrary: v.lib, newName: v.name.trim(), props: [], remove, mv: false }); }
    catch (e) { msg.warn('Das Bauteil konnte nicht dupliziert werden:\n' + e); return; }
    await this.afterChange(`${p.symbol} dupliziert als ${v.name.trim()}`, v.lib + ':' + v.name.trim());
    this.select(this.cur, true);
  },

  async usageWarn(list, what) {
    const m = await Usage.load().catch(() => ({}));
    const used = list.map(p => [p, (m[partKey(p)] || [])]).filter(x => x[1].length);
    if (!used.length) return true;
    const lines = used.slice(0, 8).map(([p, us]) => `• ${p.symbol}: ${us.map(u => u.project).slice(0, 3).join(', ')}${us.length > 3 ? ' …' : ''}`).join('\n') + (used.length > 8 ? '\n…' : '');
    return askHtml(paras(used.length === 1 ? 'Ein Bauteil wird in Projekten verwendet:' : `${used.length} Bauteile werden in Projekten verwendet:`)
      + `<div class="d-p mono">${esc(lines)}</div>`
      + paras(`Die Schaltpläne behalten ihre Kopie des Symbols; „Symbol aus Bibliothek aktualisieren“ in KiCad findet es nach dem ${what} aber nicht mehr unter dem alten Namen. Trotzdem fortfahren?`),
    { kind: 'warning', defaultNo: true, yes: 'Fortfahren' });
  },

  async rename(p) {
    if (!await this.confirmLeave()) return;
    const v = await formDialog({
      title: 'Bauteil umbenennen', text: p.library + ' · ' + p.symbol, ok: 'Umbenennen', ic: 'pencil',
      fields: [{ id: 'name', label: 'Neuer Symbolname', value: p.symbol }, { id: 'val', type: 'check', label: 'Wert (Value) mit umbenennen', value: prop(p, 'Value') === p.symbol }],
      validate: v => !v.name.trim() ? 'Bitte einen Namen eingeben.' : /[":/\\]/.test(v.name) ? 'Der Name darf keine " : / \\ enthalten.' : (v.name.trim() !== p.symbol && Parts.all.some(x => x.library === p.library && x.symbol === v.name.trim())) ? 'Diesen Namen gibt es in der Bibliothek schon.' : null,
    });
    if (!v || v.name.trim() === p.symbol) return;
    if (!await this.usageWarn([p], 'Umbenennen')) return;
    const name = v.name.trim();
    try {
      await ActionHistory.batch(`${p.symbol} umbenannt in ${name}`, async () => {
        await invoke('rename_symbol', { lib: App.lib, library: p.library, old: p.symbol, new: name });
        if (v.val) {
          // Wert gehört zum umbenannten Symbol: für Zurück den alten Wert merken
          const oldVal = prop(p, 'Value');
          await ActionHistory.silent(() => invoke('set_symbol_props', { lib: App.lib, items: [[p.library, name]], props: [['Value', name]] }));
          ActionHistory.push({ label: 'Wert', data: true,
            undo: () => invoke('set_symbol_props', { lib: App.lib, items: [[p.library, name]], props: [['Value', oldVal]] }),
            redo: () => invoke('set_symbol_props', { lib: App.lib, items: [[p.library, name]], props: [['Value', name]] }) });
        }
      });
    } catch (e) { msg.warn('Das Bauteil konnte nicht umbenannt werden:\n' + e); return; }
    if (!prop(p, 'LCSC')) await StockMeta.rekey(partKey(p), p.library + ':' + name);
    await this.afterChange(`${p.symbol} umbenannt in ${name}`, p.library + ':' + name);
  },

  async moveSel(list) {
    list = list || [...this.sel].map(k => this.find(k)).filter(Boolean);
    if (!list.length || !await this.confirmLeave()) return;
    const libs = this.symLibs();
    const v = await formDialog({
      title: 'In andere Bibliothek verschieben', text: list.length === 1 ? list[0].library + ' · ' + list[0].symbol : `${list.length} Bauteile`, ok: 'Verschieben', ic: 'library',
      fields: [{ id: 'lib', label: 'Zielbibliothek', type: 'select', value: libs.find(l => l !== list[0].library) || libs[0], options: libs.map(l => [l, l]) }],
    });
    if (!v) return;
    const todo = list.filter(p => p.library !== v.lib);
    if (!todo.length) return;
    if (!await this.usageWarn(todo, 'Verschieben')) return;
    const errs = [];
    for (const p of todo) {
      try {
        await invoke('copy_symbol', { lib: App.lib, fromLibrary: p.library, symbol: p.symbol, toLibrary: v.lib, newName: p.symbol, props: [], remove: [], mv: true });
        if (!prop(p, 'LCSC')) await StockMeta.rekey(partKey(p), v.lib + ':' + p.symbol);
      } catch (e) { errs.push(p.symbol + ': ' + e); }
    }
    if (errs.length) msg.warn('Nicht verschoben:\n\n' + errs.join('\n'));
    await this.afterChange(`${todo.length - errs.length} Bauteil${todo.length - errs.length === 1 ? '' : 'e'} nach ${v.lib} verschoben`, todo.length === 1 && !errs.length ? v.lib + ':' + todo[0].symbol : null);
  },

  async deleteSel(list) {
    list = list || [...this.sel].map(k => this.find(k)).filter(Boolean);
    if (!list.length) return;
    this.dirty = false;
    const names = list.slice(0, 10).map(p => '• ' + p.library + ' · ' + p.symbol).join('\n') + (list.length > 10 ? '\n…' : '');
    const m = await Usage.load().catch(() => ({}));
    const used = list.filter(p => (m[partKey(p)] || []).length);
    const usedNames = used.slice(0, 3).map(p => p.symbol).join(', ') + (used.length > 3 ? ' …' : '');
    const r = await dialog({
      kind: 'warning', title: list.length === 1 ? 'Bauteil löschen?' : `${list.length} Bauteile löschen?`,
      html: `<div class="d-p mono">${esc(names)}</div>` + paras(
        used.length === 1 ? `Achtung: Ein Bauteil wird noch in Projekten verwendet (${usedNames}). Die Schaltpläne behalten ihre Kopie des Symbols.`
          : used.length ? `Achtung: ${used.length} Bauteile werden noch in Projekten verwendet (${usedNames}). Die Schaltpläne behalten ihre Kopie des Symbols.` : '',
        'Die Symbole werden aus der Bibliothek entfernt und im Papierkorb des Library Desktop aufbewahrt (Seite „Bibliothek“ → Papierkorb → Wiederherstellen). Footprints, 3D-Modelle und Datenblätter bleiben liegen.'),
      buttons: [{ label: 'Löschen', value: true, danger: true }, { label: 'Abbrechen', value: false, primary: true }], defaultValue: false,
    });
    if (!r) return;
    let removed;
    try { removed = await invoke('delete_symbols', { lib: App.lib, items: list.map(p => [p.library, p.symbol]) }); }
    catch (e) { msg.warn('Löschen fehlgeschlagen:\n' + e); return; }
    const t = nowIso();
    removed.forEach(x => LibTrash.items.unshift({ t, library: x.library, symbol: x.symbol, block: x.block }));
    if (LibTrash.items.length > 500) LibTrash.items.length = 500;
    await LibTrash.save().catch(e => msg.warn('Der Papierkorb konnte nicht gespeichert werden:\n' + e));
    this.cur = null; this.sel.clear();
    await this.afterChange(removed.length === 1 ? `${removed[0].symbol} gelöscht (im Papierkorb)` : `${removed.length} Bauteile gelöscht (im Papierkorb)`);
  },

  async restore(i) {
    const x = LibTrash.items[i];
    if (!x) return;
    try { await invoke('restore_symbol', { lib: App.lib, library: x.library, block: x.block }); }
    catch (e) { msg.warn('Wiederherstellen fehlgeschlagen:\n' + e); return; }
    LibTrash.items.splice(i, 1);
    await LibTrash.save();
    await this.afterChange(`${x.symbol} wiederhergestellt`, x.library + ':' + x.symbol);
  },

  async dropTrash(i) {
    const x = LibTrash.items[i];
    if (!x || !await msg.ask(`„${x.symbol}“ endgültig aus dem Papierkorb entfernen?`, { danger: true, yes: 'Endgültig entfernen', defaultNo: true })) return;
    LibTrash.items.splice(i, 1);
    await LibTrash.save();
    this.renderHome();
  },

  async bulkField(list) {
    if (!list.length) return;
    const v = await formDialog({
      title: 'Feld für mehrere Bauteile setzen', text: `${list.length} Bauteile`, ok: 'Setzen', ic: 'edit',
      fields: [{ id: 'k', label: 'Feldname', placeholder: 'z. B. Manufacturer, Package, Temperature' }, { id: 'v', label: 'Wert (leer = Feld entfernen)' }],
      validate: v => !v.k.trim() ? 'Bitte einen Feldnamen eingeben.' : /"/.test(v.k) ? 'Der Feldname darf kein " enthalten.' : (!v.v.trim() && ['Reference', 'Value'].includes(v.k.trim())) ? 'Dieses Pflichtfeld kann nicht entfernt werden.' : null,
    });
    if (!v) return;
    const k = v.k.trim(), val = v.v.trim().replace(/"/g, '\'');
    try {
      const n = await invoke('set_symbol_props', { lib: App.lib, items: list.map(p => [p.library, p.symbol]), props: val || KI_REQUIRED.includes(k) ? [[k, val]] : [], remove: val || KI_REQUIRED.includes(k) ? [] : [k] });
      await this.afterChange(`Feld „${k}“ bei ${n} Bauteilen ${val ? 'gesetzt' : 'entfernt'}`);
    } catch (e) { msg.warn('Das Feld konnte nicht gesetzt werden:\n' + e); }
  },

  async startKicad() {
    const k = (App.ov && App.ov.kicads) || [];
    if (!k.length) { KiCad.offer(); return; }
    try { await invoke('start_program', { path: k[0].kicad_exe }); status('KiCad wird gestartet …'); }
    catch (e) { msg.warn('KiCad konnte nicht gestartet werden:\n' + e); }
  },

  // Einträge fürs Kontextmenü eines Bauteils: Symbol und Footprint in den Editoren von KiCad öffnen oder mit der KI ändern
  kicadItems(p) {
    const off = !KiCad.ok() || !!this.kicadBusy;
    return [
      { label: 'Symbol in KiCad bearbeiten', icon: 'kicad', disabled: off, action: () => this.openEditor('symbol', p) },
      { label: 'Footprint in KiCad bearbeiten', icon: 'kicad', disabled: off || !/^[^:]+:.+/.test(prop(p, 'Footprint').trim()), action: () => this.openEditor('footprint', p) },
      { label: 'Symbol und Footprint mit KI ändern …', icon: 'ai', action: () => AiPart.openChange(p) },
      { label: AiPart.freeSlot(p) ? 'Alternative mit KI hinzufügen …' : 'Alternative mit KI hinzufügen   (2. und 3. Quelle belegt)', icon: 'ai', disabled: p._np || !AiPart.freeSlot(p), action: () => AiPart.openAlternative(p) },
      { label: 'Bauteil mit KI prüfen …', icon: 'check', disabled: p._np, action: () => AiPart.openCheck(p) },
    ];
  },
  // kind: symbol | footprint
  async openEditor(kind, p) {
    if (!((App.ov && App.ov.kicads) || []).length) { KiCad.offer(); return; }
    if (this.kicadBusy || !await this.confirmLeave()) return;
    const fp = prop(p, 'Footprint').trim(), i = fp.indexOf(':');
    const [library, name] = kind === 'symbol' ? [p.library, p.symbol] : [fp.slice(0, i), fp.slice(i + 1)];
    const editor = kind === 'symbol' ? 'Symbol-Editor' : 'Footprint-Editor';
    this.kicadBusy = true;
    status(`${editor} von KiCad wird geöffnet …`);
    $('#statusDot').classList.add('busy');
    let r, bad;
    try { r = await invoke('open_kicad_editor', { kind, library, name }); }
    catch (e) { bad = String(e); }
    this.kicadBusy = false;
    if (!this.status.running) $('#statusDot').classList.remove('busy');
    if (bad) { status(`${editor} nicht geöffnet`); msg.warn(bad); return; }
    if (r !== 'open') {
      // KiCad liest neu angelegte Teile erst nach einem Neustart ein; ein Hinweis am Rand statt eines Fensters
      const t = `KiCad kennt „${name}“ noch nicht, bitte KiCad neu starten`;
      status(t); toast(t, true);
      return;
    }
    status(`${name} im ${editor} geöffnet, nach dem Speichern in KiCad hier mit F5 neu einlesen`);
  },

  // ================================================================== Seite: eigenes Lager
  buildStock() {
    const el = $('#page-libstock');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card parts-card">
      <div class="parts-tools">
        <div class="icon-bar">
          <button class="btn icon-btn" id="lsIn" title="Zugang buchen …"><span data-icon="plus"></span></button>
          <button class="btn icon-btn" id="lsOut" title="Entnahme buchen …"><span data-icon="up"></span></button>
          <button class="btn icon-btn" id="lsInv" title="Inventur / Bestand setzen …"><span data-icon="edit"></span></button>
          <button class="btn icon-btn" id="lsMeta" title="Lagerort und Meldebestand …"><span data-icon="archive"></span></button>
          <span class="sep"></span>
          <button class="btn icon-btn" id="lsImp" title="Import … – CSV mit Spalten Bauteil (LCSC, MPN oder Symbolname); Menge; optional Lagerort"><span data-icon="upload"></span></button>
          <button class="btn icon-btn" id="lsExp" title="Export … – Lagerliste als CSV speichern"><span data-icon="download"></span></button>
          <span class="sep"></span>
          ${this.grids.ls.barHtml()}
        </div>
        <div class="row">
          <div class="search-field"><span data-icon="search"></span><input class="field" id="lsSearch" placeholder="Bauteil, LCSC, MPN, Lagerort …" spellcheck="false"></div>
          <label class="check"><input type="checkbox" id="lsKnown"><span>nur erfasste</span></label>
          <label class="check"><input type="checkbox" id="lsLow"><span>nur unter Meldebestand</span></label>
          <span class="spacer"></span><span class="muted small" id="lsCount"></span>
        </div>
      </div>
      <div class="parts-main">
        <div class="table-wrap" id="lsWrap" tabindex="0">${this.grids.ls.tableHtml('ls-table', 'lsBody')}</div>
        <div class="part-detail ls-log"><div class="pd-sec">Buchungen</div><div id="lsLog"></div></div>
      </div>
      <div class="parts-foot" id="lsFoot"></div>
    </div>`));
    applyIcons(el);
    this.grids.ls.bind();
    $('#lsSearch').oninput = e => { this.stock.search = e.target.value.toLowerCase().trim(); this.renderStock(); };
    $('#lsKnown').onchange = e => { this.stock.onlyKnown = e.target.checked; this.renderStock(); };
    $('#lsLow').onchange = e => { this.stock.onlyLow = e.target.checked; this.renderStock(); };
    const withCur = fn => async () => {
      if (!await partsAvailable()) return;
      const p = this.stock.sel && this.find(this.stock.sel);
      if (p) fn(p); else msg.info('Bitte zuerst ein Bauteil in der Liste markieren.');
    };
    $('#lsIn').onclick = withCur(p => this.bookDialog(p, 1));
    $('#lsOut').onclick = withCur(p => this.bookDialog(p, -1));
    $('#lsInv').onclick = withCur(p => this.bookDialog(p, 0));
    $('#lsMeta').onclick = withCur(p => this.metaDialog(p));
    $('#lsImp').onclick = async () => { if (await partsAvailable()) this.importStock(); };
    $('#lsExp').onclick = async () => { if (await partsAvailable()) this.exportStock(); };
  },

  renderStock() {
    if (!$('#lsBody')) return;
    $('#lsKnown').checked = this.stock.onlyKnown;
    $('#lsLow').checked = this.stock.onlyLow;
    $('#lsSearch').value = this.stock.search;
    const words = this.stock.search.split(/\s+/).filter(Boolean);
    const list = Parts.all.filter(p => {
      if (p._np) return false;             // Fiducials, Testpunkte und Programmierports werden nicht gelagert
      const own = Lager.get(p);
      if (this.stock.onlyKnown && own < 0 && !StockMeta.get(p).loc) return false;
      if (this.stock.onlyLow && !StockMeta.low(p)) return false;
      const m = StockMeta.get(p);
      return words.every(w => (p._search + ' ' + (m.loc || '') + ' ' + (m.note || '')).toLowerCase().includes(w));
    }).sort((a, b) => collator.compare(a.library, b.library) || a._i - b._i);
    this.stockRows = this.grids.ls.render(list, (p, i, tds) => `<tr class="item${this.stock.sel === partKey(p) ? ' sel' : ''}" data-r="${i}">${tds}</tr>`,
      !Parts.all.some(p => !p._np) ? 'Keine Bauteile angelegt oder verfügbar'
        : this.stock.onlyKnown ? 'Noch keine Bestände erfasst. „nur erfasste“ ausschalten, um alle Bauteile zu sehen.' : 'Keine Bauteile gefunden');
    const allStock = Parts.all.filter(p => !p._np).length;
    $('#lsCount').textContent = !allStock ? 'keine Bauteile vorhanden' : list.length === allStock ? `${nf0.format(list.length)} Bauteile` : `${nf0.format(list.length)} von ${nf0.format(allStock)} Bauteilen`;
    eachRow($('#lsTable'), 'tr.item', tr => {
      const p = this.stockRows[+tr.dataset.r];
      tr.classList.toggle('sel', this.stock.sel === partKey(p));
      tr.onmousedown = () => { this.stock.sel = partKey(p); $$('#lsBody tr.sel').forEach(x => x.classList.remove('sel')); tr.classList.add('sel'); this.renderStockLog(); };
      tr.ondblclick = e => { if (!e.target.closest('button')) this.bookDialog(p, 0); };
      tr.oncontextmenu = e => {
        e.preventDefault(); tr.onmousedown();
        contextMenu(e.clientX, e.clientY, [
          { label: 'Zugang buchen …', icon: 'plus', action: () => this.bookDialog(p, 1) },
          { label: 'Entnahme buchen …', icon: 'up', action: () => this.bookDialog(p, -1) },
          { label: 'Inventur / Bestand setzen …', icon: 'edit', bold: true, action: () => this.bookDialog(p, 0) },
          { label: 'Lagerort und Meldebestand …', icon: 'archive', action: () => this.metaDialog(p) },
          '-',
          { label: 'Bauteil bearbeiten', icon: 'pencil', action: () => this.edit(p) },
          ...this.kicadItems(p),
          { label: 'Im Engineering Desktop zeigen', icon: 'chip', disabled: p._np, action: () => this.showInEng(p) },
          { label: 'Nicht mehr erfassen', icon: 'x', disabled: Lager.get(p) < 0, action: async () => { await StockMeta.book(p, { abs: -1, note: 'nicht mehr erfasst' }); this.renderStock(); } },
        ]);
      };
      $$('button', tr).forEach(b => b.onclick = e => { e.stopPropagation(); this.bookDialog(p, b.dataset.a === 'in' ? 1 : -1); });
    });
    const known = Parts.all.filter(p => !p._np && Lager.get(p) >= 0);
    const pieces = known.reduce((s, p) => s + Lager.get(p), 0);
    const value = known.reduce((s, p) => s + (isNaN(p._price) ? 0 : p._price * Lager.get(p)), 0);
    const low = Parts.all.filter(p => !p._np && StockMeta.low(p)).length;
    $('#lsFoot').innerHTML = `<span>${nf0.format(known.length)} Bauteile erfasst</span><span>${nf0.format(pieces)} Stück</span><span>Wert nach LCSC-Preis: <b>${esc(euro(value))}</b></span>${low ? `<span class="warn-text">${low} unter Meldebestand</span>` : ''}`;
    this.renderStockLog();
  },

  renderStockLog() {
    const box = $('#lsLog');
    if (!box) return;
    const k = this.stock.sel;
    const p = k && this.find(k);
    const entries = StockMeta.log.filter(e => !p || e.part === k || e.key === Lager.key(p)).slice(0, 150);
    box.innerHTML = (p ? `<div class="muted small" style="margin-bottom:6px">${esc(p.symbol)} · <a href="#" id="lsAll">alle Buchungen zeigen</a></div>` : '')
      + (entries.length ? `<div class="lh-log">${entries.map(e => this.logLine(e)).join('')}</div>` : '<div class="muted small">Noch keine Buchungen.</div>');
    const a = $('#lsAll');
    if (a) a.onclick = e => { e.preventDefault(); this.stock.sel = null; $$('#lsBody tr.sel').forEach(x => x.classList.remove('sel')); this.renderStockLog(); };
  },

  // dir: 1 Zugang, -1 Entnahme, 0 Inventur (Bestand setzen)
  async bookDialog(p, dir) {
    const own = Lager.get(p), m = StockMeta.get(p);
    const title = dir > 0 ? 'Zugang buchen' : dir < 0 ? 'Entnahme buchen' : 'Inventur – Bestand setzen';
    const v = await formDialog({
      title, text: `${p.symbol}${prop(p, 'LCSC') ? '  ·  ' + prop(p, 'LCSC') : ''}  ·  Bestand ${own >= 0 ? nf0.format(own) : 'nicht erfasst'}${m.loc ? '  ·  ' + m.loc : ''}`, ok: dir ? 'Buchen' : 'Speichern', kind: 'info', ic: dir > 0 ? 'plus' : dir < 0 ? 'up' : 'edit',
      fields: [{ id: 'n', label: dir ? 'Menge (Stück)' : 'Neuer Bestand (Stück, leer = nicht mehr erfassen)', type: 'number', value: dir ? '' : (own >= 0 ? String(own) : '') },
        { id: 'note', label: 'Notiz (optional)', placeholder: dir > 0 ? 'z. B. Bestellung LCSC 12/2026' : dir < 0 ? 'z. B. Projekt XY, 5 Platinen' : 'z. B. Inventur' }],
      validate: v => (v.n.trim() === '' && !dir) || /^\d+$/.test(v.n.trim()) ? (dir && !(+v.n > 0) ? 'Bitte eine Menge größer 0 eingeben.' : (dir < 0 && +v.n > Math.max(0, own) ? `Es sind nur ${Math.max(0, own)} Stück am Lager.` : null)) : 'Bitte eine ganze Zahl eingeben.',
    });
    if (!v) return;
    try {
      const n = v.n.trim() === '' ? null : parseInt(v.n, 10);
      const res = dir ? await StockMeta.book(p, { delta: dir * n, note: v.note.trim() }) : await StockMeta.book(p, { abs: n == null ? -1 : n, note: v.note.trim() || 'Inventur' });
      toast(`${p.symbol}: Bestand ${res >= 0 ? nf0.format(res) : 'nicht erfasst'}`);
    } catch (e) { msg.warn('Die Buchung konnte nicht gespeichert werden:\n' + e); return; }
    this.stock.sel = partKey(p);
    this.refreshViews();
  },

  async metaDialog(p) {
    const m = StockMeta.get(p);
    const v = await formDialog({
      title: 'Lagerort und Meldebestand', text: p.symbol, ok: 'Speichern', kind: 'info', ic: 'archive',
      fields: [{ id: 'loc', label: 'Lagerort', value: m.loc || '', placeholder: 'z. B. Schrank A, Fach 3' },
        { id: 'min', label: 'Meldebestand (Warnung, wenn der Bestand darunter fällt)', type: 'number', value: m.min > 0 ? String(m.min) : '' },
        { id: 'note', label: 'Notiz', value: m.note || '' }],
      validate: v => v.min === '' || /^\d+$/.test(v.min.trim()) ? null : 'Bitte eine ganze Zahl eingeben.',
    });
    if (!v) return;
    await StockMeta.set(p, { loc: v.loc.trim(), min: v.min.trim() === '' ? null : parseInt(v.min, 10), note: v.note.trim() });
    this.refreshViews();
  },

  refreshViews() {
    if (App.page === 'libstock') this.renderStock();
    if (App.page === 'libparts') { this.renderList(); this.renderEditor(); }
    if (App.page === 'libhome') this.renderHome();
    Parts.render();
  },

  async exportStock() {
    const f = await pickDialog('pick_save', { title: 'Lager exportieren', name: `Lager_${stamp()}.csv`, filter: 'CSV', exts: ['csv'] });
    if (!f) return;
    const q = s => /[;"\n]/.test(String(s)) ? '"' + String(s).replace(/"/g, '""') + '"' : String(s);
    const rows = [['Bibliothek', 'Symbol', 'LCSC', 'MPN', 'Hersteller', 'Lagerort', 'Meldebestand', 'Bestand', 'Notiz'].join(';')];
    Parts.all.filter(p => !p._np && (Lager.get(p) >= 0 || StockMeta.get(p).loc)).forEach(p => {
      const m = StockMeta.get(p);
      rows.push([p.library, p.symbol, prop(p, 'LCSC'), prop(p, 'MPN'), prop(p, 'Manufacturer'), m.loc || '', m.min || '', Lager.get(p) >= 0 ? Lager.get(p) : '', m.note || ''].map(q).join(';'));
    });
    try { await invoke('write_text', { path: f, text: rows.join('\n') + '\n' }); toast(`${rows.length - 1} Bauteile exportiert`); }
    catch (e) { msg.warn('Export fehlgeschlagen:\n' + e); }
  },

  // CSV: erste Spalte LCSC-Nummer, MPN oder Symbolname (bzw. Spalten mit Überschrift LCSC/MPN/Symbol), Menge, optional Lagerort
  async importStock() {
    const f = await pickDialog('pick_file', { title: 'Lagerbestand importieren (CSV)', filter: 'CSV', exts: ['csv', 'txt'] });
    if (!f) return;
    let text;
    try { text = await invoke('read_text', { path: f }); } catch (e) { msg.warn(String(e)); return; }
    const lines = text.split(/\r?\n/).filter(l => l.trim());
    if (!lines.length) return;
    const sep = (lines[0].match(/;/g) || []).length >= (lines[0].match(/,/g) || []).length ? ';' : ',';
    const split = l => { const out = []; let cur = '', qt = false; for (const c of l) { if (c === '"') qt = !qt; else if (c === sep && !qt) { out.push(cur); cur = ''; } else cur += c; } out.push(cur); return out.map(x => x.trim()); };
    let head = split(lines[0]).map(x => x.toLowerCase());
    const hasHead = head.some(x => /lcsc|mpn|symbol|bestand|menge|qty|quantity|stock/.test(x));
    const col = (...names) => head.findIndex(x => names.some(n => x.includes(n)));
    const ci = hasHead ? { lcsc: col('lcsc'), mpn: col('mpn', 'hersteller­nummer', 'part number'), sym: col('symbol'), n: col('bestand', 'menge', 'qty', 'quantity', 'stock', 'anzahl'), loc: col('lagerort', 'location', 'ort') } : { id: 0, n: 1, loc: 2 };
    const byL = new Map(), byM = new Map(), byS = new Map();
    Parts.all.forEach(p => { if (prop(p, 'LCSC')) byL.set(prop(p, 'LCSC').toUpperCase(), p); if (prop(p, 'MPN')) byM.set(prop(p, 'MPN').toUpperCase(), p); byS.set(p.symbol.toUpperCase(), p); });
    const found = [], missing = [];
    for (const l of lines.slice(hasHead ? 1 : 0)) {
      const c = split(l);
      let p = null;
      if (hasHead) p = (ci.lcsc >= 0 && byL.get((c[ci.lcsc] || '').toUpperCase())) || (ci.mpn >= 0 && byM.get((c[ci.mpn] || '').toUpperCase())) || (ci.sym >= 0 && byS.get((c[ci.sym] || '').toUpperCase())) || null;
      else { const id = (c[0] || '').toUpperCase(); p = byL.get(id) || byM.get(id) || byS.get(id) || null; }
      const n = parseInt(String(c[ci.n] || '').replace(/[^\d]/g, ''), 10);
      if (!p || isNaN(n)) { missing.push(l); continue; }
      found.push({ p, n, loc: ci.loc >= 0 ? (c[ci.loc] || '') : '' });
    }
    if (!found.length) { msg.warn(`Keine Zeile passte zu einem Bauteil der Bibliothek.\n\nErwartet: LCSC-Nummer, MPN oder Symbolname; Menge; optional Lagerort.`); return; }
    if (!await askHtml(paras(`${found.length} Bestände übernehmen (als Inventur, der bisherige Bestand wird ersetzt)?`, missing.length ? `${missing.length} Zeilen ohne passendes Bauteil werden übersprungen:` : '')
      + (missing.length ? `<div class="d-p mono">${esc(missing.slice(0, 6).join('\n') + (missing.length > 6 ? '\n…' : ''))}</div>` : ''), { yes: 'Übernehmen' })) return;
    for (const x of found) {
      await StockMeta.book(x.p, { abs: x.n, note: 'Import ' + P.name(f) });
      if (x.loc) await StockMeta.set(x.p, { loc: x.loc });
    }
    this.stock.onlyKnown = true;
    this.refreshViews();
    toast(`${found.length} Bestände importiert`);
  },

  // ================================================================== Seite: Bauteilstatus
  buildStatus() {
    const el = $('#page-libstatus');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card parts-card">
      <div class="parts-tools">
        <div class="icon-bar">
          <button class="btn primary" id="stQuery"><span data-icon="refresh"></span>Markierte abfragen</button>
          <button class="btn danger" id="stStop" hidden><span data-icon="stop"></span>Abfrage abbrechen</button>
          <span class="sep"></span>
          <button class="btn icon-btn" id="stQueryAll" title="Alle angezeigten abfragen"><span data-icon="layers"></span></button>
          <button class="btn icon-btn" id="stApply" title="Ergebnisse übernehmen (abweichende Abfrageergebnisse eintragen)" disabled><span data-icon="check"></span></button>
          <button class="btn icon-btn" id="stSet" title="Status der markierten Bauteile von Hand setzen …"><span data-icon="edit"></span></button>
          <span class="sep"></span>
          ${this.grids.st.barHtml()}
        </div>
        <div class="row">
          <div class="search-field"><span data-icon="search"></span><input class="field" id="stSearch" placeholder="Suchen …" spellcheck="false"></div>
          <span class="spacer"></span><span class="muted small" id="stCount"></span>
        </div>
        <div class="row ls-chips" id="lsChips"></div>
      </div>
      <div class="table-wrap" id="stWrap" tabindex="0">${this.grids.st.tableHtml('st-table', 'stBody')}</div>
      <div class="parts-foot" id="stFoot"><span>Der Status kommt sonst aus „Preise & Lager prüfen“. Von Hand gesetzte Werte (Quelle „Benutzer“) überschreibt nur das Übernehmen hier, nie die automatische Prüfung.</span></div>
    </div>`));
    applyIcons(el);
    this.grids.st.bind();
    $('#stSearch').oninput = e => { this.status.search = e.target.value.toLowerCase().trim(); this.renderStatus(); };
    $('#stQuery').onclick = async () => { if (!await partsAvailable()) return; const l = [...this.status.sel].map(k => this.find(k)).filter(Boolean); l.length ? this.queryStatus(l) : msg.info('Bitte zuerst Bauteile markieren (Strg-/Umschalt-Klick für mehrere).'); };
    $('#stQueryAll').onclick = async () => {
      if (!await partsAvailable()) return;
      const l = this.statusRows || [];
      if (l.length > 30 && !await msg.ask(`${l.length} Bauteile abfragen? Das dauert etwa ${Math.ceil(l.length * 2.5 / 60)} Minuten.`)) return;
      this.queryStatus(l);
    };
    $('#stStop').onclick = () => this.cancelQuery();
    $('#stApply').onclick = () => this.applyAll();
    $('#stSet').onclick = () => {
      const l = [...this.status.sel].map(k => this.find(k)).filter(Boolean);
      if (!l.length) { msg.info('Bitte zuerst Bauteile markieren.'); return; }
      const r = $('#stSet').getBoundingClientRect();
      contextMenu(r.left, r.bottom + 4, [...LC_ORDER.map(s => ({ label: LIFECYCLE[s].label + ' – ' + LIFECYCLE[s].text, icon: LIFECYCLE[s].ic, action: () => this.setStatus(l, s) })), '-', { label: 'Zurück auf automatisch', icon: 'auto', action: () => this.setStatus(l, '') }]);
    };
    $('#stWrap').addEventListener('keydown', e => { if (e.ctrlKey && e.key.toLowerCase() === 'a') { e.preventDefault(); this.status.sel = new Set((this.statusRows || []).map(partKey)); this.renderStatus(); } });
  },

  renderStatus() {
    if (!$('#stBody')) return;
    const cnt = { all: Parts.all.length, none: 0, bad: 0, user: 0, res: Object.keys(this.status.results).length };
    LC_ORDER.forEach(s => { cnt[s] = 0; });
    Parts.all.forEach(p => { const s = lcOf(p); if (s) cnt[s]++; else cnt.none++; if (['NRND', 'EOL', 'Gesperrt'].includes(s)) cnt.bad++; if (lcUser(p)) cnt.user++; });
    const chips = [['', 'Alle', cnt.all], ...LC_ORDER.map(s => [s, LIFECYCLE[s].label, cnt[s]]), ['none', 'unbekannt', cnt.none], ['bad', 'NRND / EOL / Gesperrt', cnt.bad], ['user', 'von Hand gesetzt', cnt.user], ['diff', 'Abfrage weicht ab', this.diffList().length]];
    $('#lsChips').innerHTML = chips.map(([k, l, n]) => `<button class="chip${this.status.filter === k ? ' on' : ''}" data-f="${esc(k)}">${LIFECYCLE[k] ? lcIcon(k) : ''}<span>${esc(l)}</span><b>${n}</b></button>`).join('');
    $$('#lsChips .chip').forEach(c => c.onclick = () => { this.status.filter = c.dataset.f; this.renderStatus(); });
    const words = this.status.search.split(/\s+/).filter(Boolean);
    const f = this.status.filter;
    const diff = new Set(this.diffList().map(partKey));
    const list = Parts.all.filter(p => {
      const s = lcOf(p);
      if (f === 'none' && s) return false;
      if (f === 'bad' && !['NRND', 'EOL', 'Gesperrt'].includes(s)) return false;
      if (f === 'user' && !lcUser(p)) return false;
      if (f === 'diff' && !diff.has(partKey(p))) return false;
      if (LIFECYCLE[f] && s !== f) return false;
      return words.every(w => p._search.includes(w));
    }).sort((a, b) => collator.compare(a.library, b.library) || a._i - b._i);
    this.statusRows = this.grids.st.render(list, (p, i, tds) => `<tr class="item${this.status.sel.has(partKey(p)) ? ' sel' : ''}${p._np ? ' np' : ''}" data-r="${i}">${tds}</tr>`, 'Keine Bauteile');
    $('#stCount').textContent = list.length === Parts.all.length ? `${nf0.format(list.length)} Bauteile` : `${nf0.format(list.length)} von ${nf0.format(Parts.all.length)} Bauteilen`;
    eachRow($('#stTable'), 'tr.item', tr => {
      const p = this.statusRows[+tr.dataset.r];
      tr.classList.toggle('sel', this.status.sel.has(partKey(p)));
      tr.onmousedown = e => {
        const k = partKey(p);
        if (e.button === 2 && this.status.sel.has(k)) return;
        if (e.ctrlKey) { if (this.status.sel.has(k)) this.status.sel.delete(k); else this.status.sel.add(k); this.status.anchor = k; }
        else if (e.shiftKey && this.status.anchor) {
          const a = this.statusRows.findIndex(x => partKey(x) === this.status.anchor), b = this.statusRows.indexOf(p);
          if (a >= 0) this.status.sel = new Set(this.statusRows.slice(Math.min(a, b), Math.max(a, b) + 1).map(partKey));
        } else { this.status.sel = new Set([k]); this.status.anchor = k; }
        $$('#stBody tr.item').forEach(x => x.classList.toggle('sel', this.status.sel.has(partKey(this.statusRows[+x.dataset.r]))));
      };
      tr.ondblclick = () => this.edit(p);
      tr.oncontextmenu = e => {
        e.preventDefault();
        const l = [...this.status.sel].map(k => this.find(k)).filter(Boolean);
        const r = this.status.results[partKey(p)];
        const hasRes = q => { const x = this.status.results[partKey(q)]; return !!x && !q._np && (!!x.status || Object.values(x.alt || {}).some(y => y && y.status)); };
        // mehrere markiert: die Ergebnisse aller markierten Bauteile übernehmen, nicht nur das angeklickte
        const withRes = l.filter(hasRes);
        contextMenu(e.clientX, e.clientY, [
          this.status.running ? { label: 'Abfrage abbrechen', icon: 'stop', bold: true, action: () => this.cancelQuery() } :
          { label: l.length > 1 ? `${l.length} Bauteile abfragen` : 'Jetzt abfragen', icon: 'refresh', bold: true, disabled: Tools.querying(), action: () => this.queryStatus(l) },
          l.length > 1
            ? { label: `Ergebnisse übernehmen (${withRes.length} von ${l.length} Bauteilen)`, icon: 'check', disabled: !withRes.length, action: () => this.applyAll(withRes) }
            : { label: r && r.status ? `Ergebnis übernehmen (${lcLabel(r.status)})` : 'Ergebnis übernehmen', icon: 'check', disabled: !hasRes(p), action: () => this.applyQueried(p, r) },
          '-', { header: 'Von Hand setzen' },
          ...LC_ORDER.map(s => ({ label: LIFECYCLE[s].label, icon: LIFECYCLE[s].ic, action: () => this.setStatus(l, s) })),
          { label: 'Zurück auf automatisch', icon: 'auto', action: () => this.setStatus(l, '') },
          '-', { label: 'Bauteil bearbeiten', icon: 'pencil', action: () => this.edit(p) },
          ...this.kicadItems(p),
          { label: 'Im Engineering Desktop zeigen', icon: 'chip', disabled: p._np, action: () => this.showInEng(p) },
        ]);
      };
    });
    $('#stApply').disabled = !this.diffList().length || this.status.running;
    $('#stQuery').disabled = $('#stQueryAll').disabled = this.status.running;
    $('#stStop').hidden = !this.status.running;
    $('#stQuery').hidden = this.status.running;
    this.syncQueryLock();
  },

  // Abfrageergebnisse, die vom eingetragenen Status abweichen
  diffList() {
    return Parts.all.filter(p => {
      const r = this.status.results[partKey(p)];
      if (p._np || !r) return false;
      if (r.status && r.status !== lcMain(p)) return true;
      return Object.entries(r.alt || {}).some(([n, x]) => x && x.status && x.status !== lcNorm(prop(p, 'Lifecycle ' + n)));
    });
  },

  resultHtml(r, cur) {
    if (!r) return '';
    if (r.error && !r.lcsc && !r.mouser) return `<span class="warn-text small">${esc(r.error)}</span>`;
    const part = (name, x) => {
      if (!x) return '';
      if (x.error) return `<span class="st-src"><b>${name}</b> <span class="warn-text">${esc(x.error)}</span></span>`;
      return `<span class="st-src">${lcIcon(x.status)}<b>${name}</b> ${esc(lcLabel(x.status))}${x.stock >= 0 ? ` <span class="muted">· Lager ${nf0.format(x.stock)}</span>` : ''}${x.raw ? ` <span class="muted">(${esc(x.raw)})</span>` : ''}</span>`;
    };
    const sug = r.status ? `<span class="st-sug${cur !== undefined && r.status !== cur ? ' diff' : ''}">→ ${esc(lcLabel(r.status))}</span>` : '';
    const alt = Object.entries(r.alt || {}).filter(([, x]) => x && (x.status || x.error)).map(([n, x]) => `<span class="st-src"><b>${esc(altLabel(+n))}</b> ${x.status ? lcIcon(x.status) + esc(lcLabel(x.status)) : `<span class="warn-text">${esc(x.error || '')}</span>`}</span>`).join('');
    return `<span class="st-r">${part('LCSC', r.lcsc)}${part('Mouser', r.mouser)}${alt}${r.note ? `<span class="muted small">${esc(r.note)}</span>` : ''}${sug}</span>`;
  },

  // eine Quelle abfragen ({ lcsc, mpn, man, mouser }); Ergebnis: der kritischste Status aus LCSC und Mouser. Liefert ein
  // Lieferant diesmal keinen Status, gilt sein zuletzt eingetragener weiter (old = { st, src }, wie in Check_Prices.ps1)
  async queryOneSource(s, old) {
    const { lcsc, mpn, mouser } = s;
    if (!lcsc && !mpn && !mouser) return { error: 'keine LCSC-Nummer und keine MPN' };
    let j;
    try { j = JSON.parse(await invoke('query_part_status', { lcsc, mpn, manufacturer: s.man, mouser })); }
    catch (e) { return { error: String(e) }; }
    const r = { lcsc: j.lcsc, mouser: j.mouser, status: '', from: '' };
    const cands = [['LCSC', j.lcsc], ['Mouser', j.mouser]].filter(([, x]) => x && x.status && !x.error);
    cands.forEach(([n, x]) => {
      if (!r.status || LIFECYCLE[x.status].rank > LIFECYCLE[r.status].rank) { r.status = x.status; r.from = n; }
      else if (x.status === r.status) r.from = r.from ? r.from + ' + ' + n : n;
    });
    if (old && old.st && r.status && LIFECYCLE[old.st].rank > LIFECYCLE[r.status].rank) {
      const n = [['Mouser', j.mouser], ['LCSC', j.lcsc]].filter(([k, x]) => old.src.includes(k) && !(x && x.status && !x.error)).map(([k]) => k)[0];
      if (n) { r.status = old.st; r.from = n; }
    }
    if ((mpn || mouser) && !j.mouser) r.note = 'Mouser nicht abgefragt (kein API-Key)';
    return r;
  },
  mainSource(p) { return { lcsc: prop(p, 'LCSC'), mpn: prop(p, 'MPN'), man: prop(p, 'Manufacturer'), mouser: prop(p, 'Mouser') }; },
  // zuletzt automatisch ermittelter Status der Hauptquelle mit Herkunft
  lcAuto(p) {
    if (prop(p, 'Lifecycle Auto')) return { st: lcNorm(prop(p, 'Lifecycle Auto')), src: prop(p, 'Lifecycle Auto Source') };
    return lcUser(p) ? null : { st: lcNorm(prop(p, 'Lifecycle')), src: prop(p, 'Lifecycle Source') };
  },
  // Bauteil abfragen: Hauptquelle und die eingetragenen weiteren Quellen (r.alt[n]). stopped: nach dem Abbrechen keine weiteren Quellen
  async queryOne(p, stopped = () => false) {
    const r = await this.queryOneSource(this.mainSource(p), this.lcAuto(p));
    r.alt = {};
    for (const a of altSources(p)) {
      if (!a.lcsc && !a.mpn && !a.mouser) continue;
      if (stopped()) break;
      r.alt[a.n] = await this.queryOneSource(a, { st: lcNorm(prop(p, 'Lifecycle ' + a.n)), src: prop(p, `Lifecycle ${a.n} Source`) });
    }
    return r;
  },

  // Solange im Engineering Desktop „Preise & Lager prüfen“ läuft, sind die Abfragen bei LCSC / Mouser hier ausgegraut
  // (beide würden sich das Abfragelimit der Lieferanten teilen). done: Knopf, dessen eigene Abfrage gerade fertig ist
  syncQueryLock(done) {
    if (done) done.disabled = false;
    const lock = Tools.querying();
    $$('#lpEd [data-act="query"], #lpEd [data-act="lcsc"], #lpEd [data-act="mouser"], #lpEd [data-a="status"], #stQuery, #stQueryAll').forEach(b => {
      if (lock) { b.disabled = true; b.dataset.lock = '1'; }
      else if (b.dataset.lock) { b.disabled = b.id.startsWith('st') && !!this.status.running; delete b.dataset.lock; }
    });
    const out = $('#edQuery');
    if (out && lock && !out.textContent) { out.textContent = 'Gesperrt, solange „Preise & Lager prüfen“ läuft'; out.dataset.lock = '1'; }
    else if (out && !lock && out.dataset.lock) { out.textContent = ''; delete out.dataset.lock; }
  },

  // laufende Abfrage sofort abbrechen: Ergebnisse der fertigen Bauteile bleiben, das gerade abgefragte wird verworfen
  cancelQuery() {
    if (!this.status.running || this.status.stop) return;
    this.status.stop = true;
    invoke('cancel_part_status').catch(() => {}).then(this.status.cancel);     // beendet auch das Warten auf das Limit von Mouser
  },

  // Bauteile im Reiter Bauteilstatus oben in der Tabelle zeigen und abfragen. Suche, Filter und eingeklappte
  // Bibliotheken würden sie verdecken und werden deshalb zurückgesetzt
  async jumpToStatus(list) {
    if (!list.length) return;
    const st = this.status;
    st.sel = new Set(list.map(partKey)); st.anchor = partKey(list[0]);
    st.search = ''; st.filter = '';
    list.forEach(p => this.grids.st.collapsed.delete(p.library));
    if (App.page !== 'libstatus') await App.go('libstatus');
    if (App.page !== 'libstatus') return;
    list = list.map(p => this.find(partKey(p))).filter(Boolean);     // beim Öffnen des Reiters neu eingelesen
    $('#stSearch').value = '';
    this.renderStatus();
    this.queryStatus(list);
    const first = this.statusRows.findIndex(p => st.sel.has(partKey(p)));
    const tr = rowAt($('#stTable'), first);
    if (tr) scrollRowTop($('#stWrap'), tr);
    $('#stWrap').focus({ preventScroll: true });
  },

  async queryStatus(list) {
    if (this.status.running) return;
    if (Tools.querying()) { msg.info('Es läuft bereits: ' + Tools.runTitle); return; }
    list = list.filter(p => p && !p._np);
    if (!list.length) return;
    if (App.page !== 'libstatus') App.go('libstatus');
    this.status.running = true; this.status.stop = false;
    let stopped = false;
    const cancelled = new Promise(ok => { this.status.cancel = () => { stopped = true; ok(null); }; });
    this.renderStatus();
    let i = 0, n = 0;
    for (const p of list) {
      if (this.status.stop) break;
      i++;
      status(`Bauteilstatus wird abgefragt … ${i} / ${list.length}: ${p.symbol}`);
      $('#statusDot').classList.add('busy');
      const r = await Promise.race([this.queryOne(p, () => stopped), cancelled]);
      if (!r || this.status.stop) break;
      this.status.results[partKey(p)] = r;
      n++;
      if (App.page === 'libstatus') this.renderStatus();
      // das Limit von Mouser (30 Abfragen pro Minute) hält das Backend ein (mouser_slot in libedit.rs)
      if (i < list.length) await Promise.race([new Promise(ok => setTimeout(ok, 250)), cancelled]);
    }
    this.status.running = false;
    $('#statusDot').classList.remove('busy');
    const d = this.diffList().length;
    status(`${n} Bauteile abgefragt${this.status.stop ? ' (abgebrochen)' : ''}${d ? ` – bei ${d} weicht der Status ab` : ''}`);
    this.renderStatus();
  },

  // Felder aus einem Abfrageergebnis. main = false: von Hand gesetzten Status der Hauptquelle behalten
  // (der abgefragte Wert landet dann nur in „Lifecycle Auto“)
  resultProps(p, r, main = true) {
    const props = [];
    if (r && r.status) {
      const src = `${r.from} (${todayStr()})`;
      props.push(['Lifecycle Auto', r.status], ['Lifecycle Auto Source', src]);
      if (main || !lcUser(p)) props.push(['Lifecycle', r.status], ['Lifecycle Source', src]);
    }
    Object.entries((r && r.alt) || {}).forEach(([n, x]) => { if (x && x.status) props.push(['Lifecycle ' + n, x.status], [`Lifecycle ${n} Source`, `${x.from} (${todayStr()})`]); });
    return props;
  },

  async applyQueried(p, r) {
    if (!r || p._np) return;
    const props = this.resultProps(p, r, true);
    if (!props.length) return;
    try {
      await invoke('set_symbol_props', { lib: App.lib, items: [[p.library, p.symbol]], props });
    } catch (e) { msg.warn('Der Status konnte nicht gespeichert werden:\n' + e); return; }
    await this.afterChange(`${p.symbol}: Status ${lcLabel(r.status || lcMain(p))}${r.from ? ' (' + r.from + ')' : ''}`, App.page === 'libparts' ? partKey(p) : null);
  },

  // abweichende Abfrageergebnisse übernehmen: alle (Knopf) oder die markierten Bauteile (Rechtsklick)
  async applyAll(only) {
    const list = only ? only.filter(p => !p._np && this.status.results[partKey(p)]) : this.diffList();
    if (!list.length) return;
    const user = list.filter(p => lcUser(p) && this.status.results[partKey(p)].status && this.status.results[partKey(p)].status !== lcMain(p));
    if (only && list.length === 1) { await this.applyQueried(list[0], this.status.results[partKey(list[0])]); return; }
    let skipUser = false;
    if (user.length) {
      const r = await dialog({ kind: 'question', title: 'Ergebnisse übernehmen', text: `${list.length} Bauteile bekommen den abgefragten Status.\n\n${user.length} davon haben einen von Hand gesetzten Status (${user.slice(0, 4).map(p => p.symbol).join(', ')}${user.length > 4 ? ' …' : ''}). Diese auch überschreiben?`,
        buttons: [{ label: 'Alle übernehmen', value: 'all' }, { label: 'Von Hand gesetzte behalten', value: 'skip', primary: true }, { label: 'Abbrechen', value: null }] });
      if (!r) return;
      skipUser = r === 'skip';
    }
    let n = 0;
    try {
      await ActionHistory.batch(`Abfrageergebnisse übernommen (${list.length} Bauteile)`, async () => {
        for (const p of list) {
          const props = this.resultProps(p, this.status.results[partKey(p)], !skipUser);
          if (!props.length) continue;
          await invoke('set_symbol_props', { lib: App.lib, items: [[p.library, p.symbol]], props });
          n++;
        }
      });
    } catch (e) { msg.warn('Der Status konnte nicht gespeichert werden:\n' + e); }
    await this.afterChange(`Status bei ${n} Bauteilen übernommen`);
  },

  // „Zurück auf automatisch“ ohne gemerkten Status: jetzt bei LCSC / Mouser abfragen
  async autoProps(p) {
    status(`${p.symbol}: letzter bekannter Status wird abgefragt …`);
    const r = await this.queryOneSource(this.mainSource(p), this.lcAuto(p));
    if (r.status) {
      const src = `${r.from} (${todayStr()})`;
      return [['Lifecycle', r.status], ['Lifecycle Source', src], ['Lifecycle Auto', r.status], ['Lifecycle Auto Source', src]];
    }
    return [['Lifecycle', ''], ['Lifecycle Source', '']];
  },

  async setStatus(list, st) {
    const all = list.filter(Boolean);
    list = all.filter(p => !p._np);
    if (all.length > list.length) toast('Fiducials, Testpunkte und Programmierports haben immer den Status Mass Production');
    if (!list.length) return;
    let n = 0;
    try {
      // gleiche Felder in einem Rutsch schreiben
      const groups = new Map();
      for (const p of list) {
        let props = lcProps(p, st);
        if (props === null) props = await this.autoProps(p);
        if (!props.length) continue;
        const k = JSON.stringify(props);
        if (!groups.has(k)) groups.set(k, { props, items: [] });
        groups.get(k).items.push([p.library, p.symbol]);
        n++;
      }
      await ActionHistory.batch(`Bauteilstatus von ${list.length === 1 ? list[0].symbol : list.length + ' Bauteilen'}`, async () => {
        for (const g of groups.values()) await invoke('set_symbol_props', { lib: App.lib, items: g.items, props: g.props });
      });
    } catch (e) { msg.warn('Der Status konnte nicht gespeichert werden:\n' + e); return; }
    await this.afterChange(`${list.length === 1 ? list[0].symbol : list.length + ' Bauteile'}: Status ${st ? LIFECYCLE[st].label : 'automatisch (letzter bekannter Status)'}`, list.length === 1 && App.page === 'libparts' ? partKey(list[0]) : null);
  },

  // Editor: Status je Quelle (Hauptquelle, 2./3. Quelle) und für welches Bauteil der wirksame Status gilt
  lcSourcesHtml(p) {
    if (p._np) return '';
    const i = lcInfo(p);
    const row = (label, st, src, on) => `<div class="ed-lcs-r${on ? ' on' : ''}">${lcIcon(st, src)}<span class="ed-lcs-l">${esc(label)}</span><b>${esc(lcLabel(st))}</b><span class="muted small">${esc(src || '')}</span>${on ? '<span class="ed-lcs-tag">wirksam</span>' : ''}</div>`;
    const main = [prop(p, 'Manufacturer'), prop(p, 'MPN')].filter(Boolean).join(' ') || prop(p, 'LCSC');
    const rows = [row('Hauptquelle' + (main ? ': ' + main : ''), lcMain(p), prop(p, 'Lifecycle Source'), i.n === 1)];
    altSources(p).forEach(a => rows.push(row(`${altLabel(a.n)}: ${lcAltPart(p, a.n)}`, lcNorm(prop(p, 'Lifecycle ' + a.n)), prop(p, `Lifecycle ${a.n} Source`), i.n === a.n)));
    if (lcUser(p) && prop(p, 'Lifecycle Auto')) rows.push(`<div class="muted small">Zuletzt automatisch ermittelt: ${esc(lcLabel(lcNorm(prop(p, 'Lifecycle Auto'))))} (${esc(prop(p, 'Lifecycle Auto Source'))}) – „automatisch“ stellt ihn wieder her.</div>`);
    return `<div class="ed-f wide"><span>Status je Quelle${i.n > 1 ? ' – die ' + esc(altLabel(i.n)) + ' hat den besseren Status, er gilt für das Bauteil' : ''}</span><div class="ed-lcs">${rows.join('')}</div></div>`;
  },

  // ================================================================== Seite: Bibliothek prüfen
  buildCheck() {
    const el = $('#page-libcheck');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card parts-card">
      <div class="parts-tools">
        <div class="icon-bar">
          <button class="btn primary" id="lcRun"><span data-icon="check"></span>Prüfung starten</button>
          <span class="sep"></span>
          ${this.grids.lc.barHtml()}
        </div>
        <div class="row">
          <label class="check"><input type="checkbox" id="lcUnused"><span>auch Bauteile melden, die in keinem Projekt verwendet werden</span></label>
          <span class="spacer"></span><span class="muted small" id="lcInfo"></span>
        </div>
        <div class="row ls-chips" id="lcChips"></div>
      </div>
      <div class="table-wrap">${this.grids.lc.tableHtml('lc-table', 'lcBody')}</div>
    </div>`));
    applyIcons(el);
    this.grids.lc.bind();
    $('#lcRun').onclick = () => this.runCheck();
    $('#lcUnused').onchange = () => { if (this.check.issues) this.runCheck(); };
  },

  async runCheck() {
    if (!App.lib || !await partsAvailable()) return;
    $('#lcRun').disabled = true;
    $('#lcInfo').textContent = 'wird geprüft …';
    try {
      this.libFiles = await invoke('library_files', { lib: App.lib });
      const usage = await Usage.load().catch(() => ({}));
      this.check.issues = this.computeIssues(this.libFiles, usage, $('#lcUnused').checked);
      this.check.time = Date.now();
    } catch (e) { msg.warn('Die Prüfung ist fehlgeschlagen:\n' + e); }
    finally { $('#lcRun').disabled = false; }
    this.renderCheck();
  },

  computeIssues(files, usage, unused) {
    const out = [];
    const add = (p, sev, cat, text) => out.push({ key: partKey(p), sev, cat, text });
    const fps = new Set(files.footprints.map(x => x.toLowerCase()));
    const ownFpLibs = new Set(files.footprints.map(x => x.split(':')[0].toLowerCase()));
    const models = new Set(files.models.map(x => x.replace(/\\/g, '/').toLowerCase()));
    const sheets = new Set(files.datasheets.map(x => x.replace(/\\/g, '/').toLowerCase()));
    const lcscSeen = new Map(), mpnSeen = new Map();
    Parts.all.forEach(p => {
      const fp = prop(p, 'Footprint').trim();
      const ref = prop(p, 'Reference');
      const virtualRef = /^#/.test(ref);
      if (!virtualRef && !/^[A-Za-z]+[\d?*]*$/.test(ref.trim())) add(p, 'err', 'Referenz', ref.trim() ? `„${ref}“ ist kein gültiger Referenz-Präfix` : 'Kein Referenz-Präfix eingetragen');
      if (!fp) { if (!virtualRef) add(p, 'warn', 'Footprint', 'Kein Footprint eingetragen'); }
      else {
        const lib = fp.split(':')[0].toLowerCase();
        if (!fp.includes(':')) add(p, 'err', 'Footprint', `„${fp}“ hat keine Bibliotheksangabe (Bibliothek:Name)`);
        else if (ownFpLibs.has(lib) && !fps.has(fp.toLowerCase())) add(p, 'err', 'Footprint', `„${fp}“ fehlt in footprints\\${fp.split(':')[0]}.pretty`);
        else if (!ownFpLibs.has(lib)) add(p, 'info', 'Footprint', `„${fp}“ stammt aus einer fremden Bibliothek`);
        else {
          const ms = files.fp_models[Object.keys(files.fp_models).find(k => k.toLowerCase() === fp.toLowerCase())] || [];
          if (!ms.length) add(p, 'info', '3D-Modell', `Footprint „${fp}“ hat kein 3D-Modell`);
          ms.forEach(m => {
            const r = m.replace(/^\$\{KICAD_LIBRARY\}\//i, '').replace(/\\/g, '/').toLowerCase();
            if (m.startsWith('${KICAD_LIBRARY}') && !models.has(r) && !models.has(r.replace(/\.wrl$/, '.step')) && !models.has(r.replace(/\.step$/, '.wrl'))) add(p, 'warn', '3D-Modell', `3D-Modell fehlt: ${m}`);
          });
        }
      }
      if (p._np) return;                   // Fiducials, Testpunkte und Programmierports: nur Footprint und 3D-Modell prüfen
      const ds = prop(p, 'Datasheet').trim();
      if (!ds || ds === '~') add(p, 'warn', 'Datenblatt', 'Kein Datenblatt eingetragen');
      else if (ds.startsWith('${KICAD_LIBRARY}')) {
        const r = ds.replace(/^\$\{KICAD_LIBRARY\}\//i, '').replace(/\\/g, '/').toLowerCase();
        if (!sheets.has(r)) add(p, 'err', 'Datenblatt', `Datei fehlt: ${ds}`);
      }
      const lcsc = prop(p, 'LCSC').toUpperCase(), mpn = prop(p, 'MPN'), mouser = prop(p, 'Mouser');
      if (!lcsc && !mpn && !mouser) add(p, 'warn', 'Bezugsquelle', 'Keine LCSC-Nummer, keine MPN, keine Mouser-Nummer');
      else {
        if (!prop(p, 'Manufacturer')) add(p, 'info', 'Bezugsquelle', 'Hersteller fehlt');
        if (!mpn) add(p, 'info', 'Bezugsquelle', 'Herstellernummer (MPN) fehlt – Mouser kann nicht abgefragt werden');
        if (lcsc && !/^C\d+$/.test(lcsc)) add(p, 'err', 'Bezugsquelle', `Ungültige LCSC-Nummer „${lcsc}“`);
      }
      if (lcsc) { if (!lcscSeen.has(lcsc)) lcscSeen.set(lcsc, []); lcscSeen.get(lcsc).push(p); }
      if (mpn) { const k = mpn.toUpperCase(); if (!mpnSeen.has(k)) mpnSeen.set(k, []); mpnSeen.get(k).push(p); }
      if (!partDesc(p)) add(p, 'info', 'Daten', 'Keine Beschreibung');
      const st = lcOf(p);
      const us = usage[partKey(p)] || [];
      if (!st && (lcsc || mpn)) add(p, 'info', 'Status', 'Bauteilstatus unbekannt – „Status abfragen“ oder „Preise & Lager prüfen“ ausführen');
      if (['EOL', 'Gesperrt'].includes(st)) add(p, us.length ? 'err' : 'warn', 'Status', `${LIFECYCLE[st].label}${us.length ? ` und verwendet in ${us.map(u => u.project).slice(0, 3).join(', ')}${us.length > 3 ? ' …' : ''}` : ''}${p._alt.length ? '' : ' – keine 2. Quelle eingetragen'}`);
      else if (st === 'NRND') add(p, 'warn', 'Status', `NRND${us.length ? ` und verwendet in ${us.length} Projekt${us.length === 1 ? '' : 'en'}` : ''}`);
      const best = Math.max(-1, ...distStocks(p).filter(v => v >= 0));
      if (best === 0 && !p._alt.length) add(p, 'warn', 'Lager', 'Bei keinem Lieferanten lieferbar und keine 2. Quelle');
      if (StockMeta.low(p)) add(p, 'warn', 'Lager', `Eigenes Lager ${Lager.get(p)} unter Meldebestand ${StockMeta.get(p).min}`);
      if (unused && !us.length) add(p, 'info', 'Verwendung', 'In keinem Projekt verwendet');
    });
    lcscSeen.forEach((ps, k) => { if (ps.length > 1) ps.forEach(p => add(p, 'warn', 'Doppelt', `LCSC ${k} auch bei ${ps.filter(x => x !== p).map(x => x.symbol).join(', ')}`)); });
    mpnSeen.forEach((ps, k) => { if (ps.length > 1) ps.forEach(p => add(p, 'info', 'Doppelt', `MPN ${k} auch bei ${ps.filter(x => x !== p).map(x => x.symbol).join(', ')}`)); });
    const rank = { err: 0, warn: 1, info: 2 };
    return out.sort((a, b) => rank[a.sev] - rank[b.sev] || collator.compare(a.cat, b.cat) || collator.compare(a.key, b.key));
  },

  renderCheck() {
    if (!$('#lcBody')) return;
    const all = this.check.issues;
    if (!all) {
      $('#lcChips').innerHTML = '';
      $('#lcInfo').textContent = '';
      this.grids.lc.render([], () => '', '„Prüfung starten“ sucht fehlende Footprints, 3D-Modelle und Datenblätter, fehlende Bezugsquellen, doppelte Nummern, abgekündigte Bauteile in Projekten und knappe Lagerbestände.');
      return;
    }
    const n = s => all.filter(x => x.sev === s).length;
    const cats = [...new Set(all.map(x => x.cat))];
    $('#lcInfo').textContent = `${Parts.all.length} Bauteile geprüft · ${fmtDate(this.check.time)}`;
    const chips = [['', 'Alle', all.length], ['err', 'Fehler', n('err')], ['warn', 'Warnungen', n('warn')], ['info', 'Hinweise', n('info')], ...cats.map(c => ['cat:' + c, c, all.filter(x => x.cat === c).length])];
    $('#lcChips').innerHTML = chips.map(([k, l, c]) => `<button class="chip${this.check.sev === k ? ' on' : ''}${k === 'err' && c ? ' err' : ''}" data-f="${esc(k)}"><span>${esc(l)}</span><b>${c}</b></button>`).join('');
    $$('#lcChips .chip').forEach(c => c.onclick = () => { this.check.sev = c.dataset.f; this.renderCheck(); });
    const f = this.check.sev;
    const list = all.filter(x => !f || x.sev === f || (f.startsWith('cat:') && x.cat === f.slice(4)));
    this.checkRows = this.grids.lc.render(list, (x, i, tds) => `<tr class="item" data-r="${i}">${tds}</tr>`);
    eachRow($('#lcTable'), 'tr.item', tr => {
      const x = this.checkRows[+tr.dataset.r];
      tr.ondblclick = () => { const p = this.find(x.key); if (p) this.edit(p); };
      tr.onmousedown = () => { $$('#lcBody tr.sel').forEach(t => t.classList.remove('sel')); tr.classList.add('sel'); };
      tr.oncontextmenu = e => {
        e.preventDefault();
        const p = this.find(x.key);
        if (!p) return;
        contextMenu(e.clientX, e.clientY, [
          { label: 'Bauteil bearbeiten', icon: 'pencil', bold: true, action: () => this.edit(p) },
          ...this.kicadItems(p),
          { label: 'Im Engineering Desktop zeigen', icon: 'chip', disabled: p._np, action: () => this.showInEng(p) },
          { label: 'Status abfragen', icon: 'refresh', disabled: Tools.querying(), action: () => this.jumpToStatus([p]) },
          { label: 'Datenblatt öffnen', icon: 'datasheet', action: () => Parts.openDatasheet(p) },
        ]);
      };
    });
  },
};
