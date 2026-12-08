// Übersicht: Zustand der Bibliothek und der KiCad-Einrichtung, Schnellzugriffe, Projekte
const Overview = {
  el: null,

  build() {
    this.el = $('#page-overview');
    this.el.innerHTML = '';
    this.el.appendChild(h(`
      <div class="stats" id="ovStats"></div>`));
    this.el.appendChild(h(`
      <div class="ov-grid">
        <div class="card">
          <div class="card-head"><h2>Allgemein</h2><span class="sub" id="ovSub"></span></div>
          <div class="card-body"><div class="info-list" id="ovInfo"></div></div>
        </div>
        <div class="card quick">
          <button class="btn primary" id="ovKiCad"><span data-icon="kicad"></span>KiCad starten</button>
          <button class="btn" id="ovLib"><span data-icon="library"></span>Bibliotheksordner öffnen</button>
          <button class="btn" id="ovProj"><span data-icon="folder"></span>Projektordner öffnen</button>
          <button class="btn" id="ovScripts"><span data-icon="file"></span>Skriptordner öffnen</button>
        </div>
      </div>`));
    this.el.appendChild(Projects.build());
    $('#ovKiCad').onclick = () => this.startKiCad();
    $('#ovLib').onclick = () => App.lib && showInExplorer(App.lib);
    $('#ovProj').onclick = async () => {
      const d = App.projectsRoot;
      const info = await invoke('path_info', { path: d });
      if (info.exists) showInExplorer(d);
      else msg.warn('Der Projektordner wurde nicht gefunden:\n' + d + '\n\nÜber „Projektordner wechseln …“ einen anderen Ordner wählen.');
    };
    $('#ovScripts').onclick = () => App.scriptsDir && showInExplorer(App.scriptsDir);
  },

  async startKiCad() {
    const k = (App.ov && App.ov.kicads) || [];
    if (!k.length) { msg.warn('KiCad wurde nicht gefunden.'); return; }
    try { await invoke('start_program', { path: k[0].kicad_exe }); status('KiCad wird gestartet …'); }
    catch (e) { msg.warn('KiCad konnte nicht gestartet werden:\n' + e); }
  },

  render() {
    const ov = App.ov;
    if (!ov) return;
    const rows = [];
    const add = (k, v, cls) => rows.push(`<div class="k">${esc(k)}</div><div class="v ${cls || ''}">${esc(v)}</div>`);
    // zuerst die drei Ordner untereinander
    add('Bibliotheksordner', App.lib || 'nicht gefunden', App.lib ? '' : 'warn');
    add('Projektordner', App.projectsRoot, App.projectsRootExists ? '' : 'warn');
    add('Skriptordner', (App.scriptsDir || 'nicht verfügbar' + (App.scriptsError ? ' (' + App.scriptsError + ')' : '')) + (App.scriptsEmbedded ? '   (aus der .exe entpackt)' : ''), App.scriptsDir ? '' : 'warn');
    if (!ov.kicads.length) add('KiCad', 'nicht gefunden – bitte KiCad installieren (kicad.org)', 'warn');
    else add('KiCad', ov.kicads.map(k => k.version).join(', ') + '   (' + ov.kicads[0].dir + ')');
    const libVar = ov.kicad_library_var ? P.win(ov.kicad_library_var) : null;
    if (!libVar) add('KICAD_LIBRARY', `in KiCad ${ov.cfg_version} nicht gesetzt – bitte unter Werkzeuge „KiCad einrichten“ ausführen`, 'warn');
    else if (P.same(libVar, App.lib)) add('KICAD_LIBRARY', `${libVar}   –  OK, KiCad ${ov.cfg_version} ist eingerichtet`, 'ok');
    else add('KICAD_LIBRARY', `${libVar}   –  zeigt nicht auf diesen Ordner – bitte „KiCad einrichten“ ausführen`, 'warn');
    const useMouser = App.useMouser;
    add('Mouser', !ov.has_mouser_key ? 'kein API-Key – unter Werkzeuge → Preise prüfen eintragen'
      : useMouser ? 'API-Key eingetragen, wird bei „Preise prüfen“ mit abgefragt' : 'API-Key eingetragen, Abfrage ist ausgeschaltet',
      ov.has_mouser_key ? '' : 'dim');

    const st = Parts.stats();
    const stats = [];
    if (st) {
      const minText = nf0.format(st.min);
      const detail = (st.lowL + st.lowM > 0)
        ? `   (unter ${minText} Stück bei LCSC: ${st.lowL}${st.mouser > 0 ? `, bei Mouser: ${st.lowM}, bei beiden: ${st.lowBoth}` : ''}  –  im Bauteile-Reiter rot)` : '';
      add('Bauteile', `${st.parts} Bauteile in ${st.libs} Bibliotheken  ·  ${st.lcsc} mit LCSC-Nummer  ·  ${st.mouser} mit Mouser-Nummer${st.mouser === 0 ? ' (noch keine Mouser-Abfrage)' : ''}`);
      add('Lager', st.low === 0
        ? `alle Bauteile sind bei mindestens einem Lieferanten mit ${minText} Stück oder mehr verfügbar${detail}`
        : `${st.low} Bauteile sind bei keinem Lieferanten mit ${minText} Stück verfügbar${detail}`,
        st.low === 0 ? (st.lowL + st.lowM > 0 ? '' : 'ok') : 'warn');
      if (st.noPrice > 0) add('Preise', `${st.noPrice} Bauteile mit LCSC-Nummer ohne Preis – „Preise prüfen“ ausführen`, 'warn');
      if (App.scan && App.scan.errors.length) add('Lesefehler', App.scan.errors.join('; '), 'warn');
      stats.push(['Bauteile', nf0.format(st.parts), `in ${st.libs} Bibliotheken`, '']);
      stats.push(['Knapp am Lager', nf0.format(st.low), `unter ${minText} Stück bei allen Lieferanten`, st.low ? 'warn' : 'ok']);
    }
    const lr = ov.last_report;
    add('Letzter Preisbericht', lr ? `${fmtDate(lr.mtime)}   (${lr.name})` : 'noch keiner');
    // älter als eine Woche: rot, sonst grün
    const old = !lr || Date.now() - lr.mtime > 7 * 86400000;
    stats.push(['Letzter Preisbericht', lr ? fmtDate(lr.mtime).split(' ')[0] : '–', lr ? fmtDate(lr.mtime).split(' ')[1] + ' Uhr' + (old ? ' · älter als eine Woche' : '') : 'noch keiner', old ? 'warn' : 'ok']);
    $('#ovInfo').innerHTML = rows.join('');
    $('#ovStats').innerHTML = stats.map(s => `<div class="card stat ${s[3]}"><div class="n">${esc(s[1])}</div><div class="l"><b>${esc(s[0])}</b> · ${esc(s[2])}</div></div>`).join('');
    $('#ovSub').textContent = ov.kicads.length ? 'KiCad ' + ov.kicads[0].version : '';
    $('#ovKiCad').disabled = !ov.kicads.length;
  },
};
