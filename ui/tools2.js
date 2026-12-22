// Werkzeuge: Fertigungspaket, Projekt prüfen
Object.assign(Tools, {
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
      this.runBtn('Fertigungspaket erzeugen', () => this.doPackage(), true));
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
    if (this.v.bomMouser) a.push(['-MouserListe']);
    this.run('Fertigungspaket', 'Package.ps1', a, () => Projects.reload(), null, async () => {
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
      this.runBtn('Projekt prüfen', () => this.doCheck(), true));
  },

  async doCheck() {
    const p = await this.projectPath();
    if (!p) return;
    const pr = this.projectOf(p);
    let result = null, report = null, rev = '';
    const od = await outDirs(pr.dir), fert = od.misc;
    // Rohdaten der Prüfung im Datenordner des Programms (wird jedes Mal überschrieben); im Projekt entsteht nur der HTML-Bericht
    if (!App.paths || !App.paths.data_dir) App.paths = await invoke('app_paths').catch(() => ({}));
    const raw = App.paths.data_dir ? P.join(App.paths.data_dir, 'last_check.json') : '';
    const args = [['-Pfad', p], ['-LibraryRoot', App.lib]];
    if (raw) args.push(['-Ergebnis', raw]);
    this.run('Projekt prüfen', 'Check_Project.ps1', args, async () => {
      try {
        if (!raw) throw new Error('Datenordner nicht gefunden');
        const j = JSON.parse(await invoke('read_text', { path: raw }));
        result = evaluateCheck(j, { platinen: this.v.platinen || 1, useOwn: this.v.chkOwn, pcbCost: this.v.pcbCost, asmCost: this.v.asmCost });
        rev = j.rev || (await this.revisionOf(pr));
        const dir = j.misc || fert;
        report = P.join(dir, pr.name + '_Pruefbericht.html');
        await invoke('write_text', { path: report, text: checkReportHtml(j, result, { name: pr.name, rev, dir: pr.dir }) });
        this.append('Gray', '\nPrüfbericht: ' + report + '\n');
        this.append('', '\n');
        result.rows.forEach(r => this.append(r[0] === 'red' ? 'Red' : r[0] === 'yellow' ? 'Yellow' : r[0] === 'green' ? 'Green' : 'Gray', `● ${r[1]}: ${r[2]}\n`));
        result.short.slice(0, 20).forEach(s => this.append('Yellow', '   ' + s + '\n'));
        this.append('', `\nKosten Bauteile: ${euro(result.total)}  ·  gesamt: ${euro(result.all)}  ·  pro Platine: ${euro(result.all / (this.v.platinen || 1))}\n`);
      } catch (e) { this.append('Red', 'FEHLER beim Auswerten: ' + e + '\n'); }
    }, null, () => result ? {
      kind: result.worst === 'green' ? 'success' : 'warning', title: 'Prüfergebnis – ' + pr.name + (rev ? ' · Revision ' + rev : ''), html: result.html,
      file: report, fileLabel: 'Prüfbericht öffnen', folder: report ? P.dir(report) : fert,
    } : null);
  },
});
