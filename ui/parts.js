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

// Weitere Bezugsquellen (2nd/3rd Source): Symbolfelder „Manufacturer 2“, „MPN 2“, „LCSC 2“, „Mouser 2“ (bzw. 3);
// Preise und Lager trägt „Preise & Lager prüfen“ ein: „Price LCSC 2 (EUR, <Menge> pcs)“, „Stock 2 (LCSC)“,
// „Price Mouser 2 (EUR, <Menge> pcs)“, „Stock 2 (Mouser)“
const ALT_N = [2, 3];
// Der Lieferant führt das Teil nicht: „Stock (LCSC)“ bzw. „Stock (Mouser)“ steht dann auf „nicht gelistet (Datum)“ (Check_Prices.ps1).
// C-Nummern, die nur bei der Bestückung gelten, kennt LCSC selbst nicht. n: '' für die Hauptquelle, sonst '2 ' oder '3 '
function unlisted(p, n, d) { return /^nicht gelistet/i.test(prop(p, `Stock ${n}(${d})`).trim()); }
const ALT_KEYS = ['Manufacturer', 'MPN', 'LCSC', 'Mouser'];
// zusätzlich je weitere Quelle: „Datasheet 2“ / „Datasheet 3“ (Datei oder Webadresse, optional)
const ALT_FIELDS = [...ALT_KEYS, 'Datasheet'];
function altSources(p) {
  return ALT_N.map(n => ({
    n, man: prop(p, 'Manufacturer ' + n), mpn: prop(p, 'MPN ' + n), lcsc: prop(p, 'LCSC ' + n), mouser: prop(p, 'Mouser ' + n), ds: prop(p, 'Datasheet ' + n),
    price: parseNum(propPrefix(p, `Price LCSC ${n} (EUR, `)), stock: parseStock(prop(p, `Stock ${n} (LCSC)`)),
    mprice: parseNum(propPrefix(p, `Price Mouser ${n} (EUR, `)), mstock: parseStock(prop(p, `Stock ${n} (Mouser)`)), unl: unlisted(p, n + ' ', 'LCSC'),
  })).filter(a => a.man || a.mpn || a.lcsc || a.mouser).map(a => a.unl ? Object.assign(a, { price: NaN }) : a);
}
function altLabel(n) { return n === 2 ? '2. Quelle' : n === 3 ? '3. Quelle' : n + '. Quelle'; }
// alle Bezugsquellen eines Bauteils (Hauptquelle und freigegebene 2./3. Quelle) mit Preis und Lager je Distributor
function partSources(p) {
  const main = {
    n: 1, label: 'Hauptquelle', man: prop(p, 'Manufacturer'), mpn: prop(p, 'MPN'), lcsc: prop(p, 'LCSC'), mouser: prop(p, 'Mouser'),
    price: p._price, stock: prop(p, 'LCSC') ? p._stock : -1, mprice: p._mprice, mstock: p._mstock, st: lcMain(p), old: p.old, unl: unlisted(p, '', 'LCSC'),
  };
  return [main, ...(p._alt || []).map(a => Object.assign({}, a, { label: altLabel(a.n), st: lcNorm(prop(p, 'Lifecycle ' + a.n)) }))]
    .map(s => Object.assign(s, { part: [s.man, s.mpn].filter(Boolean).join(' ') || s.lcsc || s.mouser || '–' }));
}
// Gesamtlager bei den Distributoren: Summe aller bekannten Lagerzahlen (LCSC und Mouser, alle Quellen); -1 = unbekannt
function totalStock(srcs) {
  let t = -1;
  srcs.forEach(s => [s.stock, s.mstock].forEach(v => { if (v >= 0) t = (t < 0 ? 0 : t) + v; }));
  return t;
}
// Zusatz im Tooltip, wenn Preis und Lager eines Lieferanten (d: L oder M, für den Preis Lp oder Mp) aus einem früheren Preisbericht stammen
function oldNote(o, d) { return o.old && o.old[d] ? `Aus dem Preisbericht vom ${fmtDate(o.old[d])}` : ''; }
const OLD_COLS = { stock: 'L', price: 'Lp', mstock: 'M', mprice: 'Mp' };
// alle Lieferanten-Lagerzahlen eines Bauteils (Hauptquelle und weitere Quellen), -1 = unbekannt
function distStocks(p) {
  const v = [prop(p, 'LCSC') ? p._stock : -1, prop(p, 'Mouser') ? p._mstock : -1];
  (p._alt || []).forEach(a => { if (a.lcsc) v.push(a.stock); if (a.mouser) v.push(a.mstock); });
  return v;
}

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
    prop(p, 'Package'), partDesc(p), prop(p, 'ki_keywords'), prop(p, 'Footprint'),
    ...ALT_N.flatMap(n => ALT_KEYS.map(k => prop(p, k + ' ' + n)))].join(' ').toLowerCase();
}
// Fiducials, Testpunkte und Programmierports (AVR ISP, ARM SWD) sind keine Bauteile zum Bestücken: nicht in Stücklisten, Bauteiltabelle und Lager,
// nur in den Bestückungsdaten (Position und Winkel). Ihr Status ist immer Mass Production.
function isNonPart(p) {
  const ref = prop(p, 'Reference').replace(/[\d?*]+$/, '').toUpperCase();
  if (ref === 'FID' || ref === 'TP') return true;
  return /fiducial|test[ _-]?point|testpunkt|passermarke|^prog_|[ :_]prog_|avr[ _-]?isp|arm[ _-]?swd|\bswd\b|\bisp\b|programmierport|programming[ _-]?port/i.test([p.symbol, prop(p, 'Value'), prop(p, 'Footprint')].join(' '));
}
// Abfragen und Prüfungen, die Bauteile brauchen: bei leerer Bibliothek erscheint stattdessen ein Hinweisfenster.
// Liefert true, wenn Bauteile vorhanden sind. need = 'lcsc': es muss auch etwas mit LCSC-Nummer geben (Preise und Lager)
async function partsAvailable(need) {
  if (!Parts.all.length && App.lib) {     // inzwischen von außen hinzugefügt?
    App.scan = await invoke('scan_library', { lib: App.lib, now: dateNow() });
    Parts.load(App.scan);
    Overview.render();
  }
  if (!Parts.all.length) {
    await msg.info('Es sind keine Bauteile vorhanden, die Bibliothek ist leer.\n\nNeue Bauteile legst du im Library Desktop unter „Bauteile verwalten“ an.', 'Bibliothek ist leer');
    return false;
  }
  if (need === 'lcsc' && !Parts.all.some(priceable)) {
    await msg.info(App.useMouser ? 'Kein Bauteil der Bibliothek hat eine LCSC-Nummer oder MPN. Preise und Lagerbestand können deshalb nicht abgefragt werden.'
      : 'Kein Bauteil der Bibliothek hat eine LCSC-Nummer. Preise und Lagerbestand können deshalb nicht abgefragt werden.', 'Keine abfragbaren Bauteile');
    return false;
  }
  return true;
}
// von „Preise & Lager prüfen“ abfragbar (gleiche Regel wie in Check_Prices.ps1): eine der Quellen hat eine LCSC-Nummer oder,
// wenn Mouser abgefragt wird, eine MPN oder Mouser-Nummer
function isMpn(v) { const t = String(v || '').trim(); return !!t && !/^(~|-|–|\?|n\/?a|none|see datasheet)$/i.test(t); }
function priceable(p) {
  return !p._np && !p.power && ['', ...ALT_N.map(n => ' ' + n)].some(n => /^C\d+$/i.test(prop(p, 'LCSC' + n).trim()) || App.useMouser && (isMpn(prop(p, 'MPN' + n)) || isMpn(prop(p, 'Mouser' + n))));
}
// Status je Quelle: Hauptquelle im Feld „Lifecycle“ (von Hand gesetzt, wenn „Lifecycle Source“ mit „Benutzer“ beginnt),
// 2./3. Quelle in „Lifecycle 2“ / „Lifecycle 3“ (aus „Preise & Lager prüfen“ bzw. der Abfrage). Der zuletzt aus dem
// Internet ermittelte Status der Hauptquelle steht zusätzlich in „Lifecycle Auto“ (für „Zurück auf automatisch“).
function lcUser(p) { return prop(p, 'Lifecycle Source').startsWith('Benutzer'); }
function lcMain(p) { return (p._np != null ? p._np : isNonPart(p)) ? 'Mass Production' : lcNorm(prop(p, 'Lifecycle')); }
// wirksamer Status: von Hand gesetzt gilt immer; sonst der beste Status aus Hauptquelle und weiteren Quellen.
// n = Quelle, für die der Status gilt (1 = Hauptquelle, 2/3 = weitere Quelle)
function lcInfo(p) {
  if (p._np != null ? p._np : isNonPart(p)) return { st: 'Mass Production', n: 1, src: '', fixed: true };
  const main = { st: lcNorm(prop(p, 'Lifecycle')), n: 1, src: prop(p, 'Lifecycle Source') };
  if (lcUser(p)) return main;
  let best = main;
  for (const n of ALT_N) {
    if (!ALT_KEYS.some(k => prop(p, k + ' ' + n))) continue;
    const st = lcNorm(prop(p, 'Lifecycle ' + n));
    if (st && (!best.st || LIFECYCLE[st].rank < LIFECYCLE[best.st].rank)) best = { st, n, src: prop(p, `Lifecycle ${n} Source`) };
  }
  return best;
}
function lcOf(p) { return lcInfo(p).st; }
// Herkunft des wirksamen Status (für Tooltips und Details)
function lcSrc(p) {
  const i = lcInfo(p);
  return i.n > 1 ? `${altLabel(i.n)}${i.src ? ' – ' + i.src : ''}` : i.src;
}
// Bauteil, für das ein von einer weiteren Quelle übernommener Status gilt
function lcAltPart(p, n) {
  const a = altSources(p).find(x => x.n === n);
  return a ? [a.man, a.mpn].filter(Boolean).join(' ') || a.lcsc || a.mouser : '';
}
// Zeile „Status gilt für“ in den Details, wenn der Status von einer weiteren Quelle übernommen wurde
function lcStatusFor(p) {
  const i = lcInfo(p);
  if (i.n < 2) return '';
  const main = lcNorm(prop(p, 'Lifecycle'));
  return `<div class="k">Status gilt für</div><div class="v selectable"><b>${esc(altLabel(i.n))}: ${esc(lcAltPart(p, i.n))}</b><div class="muted small">Hauptquelle ${esc([prop(p, 'Manufacturer'), prop(p, 'MPN')].filter(Boolean).join(' ') || prop(p, 'LCSC'))}: ${esc(main ? LIFECYCLE[main].label : 'unbekannt')}</div></div>`;
}
// Felder zum Setzen des Status von Hand (st) bzw. zurück auf automatisch (st = ''). Beim Setzen von Hand bleibt der
// zuletzt automatisch ermittelte Status in „Lifecycle Auto“ erhalten; „automatisch“ stellt ihn wieder her.
// Liefert null, wenn für „automatisch“ kein bekannter Status vorliegt (dann muss abgefragt werden).
function lcProps(p, st) {
  if (st) {
    const props = [];
    if (!lcUser(p) && prop(p, 'Lifecycle')) props.push(['Lifecycle Auto', prop(p, 'Lifecycle')], ['Lifecycle Auto Source', prop(p, 'Lifecycle Source')]);
    props.push(['Lifecycle', st], ['Lifecycle Source', `Benutzer (${today()})`]);
    return props;
  }
  if (!lcUser(p)) return [];
  const auto = lcNorm(prop(p, 'Lifecycle Auto'));
  return auto ? [['Lifecycle', auto], ['Lifecycle Source', prop(p, 'Lifecycle Auto Source')]] : null;
}
// Das frühere, im Schaltplan sichtbare Feld „Part Status“ wird nicht mehr verwendet (der Status steht in „Lifecycle“):
// es wird aus allen Symbolen der Bibliothek entfernt, sobald sie eingelesen ist
const PartStatusField = {
  busy: false,
  async sync(parts) {
    if (this.busy || !App.lib || (typeof Tools !== 'undefined' && Tools.running)) return;
    const ps = parts.filter(p => p.props && 'Part Status' in p.props);
    if (!ps.length) return;
    this.busy = true;
    try {
      await ActionHistory.silent(() => invoke('set_symbol_props', { lib: App.lib, items: ps.map(p => [p.library, p.symbol]), props: [], remove: ['Part Status'] }));
      ps.forEach(p => { delete p.props['Part Status']; });
      status(`Feld „Part Status“ aus ${ps.length} Bauteilen entfernt`);
    } catch (e) { status('Feld „Part Status“ konnte nicht entfernt werden: ' + e); }
    finally { this.busy = false; }
  },
};
function lcIcon(st, src) {
  const d = LIFECYCLE[st];
  if (!d) return `<span class="lc lc-none" title="Status unbekannt">${icon('dot')}</span>`;
  return `<span class="lc ${d.cls}" title="${esc(d.label + ' – ' + d.text + (src ? '\nQuelle: ' + src : ''))}">${icon(d.ic)}</span>`;
}

// Hinweis an den anklickbaren Karten unter „Lager“ in den Details
const PICK_TITLE = 'Anklicken: nur diesen Verlauf unten zeigen · Strg+Klick: mehrere Verläufe zusammen · Umschalt+Klick: alle bis hierher · erneut anklicken: Gesamtlager';

// Spalten der Bauteiltabelle; „Bauteile verwalten“ im Library Desktop zeigt dieselben (GridTable mit shared: Parts)
const PART_COLS = [
  { key: 'st', head: 'Status', menu: 'Status (Ampel)', w: 34, num: true, html: p => lcIcon(lcOf(p), lcSrc(p)), headHtml: () => icon('dot', 'lc-head'),
    get: p => { const d = LIFECYCLE[lcOf(p)]; return d ? d.rank : -1; }, text: p => lcOf(p) || 'unbekannt' },
  { key: 'lib', head: 'Bibliothek', w: 110, get: p => p.library, cls: 'lib', onlyFlat: true },
  { key: 'sym', head: 'Symbol', w: 230, get: p => p.symbol, cls: 'sym' },
  { key: 'val', head: 'Wert', w: 110, get: p => prop(p, 'Value') },
  { key: 'man', head: 'Hersteller', w: 120, get: p => prop(p, 'Manufacturer') },
  { key: 'mpn', head: 'MPN', w: 160, get: p => prop(p, 'MPN') },
  { key: 'lcsc', head: 'LCSC', w: 90, get: p => prop(p, 'LCSC') },
  { key: 'stock', head: 'LCSC Lager', w: 95, num: true, get: p => p._stock, fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'price', head: 'LCSC €', headText: () => `LCSC € (${nf0.format(Parts.lastMenge)})`, w: 90, num: true, get: p => p._price, fmt: v => isNaN(v) ? '' : nf4.format(v) },
  { key: 'mstock', head: 'Mouser Lager', w: 105, num: true, get: p => p._mstock, fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'mprice', head: 'Mouser €', headText: () => `Mouser € (${nf0.format(Parts.lastMenge)})`, w: 90, num: true, get: p => p._mprice, fmt: v => isNaN(v) ? '' : nf4.format(v) },
  { key: 'own', head: 'Eigenes Lager', w: 100, num: true, get: p => Lager.get(p), fmt: v => v < 0 ? '' : nf0.format(v) },
  { key: 'pkg', head: 'Package', w: 100, get: p => prop(p, 'Package') },
  { key: 'desc', head: 'Beschreibung', w: 260, get: p => partDesc(p) },
  { key: 'created', head: 'Erstellt am', w: 125, get: p => prop(p, 'Created'), fmt: dateShow },
  { key: 'modified', head: 'Geändert am', w: 125, get: p => prop(p, 'Modified'), fmt: dateShow },
];
// in der Bauteiltabelle zunächst ausgeblendet, in „Bauteile verwalten“ sichtbar; die Auswahl gilt je Tabelle
const PART_DATE_COLS = ['created', 'modified'];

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
  expanded: new Set(), // aufgeklappte Bauteile mit weiteren Quellen (partKey)
  histSel: { key: '', shown: new Set(['all']), off: new Set() },   // Auswahl im Lagerverlauf der Details (siehe bindHistory)
  pdH: {},             // Höhe der Vorschau Symbol/Footprint im Detailbereich

  async build() {
    const el = $('#page-parts');
    el.innerHTML = '';
    this.grouped = (await Settings.get('PartsGrouped')) !== '0';
    try { this.colW = JSON.parse((await Settings.get('TauriPartsCols3')) || '{}') || {}; } catch { this.colW = {}; }
    try { this.hidden = new Set(JSON.parse((await Settings.get('TauriPartsHidden')) || '[]')); } catch { this.hidden = new Set(); }
    let dates = [];
    try { dates = JSON.parse((await Settings.get('TauriPartsDates')) || '[]') || []; } catch { /* Standard */ }
    PART_DATE_COLS.forEach(k => { if (!dates.includes(k)) this.hidden.add(k); });
    try { this.order = JSON.parse((await Settings.get('TauriPartsOrder2')) || '[]') || []; } catch { this.order = []; }
    try { this.pdH = JSON.parse((await Settings.get('TauriPreviewHeight')) || '{}') || {}; } catch { this.pdH = {}; }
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
            <span class="sep"></span>
            <button class="btn icon-btn" id="ptDetail" title="Details: Vorschau, Lagerverlauf, eigenes Lager, Verwendung (Leertaste)"><span data-icon="info"></span></button>
          </div>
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
    $('#ptDs').onclick = () => this.openDatasheet(this.cur);
    $('#ptLcsc').onclick = () => this.openLcsc(this.cur);
    $('#ptMouser').onclick = () => this.openMouser(this.cur);
    $('#ptToggle').onclick = () => this.toggleAll();
    $('#ptGroup').onclick = () => { this.grouped = !this.grouped; Settings.set('PartsGrouped', this.grouped ? '1' : '0'); this.render(); };
    $('#ptSearch').oninput = e => { this.search = e.target.value.toLowerCase().trim(); this.render(); };
    $('#ptLib').onchange = e => { this.libFilter = e.target.value; this.render(); };
    $('#ptWrap').addEventListener('keydown', e => this.onKey(e));
    $('#ptDetail').onclick = () => this.setDetail(!this.detail);
    $('#ptDet').addEventListener('contextmenu', e => e.preventDefault());      // kein Rechtsklickmenü in den Details
    attachSplitter($('#ptSplit'), { host: $('.parts-main'), cssVar: '--det-w', setting: 'TauriDetailWidth', side: 'right', min: 440, max: 900, def: 440 });   // min: schmaler passen Bestellnummer, Preis und Lager nicht mehr in eine Zeile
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
      delete p.old;
      p._price = unlisted(p, '', 'LCSC') ? NaN : parseNum(propPrefix(p, 'Price LCSC (EUR, '));
      p._mprice = parseNum(propPrefix(p, 'Price Mouser (EUR, '));
      p._stock = parseStock(prop(p, 'Stock (LCSC)'));
      p._mstock = parseStock(prop(p, 'Stock (Mouser)'));
      p._alt = altSources(p);
      p._np = isNonPart(p);
      p._search = partSearch(p);
      return p;
    });
    this.libs = [...new Set(this.all.map(p => p.library))].sort(collator.compare);
    this.anyAlt = this.all.some(p => p._alt.length);
    const sel = $('#ptLib');
    if (!this.libs.includes(this.libFilter)) this.libFilter = '';
    sel.innerHTML = '<option value="">(alle)</option>' + this.libs.map(l => `<option>${esc(l)}</option>`).join('');
    sel.value = this.libFilter;
    if (this.cur) this.cur = this.all.find(p => p.library === this.cur.library && p.symbol === this.cur.symbol) || null;
    this.updatePriceState();
    this.render();
    PartStatusField.sync(this.all);
    this.fillFromReports();
  },

  // Bauteile ohne Preis und Lager in der Library: Werte aus vorhandenen Preisberichten nachtragen (nur Anzeige)
  async fillFromReports() {
    const all = this.all, open = all.filter(p => Hist.missing(p).length);
    if (!open.length) return;
    await Hist.load();
    if (this.all !== all) return;          // inzwischen neu eingelesen
    const got = open.filter(p => Hist.fill(p));
    if (!got.length) return;
    this.render();
    Overview.render();
    if (App.page === 'libparts') LibDesk.renderList();
    if (this.detail && got.includes(this.cur)) this.renderDetail(this.cur);
  },

  lagerMin() { return (Tools.v && Tools.v.lagerMin != null) ? Tools.v.lagerMin : 1000; },

  // Stand der Preise in der Bibliothek (last_query.txt, sonst Datum in den Lagerfeldern)
  updatePriceState() {
    const st = (App.ov && App.ov.price_state) || {};
    const m = parseInt(st.Menge || '', 10);
    // ohne gespeicherte Abfrage: Staffel aus den Preisfeldern, in einer Bibliothek ohne Preise die aus den Einstellungen
    const inLib = () => { for (const p of this.all) for (const k in p.props) { const x = k.match(/^Price (?:LCSC |Mouser )?(?:\d )?\(EUR, (\d+) pcs\)$/i); if (x) return +x[1]; } return 0; };
    this.lastMenge = m > 0 ? m : inLib() || (Tools.v && Tools.v.menge) || 500;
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
      if (p._np) return;                   // Fiducials, Testpunkte und Programmierports zählen nicht als Bauteil
      s.parts++;
      let l = false, m = false;
      const hasL = !!prop(p, 'LCSC'), hasM = !!prop(p, 'Mouser');
      if (hasL) { s.lcsc++; if (p._stock >= 0 && p._stock < min) { s.lowL++; l = true; } if (isNaN(p._price) && !unlisted(p, '', 'LCSC')) s.noPrice++; }
      if (hasM) { s.mouser++; if (p._mstock >= 0 && p._mstock < min) { s.lowM++; m = true; } }
      // effektiv knapp: weder ein Lieferant noch das eigene Lager hat mindestens die Grenze
      // (ohne Lieferantendaten zählt ein Bauteil nicht als knapp)
      // weitere Bezugsquellen zählen mit: hat eine davon genug, ist das Bauteil nicht knapp
      if (stockLow(distStocks(p), Lager.get(p), min)) s.low++;
      if (l && m) s.lowBoth++;
    });
    return s;
  },

  // Spalten in der gespeicherten Reihenfolge (neue Spalten an ihrer Standardposition)
  ordered() {
    const keys = (this.order || []).filter(k => PART_COLS.some(c => c.key === k));
    PART_COLS.forEach((c, i) => { if (!keys.includes(c.key)) keys.splice(Math.min(i, keys.length), 0, c.key); });
    return keys.map(k => PART_COLS.find(c => c.key === k));
  },
  cols() { return this.ordered().filter(c => (!c.onlyFlat || !this.grouped) && (c.key === 'sym' || !this.hidden || !this.hidden.has(c.key))); },

  // Spalten ein-/ausblenden (Symbol bleibt immer sichtbar)
  colMenu(x, y) {
    const items = [{ header: 'Spalten anzeigen' }];
    this.ordered().forEach(c => {
      if (c.key === 'sym') return;
      let label = c.menu || c.head;
      if (c.onlyFlat) label += '   (nur ohne Kategorien)';
      items.push({ label, check: !this.hidden.has(c.key), keepOpen: true, action: () => this.toggleCol(c.key) });
    });
    items.push('-', { label: 'Alle Spalten anzeigen', icon: 'refresh', disabled: !this.hidden.size, action: () => { this.hidden.clear(); this.saveHidden(); } });
    items.push({ label: 'Spaltenreihenfolge zurücksetzen', icon: 'columns', disabled: !(this.order && this.order.length), action: () => { this.order = []; this.saveCols(); this.render(); } });
    contextMenu(x, y, items);
  },
  // liefert true, wenn die Spalte danach sichtbar ist
  toggleCol(key) {
    if (this.hidden.has(key)) this.hidden.delete(key); else this.hidden.add(key);
    this.saveHidden();
    return !this.hidden.has(key);
  },
  saveHidden() {
    this.saveCols();
    this.render();
  },
  // Breite, Reihenfolge und Auswahl der Spalten (gelten auch für „Bauteile verwalten“). TauriPartsOrder2: mit 0.2.25 hat
  // sich die Standardreihenfolge geändert, eine früher gespeicherte wird deshalb nicht übernommen
  saveCols() {
    Settings.set('TauriPartsCols3', JSON.stringify(this.colW));
    Settings.set('TauriPartsHidden', JSON.stringify([...this.hidden].filter(k => !PART_DATE_COLS.includes(k))));
    Settings.set('TauriPartsDates', JSON.stringify(PART_DATE_COLS.filter(k => !this.hidden.has(k))));
    Settings.set('TauriPartsOrder2', JSON.stringify(this.order));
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
    $('#ptTable colgroup').innerHTML = cols.map(() => '<col>').join('');
    $('#ptTable thead').innerHTML = '<tr>' + cols.map(c => {
      const head = c.headText ? c.headText() : c.head;
      const s = this.sortCol === c.key ? `<span class="sort">${this.sortDir > 0 ? '▲' : '▼'}</span>` : '';
      if (c.headHtml) return `<th class="sortable th-st" data-col="${c.key}" title="${esc(c.menu || c.head)} – sortieren">${c.headHtml()}${s}</th>`;
      return `<th class="sortable" data-col="${c.key}" style="${c.num ? 'text-align:right' : ''}">${esc(head)}${s}</th>`;
    }).join('') + '</tr>';
    // Spaltenbreiten per Ziehen am rechten Rand der Überschrift
    const widths = cols.map(c => this.colW[c.key] || c.w);
    attachColResize($('#ptTable'), widths, w => {
      cols.forEach((c, i) => { this.colW[c.key] = w[i]; });
      this.saveCols();
    });
    // Spalten per Ziehen am Kopf verschieben
    attachColDrag($('#ptTable'), (from, to) => {
      const keys = this.ordered().map(c => c.key);
      const a = keys.indexOf(cols[from].key), b = keys.indexOf(cols[to].key);
      keys.splice(b, 0, keys.splice(a, 1)[0]);
      this.order = keys;
      this.saveCols();
      this.render();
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
    let list = this.all.filter(p => !p._np && (!this.libFilter || p.library === this.libFilter) && words.every(w => p._search.includes(w)));
    const total = list.length;
    list = this.sorted(list);
    const min = this.lagerMin();
    const rows = [], pos = [];
    this.rows = [];
    const partRow = p => {
      const i = this.rows.length;
      this.rows.push(p);
      pos.push(rows.length);
      const open = p._alt.length && this.expanded.has(partKey(p));
      const tds = cols.map(c => this.cellHtml(c, p, i, open, min)).join('');
      rows.push(`<tr class="item${p === this.cur ? ' sel' : ''}${open ? ' alt-open' : ''}" data-r="${i}">${tds}</tr>`);
      if (open) p._alt.forEach(a => rows.push(this.altRow(p, a, i, cols, p === this.cur)));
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
    const table = $('#ptTable');
    setRows(table, rows, pos, `<tr><td class="empty" colspan="${cols.length}" style="max-width:none">Keine Bauteile gefunden</td></tr>`);
    const real = this.all.filter(p => !p._np).length;
    $('#ptCount').textContent = total === real ? `${nf0.format(total)} Bauteile` : `${nf0.format(total)} von ${nf0.format(real)} Bauteilen`;
    eachRow(table, 'tr.group', tr => tr.onclick = () => this.toggleGroup(tr.dataset.lib));
    eachRow(table, '.alt-tog[data-r]', t => {
      t.onmousedown = e => e.stopPropagation();
      t.onclick = e => { e.stopPropagation(); this.toggleAlt(this.rows[+t.dataset.r]); };
    });
    eachRow(table, 'tr.alt', tr => {
      const p = this.rows[+tr.dataset.p];
      tr.onmousedown = () => this.select(p);
      tr.ondblclick = () => this.showDetails(p);
      tr.oncontextmenu = e => { e.preventDefault(); this.select(p); this.menu(e.clientX, e.clientY); };
    });
    eachRow(table, 'tr.item', tr => {
      const p = this.rows[+tr.dataset.r];
      tr.classList.toggle('sel', p === this.cur);
      tr.onmousedown = () => this.select(p);
      tr.ondblclick = () => this.openDatasheet(p);
      tr.oncontextmenu = e => { e.preventDefault(); this.select(p); this.menu(e.clientX, e.clientY); };
    });
    this.updateButtons();
  },

  // Zelle der Spalte c für Bauteil p in Zeile i (auch für „Bauteile verwalten“); open: weitere Quellen aufgeklappt
  cellHtml(c, p, i, open, min = this.lagerMin()) {
    const v = c.get(p);
    if (c.html) return `<td class="td-st">${c.html(p)}</td>`;
    let cls = c.cls || '';
    if (c.num) cls += ' num';
    if ((c.key === 'stock' || c.key === 'mstock') && v >= 0 && v < min) cls += ' low';
    if (c.key === 'mprice' && !isNaN(v) && !isNaN(p._price) && v < p._price) cls += ' cheaper';
    const text = c.fmt ? c.fmt(v) : v;
    const old = text && OLD_COLS[c.key] ? oldNote(p, OLD_COLS[c.key]) : '';
    if (old) return `<td class="${cls} from-report" title="${esc(old)}">${esc(text)}</td>`;
    if (c.key === 'sym' && this.anyAlt) {
      // Aufklapper für weitere Bezugsquellen (Platz wird bei allen Zeilen frei gehalten)
      const tog = p._alt.length
        ? `<span class="alt-tog" data-r="${i}" title="${p._alt.length === 1 ? '1 weitere Quelle' : p._alt.length + ' weitere Quellen'} – auf-/zuklappen">${icon(open ? 'chevDown' : 'chevRight')}</span>`
        : '<span class="alt-tog none"></span>';
      return `<td class="${cls}" title="${esc(text)}"><span class="sym-cell">${tog}<span class="sym-t">${esc(text)}</span>${p._alt.length ? `<span class="alt-badge">+${p._alt.length}</span>` : ''}</span></td>`;
    }
    return `<td class="${cls}" title="${esc(text)}">${esc(text)}</td>`;
  },

  // Unterzeile einer weiteren Bezugsquelle: Werte in den passenden Spalten (auch für „Bauteile verwalten“)
  altRow(p, a, i, cols, sel) {
    const min = this.lagerMin();
    const val = {
      sym: altLabel(a.n), man: a.man, mpn: a.mpn, lcsc: a.lcsc,
      price: isNaN(a.price) ? '' : nf4.format(a.price), stock: a.stock < 0 ? '' : nf0.format(a.stock),
      mprice: isNaN(a.mprice) ? '' : nf4.format(a.mprice), mstock: a.mstock < 0 ? '' : nf0.format(a.mstock),
      desc: a.mouser ? 'Mouser ' + a.mouser : '',
    };
    const tds = cols.map(c => {
      if (c.html) return '<td class="td-st"></td>';
      const text = val[c.key] || '';
      let cls = c.num ? 'num' : '';
      if (c.key === 'stock' && a.stock >= 0 && a.stock < min) cls += ' low';
      if (c.key === 'mstock' && a.mstock >= 0 && a.mstock < min) cls += ' low';
      if (c.key === 'price' && !isNaN(a.price) && !isNaN(p._price) && a.price < p._price) cls += ' cheaper';
      if (c.key === 'mprice' && !isNaN(a.mprice) && !isNaN(p._mprice) && a.mprice < p._mprice) cls += ' cheaper';
      if (c.key === 'sym') return `<td class="alt-sym" title="${esc(altLabel(a.n) + ' von ' + p.symbol)}"><span class="sym-cell"><span class="alt-tog none"></span><span class="alt-line"></span><span class="sym-t">${esc(text)}</span></span></td>`;
      const old = text && OLD_COLS[c.key] ? oldNote(a, OLD_COLS[c.key]) : '';
      return `<td class="${cls}${old ? ' from-report' : ''}" title="${esc(old || text)}">${esc(text)}</td>`;
    }).join('');
    return `<tr class="alt${sel ? ' sel-alt' : ''}" data-p="${i}">${tds}</tr>`;
  },
  toggleAlt(p, on) {
    if (!p || !p._alt.length) return;
    const k = partKey(p);
    if (on === undefined) on = !this.expanded.has(k);
    if (on) this.expanded.add(k); else this.expanded.delete(k);
    this.render();
    this.select(p);
  },
  collapseAll() {
    this.expanded.clear();
    this.render();
    this.select(this.cur);
  },

  select(p, scroll) {
    this.cur = p;
    $$('#ptTable tr.item.sel').forEach(tr => tr.classList.remove('sel'));
    $$('#ptTable tr.alt.sel-alt').forEach(tr => tr.classList.remove('sel-alt'));
    const i = this.rows.indexOf(p);
    const tr = rowAt($('#ptTable'), i);
    if (tr) { tr.classList.add('sel'); if (scroll === 'top') scrollRowTop($('#ptWrap'), tr); else if (scroll) tr.scrollIntoView({ block: 'nearest' }); }
    $$(`#ptTable tr.alt[data-p="${i}"]`).forEach(x => x.classList.add('sel-alt'));
    this.updateButtons();
    if (this.detail) {
      clearTimeout(this._detT);
      this._detT = setTimeout(() => this.renderDetail(this.cur), 120);
    }
  },

  // Bauteil im Reiter zeigen (Schnellsuche, neues Bauteil)
  reveal(p) {
    if (App.page !== 'parts') App.go('parts');
    const q = this.all.find(x => x.library === p.library && x.symbol === p.symbol) || p;
    if (!this.rows.includes(q)) {
      this.search = ''; this.libFilter = '';
      $('#ptSearch').value = ''; $('#ptLib').value = '';
      this.collapsed.delete(q.library);
      this.render();
    }
    // weit unten in einer sehr großen Library: die anderen Bibliotheken einklappen, statt alles davor zu zeichnen
    if (this.grouped && this.rows.indexOf(q) > 3000) { this.collapsed = new Set(this.libs.filter(l => l !== q.library)); this.render(); }
    this.select(q, 'top');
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
    const own = Math.max(0, Lager.get(p));      // nicht erfasst = leeres Lager
    const srcs = partSources(p);
    if (this.histSel.key !== partKey(p)) this.histSel = { key: partKey(p), shown: new Set(['all']), off: new Set() };
    const field = (k, v) => v ? `<div class="k">${esc(k)}</div><div class="v selectable">${esc(v)}</div>` : '';
    // technische Merkmale wie unter „Weitere Felder“ in „Bauteile verwalten“; Feldnamen stehen wie im Symbol
    const more = otherFields(p).filter(k => prop(p, k).trim()).map(k => `<div class="k" data-no-i18n>${esc(k)}</div><div class="v selectable" data-no-i18n>${esc(prop(p, k))}</div>`).join('');
    el.innerHTML = `<div class="pd-head"><div class="pd-t">${esc(p.symbol)}</div><div class="muted small">${esc(p.library)}</div></div>
      <div class="pd-prev"><div class="pd-img" id="pdSym"><span class="muted small">Symbol wird gezeichnet …</span></div><div class="pd-grip" data-k="sym"></div>
        <div class="pd-img" id="pdFp">${fp ? '<span class="muted small">Footprint wird gezeichnet …</span>' : '<span class="muted small">kein Footprint</span>'}</div><div class="pd-grip" data-k="fp"></div></div>
      <div class="pd-sec">Daten</div>
      <div class="d-info pd-info"><div class="k">Status</div><div class="v pd-lc">${lcIcon(lcOf(p), lcSrc(p))}<span>${esc(lcOf(p) ? LIFECYCLE[lcOf(p)].label + ' – ' + LIFECYCLE[lcOf(p)].text : 'unbekannt')}</span>${lcSrc(p) ? `<span class="muted small">${esc(lcSrc(p))}</span>` : ''}</div>${lcStatusFor(p)}${field('Wert', prop(p, 'Value'))}${field('Gehäuse', prop(p, 'Package'))}${field('Footprint', fp)}${field('Beschreibung', partDesc(p))}${field('Erstellt am', dateShow(prop(p, 'Created')))}${field('Geändert am', dateShow(prop(p, 'Modified')))}${more ? '<div class="pd-line"></div>' + more : ''}</div>
      <div class="pd-sec">Lager${srcs.length > 1 ? `<span class="pd-sec-n">${srcs.length}</span>` : ''}</div>
      <div class="pd-srcs">${srcs.map(sr => this.sourceHtml(sr, srcs)).join('')}</div>
      ${p._alt.length ? '' : '<div class="muted small">Keine 2. oder 3. Quelle eingetragen (wird im Library Desktop gepflegt).</div>'}
      <div class="pd-own pd-pick" data-src="own" tabindex="0" title="${esc(PICK_TITLE)}"><div class="pd-own-t"><label class="check pd-cb" title="Im Lagerverlauf anzeigen"><input type="checkbox" data-own></label>Eigenes Lager</div>
        <div class="d-info pd-info"><div class="k">Bestand</div><div class="v">${nf0.format(own)} Stück</div></div>
      </div>
      <div class="pd-sec">Lagerverlauf</div><div id="pdHist"><span class="muted small">wird aus den Berichten gelesen …</span></div>
      <div class="pd-sec">Wo verwendet</div><div id="pdUse"><span class="muted small">Projekte werden durchsucht …</span></div>
      <div class="pd-sec">Alternativen</div>
      <div class="row pd-alt"><button class="btn" id="pdAltL">${icon('external')}Bei LCSC suchen</button><button class="btn" id="pdAltM">${icon('external')}Bei Mouser suchen</button></div>
      <div class="muted small">Suche nach „${esc(altQuery(p))}“</div>`;
    $('#pdAltL', el).onclick = () => searchAlternatives(p, 'lcsc');
    // Vorschau Symbol/Footprint: Höhe mit der Maus am unteren Rand ziehen (Doppelklick = Standard)
    [['sym', '#pdSym'], ['fp', '#pdFp']].forEach(([k, id]) => {
      const box = $(id, el);
      if (this.pdH[k]) box.style.height = this.pdH[k] + 'px';
      attachHeightGrip($(`.pd-grip[data-k="${k}"]`, el), box, h => {
        if (h) this.pdH[k] = h; else delete this.pdH[k];
        Settings.set('TauriPreviewHeight', JSON.stringify(this.pdH));
      });
    });
    $('#pdAltM', el).onclick = () => searchAlternatives(p, 'mouser');
    const put = (id, html) => { if (gen === this.detGen) { const x = $('#' + id, el); if (x) x.innerHTML = html; } };
    this.svg('sym', p.library + ':' + p.symbol, () => invoke('render_symbol', { lib: App.lib, library: p.library, symbol: p.symbol }))
      .then(u => { put('pdSym', `<img src="${u}" alt="Symbol" draggable="false">`); const b = $('#pdSym', el); if (gen === this.detGen && b && $('img', b)) makeZoomable(b, $('img', b)); }).catch(e => put('pdSym', `<span class="muted small">Keine Vorschau: ${esc(String(e)).slice(0, 160)}</span>`));
    if (fp) this.svg('fp', fp, () => invoke('render_footprint', { lib: App.lib, fp }))
      .then(u => { put('pdFp', `<img src="${u}" alt="Footprint" draggable="false">`); const b = $('#pdFp', el); if (gen === this.detGen && b && $('img', b)) makeZoomable(b, $('img', b)); }).catch(e => put('pdFp', `<span class="muted small">Keine Vorschau: ${esc(String(e)).slice(0, 160)}</span>`));
    this.bindHistory(p, srcs, el, gen);
    Usage.of(p).then(us => {
      if (!us.length) { put('pdUse', '<span class="muted small">In keinem Projekt unter dem Projektordner.</span>'); return; }
      put('pdUse', '<div class="pd-use">' + us.map((u, i) => `<a href="#" data-u="${i}">${icon('project')}<span>${esc(u.project)}</span><span class="muted small">${u.count}×</span></a>`).join('') + '</div>');
      $$('#pdUse a', el).forEach(a => a.onclick = e => { e.preventDefault(); const u = us[+a.dataset.u]; App.go('overview'); Projects.navigateTo(P.dir(u.sch)); });
    }).catch(() => put('pdUse', '<span class="muted small">Projekte konnten nicht durchsucht werden.</span>'));
  },

  // Lagerverlauf in den Details: Die Karten unter „Lager“ (Quellen und eigenes Lager) wählen, welche Linien der Graph zeigt.
  // Klick = nur diese Karte (erneuter Klick: zurück zum Gesamtlager), Strg+Klick = mehrere, je Karte eine Linie in eigener Farbe.
  // Umschalt+Klick = alle Karten von der zuletzt angeklickten bis zu dieser (mit Strg: zusätzlich zur bisherigen Auswahl).
  // Die Häkchen vor LCSC und Mouser bestimmen, welche Lieferanten in die Linie ihrer Quelle (und ins Gesamtlager) eingehen.
  // histSel.shown: 'all' (Gesamtlager, Standard), 1/2/3 (Quelle) und 'own'; histSel.off: abgewählte Lieferanten („1L“, „2M“ …);
  // histSel.anchor: zuletzt angeklickte Karte
  bindHistory(p, srcs, el, gen) {
    const st = this.histSel;
    const cards = $$('.pd-pick', el);
    const idOf = c => c.dataset.src === 'own' ? 'own' : +c.dataset.src;
    let points = null;            // Berichtspunkte des Bauteils, null = noch nicht gelesen
    const update = () => {
      cards.forEach(c => {
        const on = st.shown.has(idOf(c));
        c.classList.toggle('on', on);
        c.setAttribute('aria-pressed', on);
      });
      $$('.pd-cb input[data-sup]', el).forEach(i => { i.checked = !st.off.has(i.dataset.sup); });
      $('.pd-cb input[data-own]', el).checked = st.shown.has('own');
      if (points && gen === this.detGen) this.drawHistory(p, srcs, $('#pdHist', el), points);
    };
    const pick = (id, multi, range) => {
      if (range) {
        const ids = cards.map(idOf), a = Math.max(0, ids.indexOf(st.anchor)), b = ids.indexOf(id);
        st.shown = new Set([...(multi ? st.shown : []), ...ids.slice(Math.min(a, b), Math.max(a, b) + 1)]);
        st.shown.delete('all');
        update();
        return;
      }
      st.anchor = id;
      if (!multi) {
        const only = st.shown.size === 1 && st.shown.has(id);
        st.shown = new Set([only ? 'all' : id]);
      } else {
        if (st.shown.has(id)) st.shown.delete(id); else st.shown.add(id);
        if (id !== 'own') st.shown.delete('all');       // einzelne Quellen ersetzen das Gesamtlager
        if (!st.shown.size) st.shown.add('all');
      }
      update();
    };
    cards.forEach(c => {
      // Den Rahmen für die Tastaturbedienung (:focus-visible) nicht zusätzlich zur Markierung zeigen, wenn die Karte mit der
      // Maus gewählt wurde: Chromium zeigt ihn sonst, sobald dabei Umschalt oder Strg gedrückt ist
      c.addEventListener('blur', () => c.classList.remove('by-mouse'));
      // Umschalt+Klick wählt Karten, statt Text zu markieren
      c.addEventListener('mousedown', e => {
        if (e.target.closest('.pd-cb')) return;
        c.classList.add('by-mouse');
        if (!e.shiftKey || e.button !== 0) return;
        e.preventDefault();
        window.getSelection().removeAllRanges();
        c.focus({ preventScroll: true });
      });
      c.addEventListener('click', e => {
        if (e.target.closest('.pd-cb')) return;
        const sel = window.getSelection();
        if (sel && !sel.isCollapsed && c.contains(sel.anchorNode)) return;     // Text markiert (z. B. Bestellnummer), kein Klick
        pick(idOf(c), e.ctrlKey || e.metaKey, e.shiftKey);
      });
      c.addEventListener('keydown', e => {
        if (e.target !== c || (e.key !== 'Enter' && e.key !== ' ')) return;
        e.preventDefault();
        pick(idOf(c), e.ctrlKey || e.metaKey, e.shiftKey);
      });
    });
    $('.pd-cb input[data-own]', el).onchange = () => pick('own', true);
    $$('.pd-cb input[data-sup]', el).forEach(i => i.onchange = () => {
      const k = i.dataset.sup, n = +k[0];
      if (i.checked) st.off.delete(k); else st.off.add(k);
      // ein Lieferant je Quelle bleibt gewählt: beim Abwählen des letzten wechselt die Auswahl auf den anderen
      const sib = $$(`.pd-cb input[data-sup^="${n}"]`, el).map(x => x.dataset.sup);
      if (sib.every(x => st.off.has(x))) st.off.delete(sib.find(x => x !== k) || k);
      // Häkchen einer Quelle, die der Graph gerade nicht zeigt: diese Quelle anzeigen
      if (!st.shown.has('all') && !st.shown.has(n)) st.shown = new Set([n]);
      update();
    });
    update();
    Promise.all([Hist.load(), StockMeta.log.length ? null : StockMeta.load().catch(() => {})]).then(() => {
      if (gen !== this.detGen) return;
      points = dailyPoints(withCurrentStock(srcs, Hist.of(p)));
      update();
    });
  },

  // Linien des Lagerverlaufs nach der Auswahl in histSel zeichnen
  drawHistory(p, srcs, box, points) {
    const st = this.histSel;
    const series = [];
    const add = (id, ns, name, cls) => {
      const rows = $$('.pd-cb input[data-sup]').map(i => i.dataset.sup).filter(k => ns.includes(+k[0]));
      const sup = d => rows.some(k => k[1] === d && !st.off.has(k));
      const part = rows.some(k => st.off.has(k));
      const which = !part && id === 'all' ? (srcs.some(s => s.lcsc && !s.unl) ? 'LCSC + Mouser' : 'Mouser') : [sup('L') && 'LCSC', sup('M') && 'Mouser'].filter(Boolean).join(' + ');
      const tail = id === 'all' && srcs.length > 1 ? (part ? ', ausgewählte Lieferanten' : ', alle Quellen') : '';
      series.push({ id, cls, label: name + (which ? ` (${which}${tail})` : ''),
        pts: points.map(x => Object.assign({}, x, { v: histStock(x, ns, st.off) })).filter(x => x.v >= 0) });
    };
    if (st.shown.has('all')) add('all', srcs.map(s => s.n), 'Gesamtlager', 'sc-c1');
    srcs.forEach(s => { if (st.shown.has(s.n)) add(s.n, [s.n], s.label, 'sc-c' + s.n); });
    if (st.shown.has('own')) series.push({ id: 'own', cls: 'sc-own', label: 'Eigenes Lager', pts: ownHistory(p, points) });
    const pts = series.flatMap(s => s.pts);
    if (!pts.length) {
      box.innerHTML = '<span class="muted small">Noch keine Preisberichte mit diesem Bauteil.</span>';
      return;
    }
    const multi = series.length > 1;
    const head = series.map(s => {
      const last = s.pts[s.pts.length - 1];
      return `<div class="pd-chart-h">${multi ? `<span class="sc-key ${s.cls}"></span>` : ''}<span>${esc(s.label)}</span><b>${last ? nf0.format(last.v) + ' Stück' : '–'}</b></div>`;
    }).join('');
    const ownOnly = !multi && series[0].id === 'own';
    const reps = new Set(series.filter(s => s.id !== 'own').flatMap(s => s.pts.filter(x => !x.live).map(x => x.t)));
    const from = Math.min(...pts.map(x => x.t)), to = Math.max(...pts.map(x => x.t));
    const span = from === to ? fmtDate(from).slice(0, 10) : `${fmtDate(from).slice(0, 10)} bis ${fmtDate(to).slice(0, 10)}`;
    box.innerHTML = `${head}<div class="pd-chart" id="pdChT"></div><div class="muted small">${ownOnly
      ? `Buchungen und Preisberichte, ${span} · Punkt überfahren oder anklicken für Datum und Bestand`
      : !reps.size ? 'Kein Preisbericht vorhanden, aktueller Wert aus dem Bauteil'
      : `${reps.size === 1 ? '1 Tag' : reps.size + ' Tage'} mit Preisbericht, ${span} · Punkt überfahren oder anklicken für Datum, Bestand und Aufschlüsselung`}</div>`;
    const shown = series[0].id === 'all' ? srcs : srcs.filter(s => s.n === series[0].id);
    stockChart($('#pdChT', box), series, {
      xTitle: st.shown.has('own') || points.some(x => x.live) ? 'Datum' : null, prevText: ownOnly ? 'seit dem Stand davor' : null,
      tip: ownOnly ? null : x => histBreakdownHtml(x, shown, st.off),
    });
  },

  // eine Bezugsquelle in den Details: Bauteil, Status, LCSC und Mouser mit Preis und Lager (günstigster Preis grün)
  sourceHtml(sr, srcs) {
    const prices = srcs.flatMap(x => [x.price, x.mprice]).filter(v => !isNaN(v) && v > 0);
    const best = prices.length > 1 ? Math.min(...prices) : NaN;
    const min = this.lagerMin();
    const dist = (d, name, nr, price, stock) => nr || price > 0 || stock >= 0
      ? `<div class="pd-src-d${sr.old && (sr.old[d] || sr.old[d + 'p']) ? ' from-report' : ''}"><label class="check pd-cb pd-src-dn" title="Im Lagerverlauf berücksichtigen"><input type="checkbox" data-sup="${sr.n}${d}" checked>${name}</label><span class="selectable mono small">${esc(nr || '–')}</span>
          <span class="pd-src-pr${price === best ? ' best' : ''}">${!isNaN(price) ? nf4.format(price) + ' €' : ''}</span>
          <span class="pd-src-st${stock >= 0 && stock < min ? ' low' : ''}">${stock >= 0 ? nf0.format(stock) + ' Stk.' : '–'}</span></div>` : '';
    const st = sr.st ? LIFECYCLE[sr.st] : null;
    // ohne LCSC: Preis und Lager kommen nur von Mouser, falls Mouser das Teil führt
    const none = !this.cur._np && (!sr.lcsc || sr.unl), m = sr.n === 1 ? '' : sr.n + ' ';
    const hint = !none || sr.mprice > 0 || sr.mstock >= 0 ? '' : unlisted(this.cur, m, 'Mouser') ? 'Kein Preis und kein Lager, Mouser führt das Bauteil nicht.'
      : isMpn(sr.mpn) || isMpn(sr.mouser) ? 'Noch kein Preis und kein Lager. „Preise & Lager prüfen“ fragt das Bauteil bei Mouser ab.' : 'Kein Preis und kein Lager. Für die Abfrage braucht das Bauteil eine LCSC-Nummer oder MPN.';
    return `<div class="pd-src pd-pick${sr.n === 1 ? ' main' : ''}" data-src="${sr.n}" tabindex="0" title="${esc(PICK_TITLE)}">
      <div class="pd-src-h"><span class="pd-src-n n${sr.n}">${sr.n === 1 ? 'H' : sr.n}</span><span class="pd-src-l">${esc(sr.label)}</span>
        ${lcIcon(sr.st, '')}<span class="muted small">${esc(st ? st.label : 'Status unbekannt')}</span>${none ? '<span class="pill info pd-nol">ohne LCSC</span>' : ''}</div>
      <div class="pd-src-p selectable" title="${esc(sr.part)}">${esc(sr.part)}</div>
      ${sr.unl ? `<div class="pd-src-d"><span class="pd-src-dn">C-Nr.</span><span class="selectable mono small">${esc(sr.lcsc)}</span></div>` : dist('L', 'LCSC', sr.lcsc, sr.price, sr.stock)}${dist('M', 'Mouser', sr.mouser, sr.mprice, sr.mstock)}${[...new Set(['L', 'Lp', 'M', 'Mp'].map(d => oldNote(sr, d)).filter(Boolean))].map(t => `<div class="muted small">${esc(t)}</div>`).join('')}${hint ? `<div class="muted small">${esc(hint)}</div>` : ''}
    </div>`;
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
    else if ((e.key === 'ArrowRight' || e.key === 'ArrowLeft') && this.cur && this.cur._alt.length) {
      e.preventDefault(); this.toggleAlt(this.cur, e.key === 'ArrowRight');
    }
    else if ((e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) && this.cur) {
      e.preventDefault();
      const tr = $('#ptTable tr.item.sel');
      const r = tr ? tr.getBoundingClientRect() : { left: 100, bottom: 100 };
      this.menu(r.left + 40, r.bottom);
    }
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
  // Datenblatt (Datei oder Webadresse) einer Quelle: Hauptquelle „Datasheet“ / „Datasheet URL“, weitere Quelle „Datasheet <n>“
  dsOf(p, n) {
    if (n === 1) return this.datasheetFile(p) || this.datasheetUrl(p);
    const ds = prop(p, 'Datasheet ' + n).trim();
    if (!ds || ds === '~') return null;
    return /^https?:/i.test(ds) ? ds : P.win(ds.replace('${KICAD_LIBRARY}', App.lib));
  },
  // Mit 2. / 3. Quelle: ein Ordner mit den Datenblättern aller freigegebenen Bauteile dieses Artikels
  // (datasheets\<Bibliothek>\<Symbol>, arrange.rs). Denselben Ordner öffnet KiCad mit „Datenblatt anzeigen“. Fehlende
  // Datenblätter lädt das Programm von LCSC; klappt das nicht, liegt eine Verknüpfung im Ordner.
  async openDatasheetFolder(p) {
    status(`Datenblätter von ${p.symbol} werden zusammengestellt …`, true);
    try {
      const r = await invoke('datasheet_folder', { lib: App.lib, library: p.library, symbol: p.symbol });
      if (!r.count) { status(''); msg.info('Für dieses Bauteil und seine weiteren Quellen ist kein Datenblatt vorhanden.'); return; }
      openPath(r.folder);
      status(`Ordner mit den Datenblättern von ${p.symbol} geöffnet`);
      if (r.errors.length) msg.warn('Nicht alle Datenblätter konnten geladen werden:\n' + r.errors.join('\n'));
    } catch (e) { status(''); msg.warn('Die Datenblätter konnten nicht zusammengestellt werden:\n' + e); }
  },
  async openDatasheet(p) {
    if (!p) return;
    if (p._alt && p._alt.length) return this.openDatasheetFolder(p);
    const f = this.datasheetFile(p);
    if (f && (await invoke('path_info', { path: f })).exists) { openPath(f); return; }
    const u = this.datasheetUrl(p);
    if (u) { openPath(u); return; }
    msg.info('Für dieses Bauteil ist kein Datenblatt vorhanden.');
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
  // Status von Hand setzen (derzeit nicht im Menü; Quelle „Benutzer“, wird von „Preise & Lager prüfen“ nicht überschrieben);
  // leer = zurück auf automatisch (Feld leeren, beim nächsten „Preise & Lager prüfen“ von Mouser/LCSC)
  async setStatus(p, st) {
    if (!p) return;
    const props = lcProps(p, st) || [['Lifecycle', ''], ['Lifecycle Source', '']];
    if (!props.length) return;
    try {
      await invoke('set_symbol_props', { lib: App.lib, items: [[p.library, p.symbol]], props });
    } catch (e) { msg.warn('Der Status konnte nicht gespeichert werden:\n' + e); return; }
    props.forEach(([k, v]) => { p.props[k] = v; });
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
      p._alt.length
        ? { label: `Datenblätter öffnen (Ordner mit ${p._alt.length + 1} Bauteilen)`, icon: 'datasheet', bold: true, key: 'Eingabe', action: () => this.openDatasheet(p) }
        : { label: 'Datenblatt öffnen', icon: 'datasheet', bold: true, key: 'Eingabe', disabled: !fExists && !this.datasheetUrl(p), action: () => this.openDatasheet(p) },
      { label: 'Details anzeigen', icon: 'info', key: 'Leertaste', action: () => this.showDetails(p) },
      { label: 'Alle Bauteile einklappen', icon: 'chevRight', disabled: !this.rows.some(x => x._alt.length && this.expanded.has(partKey(x))), action: () => this.collapseAll() },
      { label: priceable(p) ? 'Preise und Lagerbestand abfragen' : App.useMouser ? 'Preise und Lagerbestand abfragen   (keine LCSC-Nummer oder MPN)' : 'Preise und Lagerbestand abfragen   (keine LCSC-Nummer)', icon: 'refresh', disabled: !priceable(p) || Tools.running, action: () => Tools.queryPart(p) },
      '-',
      { header: 'Alternativen suchen' },
      { label: 'Bei LCSC   (' + altQuery(p) + ')', icon: 'search', action: () => searchAlternatives(p, 'lcsc') },
      { label: 'Bei Mouser', icon: 'search', action: () => searchAlternatives(p, 'mouser') },
      '-',
      { label: lcsc ? `LCSC-Seite öffnen   (${lcsc})` : 'LCSC-Seite öffnen   (keine LCSC-Nummer)', icon: 'external', disabled: !lcsc, action: () => this.openLcsc(p) },
      { label: mouser ? `Mouser-Seite öffnen   (${mouser})` : mpn ? `Bei Mouser suchen   (${mpn})` : 'Mouser-Seite öffnen   (keine Nummer)', icon: 'external', disabled: !mouser && !mpn, action: () => this.openMouser(p) },
      '-',
      { header: 'Weitere Quellen' },
      ...p._alt.flatMap(a => [
        a.lcsc ? { label: `${altLabel(a.n)}: LCSC-Seite öffnen   (${a.lcsc})`, icon: 'external', action: () => openPath('https://www.lcsc.com/product-detail/' + encodeURIComponent(a.lcsc) + '.html') } : null,
        (a.mouser || a.mpn) ? { label: a.mouser ? `${altLabel(a.n)}: Mouser-Seite öffnen   (${a.mouser})` : `${altLabel(a.n)}: bei Mouser suchen   (${a.mpn})`, icon: 'external',
          action: () => openPath(a.mouser ? 'https://www.mouser.de/ProductDetail/' + encodeURIComponent(a.mouser) : 'https://www.mouser.de/c/?q=' + encodeURIComponent(a.mpn)) } : null,
      ].filter(Boolean)),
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
