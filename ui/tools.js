// Werkzeuge: Auswahl, Einstellungen je Werkzeug, Skriptstart mit farbigem Protokoll
const TOOL_ORDER = ['BOM exportieren', 'Gerber-Daten erzeugen', 'Bestückungsdaten erzeugen', 'Fertigungspaket', 'Projekt prüfen', 'Preise prüfen', 'Neues Bauteil', 'Bibliothek prüfen', 'Entwicklungswerkzeuge', 'KiCad einrichten'];
const TOOL_ICONS = {
  'BOM exportieren': 'cart', 'Gerber-Daten erzeugen': 'layers', 'Bestückungsdaten erzeugen': 'chip', 'Preise prüfen': 'chart',
  'Bibliothek laden': 'download', 'GitHub': 'git', 'Entwicklungswerkzeuge': 'wrench', 'KiCad einrichten': 'kicad',
  'Fertigungspaket': 'archive', 'Projekt prüfen': 'check', 'Neues Bauteil': 'plus', 'Bibliothek prüfen': 'search',
};
const TOOL_DESC = {
  'BOM exportieren': 'Erzeugt aus einem Schaltplan (.kicad_sch oder .kicad_pro) im Unterordner „bom“ die Stückliste im gewählten Format und eine Kostenübersicht. Die Datei kann auch auf das Fenster gezogen werden.',
  'Gerber-Daten erzeugen': 'Fertigungsdaten der Leiterplatte (.kicad_pcb) für den Leiterplattenhersteller.',
  'Bestückungsdaten erzeugen': 'Pick-&-Place-Daten aller Bauteile der Leiterplatte.',
  'Preise prüfen': 'Fragt Preis und Lagerbestand aller Bauteile ab, trägt sie in die Symbole ein und speichert einen Bericht (HTML) unter .misc\\app-tauri\\log.',
  'Bibliothek laden': 'Lädt fehlende Footprints und 3D-Modelle (KiCad 10.0.8) sowie die Datenblätter (LCSC/Hersteller) in den Bibliotheksordner. Vorhandene Dateien werden übersprungen.',
  'GitHub': 'Versionsverwaltung der Bibliothek: Stand prüfen, Änderungen von GitHub holen und eigene Änderungen hochladen (Commit + Push). Braucht Git für Windows.',
  'Entwicklungswerkzeuge': 'Pflege der Bibliothek selbst: fehlende Footprints, 3D-Modelle und Datenblätter laden und den Stand mit GitHub abgleichen. Da hierüber die Dateien der Bibliothek und auf GitHub geändert werden, ist der Zugriff mit einem Passwort geschützt.',
  'Fertigungspaket': 'Alles für die Fertigung mit einem Klick: Gerber- und Bohrdaten, Bestückungsdaten, Stückliste, Schaltplan als PDF und 3D-Modell (STEP) – in einem Ordner mit Revision und Datum und als ZIP.',
  'Projekt prüfen': 'Ampel vor dem Bestellen: Schaltplan (ERC), Leiterplatte (DRC und Abgleich mit dem Schaltplan), LCSC-Nummern, Preise, Lager für die gewünschte Platinenanzahl, aktuelle Gerber-Daten – dazu die Kosten.',
  'Neues Bauteil': 'Legt eine Variante eines vorhandenen Bauteils an: LCSC-Nummer eingeben, die Daten (Hersteller, MPN, Gehäuse, Datenblatt, Preis, Lager) kommen von LCSC. Grafik und Pins stammen von einem Symbol, das schon in der Bibliothek steht, und der Footprint muss ebenfalls schon vorhanden sein – für Bauteile ohne passendes Symbol oder ohne Footprint geht das hier nicht (die zuerst in KiCad bzw. über „Bibliothek laden“ anlegen).',
  'Bibliothek prüfen': 'Sucht Fehler in der Bibliothek: fehlende Felder, Footprints, 3D-Modelle und Datenblätter, doppelte LCSC-Nummern, Bauteile ohne Preis oder knapp am Lager, unbenutzte Symbole und Footprints.',
  'KiCad einrichten': 'Trägt KICAD_LIBRARY, alle Symbol- und Footprint-Bibliotheken, Vorlagen und Zeichnungsrahmen in KiCad ein (bestehende Einträge bleiben erhalten). KiCad muss dafür geschlossen sein.',
};

const Tools = {
  current: null,
  running: false,
  runTitle: '',
  after: null,
  stopRequested: false,
  runStart: 0,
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
      menge: 500, mengeInit: false,
      lagerMin: parseInt(await g('TauriLagerMin', '1000'), 10) || 1000,
      bomOwn: (await g('TauriBomOwn', '0')) === '1', bomMouser: (await g('TauriBomMouser', '0')) === '1',
      pkgFormat: (await g('TauriPkgFormat', 'JLCPCB')) === 'Standard' ? 'Standard' : 'JLCPCB', pkgDrc: true, pkgStep: true, pkgOpen: true,
      pcbCost: parseFloat(await g('TauriPcbCost', '0')) || 0, asmCost: parseFloat(await g('TauriAsmCost', '0')) || 0, chkOwn: true,
      npCode: '', npData: null, npLib: '', npTemplate: '', npName: '', npValue: '', npFp: '', npDesc: '',
      mouser: (await g('UseMouser', '1')) !== '0',
      nurBericht: false, keinBrowser: false,
      force: false,
      commit: '',
      kiVer: '10.0',
    };
    this.v.devTab = await g('TauriDevTab', 'load');
    this.v.gitRelease = (await g('TauriGitRelease', '1')) !== '0';
    let last = await g('SelectedTool', TOOL_ORDER[0]);
    // bis 2.1.x eigene Werkzeuge, jetzt unter „Entwicklungswerkzeuge“
    if (last === 'GitHub' || last === 'Bibliothek laden') { this.v.devTab = last === 'GitHub' ? 'git' : 'load'; last = 'Entwicklungswerkzeuge'; }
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
      'BOM exportieren': this.formBom, 'Gerber-Daten erzeugen': this.formGerber, 'Bestückungsdaten erzeugen': this.formPos,
      'Preise prüfen': this.formPrices, 'Entwicklungswerkzeuge': this.formDev, 'KiCad einrichten': this.formSetup,
      'Fertigungspaket': this.formPackage, 'Projekt prüfen': this.formCheck, 'Neues Bauteil': this.formNewPart, 'Bibliothek prüfen': this.formLint,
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
  browse(onClick) {
    const b = h(`<button class="icon-btn" title="Durchsuchen …" style="border:1px solid var(--border-strong);background:var(--surface)">${icon('folderOpen')}</button>`);
    b.onclick = onClick;
    return b;
  },
  section(text, n) { return h(`<div class="section">${n ? `<span class="num">${n}</span>` : ''}${esc(text)}</div>`); },
  info(text) { return h(`<div class="info-box">${esc(text)}</div>`); },
  runBtn(text, fn) {
    const r = h(`<div class="run-row"><button class="btn primary big run">${icon('play')}${esc(text)}</button></div>`);
    r.firstElementChild.onclick = fn;
    return r;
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
      this.row('Format:', this.select('bomFormat', [['LCSC', 'LCSC  –  zum Hochladen im LCSC-BOM-Tool']])),
      this.row('Anzahl Platinen:', this.input('platinen', { type: 'number', min: 1 })),
      this.info('Für wie viele Platinen bestellt wird: Die Stückzahl jeder Position ist „Menge pro Platine × Anzahl Platinen“. Damit rechnen die Bestellmengen in der LCSC-Datei, die Kosten und die Lagerprüfung.'),
      this.check('bomOwn', 'Eigenes Lager von der Bestellmenge abziehen', v => Settings.set('TauriBomOwn', v ? '1' : '0')),
      this.check('bomMouser', 'Zusätzlich Mouser-Bestellliste (CSV für das Mouser-BOM-Tool)', v => Settings.set('TauriBomMouser', v ? '1' : '0')),
      this.check('bomOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('BOM exportieren', () => this.doBom()));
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
      const rev = /^\d{1,3}$/.test(P.name(pr.dir)) ? P.name(pr.dir) : '';
      html = `${icon(problem ? 'alert' : 'project')}<div><div class="pb-name">Projekt: ${esc(pr.name)}${rev ? ` <span class="pb-rev">Revision ${esc(rev)}</span>` : ''}</div>`
        + `<div class="muted small">${esc(pr.dir).replace(/\\/g, '\\<wbr>')}</div>${problem ? `<div class="warn-text small">${esc(problem)}</div>` : ''}</div>`;
    }
    if (gen !== el._gen) return;
    el.className = 'proj-badge' + (cls ? ' ' + cls : '');
    el.innerHTML = html;
  },

  formGerber(b) {
    b.append(
      this.projectRow(),
      this.row('Format:', this.select('gerberFormat', [['Standard', 'Standard  –  RS-274X mit X2-Attributen'], ['JLCPCB', 'JLCPCB  –  nach JLCPCB-Empfehlung']], v => Settings.set('GerberFormat', v))),
      this.info('Erzeugt alle Kupfer-, Lötstopp-, Pasten-, Bestückungsdruck- und Umrisslagen, die Bohrdaten (Excellon, PTH/NPTH getrennt) und den Bohrplan im Revisionsordner unter „cam-data“.'),
      this.check('gerberDrc', 'Vorher Designregeln prüfen (DRC), bei Fehlern abbrechen'),
      this.check('gerberZip', 'Alle Dateien zusätzlich als ZIP packen (zum Hochladen)'),
      this.check('gerberOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('Gerber-Daten erzeugen', () => this.doFertigung('Gerber')));
  },

  formPos(b) {
    b.append(
      this.projectRow(),
      this.row('Format:', this.select('posFormat', [['Allgemein', 'Allgemein  –  alle Bauteildaten (CSV)'], ['JLCPCB', 'JLCPCB  –  CPL-Datei + passende BOM']], v => Settings.set('PosFormat', v))),
      this.info('Je Bauteil: Referenz, Mittelpunkt X/Y in mm, Drehwinkel und Seite sowie Wert, Footprint, Hersteller, MPN, LCSC, Mouser und Beschreibung – zum Import beim Bestücker. Gespeichert im Revisionsordner unter „production\\bestueckung“.'),
      this.check('posSmd', 'Nur SMD-Bauteile (ohne THT)'),
      this.check('posDnp', 'Nicht bestückte Bauteile (DNP) weglassen'),
      this.check('posOpen', 'Ausgabeordner danach öffnen'),
      this.runBtn('Bestückungsdaten erzeugen', () => this.doFertigung('Bestueckung')));
  },

  formPrices(b) {
    if (!this.v.mengeInit && Parts.lastMenge) { this.v.menge = Parts.lastMenge; this.v.mengeInit = true; }
    const hint = h('<div class="hint-text warn" hidden></div>');
    const nur = this.check('nurBericht', 'Nur Bericht erstellen, nichts in die Bibliothek eintragen');
    const upd = () => {
      const changed = this.mengeChanged();
      hint.hidden = !changed;
      hint.textContent = `Andere Preisstaffel als in der Bibliothek (${nf0.format(Parts.lastMenge)} Stück): alle Preise werden für ${nf0.format(this.v.menge)} Stück neu eingetragen, die Felder werden umbenannt.`;
      const cb = nur.querySelector('input');
      if (changed) { cb.checked = false; this.v.nurBericht = false; }
      cb.disabled = changed;
    };
    const menge = this.input('menge', { type: 'number', min: 1, change: upd });
    const lager = this.input('lagerMin', { type: 'number', min: 0, change: () => { Parts.render(); Overview.render(); } });
    const keyBtn = h(`<button class="btn">${icon('key')}API-Key …</button>`);
    keyBtn.onclick = () => this.editMouserKey();
    b.append(
      this.section('Preis', 1),
      this.row('Preisstaffel:', menge, h('<span class="muted">Stück</span>')),
      hint,
      this.section('Lieferanten', 2),
      this.row('LCSC:', h('<span class="pill info">wird immer abgefragt</span>')),
      this.row('Mouser:', this.check('mouser', 'zusätzlich abfragen', v => { Settings.set('UseMouser', v ? '1' : '0'); App.useMouser = v; Overview.render(); }), keyBtn),
      this.section('Lager und Ausgabe', 3),
      this.row('Lager rot unter:', lager, h('<span class="muted">Stück</span>')),
      nur,
      this.check('keinBrowser', 'Bericht danach nicht im Browser öffnen'),
      this.runBtn('Preise prüfen', () => this.doPrices()));
    upd();
  },

  formLoad(b) {
    b.append(
      this.check('force', 'Alles neu laden (vorhandene Dateien überschreiben)'),
      this.runBtn('Bibliothek laden', () => this.run('Bibliothek laden', 'Bibliothek_laden.ps1',
        [['-LibraryRoot', App.lib]].concat(this.v.force ? [['-Force']] : []), () => App.refreshAll(), null, () => ({
          lines: [['Bibliothek', App.lib], ['Footprints', P.join(App.lib, 'footprints')], ['3D-Modelle', P.join(App.lib, '3dmodels')],
            ['Datenblätter', P.join(App.lib, 'datasheets')], ['Modus', this.v.force ? 'alles neu geladen' : 'nur fehlende Dateien geladen']],
          folder: App.lib,
        }))));
  },

  // ------------------------------------------------------------ Entwicklungswerkzeuge (Bibliothek laden + GitHub)
  // ein gemeinsames Passwort schützt beide Unterwerkzeuge; entsperrt bis zum Schließen des Programms oder „Sperren“
  formDev(b) {
    if (!this.devUnlocked) { this.formDevLocked(b); return; }
    const tab = this.v.devTab === 'git' ? 'git' : 'load';
    const btn = (ic, text, fn) => { const x = h(`<button class="btn">${icon(ic)}${esc(text)}</button>`); x.onclick = fn; return x; };
    const top = h(`<div class="dev-top"><div class="seg"><button data-k="load">${icon('download')}Bibliothek laden</button><button data-k="git">${icon('git')}GitHub</button></div><div class="dev-lock"></div></div>`);
    $$('.seg button', top).forEach(x => {
      x.classList.toggle('on', x.dataset.k === tab);
      x.onclick = () => { this.v.devTab = x.dataset.k; Settings.set('TauriDevTab', x.dataset.k); this.show('Entwicklungswerkzeuge'); };
    });
    $('.dev-lock', top).append(btn('key', 'Sperren', () => { this.devUnlocked = false; this.show('Entwicklungswerkzeuge'); }), btn('pencil', 'Passwort ändern …', () => this.changeGitPw()));
    const desc = h(`<div class="tool-desc dev-desc">${esc(tab === 'git' ? TOOL_DESC.GitHub : TOOL_DESC['Bibliothek laden'])}</div>`);
    const sub = h('<div class="tool-body dev-body"></div>');
    b.append(top, desc, sub);
    if (tab === 'git') this.formGit(sub); else this.formLoad(sub);
  },

  // ------------------------------------------------------------ Passwort (Entwicklungswerkzeuge)
  // gespeichert wird nur ein PBKDF2-Hash (Einstellung TauriGitPw = Salz:Hash), nicht das Passwort
  async pwHash(pw, saltHex) {
    const enc = new TextEncoder();
    const salt = saltHex ? new Uint8Array(saltHex.match(/../g).map(x => parseInt(x, 16))) : crypto.getRandomValues(new Uint8Array(16));
    const key = await crypto.subtle.importKey('raw', enc.encode(pw), 'PBKDF2', false, ['deriveBits']);
    const bits = await crypto.subtle.deriveBits({ name: 'PBKDF2', salt, iterations: 150000, hash: 'SHA-256' }, key, 256);
    const hex = a => [...new Uint8Array(a)].map(b => b.toString(16).padStart(2, '0')).join('');
    return hex(salt) + ':' + hex(bits);
  },
  async checkGitPw(pw) {
    const stored = (await Settings.get('TauriGitPw')) || '';
    if (!stored.includes(':')) return false;
    return (await this.pwHash(pw, stored.split(':')[0])) === stored;
  },
  async formDevLocked(b) {
    const stored = (await Settings.get('TauriGitPw')) || '';
    const isNew = !stored.includes(':');
    const pw1 = h('<input class="field" type="password" autocomplete="off" style="max-width:280px">');
    const pw2 = h('<input class="field" type="password" autocomplete="off" style="max-width:280px">');
    const err = h('<div class="warn-text small" style="min-height:18px"></div>');
    const go = async () => {
      err.textContent = '';
      if (isNew) {
        if (pw1.value.length < 4) { err.textContent = 'Bitte mindestens 4 Zeichen.'; return; }
        if (pw1.value !== pw2.value) { err.textContent = 'Die beiden Eingaben stimmen nicht überein.'; return; }
        await Settings.set('TauriGitPw', await this.pwHash(pw1.value));
        toast('Passwort für die Entwicklungswerkzeuge festgelegt');
      } else if (!await this.checkGitPw(pw1.value)) {
        err.textContent = 'Falsches Passwort.';
        pw1.select();
        return;
      }
      this.devUnlocked = true;
      this.show('Entwicklungswerkzeuge');
    };
    [pw1, pw2].forEach(i => i.addEventListener('keydown', e => { if (e.key === 'Enter') go(); }));
    const btn = h(`<button class="btn primary big">${icon('key')}${isNew ? 'Festlegen und entsperren' : 'Entsperren'}</button>`);
    btn.onclick = go;
    b.append(
      h(`<div class="info-box">${isNew
        ? 'Hierüber werden die Dateien der Bibliothek und auf GitHub geändert (Bibliothek laden, GitHub). Deshalb ist der Zugriff mit einem Passwort geschützt – bitte jetzt eins festlegen.'
        : 'Hierüber werden die Dateien der Bibliothek und auf GitHub geändert (Bibliothek laden, GitHub). Bitte das Passwort eingeben.'}</div>`),
      this.row(isNew ? 'Neues Passwort:' : 'Passwort:', pw1));
    if (isNew) b.append(this.row('Wiederholen:', pw2));
    b.append(err, h('<div class="run-row"></div>'));
    $('.run-row', b).appendChild(btn);
    setTimeout(() => pw1.focus(), 0);
  },
  async changeGitPw() {
    const v = await formDialog({
      title: 'Passwort für die Entwicklungswerkzeuge ändern', ic: 'key', ok: 'Ändern',
      fields: [
        { id: 'old', type: 'password', label: 'Bisheriges Passwort' },
        { id: 'p1', type: 'password', label: 'Neues Passwort' },
        { id: 'p2', type: 'password', label: 'Neues Passwort wiederholen' },
      ],
      validate: async x => {
        if (!await this.checkGitPw(x.old)) return 'Das bisherige Passwort stimmt nicht.';
        if (x.p1.length < 4) return 'Bitte mindestens 4 Zeichen.';
        if (x.p1 !== x.p2) return 'Die beiden Eingaben stimmen nicht überein.';
        return null;
      },
    });
    if (!v) return;
    await Settings.set('TauriGitPw', await this.pwHash(v.p1));
    toast('Passwort geändert');
  },

  formGit(b) {
    const ov = App.ov || {};
    const info = this.info(ov.git_branch == null ? 'Der Bibliotheksordner ist (noch) kein Git-Repository.'
      : 'Zweig: ' + ov.git_branch + (ov.git_web ? '   ·   ' + ov.git_web : '   ·   kein GitHub-Remote'));
    const btn = (ic, text, fn, run) => { const x = h(`<button class="btn${run ? ' run' : ''}">${icon(ic)}${esc(text)}</button>`); x.onclick = fn; return x; };
    const commit = h('<textarea class="field" rows="3" spellcheck="true" placeholder="leer lassen = „Bibliothek aktualisiert (Datum Uhrzeit)“"></textarea>');
    commit.value = this.v.commit;
    commit.oninput = () => { this.v.commit = commit.value; };
    b.append(
      info,
      this.section('Anzeigen', 1),
      h('<div class="row"></div>'),
      this.section('Von GitHub holen', 2),
      h('<div class="row"></div>'),
      this.section('Auf GitHub hochladen', 3),
      h('<div class="muted">Beschreibung der Änderungen (Commit-Nachricht):</div>'),
      commit,
      this.check('gitRelease', 'Bei neuer Programmversion automatisch ein GitHub-Release erzeugen (Versionsnummer aus Cargo.toml, mit .exe)', v => Settings.set('TauriGitRelease', v ? '1' : '0')),
      this.runBtn('Alles hochladen', () => this.runGit('Hochladen')));
    const rows = $$('.row', b);
    rows[0].append(btn('chart', 'Status', () => this.runGit('Status'), true), btn('history', 'Verlauf', () => this.runGit('Verlauf'), true),
      btn('external', 'Auf GitHub öffnen', () => ov.git_web ? openPath(ov.git_web) : msg.info('Für den Bibliotheksordner ist kein GitHub-Remote eingetragen.')));
    rows[1].append(btn('download', 'Herunterladen (Pull)', () => this.runGit('Pull'), true));
    rows[0].append(btn('search', 'Änderungen ansehen und auswählen …', () => gitChangesDialog(), true));
  },

  formSetup(b) {
    const ov = App.ov || {};
    if (ov.cfg_version && (this.v.kiVer === '10.0' || !this.v.kiVer)) this.v.kiVer = ov.cfg_version;
    b.append(
      this.row('KiCad-Version:', this.input('kiVer', { placeholder: '10.0' }), h('<span class="muted small">Konfigurationsordner</span>')),
      this.runBtn('KiCad einrichten', () => this.doSetup()));
  },

  // ------------------------------------------------------------ Dateiauswahl
  async browseBom() {
    const start = this.v.bomPath ? P.dir(this.v.bomPath) : App.projectsRoot;
    const f = await pickDialog('pick_file', { title: 'KiCad-Schaltplan oder -Projekt wählen', filter: 'KiCad-Schaltplan/Projekt', exts: ['kicad_sch', 'kicad_pro'], start });
    if (!f) return false;
    this.v.bomPath = f;
    if (this.current === 'BOM exportieren') this.show(this.current);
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
    this.show('BOM exportieren');
    status('Schaltplan übernommen – Anzahl Platinen prüfen und „BOM exportieren“ klicken');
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
    this.run('BOM exportieren', 'BOM_exportieren.ps1', [
      ['-Pfad', p], ['-Platinen', String(this.v.platinen || 1)], ['-LibraryRoot', App.lib], ['-Format', 'LCSC'],
    ].concat(this.v.bomOpen ? [] : [['-KeinOrdner']])
      .concat(this.v.bomOwn ? [['-MitEigenemLager']] : [])
      .concat(this.v.bomMouser ? [['-MouserListe']] : []), () => Projects.reload(), null, () => ({
      lines: [['Projekt', name], ['Anzahl Platinen', String(this.v.platinen || 1)], ['Eigenes Lager', this.v.bomOwn ? 'abgezogen' : 'nicht berücksichtigt'], ['Gespeichert in', out],
        ['Dateien', `${name}_LCSC.csv  (zum Hochladen im LCSC-BOM-Tool)\n${name}_BOM.csv  (Kostenübersicht)` + (this.v.bomMouser ? `\n${name}_Mouser.csv  (für das Mouser-BOM-Tool)` : '')]],
      folder: out,
      url: this.v.bomMouser ? 'https://www.mouser.de/BOMTool/' : 'https://www.lcsc.com/bom', urlLabel: this.v.bomMouser ? 'Mouser-BOM-Tool öffnen' : 'LCSC-BOM-Tool öffnen',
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
      a.push(['-Format', this.v.gerberFormat]);
      if (!this.v.gerberDrc) a.push(['-KeinDRC']);
      if (!this.v.gerberZip) a.push(['-KeinZip']);
      if (!this.v.gerberOpen) a.push(['-KeinOrdner']);
      const fmt = this.v.gerberFormat === 'JLCPCB' ? 'jlcpcb' : 'standard';
      const gdir = P.join(fert, 'gerber_' + fmt);
      const lines = [['Projekt', name], ['Format', this.v.gerberFormat], ['Gespeichert in', gdir]];
      if (this.v.gerberZip) lines.push(['ZIP zum Hochladen', P.join(fert, `${name}_gerber_${fmt}.zip`)]);
      lines.push(['Designregeln (DRC)', this.v.gerberDrc ? 'geprüft, ohne Fehler' : 'nicht geprüft']);
      this.run('Gerber-Daten erzeugen', 'Fertigung.ps1', a, () => Projects.reload(), null, () => ({ lines, folder: gdir }));
    } else {
      a.push(['-Format', this.v.posFormat]);
      if (this.v.posSmd) a.push(['-NurSMD']);
      if (!this.v.posDnp) a.push(['-MitDNP']);
      if (!this.v.posOpen) a.push(['-KeinOrdner']);
      const bdir = P.join(od.prod, 'bestueckung');
      const files = this.v.posFormat === 'JLCPCB'
        ? `${name}_CPL_JLCPCB.csv  (Bestückungsdatei)\n${name}_BOM_JLCPCB.csv  (passende Stückliste)` : `${name}_Bestueckung.csv`;
      const opts = [this.v.posSmd ? 'nur SMD' : 'SMD und THT', this.v.posDnp ? 'ohne DNP' : 'mit DNP'].join(', ');
      this.run('Bestückungsdaten erzeugen', 'Fertigung.ps1', a, () => Projects.reload(), null, () => ({
        lines: [['Projekt', name], ['Format', this.v.posFormat], ['Bauteile', opts], ['Gespeichert in', bdir], ['Dateien', files]],
        folder: bdir,
      }));
    }
  },

  mengeChanged() { return Parts.lastMenge && this.v.menge !== Parts.lastMenge; },

  async doPrices() {
    let nicht = this.v.nurBericht && !this.mengeChanged();
    const extra = [];
    const running = await invoke('running_kicad');
    if (this.mengeChanged() && running.length) {
      const ok = await dialog({
        kind: 'question', title: 'KiCad ist geöffnet',
        text: `Mit der neuen Preisstaffel (${nf0.format(this.v.menge)} Stück) müssen alle Preise in die Bibliothek eingetragen werden.\n\nDanach in KiCad die Bibliotheken neu laden.`,
        buttons: [{ label: 'Eintragen', value: true, primary: true }, { label: 'Nicht starten', value: false }],
      });
      if (!ok) return;
      extra.push(['-Ja']);
    } else if (!nicht && running.length) {
      const r = await dialog({
        kind: 'question', title: 'KiCad ist geöffnet',
        text: 'Sollen die neuen Preise und Lagerbestände trotzdem in die Bibliothek eingetragen werden?\n\nDanach in KiCad die Bibliotheken neu laden.',
        buttons: [{ label: 'Eintragen', value: 'yes', primary: true }, { label: 'Nur Bericht', value: 'no' }, { label: 'Abbrechen', value: 'cancel' }],
      });
      if (r === 'cancel') return;
      if (r === 'yes') extra.push(['-Ja']); else nicht = true;
    }
    const a = [['-LibraryRoot', App.lib], ['-Menge', String(this.v.menge)], ['-LagerMin', String(this.v.lagerMin)]];
    if (this.v.keinBrowser) a.push(['-KeinBrowser']);
    if (nicht) a.push(['-NichtEintragen']);
    a.push(...extra);
    const envs = {};
    if (this.v.mouser) {
      let key = await invoke('get_secret', { key: 'MouserApiKey' });
      if (!key) {
        await msg.info('Für die Mouser-Abfrage fehlt noch der API-Key. Bitte im nächsten Fenster eintragen (oder das Häkchen „zusätzlich abfragen“ entfernen).');
        if (!await this.editMouserKey()) return;
        key = await invoke('get_secret', { key: 'MouserApiKey' });
        if (!key) return;
      }
      a.push(['-Mouser']);
      envs.KED_MOUSER_KEY = key;
    }
    this.run('Preise prüfen', 'Preise_pruefen.ps1', a, async () => {
      // komplette Ausgabe als Protokoll neben den Berichten ablegen
      try { await invoke('write_text', { path: P.join(App.lib, '.misc', 'app-tauri', 'log', 'Protokoll_letzter_Lauf.txt'), text: this.plain }); } catch { /* egal */ }
      await App.refreshAll();
    }, envs, () => {
      const r = App.ov && App.ov.last_report;
      return {
        lines: [['Preisstaffel', nf0.format(this.v.menge) + ' Stück'], ['Lieferanten', this.v.mouser ? 'LCSC und Mouser' : 'LCSC'],
          ['In die Bibliothek eingetragen', nicht ? 'nein (nur Bericht)' : 'ja – in KiCad die Bibliotheken neu laden'],
          ['Bericht', r ? r.path : P.join(App.lib, '.misc', 'app-tauri', 'log')]],
        file: r ? r.path : null, fileLabel: 'Bericht öffnen',
      };
    });
  },

  async editMouserKey() {
    const cur = await invoke('get_secret', { key: 'MouserApiKey' });
    const v = await formDialog({
      title: 'Mouser-API-Key',
      text: 'Mit dem Key fragt „Preise prüfen“ zusätzlich Preis und Lagerbestand bei Mouser ab (offizielle Mouser Search API, Suche über die Herstellernummer).',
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
    if (this.current === 'Preise prüfen') this.show(this.current);
    await App.refreshOverview();
    return true;
  },

  runGit(action, files) {
    if (!this.devUnlocked) { msg.warn('Die Entwicklungswerkzeuge sind gesperrt. Bitte unter Werkzeuge → Entwicklungswerkzeuge das Passwort eingeben.'); return; }
    const a = [['-LibraryRoot', App.lib], ['-Aktion', action]];
    const title = { Status: 'Git-Status', Verlauf: 'Git-Verlauf', Pull: 'Von GitHub herunterladen' }[action] || 'Auf GitHub hochladen';
    if (action === 'Hochladen' && this.v.commit.trim()) a.push(['-Nachricht', this.v.commit.trim()]);
    const msgText = this.v.commit.trim();
    const gitEnv = { KED_GIT_RELEASE: this.v.gitRelease ? '1' : '0' };
    if (files && files.length) gitEnv.KED_GIT_FILES = files.join('\n');
    this.run(title, 'Git.ps1', a, async () => {
      if (action === 'Hochladen' || action === 'Pull') {
        if (action === 'Hochladen') { this.v.commit = ''; if (this.current === 'Entwicklungswerkzeuge') this.show(this.current); }
        await App.refreshAll();
      }
    }, gitEnv, () => {
      const ov = App.ov || {};
      const lines = [['Repository', App.lib], ['Zweig', ov.git_branch || '–']];
      if (ov.git_web) lines.push(['GitHub', ov.git_web]);
      if (action === 'Hochladen') lines.push(['Commit-Nachricht', msgText || 'Bibliothek aktualisiert (Datum Uhrzeit)'], ['Dateien', files && files.length ? files.length + ' ausgewählt' : 'alle Änderungen'], ['GitHub-Release', this.v.gitRelease ? 'bei neuer Programmversion' : 'aus']);
      if (action === 'Status' || action === 'Verlauf') lines.push(['Ergebnis', 'steht im Protokoll unter Werkzeuge']);
      return { lines, url: ov.git_web, urlLabel: 'Auf GitHub öffnen' };
    });
  },

  async doSetup() {
    const run = await invoke('running_kicad');
    if (run.length) {
      msg.warn('KiCad ist geöffnet (' + run.join(', ') + ').\n\nBitte KiCad vollständig schließen und dann erneut auf „KiCad einrichten“ klicken.');
      return;
    }
    const ver = (this.v.kiVer || '').trim() || '10.0';
    this.run('KiCad einrichten', 'KiCad_einrichten.ps1', [['-LibraryRoot', App.lib], ['-KicadVersion', ver]], () => App.refreshAll(), null, () => ({
      lines: [['KiCad-Version', ver], ['KICAD_LIBRARY', App.lib], ['Eingetragen in', '%APPDATA%\\kicad\\' + ver + '  (kicad_common.json, sym-lib-table, fp-lib-table)'],
        ['Nächster Schritt', 'KiCad starten – Bibliotheken, Vorlagen und Zeichnungsrahmen sind verfügbar']],
    }));
  },

  // ------------------------------------------------------------ Ausführen
  // info(): liefert nach dem Lauf die Angaben für das Ergebnisfenster ({lines:[[Bezeichnung, Wert]], folder, file, url})
  async run(title, script, args, after, envs, info) {
    if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); return; }
    this.resultInfo = info || null;
    if (!App.scriptsDir) { msg.error('Die Skripte sind nicht verfügbar.' + (App.scriptsError ? '\n\n' + App.scriptsError : '')); return; }
    App.go('tools');
    $('#log').innerHTML = '';
    this.plain = '';
    this.runTitle = title;
    this.after = after;
    this.stopRequested = false;
    this.runStart = Date.now();
    const d = new Date();
    this.append('Cyan', `== ${title}   ${today()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())} ==\n\n`);
    this.setRunning(true);
    try {
      await invoke('run_tool', { script, args, envs: envs || {} });
    } catch (e) {
      this.append('Red', 'FEHLER beim Start: ' + e + '\n');
      this.after = null;
      this.setRunning(false);
    }
  },

  // wie run(), liefert aber den Ausgang: 0 = ok, >0 Fehler, -1 nicht gestartet, -2 abgebrochen (ohne Ergebnisfenster)
  runWait(title, script, args, envs) {
    return new Promise(resolve => {
      if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); resolve(-1); return; }
      this._wait = resolve;
      this.run(title, script, args, null, envs, null).then(() => {
        if (!this.running && this._wait) { const w = this._wait; this._wait = null; w(-1); }
      });
    });
  },

  // automatische Preisprüfung: wie „Preise prüfen“, ohne den Bericht im Browser zu öffnen
  async autoPrices() {
    if (this.running) return;
    App.go('tools');
    this.show('Preise prüfen');
    const kb = this.v.keinBrowser;
    this.v.keinBrowser = true;
    try { await this.doPrices(); } finally { this.v.keinBrowser = kb; }
  },

  setRunning(r) {
    this.running = r;
    $$('.run').forEach(b => b.disabled = r);
    const stop = $('#btnStop');
    if (stop) stop.disabled = !r;
    const st = $('#runState');
    if (st) { st.classList.toggle('busy', r); $('#runLabel').textContent = r ? 'Läuft: ' + this.runTitle + ' …' : 'Bereit'; }
    $('#navRunning').hidden = !r;
    $('#statusDot').classList.toggle('busy', r);
    if (r) status(this.runTitle + ' läuft …', true);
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
      if (i % 2) { const a = document.createElement('a'); a.textContent = p; a.href = '#'; a.onclick = e => { e.preventDefault(); openPath(p); }; span.appendChild(a); }
      else if (p) span.appendChild(document.createTextNode(p));
    });
    log.appendChild(span);
    this.plain += text;
    if (atEnd) log.scrollTop = log.scrollHeight;
  },

  onOutput(chunks) {
    chunks.forEach(c => this.append(c.color, c.text.endsWith('\n') ? c.text : c.text));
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
    if (this.stopRequested) {
      dialog({ kind: 'warning', title: 'Abgebrochen', html: `„${esc(this.runTitle)}“ wurde abgebrochen. Bereits erzeugte Dateien können unvollständig sein.` });
      return;
    }
    if (err) {
      const proj = inf && inf.lines ? inf.lines.filter(l => l[0] === 'Projekt') : [];
      dialog({ kind: 'error', title: 'Mit Fehlern beendet', html: `„${esc(this.runTitle)}“ ist mit Fehlern beendet.${table(proj)}<div class="muted" style="margin-top:8px">Die Details stehen im Protokoll unter Werkzeuge.</div>` });
      return;
    }
    this.showResult(inf);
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
    if (r === 'file') openPath(inf.file);
    else if (r === 'folder') showInExplorer(inf.folder);
    else if (r === 'url') openPath(inf.url);
  },

  async stop() {
    if (!this.running) return;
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
