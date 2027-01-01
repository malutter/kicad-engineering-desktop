// Werkzeuge: Auswahl, Einstellungen je Werkzeug, Skriptstart mit farbigem Protokoll
// Dateien von „BOM erzeugen“ (Auswahl im Werkzeug, Schlüssel = Wert für -Dateien des Skripts)
const BOM_FILES = [
  { key: 'LCSC', file: '_LCSC.csv', label: 'LCSC-Bestellliste', desc: 'zum Hochladen im LCSC-BOM-Tool, Mengen für alle Platinen' },
  { key: 'BOM', file: '_BOM.csv', label: 'Kostenübersicht', desc: 'für Excel: Preise, Lager, Status und Summen' },
  { key: 'Mouser', file: '_Mouser.csv', label: 'Mouser-Bestellliste', desc: 'für das Mouser-BOM-Tool' },
  { key: 'JLCPCB', file: '_JLCPCB.csv', label: 'JLCPCB-Bestückungs-BOM', desc: 'Standardformat für die JLCPCB-Bestückung (PCBA): Comment, Designator, Footprint, LCSC Part #' },
];
// Formate von „Gerber-Daten erzeugen“; jedes Format landet in einem eigenen Ordner unter cam-data
const GERBER_FORMATS = [
  { key: 'Standard', dir: 'gerber_standard', label: 'Gerber Standard', desc: 'RS-274X mit X2-Attributen, Bohrdaten (Excellon), Gerber-Jobdatei' },
  { key: 'JLCPCB', dir: 'gerber_jlcpcb', label: 'Gerber JLCPCB', desc: 'nach JLCPCB-Empfehlung: Protel-Endungen, ohne X2, Bohrdaten in mm' },
  { key: 'ODB', dir: 'odb', label: 'ODB++', desc: 'alle Fertigungsdaten in einer Datei (ODB++-Archiv)' },
  { key: 'IPC2581', dir: 'ipc2581', label: 'IPC-2581', desc: 'offener Standard: Lagen, Bohrungen, Bauteile und Stückliste in einer XML-Datei' },
];
const TOOL_ORDER = ['Fertigungspaket', 'BOM erzeugen', 'Gerber-Daten erzeugen', 'Bestückungsdaten erzeugen', 'Projekt prüfen', 'Preise & Lager prüfen', 'KiCad einrichten'];
const TOOL_ICONS = {
  'BOM erzeugen': 'cart', 'Gerber-Daten erzeugen': 'layers', 'Bestückungsdaten erzeugen': 'chip', 'Preise & Lager prüfen': 'chart',
  'KiCad einrichten': 'kicad', 'Fertigungspaket': 'archive', 'Projekt prüfen': 'check',
};
const TOOL_DESC = {
  'BOM erzeugen': 'Erzeugt aus einem Schaltplan (.kicad_sch oder .kicad_pro) im Unterordner „bom“ die gewählten Stücklisten (CSV) für Bestellung, Kosten und Bestückung. Die Datei kann auch auf das Fenster gezogen werden.',
  'Gerber-Daten erzeugen': 'Fertigungsdaten der Leiterplatte (.kicad_pcb) für den Leiterplattenhersteller – Gerber, ODB++ oder IPC-2581, jedes Format in einem eigenen Ordner.',
  'Bestückungsdaten erzeugen': 'Pick-&-Place-Daten aller Bauteile der Leiterplatte.',
  'Preise & Lager prüfen': 'Fragt Preis und Lagerbestand aller oder ausgewählter Bauteile ab, trägt sie in die Symbole ein und speichert einen Bericht (HTML) unter %APPDATA%\\KiCadEngineeringDesktop\\log.',
  'Fertigungspaket': 'Alles für die Fertigung mit einem Klick: Gerber- und Bohrdaten, Bestückungsdaten, Stückliste, Schaltplan als PDF und 3D-Modell (STEP) – in einem Ordner mit Revision und Datum und als ZIP.',
  'Projekt prüfen': 'Ampel vor dem Bestellen: Schaltplan (ERC), Leiterplatte (DRC und Abgleich mit dem Schaltplan), LCSC-Nummern, Preise, Lager für die gewünschte Platinenanzahl, aktuelle Gerber-Daten – dazu die Kosten. Ergebnis ist ein übersichtlicher Prüfbericht (HTML) im Ordner „.misc“ der Revision.',
  'KiCad einrichten': 'Trägt KICAD_LIBRARY, alle Symbol- und Footprint-Bibliotheken, Vorlagen und Zeichnungsrahmen in KiCad ein (bestehende Einträge bleiben erhalten). KiCad muss dafür geschlossen sein.',
};

const Tools = {
  current: null,
  running: false,
  runTitle: '',
  after: null,
  stopRequested: false,
  runStart: 0,
  watch: null,            // wird nach jeder neuen Ausgabe aufgerufen (SetupPopup)
  plain: '',
  v: {},                  // Formularwerte

  async build() {
    const el = $('#page-tools');
    el.innerHTML = '';
    const lay = h(`<div class="tools-layout">
        <div class="tools-left">
          <div class="tool-picker">
            <span class="muted">Werkzeug:</span>
            <button class="tool-select" id="toolSelect" aria-haspopup="menu"><span class="ts-icon"></span><span class="ts-text"></span>${icon('chevDown', 'ts-chev')}</button>
          </div>
          <div class="card tool-card" id="toolCard"></div>
        </div>
        <div class="card console">
          <div class="console-head">
            <div class="state" id="runState"><span class="dot"></span><span id="runLabel">Bereit</span></div>
            <button class="btn" id="btnStop" disabled><span data-icon="stop"></span>Abbrechen</button>
            <button class="btn ghost" id="btnClearLog" title="Protokoll leeren"><span data-icon="eraser"></span>Leeren</button>
            <button class="btn ghost" id="btnSaveLog" title="Protokoll speichern"><span data-icon="save"></span>Speichern …</button>
          </div>
          <pre class="log" id="log"><span class="log-empty">Noch keine Ausgabe – links ein Werkzeug wählen und starten.</span></pre>
        </div>
      </div>`);
    el.appendChild(lay);
    $('#btnStop').onclick = () => this.stop();
    $('#btnClearLog').onclick = () => { $('#log').innerHTML = ''; this.plain = ''; };
    $('#btnSaveLog').onclick = () => this.saveLog();
    // Auswahlliste: angezeigt wird immer nur das gewählte Werkzeug
    $('#toolSelect').onclick = () => {
      const r = $('#toolSelect').getBoundingClientRect();
      contextMenu(r.left, r.bottom + 4, TOOL_ORDER.map(t => ({ label: t, icon: TOOL_ICONS[t], bold: t === this.current, action: () => this.show(t) })));
      const m = $('#menuLayer .menu');
      if (m) m.style.minWidth = r.width + 'px';
    };

    // gespeicherte Werte
    const g = async (k, d) => { const v = await Settings.get(k); return v == null || v === '' ? d : v; };
    const lastBom = await g('LastBom', '');
    const lastProject = await g('LastProject', '');
    this.v = {
      bomPath: lastBom && (await invoke('path_info', { path: lastBom })).exists ? lastBom : '',
      bomFormat: 'LCSC',
      platinen: 1,
      bomOpen: true,
      projPath: lastProject && (await invoke('path_info', { path: lastProject })).exists ? lastProject : '',
      gerberFormat: (await g('GerberFormat', 'Standard')) === 'JLCPCB' ? 'JLCPCB' : 'Standard',
      gerberDrc: true, gerberZip: true, gerberOpen: true,
      posFormat: (await g('PosFormat', 'Allgemein')) === 'JLCPCB' ? 'JLCPCB' : 'Allgemein',
      posSmd: false, posDnp: true, posOpen: true,
      menge: parseInt(await g('TauriPriceQty', '0'), 10) || 0,      // Preisstaffel aus den Einstellungen, 0 = wie in der Bibliothek
      priceScope: 'all', priceLibs: new Set(), priceParts: new Set(),
      lagerMin: (n => isNaN(n) || n < 0 ? 1000 : n)(parseInt(await g('TauriLagerMin', '1000'), 10)),
      bomOwn: (await g('TauriBomOwn', '0')) === '1', bomMouser: (await g('TauriBomMouser', '0')) === '1',
      bomFiles: await (async () => {
        const v = await g('TauriBomFiles', '');
        const l = v ? v.split(',').filter(x => BOM_FILES.some(b => b.key === x)) : ['LCSC', 'BOM'].concat((await g('TauriBomMouser', '0')) === '1' ? ['Mouser'] : []);
        return new Set(l);
      })(),
      gerberFormats: await (async () => {
        const v = await g('TauriGerberFormats', '');
        const l = v ? v.split(',').filter(x => GERBER_FORMATS.some(b => b.key === x)) : [(await g('GerberFormat', 'Standard')) === 'JLCPCB' ? 'JLCPCB' : 'Standard'];
        return new Set(l.length ? l : ['Standard']);
      })(),
      pkgFormat: (await g('TauriPkgFormat', 'JLCPCB')) === 'Standard' ? 'Standard' : 'JLCPCB', pkgDrc: true, pkgStep: true, pkgOpen: true,
      pcbCost: parseFloat(await g('TauriPcbCost', '0')) || 0, asmCost: parseFloat(await g('TauriAsmCost', '0')) || 0, chkOwn: true,
      mouser: (await g('UseMouser', '1')) !== '0',
      eintragen: true, browser: true,
      kiVer: '',
    };
    let last = await g('SelectedTool', TOOL_ORDER[0]);
    if (last === 'Preise prüfen') last = 'Preise & Lager prüfen';   // Name bis 0.1.5
    if (last === 'BOM exportieren') last = 'BOM erzeugen';           // Name bis 0.2.4
    this.show(TOOL_ORDER.includes(last) ? last : TOOL_ORDER[0]);
  },

  show(title) {
    this.current = title;
    Settings.set('SelectedTool', title);
    $('#toolSelect .ts-icon').innerHTML = icon(TOOL_ICONS[title]);
    $('#toolSelect .ts-text').textContent = title;
    const card = $('#toolCard');
    card.innerHTML = '';
    card.appendChild(h(`<div class="card-head"><div class="ico-wrap">${icon(TOOL_ICONS[title])}</div><h2>${esc(title)}</h2></div>`));
    card.appendChild(h(`<div class="tool-desc">${esc(TOOL_DESC[title])}</div>`));
    const body = h('<div class="tool-body"></div>');
    card.appendChild(body);
    const fn = {
      'BOM erzeugen': this.formBom, 'Gerber-Daten erzeugen': this.formGerber, 'Bestückungsdaten erzeugen': this.formPos,
      'Preise & Lager prüfen': this.formPrices, 'KiCad einrichten': this.formSetup,
      'Fertigungspaket': this.formPackage, 'Projekt prüfen': this.formCheck,
    }[title];
    fn.call(this, body);
    this.setRunning(this.running);
  },

  // ------------------------------------------------------------ Formular-Bausteine
  row(label, ...ctl) {
    const r = h(`<div class="form-row"><label>${esc(label)}</label><div class="ctl"></div></div>`);
    ctl.forEach(c => r.lastElementChild.appendChild(c));
    return r;
  },
  input(key, opts = {}) {
    const i = h(`<input class="field${opts.cls ? ' ' + opts.cls : ''}" type="${opts.type || 'text'}" spellcheck="false" ${opts.min != null ? `min="${opts.min}"` : ''} ${opts.max != null ? `max="${opts.max}"` : ''} placeholder="${esc(opts.placeholder || '')}">`);
    i.value = this.v[key];
    i.oninput = () => { this.v[key] = opts.type === 'number' ? Math.max(opts.min || 0, parseInt(i.value || '0', 10) || 0) : i.value; opts.change && opts.change(); };
    return i;
  },
  select(key, items, onChange) {
    const s = h(`<select class="field">${items.map(([v, t]) => `<option value="${esc(v)}">${esc(t)}</option>`).join('')}</select>`);
    s.value = this.v[key];
    s.onchange = () => { this.v[key] = s.value; onChange && onChange(s.value); };
    return s;
  },
  check(key, text, onChange) {
    const c = h(`<label class="check"><input type="checkbox"><span>${esc(text)}</span></label>`);
    const i = c.querySelector('input');
    i.checked = !!this.v[key];
    i.onchange = () => { this.v[key] = i.checked; onChange && onChange(i.checked); };
    return c;
  },
  // Mehrfachauswahl (Häkchenliste) für Dateien bzw. Formate; mindestens ein Eintrag bleibt gewählt
  multiPick(key, items, setting, label) {
    const box = h('<div class="multi-pick"></div>');
    items.forEach(x => {
      const c = h(`<label class="check mp-item"><input type="checkbox"><span><b>${esc(label ? label(x) : x.label)}</b><span class="muted small">${esc(x.desc)}</span></span></label>`);
      const i = c.querySelector('input');
      i.checked = this.v[key].has(x.key);
      i.onchange = () => {
        if (i.checked) this.v[key].add(x.key); else this.v[key].delete(x.key);
        if (!this.v[key].size) { i.checked = true; this.v[key].add(x.key); toast('Mindestens eine Auswahl ist nötig', true); return; }
        Settings.set(setting, items.filter(y => this.v[key].has(y.key)).map(y => y.key).join(','));
      };
      box.appendChild(c);
    });
    return box;
  },
  browse(onClick) {
    const b = h(`<button class="icon-btn" title="Durchsuchen …" style="border:1px solid var(--border-strong);background:var(--surface)">${icon('folderOpen')}</button>`);
    b.onclick = onClick;
    return b;
  },
  section(text, n) { return h(`<div class="section">${n ? `<span class="num">${n}</span>` : ''}${esc(text)}</div>`); },
  info(text) { return h(`<div class="info-box">${esc(text)}</div>`); },
  // ki: das Werkzeug braucht KiCad (kicad-cli) und ist ohne KiCad ausgegraut (syncRun)
  runBtn(text, fn, ki) {
    const r = h(`<div class="run-row"><button class="btn primary big run"${ki ? ' data-ki="1"' : ''}>${icon('play')}${esc(text)}</button></div>`);
    r.firstElementChild.onclick = fn;
    if (ki) r.appendChild(h(`<div class="ki-note warn-text small" hidden>${KiCad.NONE}</div>`));
    return r;
  },
  syncRun() {
    const ok = KiCad.ok();
    $$('.run').forEach(b => { b.disabled = this.running || (!!b.dataset.ki && !ok); });
    $$('.ki-note').forEach(n => { n.hidden = ok; });
  },

  // ------------------------------------------------------------ die Werkzeuge
  formBom(b) {
    const badge = h('<div class="proj-badge"></div>');
    const path = this.input('bomPath', { placeholder: 'Schaltplan (.kicad_sch) oder Projekt (.kicad_pro)', change: () => this.updateBadge(badge, this.v.bomPath, 'bom') });
    path.id = 'bomPath';
    this.updateBadge(badge, this.v.bomPath, 'bom');
    b.append(
      this.row('Schaltplan:', path, this.browse(() => this.browseBom())),
      badge,
      this.row('Dateien:', this.multiPick('bomFiles', BOM_FILES, 'TauriBomFiles', x => `${x.label}  (…${x.file})`)),
      this.row('Anzahl Platinen:', this.input('platinen', { type: 'number', min: 1 })),
      this.info('Für wie viele Platinen bestellt wird: Die Stückzahl jeder Position ist „Menge pro Platine × Anzahl Platinen“. Damit rechnen die Bestellmengen in der LCSC- und Mouser-Datei, die Kosten und die Lagerprüfung. Fiducials, Testpunkte und Programmierports stehen in keiner Stückliste.'),
      this.check('bomOwn', 'Eigenes Lager von der Bestellmenge abziehen', v => Settings.set('TauriBomOwn', v ? '1' : '0')),
      this.check('bomOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('BOM erzeugen', () => this.doBom(), true));
  },

  projectRow() {
    const badge = h('<div class="proj-badge"></div>');
    const path = this.input('projPath', { placeholder: 'Projekt (.kicad_pro) oder Leiterplatte (.kicad_pcb)', change: () => this.updateBadge(badge, this.v.projPath, 'pcb') });
    this.updateBadge(badge, this.v.projPath, 'pcb');
    const wrap = h('<div style="display:contents"></div>');
    wrap.append(this.row('Projekt:', path, this.browse(() => this.browseProject())), badge);
    return wrap;
  },

  // Projektname und -ordner (Basis ohne Endung) aus einem Pfad
  projectOf(p) {
    p = (p || '').trim().replace(/^"|"$/g, '');
    if (!p) return null;
    const x = P.ext(p);
    if (['.kicad_pro', '.kicad_sch', '.kicad_pcb', '.kicad_prl'].includes(x)) return { name: P.stem(p), dir: P.dir(p), base: P.join(P.dir(p), P.stem(p)), file: p };
    return null;
  },

  // gut sichtbare Anzeige, welches Projekt gerade gewählt ist
  async updateBadge(el, path, kind) {
    const gen = (el._gen = (el._gen || 0) + 1);
    const pr = this.projectOf(path);
    let html, cls = '';
    if (!(path || '').trim()) { html = `${icon('info')}<div><b>Noch kein ${kind === 'bom' ? 'Schaltplan' : 'Projekt'} gewählt</b><div class="muted small">Pfad eintragen, über den Ordner-Knopf wählen oder in der Übersicht per Rechtsklick übergeben</div></div>`; cls = 'empty'; }
    else if (!pr) { html = `${icon('alert')}<div><b>Keine KiCad-Datei</b><div class="muted small">Erwartet wird .kicad_pro, .kicad_sch oder .kicad_pcb</div></div>`; cls = 'warn'; }
    else {
      const need = kind === 'bom' ? pr.base + '.kicad_sch' : pr.base + '.kicad_pcb';
      const [fileOk, needOk] = await Promise.all([invoke('path_info', { path: pr.file }), invoke('path_info', { path: need })]);
      if (gen !== el._gen) return;
      const problem = !fileOk.exists ? 'Datei nicht gefunden' : !needOk.exists ? (kind === 'bom' ? 'Schaltplan fehlt: ' : 'Leiterplatte fehlt: ') + P.name(need) : '';
      cls = problem ? 'warn' : '';
      const rev = await this.revisionOf(pr);
      if (gen !== el._gen) return;
      html = `${icon(problem ? 'alert' : 'project')}<div><div class="pb-name">Projekt: ${esc(pr.name)}${rev ? ` <span class="pb-rev">Revision ${esc(rev)}</span>` : ''}</div>`
        + `<div class="muted small">${esc(pr.dir).replace(/\\/g, '\\<wbr>')}</div>${problem ? `<div class="warn-text small">${esc(problem)}</div>` : ''}</div>`;
    }
    if (gen !== el._gen) return;
    el.className = 'proj-badge' + (cls ? ' ' + cls : '');
    el.innerHTML = html;
  },

  // Revision eines Projekts: aus dem Schriftfeld des Schaltplans (bzw. der Leiterplatte), sonst aus dem
  // Revisionsordner (…\<Projekt>\01\cad-data oder …\<Projekt>\01)
  async revisionOf(pr) {
    if (!pr) return '';
    const fromFile = String(await invoke('read_revision', { pro: pr.base + '.kicad_pro' }).catch(() => '') || '').trim();
    if (fromFile) return fromFile;
    const d = P.name(pr.dir).toLowerCase() === 'cad-data' ? P.dir(pr.dir) : pr.dir;
    return /^\d{1,3}$/.test(P.name(d)) ? P.name(d) : '';
  },

  formGerber(b) {
    b.append(
      this.projectRow(),
      this.row('Formate:', this.multiPick('gerberFormats', GERBER_FORMATS, 'TauriGerberFormats', x => `${x.label}  (cam-data\\${x.dir})`)),
      this.info('Jedes gewählte Format bekommt im Revisionsordner unter „cam-data“ einen eigenen Ordner. Die Gerber-Formate enthalten alle Kupfer-, Lötstopp-, Pasten-, Bestückungsdruck- und Umrisslagen, die Bohrdaten (Excellon, PTH/NPTH getrennt) und den Bohrplan.'),
      this.check('gerberDrc', 'Vorher Designregeln prüfen (DRC), bei Fehlern abbrechen'),
      this.check('gerberZip', 'Jedes Format zusätzlich als ZIP packen (zum Hochladen)'),
      this.check('gerberOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('Gerber-Daten erzeugen', () => this.doFertigung('Gerber'), true));
  },

  formPos(b) {
    b.append(
      this.projectRow(),
      this.row('Format:', this.select('posFormat', [['Allgemein', 'Allgemein  –  alle Bauteildaten (CSV)'], ['JLCPCB', 'JLCPCB  –  CPL-Datei + passende BOM']], v => Settings.set('PosFormat', v))),
      this.info('Je Bauteil: Referenz, Mittelpunkt X/Y in mm, Drehwinkel und Seite sowie Wert, Footprint, Hersteller, MPN, LCSC, Mouser und Beschreibung – zum Import beim Bestücker. Gespeichert im Revisionsordner unter „production\\bestueckung“.'),
      this.check('posSmd', 'Nur SMD-Bauteile (ohne THT)'),
      this.check('posDnp', 'Nicht bestückte Bauteile (DNP) weglassen'),
      this.check('posOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('Bestückungsdaten erzeugen', () => this.doFertigung('Bestueckung'), true));
  },

  formPrices(b) {
    const hint = h('<div class="hint-text warn" hidden></div>');
    const write = this.check('eintragen', 'Änderungen in die Bibliothek eintragen');
    const upd = () => {
      const changed = this.mengeChanged() && this.v.priceScope === 'all';
      hint.hidden = !changed;
      hint.textContent = `Andere Preisstaffel als in der Bibliothek (${nf0.format(Parts.lastMenge)} Stück): alle Preise werden für ${nf0.format(this.priceQty())} Stück neu eingetragen, die Felder werden umbenannt.`;
      const cb = write.querySelector('input');
      if (changed) { cb.checked = true; this.v.eintragen = true; }
      cb.disabled = changed;
    };
    const pick = h('<div class="price-pick"></div>');
    const scope = this.select('priceScope', [['all', 'Alle Bauteile'], ['libs', 'Bauteilgruppen (Bibliotheken)'], ['parts', 'Einzelne Bauteile']], () => { this.fillPricePick(pick); upd(); });
    this.fillPricePick(pick);
    const keyBtn = h(`<button class="btn">${icon('key')}API-Key …</button>`);
    keyBtn.onclick = () => this.editMouserKey();
    b.append(
      this.section('Bauteile', 1),
      this.row('Abfragen:', scope),
      pick,
      hint,
      this.section('Lieferanten', 2),
      this.row('LCSC:', h('<span class="pill info">für alle Bauteile mit LCSC-Nummer</span>')),
      this.row('Mouser:', this.check('mouser', 'abfragen, auch Bauteile ohne LCSC-Nummer (über die MPN)', v => { Settings.set('UseMouser', v ? '1' : '0'); App.useMouser = v; Overview.render(); this.fillPricePick(pick); }), keyBtn),
      this.section('Ausgabe', 3),
      write,
      this.check('browser', 'Bericht im Browser öffnen'),
      this.runBtn('Preise & Lager prüfen', () => this.doPrices()));
    upd();
  },

  // Auswahl unter „Abfragen“: Häkchenliste der Bibliotheken bzw. Aufklappliste mit Suche für einzelne Bauteile
  fillPricePick(box) {
    box.innerHTML = '';
    const all = Parts.all.filter(priceable);
    const count = h('<div class="muted small pp-count"></div>');
    const upd = () => { const n = this.priceKeys().length; count.textContent = n === 1 ? '1 Bauteil wird abgefragt' : `${nf0.format(n)} Bauteile werden abgefragt`; };
    if (this.v.priceScope === 'libs') {
      const list = h('<div class="multi-pick pp-libs"></div>');
      Parts.libs.forEach(l => {
        const n = all.filter(p => p.library === l).length;
        if (!n) return;
        const c = h(`<label class="check mp-item"><input type="checkbox"><b data-no-i18n>${esc(l)}</b><span class="muted small pp-n">${nf0.format(n)}</span></label>`);
        const i = $('input', c);
        i.checked = this.v.priceLibs.has(l);
        i.onchange = () => { if (i.checked) this.v.priceLibs.add(l); else this.v.priceLibs.delete(l); upd(); };
        list.appendChild(c);
      });
      box.append(this.row('Bauteilgruppen:', list), count);
    } else if (this.v.priceScope === 'parts') {
      const combo = h(`<div class="pp-combo"><input class="field" placeholder="Bauteil auswählen oder suchen …" spellcheck="false" autocomplete="off">${icon('chevDown', 'pp-chev')}<div class="pp-list" hidden></div></div>`);
      const q = $('input', combo), list = $('.pp-list', combo);
      const chips = h('<div class="pp-chips"></div>');
      let on = -1;
      const items = () => $$('.pp-it', list);
      const mark = i => {
        const its = items();
        on = its.length ? Math.max(0, Math.min(its.length - 1, i)) : -1;
        its.forEach((x, k) => x.classList.toggle('on', k === on));
        if (on >= 0) its[on].scrollIntoView({ block: 'nearest' });
      };
      const fill = () => {
        const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
        let last = null;
        const hits = all.filter(p => !this.v.priceParts.has(partKey(p)) && words.every(w => p._search.includes(w)))
          .sort((a, b) => collator.compare(a.library, b.library) || a._i - b._i);
        list.innerHTML = hits.map(p => {
          const head = p.library !== last ? `<div class="pp-g">${esc(p.library)}</div>` : '';
          last = p.library;
          return `${head}<div class="pp-it" data-k="${esc(partKey(p))}"><span>${esc(p.symbol)}</span><span class="muted small">${esc([prop(p, 'Value'), prop(p, 'MPN'), prop(p, 'LCSC')].filter(Boolean).join(' · '))}</span></div>`;
        }).join('') || '<div class="empty">Keine Bauteile gefunden</div>';
        list.setAttribute('data-no-i18n', '');
        if (!hits.length) list.removeAttribute('data-no-i18n');
        on = -1;
      };
      const open = v => { if (v === !list.hidden) return; list.hidden = !v; if (v) fill(); };
      const add = k => { this.v.priceParts.add(k); const top = list.scrollTop, i = on; q.value = ''; fill(); list.scrollTop = top; if (i >= 0) mark(i); show(); };
      const show = () => {
        chips.innerHTML = '';
        [...this.v.priceParts].forEach(k => {
          const p = all.find(x => partKey(x) === k);
          if (!p) { this.v.priceParts.delete(k); return; }
          const c = h(`<span class="pp-chip" data-no-i18n title="${esc([p.library, prop(p, 'MPN'), prop(p, 'LCSC')].filter(Boolean).join(' · '))}">${esc(p.symbol)}<button>${icon('x')}</button></span>`);
          $('button', c).onclick = () => { this.v.priceParts.delete(k); show(); if (!list.hidden) fill(); };
          chips.appendChild(c);
        });
        chips.hidden = !this.v.priceParts.size;
        upd();
      };
      q.onfocus = () => open(true);
      q.onclick = () => open(true);
      q.onblur = () => open(false);
      q.oninput = () => { open(true); fill(); if (q.value.trim()) mark(0); };
      q.onkeydown = e => {
        if (e.key === 'ArrowDown') { e.preventDefault(); if (list.hidden) open(true); mark(on + 1); }
        else if (e.key === 'ArrowUp') { e.preventDefault(); mark(on - 1); }
        else if (e.key === 'Enter' && on >= 0 && !list.hidden) { e.preventDefault(); add(items()[on].dataset.k); }
        else if (e.key === 'Escape') open(false);
      };
      // mousedown statt click: das Eingabefeld behält den Fokus, die Liste bleibt für das nächste Bauteil offen
      list.onmousedown = e => { e.preventDefault(); const it = e.target.closest('.pp-it'); if (it && e.button === 0) add(it.dataset.k); };
      box.append(this.row('Bauteil:', combo), chips, count);
      show();
    }
    upd();
  },
  // Schlüssel (Bibliothek:Symbol) der ausgewählten Bauteile
  priceKeys() {
    const s = this.v.priceScope;
    return Parts.all.filter(p => priceable(p) && (s === 'all' || (s === 'libs' ? this.v.priceLibs.has(p.library) : this.v.priceParts.has(partKey(p))))).map(partKey);
  },

  // Die KiCad-Version bestimmt den Einstellungsordner %APPDATA%\kicad\<Version> (z. B. 10.0), in den die
  // Bibliotheken eingetragen werden. Sie wird aus den installierten KiCad-Versionen erkannt; nur wenn
  // mehrere installiert sind, gibt es eine Auswahl (Standard: die neueste).
  kicadVersions() {
    const ks = (App.ov && App.ov.kicads) || [];
    const seen = new Set(), out = [];
    ks.forEach(k => {
      const p = String(k.version || '').split('.');
      const v = p.length >= 2 ? p[0] + '.' + p[1] : String(k.version || '');
      if (v && !seen.has(v)) { seen.add(v); out.push({ v, dir: k.dir }); }
    });
    return out;
  },
  formSetup(b) {
    const vs = this.kicadVersions();
    if (!vs.some(x => x.v === this.v.kiVer)) this.v.kiVer = vs.length ? vs[0].v : '';
    const cfg = () => '%APPDATA%\\kicad\\' + (this.v.kiVer || '…');
    const note = h('<span class="muted small"></span>');
    const upd = () => { note.textContent = 'Einstellungsordner: ' + cfg(); };
    let ctl;
    if (!vs.length) {
      ctl = h(`<span class="row"><span class="warn-text">${KiCad.NONE}</span><button class="btn">${icon('download')}KiCad herunterladen …</button></span>`);
      $('button', ctl).onclick = () => KiCad.openDownload();
    }
    else if (vs.length === 1) ctl = h(`<span class="pill info kv-pill">KiCad ${esc(vs[0].v)}</span>`);
    else { ctl = this.select('kiVer', vs.map((x, i) => [x.v, `KiCad ${x.v}${i === 0 ? '  (neueste)' : ''}`]), upd); ctl.style.flex = 'none'; ctl.style.width = '190px'; }
    upd();
    b.append(
      this.row('KiCad-Version:', ctl, vs.length ? note : h('<span></span>')),
      this.info('Die Version wird aus den installierten KiCad-Programmen erkannt und muss nicht eingegeben werden. Sie bestimmt den Einstellungsordner von KiCad, in den Bibliotheken, Pfadvariablen und Vorlagen eingetragen werden. Sind mehrere Versionen installiert, ist die neueste vorgewählt.'),
      this.runBtn('KiCad einrichten', () => this.doSetup()));
  },

  // ------------------------------------------------------------ Dateiauswahl
  async browseBom() {
    const start = this.v.bomPath ? P.dir(this.v.bomPath) : App.projectsRoot;
    const f = await pickDialog('pick_file', { title: 'KiCad-Schaltplan oder -Projekt wählen', filter: 'KiCad-Schaltplan/Projekt', exts: ['kicad_sch', 'kicad_pro'], start });
    if (!f) return false;
    this.v.bomPath = f;
    if (this.current === 'BOM erzeugen') this.show(this.current);
    return true;
  },
  async browseProject() {
    const start = this.v.projPath ? P.dir(this.v.projPath) : App.projectsRoot;
    const f = await pickDialog('pick_file', { title: 'KiCad-Projekt oder Leiterplatte wählen', filter: 'KiCad-Projekt/Leiterplatte', exts: ['kicad_pro', 'kicad_pcb'], start });
    if (!f) return false;
    this.setProject(f);
    return true;
  },
  setProject(p) {
    this.v.projPath = p;
    Settings.set('LastProject', p);
    if (['Gerber-Daten erzeugen', 'Bestückungsdaten erzeugen', 'Fertigungspaket', 'Projekt prüfen'].includes(this.current)) this.show(this.current);
  },

  // von der Projektübersicht oder per Ziehen übergeben
  takeBom(sch) {
    this.v.bomPath = sch;
    App.go('tools');
    this.show('BOM erzeugen');
    status('Schaltplan übernommen – Anzahl Platinen prüfen und „BOM erzeugen“ klicken');
  },
  // beim Wechsel auf „Werkzeuge“: das in „Übersicht → Projekte“ gewählte Projekt übernehmen,
  // sofern sich die Auswahl dort seit dem letzten Mal geändert hat
  async syncProject() {
    if (!['Gerber-Daten erzeugen', 'Bestückungsdaten erzeugen', 'Fertigungspaket', 'Projekt prüfen'].includes(this.current) || this.running) return;
    const b = await Projects.projectBase('strict').catch(() => null);   // mehrere Revisionen: nichts übernehmen
    if (!b || P.same(b, this._synced)) return;
    this._synced = b;
    const pro = b + '.kicad_pro';
    const p = (await invoke('path_info', { path: pro })).exists ? pro : b + '.kicad_pcb';
    if (!P.same(p, this.v.projPath) && (await invoke('path_info', { path: p })).exists) {
      this.setProject(p);
      status('Projekt aus der Übersicht übernommen: ' + P.stem(p));
    }
  },
  takeProject(tool, pro) {
    this._synced = P.join(P.dir(pro), P.stem(pro));
    const map = { Gerber: 'Gerber-Daten erzeugen', Bestueckung: 'Bestückungsdaten erzeugen', Paket: 'Fertigungspaket', Pruefen: 'Projekt prüfen' };
    this.setProject(pro);
    App.go('tools');
    this.show(map[tool] || 'Gerber-Daten erzeugen');
    status('Projekt übernommen – Einstellungen prüfen und starten');
  },

  // ------------------------------------------------------------ Starten
  async doBom() {
    let p = (this.v.bomPath || '').trim().replace(/^"|"$/g, '');
    if (!p || !(await invoke('path_info', { path: p })).exists) {
      if (p) await msg.warn('Datei nicht gefunden:\n' + p);
      if (!await this.browseBom()) return;
      p = this.v.bomPath;
    }
    Settings.set('LastBom', p);
    const pr = this.projectOf(p);
    const bdir = pr ? pr.dir : P.dir(p);
    const name = pr ? pr.name : P.stem(p);
    const ex = async x => (await invoke('path_info', { path: P.join(bdir, x) })).exists;
    const out = P.name(bdir).toLowerCase() === 'cad-data' ? P.join(P.dir(bdir), 'production', 'bom')
      : !(await ex('production')) && await ex('bom') ? P.join(bdir, 'bom') : P.join(bdir, 'production', 'bom');   // alte Projekte: \\bom
    const sel = BOM_FILES.filter(x => this.v.bomFiles.has(x.key));
    if (!sel.length) { msg.info('Bitte mindestens eine Datei wählen.'); return; }
    const has = k => this.v.bomFiles.has(k);
    this.run('BOM erzeugen', 'Export_BOM.ps1', [
      ['-Pfad', p], ['-Platinen', String(this.v.platinen || 1)], ['-LibraryRoot', App.lib], ['-Dateien', sel.map(x => x.key).join(',')],
    ].concat(this.v.bomOpen ? [] : [['-KeinOrdner']])
      .concat(this.v.bomOwn ? [['-EigenesLager', Lager.file()]] : []), () => Projects.reload(), null, async () => ({
      lines: [['Projekt', name], ['Revision', (await this.revisionOf(pr)) || '–'], ['Anzahl Platinen', String(this.v.platinen || 1)], ['Eigenes Lager', this.v.bomOwn ? 'abgezogen' : 'nicht berücksichtigt'], ['Gespeichert in', out],
        ['Dateien', sel.map(x => `${name}${x.file}  (${x.label})`).join('\n')]],
      folder: out,
      url: has('LCSC') ? 'https://www.lcsc.com/bom' : has('Mouser') ? 'https://www.mouser.de/BOMTool/' : null,
      urlLabel: has('LCSC') ? 'LCSC-BOM-Tool öffnen' : 'Mouser-BOM-Tool öffnen',
    }));
  },

  async doFertigung(action) {
    let p = (this.v.projPath || '').trim().replace(/^"|"$/g, '');
    if (!p || !(await invoke('path_info', { path: p })).exists) {
      if (p) await msg.warn('Datei nicht gefunden:\n' + p);
      if (!await this.browseProject()) return;
      p = this.v.projPath;
    }
    this.setProject(p);
    const pr = this.projectOf(p);
    const name = pr ? pr.name : P.name(p), pdir = pr ? pr.dir : p, od = await outDirs(pdir), fert = od.cam;
    const a = [['-Aktion', action], ['-Pfad', p], ['-LibraryRoot', App.lib]];
    if (action === 'Gerber') {
      const fm = GERBER_FORMATS.filter(x => this.v.gerberFormats.has(x.key));
      if (!fm.length) { msg.info('Bitte mindestens ein Format wählen.'); return; }
      a.push(['-Format', fm.map(x => x.key).join(',')]);
      if (!this.v.gerberDrc) a.push(['-KeinDRC']);
      if (!this.v.gerberZip) a.push(['-KeinZip']);
      if (!this.v.gerberOpen) a.push(['-KeinOrdner']);
      const lines = [['Projekt', name], ['Revision', (await this.revisionOf(pr)) || '–'], ['Formate', fm.map(x => x.label).join(', ')], ['Gespeichert in', fm.map(x => P.join(fert, x.dir)).join('\n')]];
      const zips = fm.filter(x => x.key !== 'ODB');
      if (this.v.gerberZip && zips.length) lines.push(['ZIP zum Hochladen', zips.map(x => P.join(fert, `${name}_${x.dir}.zip`)).join('\n')]);
      lines.push(['Designregeln (DRC)', this.v.gerberDrc ? 'geprüft, ohne Fehler' : 'nicht geprüft']);
      this.run('Gerber-Daten erzeugen', 'Manufacturing.ps1', a, () => Projects.reload(), null, () => ({ lines, folder: fm.length === 1 ? P.join(fert, fm[0].dir) : fert }));
    } else {
      a.push(['-Format', this.v.posFormat]);
      if (this.v.posSmd) a.push(['-NurSMD']);
      if (!this.v.posDnp) a.push(['-MitDNP']);
      if (!this.v.posOpen) a.push(['-KeinOrdner']);
      const bdir = P.join(od.prod, 'bestueckung');
      const files = this.v.posFormat === 'JLCPCB'
        ? `${name}_CPL_JLCPCB.csv  (Bestückungsdatei)\n${name}_BOM_JLCPCB.csv  (passende Stückliste)` : `${name}_Bestueckung.csv`;
      const opts = [this.v.posSmd ? 'nur SMD' : 'SMD und THT', this.v.posDnp ? 'ohne DNP' : 'mit DNP'].join(', ');
      const rev = (await this.revisionOf(pr)) || '–';
      this.run('Bestückungsdaten erzeugen', 'Manufacturing.ps1', a, () => Projects.reload(), null, () => ({
        lines: [['Projekt', name], ['Revision', rev], ['Format', this.v.posFormat], ['Bauteile', opts], ['Gespeichert in', bdir], ['Dateien', files]],
        folder: bdir,
      }));
    }
  },

  // Preisstaffel: Wert aus den Einstellungen, ohne eigene Angabe die Staffel der Bibliothek
  priceQty() { return this.v.menge || Parts.lastMenge; },
  mengeChanged() { return !!Parts.lastMenge && this.priceQty() !== Parts.lastMenge; },
  async setPriceQty(n) {
    this.v.menge = n;
    Parts.updatePriceState();              // Bibliothek ohne Preise: Anzeige folgt der Einstellung
    Parts.render();
    await Settings.set('TauriPriceQty', String(n));
    if (this.current === 'Preise & Lager prüfen' && !this.running) this.show(this.current);
    if (this.onQty) this.onQty();
  },
  // Rückfrage bei neuer Preisstaffel: sie gilt immer für die ganze Bibliothek, also müssen alle Bauteile aktualisiert werden
  askPriceQty(n, kicadOpen) {
    const old = nf0.format(Parts.lastMenge), neu = nf0.format(n);
    return dialog({
      kind: 'question', title: 'Neue Preisstaffel',
      text: `Die Preisstaffel wird von ${old} auf ${neu} Stück geändert. Dafür müssen jetzt alle Bauteile neu abgefragt und in die Bibliothek eingetragen werden.`
        + `\n\nBeim Abbrechen wird die Änderung zurückgezogen und es bleibt bei ${old} Stück.`
        + (kicadOpen ? '\n\nKiCad ist geöffnet: danach in KiCad die Bibliotheken neu laden.' : ''),
      buttons: [{ label: 'Alle Bauteile aktualisieren', value: true, primary: true }, { label: 'Abbrechen', value: false }],
    });
  },
  qtyKept() { return `Die Änderung der Preisstaffel wurde zurückgezogen, es bleibt bei ${nf0.format(Parts.lastMenge)} Stück.`; },
  // neue Preisstaffel aus den Einstellungen: gespeichert wird sie erst, wenn alle Bauteile aktualisiert sind (settlePriceQty).
  // Liefert false, wenn die Änderung zurückgezogen wurde.
  async changePriceQty(n) {
    if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); return false; }
    // Bibliothek hat diese Staffel schon oder enthält nichts, was abgefragt werden könnte
    if (n === Parts.lastMenge || !Parts.all.some(priceable)) { await this.setPriceQty(n); return true; }
    if (await this.doPrices({ all: true, menge: n })) return true;
    toast(this.qtyKept());
    return false;
  },
  // nach dem Lauf mit neuer Staffel: übernehmen, wenn sie in der Bibliothek steht, sonst (Abbruch, Fehler) zurückziehen
  async settlePriceQty(n) {
    this.pendingQty = 0;
    if (Parts.lastMenge !== n) this.exitNote = this.qtyKept();
    await this.setPriceQty(Parts.lastMenge);
  },

  // Läuft gerade „Preise & Lager prüfen“? Dann sind die Abfragen bei LCSC / Mouser im Library Desktop gesperrt.
  querying() { return !!this.running && this.runTitle === 'Preise & Lager prüfen'; },

  // ein Bauteil aus dem Reiter Bauteile abfragen (Rechtsklickmenü): läuft im Hintergrund, der Reiter bleibt offen
  queryPart(p) { return this.doPrices({ parts: [partKey(p)], quiet: p.symbol }); },

  // o.all: alle Bauteile, unabhängig von der Auswahl im Werkzeug (automatische Preisprüfung)
  // o.menge: neue Preisstaffel aus den Einstellungen (mit Rückfrage)
  // o.parts: nur diese Bauteile (Bibliothek:Symbol); o.quiet: Name für die Meldung, ohne Wechsel zu „Werkzeuge“ und ohne Ergebnisfenster
  // Liefert true, wenn die Prüfung gestartet wurde
  async doPrices(o = {}) {
    if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); return; }
    if (!await partsAvailable('lcsc')) return;
    const scope = o.all ? 'all' : o.parts ? 'parts' : this.v.priceScope;
    const keys = o.parts || (scope === 'all' ? [] : this.priceKeys());
    if (scope !== 'all' && !keys.length) { msg.info(scope === 'libs' ? 'Bitte mindestens eine Bauteilgruppe wählen.' : 'Bitte mindestens ein Bauteil wählen.'); return; }
    let partial = scope !== 'all', menge = o.menge || this.priceQty();
    // Die Preisfelder tragen die Staffel im Namen: eine neue Staffel gilt immer für die ganze Bibliothek
    const newTier = menge !== Parts.lastMenge;
    const extra = [];
    const running = await invoke('running_kicad');
    if (newTier && (partial || o.menge)) {
      if (!await this.askPriceQty(menge, running.length > 0)) {
        if (!o.menge) { await this.setPriceQty(Parts.lastMenge); toast(this.qtyKept()); }
        return;
      }
      if (partial) { partial = false; o = {}; }
      if (running.length) extra.push(['-Ja']);
    }
    let nicht = !this.v.eintragen && !newTier && (!o.quiet || !!o.bg);
    if (o.bg && !nicht) extra.push(['-Ja']);      // im Hintergrund nie nachfragen, auch wenn KiCad erst während der Prüfung geöffnet wird
    if (newTier && running.length && !extra.length) {
      const ok = await dialog({
        kind: 'question', title: 'KiCad ist geöffnet',
        text: `Mit der neuen Preisstaffel (${nf0.format(menge)} Stück) müssen alle Preise in die Bibliothek eingetragen werden.\n\nDanach in KiCad die Bibliotheken neu laden.`,
        buttons: [{ label: 'Eintragen', value: true, primary: true }, { label: 'Nicht starten', value: false }],
      });
      if (!ok) return;
      extra.push(['-Ja']);
    } else if (!newTier && !nicht && running.length && !o.bg) {
      const r = await dialog({
        kind: 'question', title: 'KiCad ist geöffnet',
        text: 'Sollen die neuen Preise und Lagerbestände trotzdem in die Bibliothek eingetragen werden?\n\nDanach in KiCad die Bibliotheken neu laden.',
        buttons: [{ label: 'Eintragen', value: 'yes', primary: true }, { label: 'Nur Bericht', value: 'no' }, { label: 'Abbrechen', value: 'cancel' }],
      });
      if (r === 'cancel') return;
      if (r === 'yes') extra.push(['-Ja']); else nicht = true;
    }
    const a = [['-LibraryRoot', App.lib], ['-Menge', String(menge)], ['-LagerMin', String(this.v.lagerMin)]];
    const shown = this.v.browser && !o.quiet;      // das Skript öffnet den Bericht selbst im Browser
    if (!shown) a.push(['-KeinBrowser']);
    if (nicht) a.push(['-NichtEintragen']);
    a.push(...extra);
    const envs = {};
    // Auswahl als Umgebungsvariable (eine Zeile je Bibliothek bzw. Bauteil), Symbolnamen können Sonderzeichen enthalten
    if (partial && scope === 'libs') envs.KED_PRICE_LIBS = [...this.v.priceLibs].join('\n');
    else if (partial) envs.KED_PRICE_PARTS = keys.join('\n');
    let key = this.v.mouser ? await invoke('get_secret', { key: 'MouserApiKey' }) : '';
    if (this.v.mouser && (key || !o.bg)) {       // im Hintergrund ohne Key: nur LCSC, nicht nach dem Key fragen
      if (!key) {
        await msg.info('Für die Mouser-Abfrage fehlt noch der API-Key. Bitte im nächsten Fenster eintragen (oder das Häkchen bei Mouser entfernen).');
        if (!await this.editMouserKey()) return;
        key = await invoke('get_secret', { key: 'MouserApiKey' });
        if (!key) return;
      }
      a.push(['-Mouser']);
      envs.KED_MOUSER_KEY = key;
    }
    const min = this.v.lagerMin;
    const what = !partial ? 'alle' : scope === 'libs' ? `${[...this.v.priceLibs].join(', ')}  (${keys.length})` : keys.length <= 5 ? keys.map(k => k.slice(k.indexOf(':') + 1)).join(', ') : `${keys.length} ausgewählte`;
    this.pendingQty = newTier ? menge : 0;
    const started = await this.run('Preise & Lager prüfen', 'Check_Prices.ps1', a, async () => {
      // Grenzwert während der Prüfung geändert: den neuen Bericht gleich anpassen
      if (this.v.lagerMin !== min) await ReportColors.all(this.v.lagerMin).catch(() => {});
      // komplette Ausgabe als Protokoll neben den Berichten ablegen
      try { if (App.logDir) await invoke('write_text', { path: P.join(App.logDir, 'last_run_log.txt'), text: this.plain }); } catch { /* egal */ }
      Hist.data = null;
      await App.refreshAll();
      if (newTier) await this.settlePriceQty(menge);
      if (Parts.detail) Parts.renderDetail(Parts.cur);
    }, envs, () => {
      const r = (App.reports || [])[0];          // neuester Bericht, auch ein Teilbericht
      return {
        lines: [['Bauteile', what], ['Preisstaffel', nf0.format(menge) + ' Stück'], ['Lieferanten', this.v.mouser ? 'LCSC und Mouser' : 'LCSC'],
          ['In die Bibliothek eingetragen', nicht ? 'nein (nur Bericht)' : 'ja – in KiCad die Bibliotheken neu laden'],
          ['Bericht', r ? r.path : App.logDir]],
        file: r ? r.path : null, fileLabel: 'Bericht öffnen', openFile: shown ? showReport : null,
      };
    }, o.quiet, o.bg ? { write: !nicht } : null);
    if (!started && newTier) await this.settlePriceQty(menge);
    return started;
  },

  async editMouserKey() {
    const cur = await invoke('get_secret', { key: 'MouserApiKey' });
    const v = await formDialog({
      title: 'Mouser-API-Key',
      text: 'Mit dem Key fragt „Preise & Lager prüfen“ auch Preis und Lagerbestand bei Mouser ab, für alle Bauteile mit MPN (offizielle Mouser Search API).',
      kind: 'info', ok: 'Speichern',
      fields: [
        { id: 'key', label: 'API-Key (Search API):', type: 'password', value: cur || '' },
        { id: 'show', type: 'check', label: 'Key anzeigen', value: false, onInit: form => {
          const c = $('[data-id="show"]', form), k = $('[data-id="key"]', form);
          c.onchange = () => { k.type = c.checked ? 'text' : 'password'; };
        } },
        { id: 'note', type: 'note', html: 'Der Key wird nur auf diesem PC gespeichert – verschlüsselt für dein Windows-Benutzerkonto – und nie in die Bibliothek oder das Git-Repository geschrieben.<br><a href="#" data-href="https://www.mouser.de/api-search/">Search API bei Mouser beantragen bzw. Key nachsehen</a>' },
      ],
      extraButtons: cur ? [{ label: 'Key entfernen', value: 'remove', danger: true }] : [],
      validate: v => v.key.trim() ? null : 'Bitte den Key eintragen.',
    });
    if (!v) return false;
    if (v.__button === 'remove') {
      await invoke('set_secret', { key: 'MouserApiKey', value: '' });
      status('Mouser-API-Key entfernt');
      await App.refreshOverview();
      return false;
    }
    try { await invoke('set_secret', { key: 'MouserApiKey', value: v.key.trim() }); }
    catch (e) { msg.error('Der Key konnte nicht gespeichert werden:\n' + e); return false; }
    this.v.mouser = true;
    Settings.set('UseMouser', '1');
    App.useMouser = true;
    status('Mouser-API-Key gespeichert');
    if (this.current === 'Preise & Lager prüfen') this.show(this.current);
    await App.refreshOverview();
    return true;
  },

  // dir: Ordner der KiCad-Installation, daraus kommen die Standardbibliotheken für noch fehlende Bibliothekstabellen
  setupArgs(ver, dir) { return [['-LibraryRoot', App.lib], ['-KicadVersion', ver]].concat(dir ? [['-KicadDir', dir]] : []); },
  async doSetup() {
    // ob KiCad läuft, prüft das Skript selbst und bricht dann mit einer Meldung im Protokoll ab
    const vs = this.kicadVersions();
    const ver = (vs.some(x => x.v === this.v.kiVer) ? this.v.kiVer : (vs[0] && vs[0].v)) || '';
    if (!ver) { KiCad.offer(); return; }
    this.run('KiCad einrichten', 'Setup_KiCad.ps1', this.setupArgs(ver, (vs.find(x => x.v === ver) || {}).dir), () => App.refreshAll(), null, () => ({
      lines: [['KiCad-Version', ver], ['KICAD_LIBRARY', App.lib], ['Eingetragen in', '%APPDATA%\\kicad\\' + ver + '  (kicad_common.json, sym-lib-table, fp-lib-table)'],
        ['Nächster Schritt', 'KiCad starten – Bibliotheken, Vorlagen und Zeichnungsrahmen sind verfügbar']],
    }));
  },

  // ------------------------------------------------------------ Ausführen
  // info(): liefert nach dem Lauf die Angaben für das Ergebnisfenster ({lines:[[Bezeichnung, Wert]], folder, file, url})
  // Liefert true, wenn das Werkzeug gestartet ist.
  // quiet: Name für die Meldung am Ende; der Reiter wird nicht gewechselt und es erscheint kein Ergebnisfenster (nur bei Fehlern)
  // bg: läuft ganz im Hintergrund, auch Fehler erscheinen nur als kurze Meldung ({ write } = Preise werden in die Bibliothek eingetragen)
  async run(title, script, args, after, envs, info, quiet, bg) {
    if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); return; }
    this.resultInfo = info || null;
    if (!App.scriptsDir) { msg.error('Die Skripte sind nicht verfügbar.' + (App.scriptsError ? '\n\n' + App.scriptsError : '')); return; }
    this.quiet = quiet || '';
    this.bg = bg || null;
    if (!quiet) App.go('tools');
    $('#log').innerHTML = '';
    this.plain = '';
    this.count = null;
    this.runTitle = title;
    this.after = after;
    this.stopRequested = false;
    this.exitNote = '';
    this.runStart = Date.now();
    sessionStorage.setItem('KedRun', JSON.stringify({ title, quiet: this.quiet, bg: this.bg, start: this.runStart, menge: this.pendingQty || 0 }));
    const d = new Date();
    this.append('Cyan', `== ${title}   ${today()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())} ==\n\n`);
    this.setRunning(true);
    try {
      await invoke('run_tool', { script, args, envs: envs || {} });
      return true;
    } catch (e) {
      this.append('Red', 'FEHLER beim Start: ' + e + '\n');
      if (bg) this.bgFailed();
      else if (quiet) msg.error('FEHLER beim Start: ' + e);
      this.after = null;
      this.setRunning(false);
      return false;
    }
  },

  // Oberfläche wurde neu geladen, während ein Werkzeug läuft: Name und Zustand wiederherstellen, damit Anzeige
  // und Abschlussmeldung stimmen (die Angaben für das Ergebnisfenster sind dann nicht mehr vorhanden)
  async resume() {
    if (!await invoke('tool_running').catch(() => false)) return;
    let r = {};
    try { r = JSON.parse(sessionStorage.getItem('KedRun')) || {}; } catch { /* ohne Angaben */ }
    this.runTitle = r.title || 'Werkzeug';
    this.quiet = r.quiet || '';
    this.bg = r.bg || null;
    this.runStart = r.start || Date.now();
    this.pendingQty = r.menge || 0;
    this.after = async () => { Hist.data = null; await App.refreshAll(); if (r.menge) await this.settlePriceQty(r.menge); };
    $('#log').innerHTML = '';
    this.setRunning(true);
  },

  // beim Öffnen des Reiters: letzte Zeile der Ausgabe zeigen
  scrollLog() { const log = $('#log'); if (log) log.scrollTop = log.scrollHeight; },

  // wie run(), liefert aber den Ausgang: 0 = ok, >0 Fehler, -1 nicht gestartet, -2 abgebrochen (ohne Ergebnisfenster)
  // quiet: Name für Meldungen, der Reiter wird dann nicht gewechselt (siehe run)
  runWait(title, script, args, envs, quiet) {
    return new Promise(resolve => {
      if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); resolve(-1); return; }
      this._wait = resolve;
      this.run(title, script, args, null, envs, null, quiet).then(() => {
        if (!this.running && this._wait) { const w = this._wait; this._wait = null; w(-1); }
      });
    });
  },

  // automatische Preisprüfung: wie „Preise & Lager prüfen“, ohne den Bericht im Browser zu öffnen
  // bg: im Hintergrund, ohne Wechsel zu „Werkzeuge“ und ohne Fenster (Rückfragen, Ergebnis, Fehler), nur kurze Meldungen
  async autoPrices(bg) {
    if (this.running) return;
    if (bg) return this.doPrices({ all: true, quiet: 'Automatische Preisprüfung', bg: true });
    App.go('tools');
    this.show('Preise & Lager prüfen');
    const kb = this.v.browser;
    this.v.browser = false;
    try { await this.doPrices({ all: true }); } finally { this.v.browser = kb; }
  },

  setRunning(r) {
    this.running = r;
    this.syncRun();
    const stop = $('#btnStop');
    // neue Preisstaffel: alle Bauteile müssen aktualisiert werden, der Lauf lässt sich hier nicht abbrechen
    const forced = r && !!this.pendingQty;
    if (stop) { stop.disabled = !r || forced; stop.title = forced ? 'Bei einer neuen Preisstaffel müssen alle Bauteile aktualisiert werden, Abbrechen ist hier nicht möglich.' : ''; }
    const st = $('#runState');
    if (st) { st.classList.toggle('busy', r); $('#runLabel').textContent = r ? 'Läuft: ' + this.runTitle + ' …' : 'Bereit'; }
    $('#navRunning').hidden = !r;
    $('#statusDot').classList.toggle('busy', r);
    if (r) status(this.runTitle + ' läuft …', true);
    LibDesk.syncQueryLock();
    if (this.onQty) this.onQty();
  },

  append(color, text) {
    if (!text) return;
    const log = $('#log');
    const atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 40;
    const span = document.createElement('span');
    if (color) span.className = 'c-' + color;
    // Webadressen anklickbar machen
    const parts = text.split(/(https?:\/\/[^\s"'<>]+)/g);
    parts.forEach((p, i) => {
      if (i % 2) { const a = document.createElement('a'); a.textContent = shortUrl(p, 60); a.title = p; a.href = '#'; a.onclick = e => { e.preventDefault(); openPath(p); }; span.appendChild(a); }
      else if (p) span.appendChild(document.createTextNode(p));
    });
    log.appendChild(span);
    this.plain += text;
    if (atEnd) log.scrollTop = log.scrollHeight;
  },

  onOutput(chunks) {
    chunks.forEach(c => {
      // Countdown (Zeichen 3 am Anfang, Wait-Countdown in Check_Prices.ps1): die Zeile ersetzt die vorige
      const count = c.text.startsWith('\x03'), text = count ? c.text.slice(1) : c.text;
      if (count && this.count) {
        this.count.span.textContent = text;
        this.plain = this.plain.slice(0, this.count.at) + text;
        return;
      }
      const at = this.plain.length;
      this.append(c.color, text);
      this.count = count ? { span: $('#log').lastElementChild, at } : null;
    });
    if (this.watch) this.watch();
  },

  async onExit(code) {
    const ms = Date.now() - this.runStart;
    const dur = Math.floor(ms / 60000) + ':' + pad2(Math.floor(ms / 1000) % 60) + ' min';
    if (this.stopRequested) this.append('Yellow', `\n== ${this.runTitle} abgebrochen (${dur}) ==\n`);
    else if (code === 0) this.append('Green', `\n== ${this.runTitle} fertig (${dur}) ==\n`);
    else this.append('Red', `\n== ${this.runTitle} beendet mit Fehlercode ${code} (${dur}) ==\n`);
    this.setRunning(false);
    const t = new Date();
    status(this.runTitle + (this.stopRequested ? ' abgebrochen' : code === 0 ? ' fertig' : ' mit Fehlern beendet') + '  –  ' + pad2(t.getHours()) + ':' + pad2(t.getMinutes()));
    const a = this.after;
    this.after = null;
    if (a) { try { await a(); } catch (e) { this.append('Red', 'FEHLER: ' + e + '\n'); } }
    if (this._wait) {
      const w = this._wait;
      this._wait = null;
      this.resultInfo = null;
      w(this.stopRequested ? -2 : (code !== 0 || this.plain.includes('FEHLER')) ? (code || 1) : 0);
      return;
    }
    // Skripte fangen Fehler teils selbst ab -> auch "FEHLER" im Protokoll beachten
    const err = code !== 0 || this.plain.includes('FEHLER');
    let inf = null;
    try { inf = this.resultInfo ? await this.resultInfo() : null; } catch { inf = null; }
    this.resultInfo = null;
    const table = ls => ls && ls.length ? '<div class="d-info">' + ls.map(([k, v]) => `<div class="k">${esc(k)}</div><div class="v">${esc(v).replace(/\\/g, '\\<wbr>').replace(/\n/g, '<br>')}</div>`).join('') + '</div>' : '';
    const note = this.exitNote ? `<div style="margin-top:8px">${esc(this.exitNote)}</div>` : '';
    if (this.stopRequested) {
      dialog({ kind: 'warning', title: 'Abgebrochen', html: `„${esc(this.runTitle)}“ wurde abgebrochen. Bereits erzeugte Dateien können unvollständig sein.${note}` });
      return;
    }
    if (err && this.bg) { this.bgFailed(); return; }
    if (err) {
      const proj = inf && inf.lines ? inf.lines.filter(l => l[0] === 'Projekt') : [];
      dialog({ kind: 'error', title: 'Mit Fehlern beendet', html: `„${esc(this.runTitle)}“ ist mit Fehlern beendet.${table(proj)}<div class="muted" style="margin-top:8px">Die Details stehen im Protokoll unter Werkzeuge.</div>${note}` });
      return;
    }
    if (this.quiet) { const t2 = this.bg && !this.bg.write ? `${this.quiet}: neuer Bericht erstellt` : `${this.quiet}: Preise und Lagerbestand aktualisiert`; status(t2); toast(t2); if (this.bg && this.bg.write && (await invoke('running_kicad').catch(() => [])).length) toast('KiCad ist geöffnet: dort die Bibliotheken neu laden'); return; }
    this.showResult(inf);
  },
  bgFailed() {
    const t = 'Automatische Preisprüfung fehlgeschlagen, Details unter Werkzeuge';
    status(t);
    toast(t, true);
  },

  async showResult(inf) {
    const table = ls => ls && ls.length ? '<div class="d-info">' + ls.map(([k, v]) => `<div class="k">${esc(k)}</div><div class="v">${esc(v).replace(/\\/g, '\\<wbr>').replace(/\n/g, '<br>')}</div>`).join('') + '</div>' : '';
    const buttons = [];
    if (inf && inf.file) buttons.push({ label: inf.fileLabel || 'Datei öffnen', value: 'file' });
    if (inf && inf.folder) buttons.push({ label: 'Ordner öffnen', value: 'folder' });
    if (inf && inf.url) buttons.push({ label: inf.urlLabel || 'Im Browser öffnen', value: 'url' });
    buttons.push({ label: 'OK', value: 'ok', primary: true });
    const kind = (inf && inf.kind) || 'success';
    const r = await dialog({ kind, title: inf && inf.title || 'Fertig', wide: true, buttons, defaultValue: 'ok',
      html: `„${esc(this.runTitle)}“ wurde ${kind === 'success' ? 'erfolgreich ' : ''}abgeschlossen.${inf && inf.html ? inf.html.replace(/>\s+</g, '><') : ''}${table(inf && inf.lines)}${inf && inf.note ? `<div class="muted" style="margin-top:8px">${esc(inf.note)}</div>` : ''}` });
    if (r === 'file') (inf.openFile || openPath)(inf.file);
    else if (r === 'folder') showInExplorer(inf.folder);
    else if (r === 'url') openPath(inf.url);
  },

  async stop() {
    if (!this.running || this.pendingQty) return;
    if (!await msg.ask(this.runTitle + ' wirklich abbrechen?')) return;
    this.stopRequested = true;
    invoke('stop_tool');
  },

  async saveLog() {
    const f = await pickDialog('pick_save', { title: 'Protokoll speichern', name: 'Protokoll_' + stamp() + '.txt', filter: 'Textdatei', exts: ['txt'] });
    if (!f) return;
    try { await invoke('write_text', { path: f, text: this.plain }); toast('Protokoll gespeichert'); }
    catch (e) { msg.warn(String(e)); }
  },
};
