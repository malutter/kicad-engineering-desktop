// Werkzeuge ab Version 2.1: Fertigungspaket, Projekt prüfen, Neues Bauteil, Bibliothek prüfen
Object.assign(Tools, {
  // ------------------------------------------------------------ Aufgaben, die in der App selbst laufen
  async runLocal(title, fn) {
    if (this.running) { msg.info('Es läuft bereits: ' + this.runTitle); return; }
    App.go('tools');
    $('#log').innerHTML = '';
    this.plain = '';
    this.runTitle = title;
    this.stopRequested = false;
    this.runStart = Date.now();
    const d = new Date();
    this.append('Cyan', `== ${title}   ${today()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}:${pad2(d.getSeconds())} ==\n\n`);
    this.setRunning(true);
    let inf = null, err = null;
    try { inf = await fn((c, t) => this.append(c, t)); } catch (e) { err = e; }
    const ms = Date.now() - this.runStart;
    const dur = Math.floor(ms / 60000) + ':' + pad2(Math.floor(ms / 1000) % 60) + ' min';
    if (err) this.append('Red', `\nFEHLER: ${err}\n\n== ${title} beendet mit Fehler (${dur}) ==\n`);
    else this.append('Green', `\n== ${title} fertig (${dur}) ==\n`);
    this.setRunning(false);
    status(title + (err ? ' mit Fehler beendet' : ' fertig'));
    if (err) dialog({ kind: 'error', title: 'Mit Fehlern beendet', html: `„${esc(title)}“ ist mit einem Fehler beendet:<div class="d-info"><div class="v" style="grid-column:1/-1">${esc(String(err))}</div></div>` });
    else this.showResult(inf);
  },

  // ------------------------------------------------------------ Fertigungspaket
  formPackage(b) {
    b.append(
      this.projectRow(),
      this.row('Format:', this.select('pkgFormat', [['JLCPCB', 'JLCPCB  –  Gerber, CPL und BOM nach JLCPCB'], ['Standard', 'Standard  –  RS-274X X2, allgemeine Bestückungsdatei']], v => Settings.set('TauriPkgFormat', v))),
      this.row('Anzahl Platinen:', this.input('platinen', { type: 'number', min: 1 })),
      this.info('Das Paket landet im Revisionsordner unter „production\\paket_<Projekt>_Rev<Revision>_<Datum>“ und als ZIP daneben: gerber\\, bestueckung\\, bom\\, Schaltplan als PDF und das 3D-Modell (STEP). Die Revision kommt aus dem Schriftfeld des Schaltplans.'),
      this.check('pkgDrc', 'Vorher Designregeln prüfen (DRC), bei Fehlern abbrechen'),
      this.check('pkgStep', '3D-Modell (STEP) mit erzeugen (dauert etwas länger)'),
      this.check('bomMouser', 'Zusätzlich Mouser-Bestellliste', v => Settings.set('TauriBomMouser', v ? '1' : '0')),
      this.check('pkgOpen', 'Paketordner danach öffnen'),
      this.runBtn('Fertigungspaket erzeugen', () => this.doPackage()));
  },

  async projectPath() {
    let p = (this.v.projPath || '').trim().replace(/^"|"$/g, '');
    if (!p || !(await invoke('path_info', { path: p })).exists) {
      if (p) await msg.warn('Datei nicht gefunden:\n' + p);
      if (!await this.browseProject()) return null;
      p = this.v.projPath;
    }
    this.setProject(p);
    return p;
  },

  async doPackage() {
    const p = await this.projectPath();
    if (!p) return;
    const pr = this.projectOf(p);
    const fert = (await outDirs(pr.dir)).prod;
    const a = [['-Pfad', p], ['-LibraryRoot', App.lib], ['-Format', this.v.pkgFormat], ['-Platinen', String(this.v.platinen || 1)]];
    if (!this.v.pkgDrc) a.push(['-KeinDRC']);
    if (!this.v.pkgStep) a.push(['-KeinStep']);
    if (!this.v.pkgOpen) a.push(['-KeinOrdner']);
    this.run('Fertigungspaket', 'Paket.ps1', a, () => Projects.reload(), null, async () => {
      const items = await invoke('list_dir', { path: fert }).catch(() => []);
      const pkg = items.filter(e => e.dir && /^paket_/i.test(e.name)).sort((x, y) => y.mtime - x.mtime)[0];
      const rev = await invoke('read_revision', { pro: p }).catch(() => '');
      return {
        lines: [['Projekt', pr.name], ['Revision', rev || '–'], ['Format', this.v.pkgFormat], ['Anzahl Platinen', String(this.v.platinen || 1)],
          ['Paket', pkg ? pkg.path : fert], ['ZIP', pkg ? pkg.path + '.zip' : '–'],
          ['Inhalt', 'gerber\\, bestueckung\\, bom\\, Schaltplan-PDF' + (this.v.pkgStep ? ', STEP' : '')]],
        folder: pkg ? pkg.path : fert,
      };
    });
  },

  // ------------------------------------------------------------ Projekt prüfen (Ampel + Kosten)
  formCheck(b) {
    const money = (key, setting) => {
      const i = h(`<input class="field" type="number" min="0" step="0.01" style="width:130px">`);
      i.value = this.v[key] || '';
      i.oninput = () => { this.v[key] = parseFloat(i.value.replace(',', '.')) || 0; Settings.set(setting, this.v[key]); };
      return i;
    };
    b.append(
      this.projectRow(),
      this.row('Anzahl Platinen:', this.input('platinen', { type: 'number', min: 1 })),
      this.section('Kosten (optional)', ''),
      this.row('Leiterplatten:', money('pcbCost', 'TauriPcbCost'), h('<span class="muted">€ gesamt, z. B. laut JLCPCB-Angebot</span>')),
      this.row('Bestückung:', money('asmCost', 'TauriAsmCost'), h('<span class="muted">€ gesamt (Bestückung, Versand …)</span>')),
      this.check('chkOwn', 'Eigenes Lager berücksichtigen'),
      this.runBtn('Projekt prüfen', () => this.doCheck()));
  },

  async doCheck() {
    const p = await this.projectPath();
    if (!p) return;
    const pr = this.projectOf(p);
    let result = null;
    const od = await outDirs(pr.dir), fert = od.misc;
    this.run('Projekt prüfen', 'Projekt_pruefen.ps1', [['-Pfad', p], ['-LibraryRoot', App.lib]], async () => {
      try {
        const j = JSON.parse(await invoke('read_text', { path: P.join(fert, 'pruefung.json') }));
        result = evaluateCheck(j, { platinen: this.v.platinen || 1, useOwn: this.v.chkOwn, pcbCost: this.v.pcbCost, asmCost: this.v.asmCost });
        this.append('', '\n');
        result.rows.forEach(r => this.append(r[0] === 'red' ? 'Red' : r[0] === 'yellow' ? 'Yellow' : r[0] === 'green' ? 'Green' : 'Gray', `● ${r[1]}: ${r[2]}\n`));
        result.short.slice(0, 20).forEach(s => this.append('Yellow', '   ' + s + '\n'));
        this.append('', `\nKosten Bauteile: ${euro(result.total)}  ·  gesamt: ${euro(result.all)}  ·  pro Platine: ${euro(result.all / (this.v.platinen || 1))}\n`);
      } catch (e) { this.append('Red', 'FEHLER beim Auswerten: ' + e + '\n'); }
    }, null, () => result ? {
      kind: result.worst === 'green' ? 'success' : 'warning', title: 'Prüfergebnis – ' + pr.name, html: result.html,
      folder: fert,
    } : null);
  },

  // ------------------------------------------------------------ Neues Bauteil aus einer LCSC-Nummer
  formNewPart(b) {
    const v = this.v;
    const code = this.input('npCode', { placeholder: 'z. B. C25744' });
    const fetchBtn = h(`<button class="btn">${icon('download')}Abrufen</button>`);
    fetchBtn.onclick = () => this.lcscFetch();
    code.addEventListener('keydown', e => { if (e.key === 'Enter') this.lcscFetch(); });
    b.append(this.row('LCSC-Nummer:', code, fetchBtn));
    const d = v.npData;
    if (!d) {
      b.append(this.info('Nach dem Abrufen erscheinen hier die Daten von LCSC. Danach Bibliothek, Vorlage (ein vorhandenes Symbol mit passender Grafik und gleichen Pins) und einen vorhandenen Footprint wählen. Gibt es noch kein passendes Symbol oder keinen Footprint, lässt sich das Bauteil hier nicht anlegen.'));
      return;
    }
    b.append(h(`<div class="np-card"><div class="np-h">${esc(d.productModel || '')}</div><div class="d-info">
      <div class="k">Hersteller</div><div class="v">${esc(d.brandNameEn || '–')}</div>
      <div class="k">Gehäuse</div><div class="v">${esc(d.encapStandard || '–')}</div>
      <div class="k">Kategorie</div><div class="v">${esc(d.catalogName || '–')}</div>
      <div class="k">Preis (${nf0.format(Parts.lastMenge)} Stück)</div><div class="v">${esc(d._price != null ? d._price.toFixed(4).replace('.', ',') + ' €' : '–')}</div>
      <div class="k">Lager</div><div class="v">${nf0.format(d.stockNumber || 0)}</div>
      <div class="k">Datenblatt</div><div class="v">${d.pdfUrl ? `<a href="#" data-href="${esc(d.pdfUrl)}">öffnen</a>` : '–'}</div></div></div>`));
    const libs = Parts.libs.filter(l => Parts.all.some(p => p.library === l));
    if (!libs.includes(v.npLib)) v.npLib = libs[0] || '';
    const tpls = Parts.all.filter(p => p.library === v.npLib).map(p => p.symbol);
    if (!tpls.includes(v.npTemplate)) v.npTemplate = tpls[0] || '';
    const libSel = this.select('npLib', libs.map(l => [l, l]), () => { v.npTemplate = ''; this.show('Neues Bauteil'); });
    const tplSel = this.select('npTemplate', tpls.map(s => [s, s]));
    const fpSel = h('<select class="field"><option value="">wird geladen …</option></select>');
    invoke('library_files', { lib: App.lib }).then(f => {
      const pkg = (d.encapStandard || '').toLowerCase().replace(/[^a-z0-9]/g, '');
      if (!v.npFp) v.npFp = f.footprints.find(x => pkg && x.toLowerCase().replace(/[^a-z0-9]/g, '').includes(pkg)) || '';
      fpSel.innerHTML = '<option value="">(wie in der Vorlage)</option>' + f.footprints.map(x => `<option${x === v.npFp ? ' selected' : ''}>${esc(x)}</option>`).join('');
      fpSel.onchange = () => { v.npFp = fpSel.value; };
    });
    b.append(
      this.section('Neues Symbol', ''),
      this.row('Bibliothek:', libSel),
      this.row('Vorlage:', tplSel),
      this.row('Symbolname:', this.input('npName')),
      this.row('Wert:', this.input('npValue')),
      this.row('Footprint:', fpSel),
      this.row('Beschreibung:', this.input('npDesc')),
      this.info('Übernommen werden Grafik, Pins und alle übrigen Felder der Vorlage; ersetzt werden Wert, Footprint, Hersteller, MPN, LCSC, Gehäuse, Beschreibung, Datenblatt, Preis und Lager. Die Vorlage muss dieselbe Pinbelegung haben; Symbole und Footprints werden hier nicht neu gezeichnet. Danach in KiCad die Symbolbibliothek neu laden.'),
      this.runBtn('Bauteil anlegen', () => this.createPart()));
  },

  async lcscFetch() {
    const c = (this.v.npCode || '').trim().toUpperCase();
    if (!c) return;
    status('LCSC wird abgefragt …');
    try {
      const d = JSON.parse(await invoke('lcsc_lookup', { code: c }));
      const ladders = (d.productPriceList || []).slice().sort((a, b) => a.ladder - b.ladder);
      let tier = ladders[0];
      ladders.forEach(t => { if (t.ladder <= Parts.lastMenge) tier = t; });
      d._price = tier && d.currencyType === 'EUR' && tier.currencyPrice != null ? +tier.currencyPrice : null;
      this.v.npData = d;
      this.v.npCode = c;
      const mpn = String(d.productModel || c);
      this.v.npName = mpn.replace(/[\\/:"]/g, '_');
      this.v.npValue = mpn;
      this.v.npDesc = String(d.productIntroEn || '').trim() || [d.catalogName, d.encapStandard, d.brandNameEn, mpn].filter(Boolean).join(' ');
      this.v.npFp = '';
      status('LCSC: ' + mpn);
    } catch (e) {
      this.v.npData = null;
      msg.warn('LCSC-Abfrage fehlgeschlagen:\n' + e);
    }
    this.show('Neues Bauteil');
  },

  async createPart() {
    const v = this.v, d = v.npData;
    if (!d) return;
    if (!v.npName.trim()) { msg.warn('Bitte einen Symbolnamen eingeben.'); return; }
    if (Parts.all.some(p => p.library === v.npLib && p.symbol === v.npName.trim())) { msg.warn('Dieses Symbol gibt es in ' + v.npLib + ' schon.'); return; }
    const run = await invoke('running_kicad');
    if (run.length && !await msg.ask('KiCad ist geöffnet. Das Symbol wird trotzdem in die Datei geschrieben – danach in KiCad die Symbolbibliothek neu laden (oder KiCad neu starten).\n\nFortfahren?')) return;
    const props = [['Value', v.npValue], ['Description', v.npDesc], ['Manufacturer', d.brandNameEn || ''], ['MPN', d.productModel || ''],
      ['LCSC', v.npCode], ['Package', d.encapStandard || ''], ['Datasheet', d.pdfUrl || '~'], ['Datasheet URL', d.pdfUrl || ''],
      ['Stock (LCSC)', `${d.stockNumber || 0} (${today()})`]];
    if (v.npFp) props.push(['Footprint', v.npFp]);
    if (d._price != null) props.push([`Price (EUR, ${Parts.lastMenge} pcs)`, d._price.toFixed(4) + ' €']);
    try {
      await invoke('create_symbol', { lib: App.lib, library: v.npLib, template: v.npTemplate, name: v.npName.trim(), props });
    } catch (e) { msg.warn('Das Symbol konnte nicht angelegt werden:\n' + e); return; }
    const name = v.npName.trim(), lib = v.npLib;
    await App.refreshAll();
    const p = Parts.all.find(x => x.library === lib && x.symbol === name);
    const r = await dialog({ kind: 'success', title: 'Bauteil angelegt', wide: true,
      html: `„${esc(name)}“ steht jetzt in der Bibliothek <b>${esc(lib)}</b> (Vorlage: ${esc(v.npTemplate)}).<div class="muted" style="margin-top:8px">Tipp: „Bibliothek laden“ holt das Datenblatt, „Bibliothek prüfen“ zeigt, ob noch etwas fehlt.</div>`,
      buttons: [{ label: 'Im Bauteile-Reiter zeigen', value: 'show' }, { label: 'OK', value: 'ok', primary: true }], defaultValue: 'ok' });
    v.npData = null; v.npCode = '';
    this.show('Neues Bauteil');
    if (r === 'show' && p) Parts.reveal(p);
  },

  // ------------------------------------------------------------ Bibliothek prüfen
  formLint(b) {
    b.append(
      this.info('Die Prüfung liest nur und ändert nichts. Fehler sind Dinge, die beim Bestellen oder in KiCad stören (fehlende Footprints, 3D-Modelle, Datenblätter, LCSC-Nummern); Hinweise und Informationen helfen beim Aufräumen.'),
      this.runBtn('Bibliothek prüfen', () => this.runLocal('Bibliothek prüfen', log => lintLibrary(log))));
  },
});
