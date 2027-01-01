// Hauptprogramm: Navigation, Darstellung, Laden, Berichte, Dokumentation
const PAGE_TITLES = {
  overview: 'Übersicht', design: 'PCB-Design', tools: 'Werkzeuge', parts: 'Bauteile', reports: 'Berichte', docs: 'Dokumentation', settings: 'Einstellungen',
  libhome: 'Bibliothek', libparts: 'Bauteile verwalten', libstock: 'Lager', libstatus: 'Bauteilstatus', libcheck: 'Bibliothek prüfen',
};
// zwei Programmbereiche: Engineering Desktop (Projekte, blau) und Library Desktop (Bibliothekspflege, rot)
const MODE_PAGES = {
  eng: ['overview', 'design', 'tools', 'parts', 'reports', 'docs', 'settings'],
  lib: ['libhome', 'libparts', 'libstock', 'libstatus', 'libcheck', 'docs', 'settings'],
};
const MODE_NAMES = { eng: 'Engineering Desktop', lib: 'Library Desktop' };

const App = {
  lib: null,
  projectsRoot: null,
  projectsRootExists: true,
  scriptsDir: null,
  scriptsEmbedded: false,
  scriptsError: null,
  ov: null,
  scan: null,
  page: 'overview',
  mode: 'eng',
  useMouser: true,
  themeMode: 'Auto',
  version: '',

  async start() {
    // Sprache der Oberfläche, Umschalter DE/EN oben rechts. Erster Start ohne gespeicherte Sprache: wie Windows
    // (Deutsch, sonst Englisch); wer das Programm schon ohne eigene Auswahl benutzt hat, behält Englisch.
    let lang = await Settings.get('Language').catch(() => null);
    if (lang !== 'de' && lang !== 'en') {
      lang = await FirstRun.needed().catch(() => false) ? await invoke('system_language').catch(() => 'en') : 'en';
      Settings.set('Language', lang).catch(() => {});
    }
    I18N.set(lang);
    $$('#langSwitch button').forEach(b => b.onclick = () => { I18N.set(b.dataset.lang); Settings.set('Language', I18N.lang); Design.render(); });
    applyIcons();
    $$('#nav .nav-item').forEach(b => b.onclick = () => this.go(b.dataset.page));
    $('#modeSwitch').onclick = () => this.setMode(this.mode === 'lib' ? 'eng' : 'lib');
    // das Programm startet immer im Engineering Desktop
    this.applyMode('eng');
    Grain.init();
    SideAnim.init();
    ActionHistory.init();
    Zoom.init();
    $$('#themeSwitch button').forEach(b => b.onclick = () => this.setTheme(b.dataset.themeMode));
    $('#btnRefresh').onclick = () => this.refreshCurrent();
    document.addEventListener('keydown', e => {
      if (e.key === 'F5' || (e.ctrlKey && !e.altKey && e.key.toLowerCase() === 'r')) { e.preventDefault(); this.refreshCurrent(); }   // nie die Oberfläche neu laden
      if (e.ctrlKey && /^[1-7]$/.test(e.key)) { e.preventDefault(); const pg = MODE_PAGES[this.mode][+e.key - 1]; if (pg) this.go(pg); }
      if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'l') { e.preventDefault(); this.setMode(this.mode === 'lib' ? 'eng' : 'lib'); }
      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'f') { e.preventDefault(); closeMenus(); Palette.open(); }
    });
    // Links: Webadressen extern öffnen, Anker in der Dokumentation anspringen
    document.addEventListener('click', e => {
      const a = e.target.closest('a[data-href]');
      if (!a) return;
      e.preventDefault();
      const href = a.dataset.href;
      if (href.startsWith('#')) {
        const t = document.getElementById(decodeURIComponent(href.slice(1)));
        if (t) t.scrollIntoView({ behavior: 'smooth', block: 'start' });
      } else if (/^https?:/i.test(href)) openPath(href);
      // relative Links der README: neben der README im Programmordner
      else if (App.readmePath) openPath(P.join(P.dir(App.readmePath), P.win(href)));
    });
    // Kontextmenü des Browsers nur in Eingabefeldern und für markierten Text zulassen: ohne Markierung enthält es
    // „Aktualisieren“, das die Oberfläche neu lädt und ein laufendes Werkzeug von ihr trennt
    document.addEventListener('contextmenu', e => {
      if (e.target.closest('input, textarea')) return;
      const sel = window.getSelection();
      if (e.target.closest('.selectable, .log, .markdown') && sel && !sel.isCollapsed && sel.containsNode(e.target, true)) return;
      e.preventDefault();
    });

    await this.initTheme();
    const info = await invoke('init');
    this.version = info.version;
    $('#version').textContent = 'Version ' + info.version;
    $('#btnPalette').onclick = () => Palette.open();
    // Logo und Programmname oben links: ein gemeinsamer Knopf (auch der Spalt dazwischen) für „Über KiCad Engineering Desktop“
    const brand = $('.brand');
    brand.classList.add('brand-click');
    brand.title = 'Über KiCad Engineering Desktop';
    brand.setAttribute('role', 'button');
    brand.tabIndex = 0;
    brand.onclick = () => About.open();
    brand.onkeydown = e => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); About.open(); } };
    this.applyInit(info);
    // Programm- und Datenordner; Berichte liegen in %APPDATA%\KiCadEngineeringDesktop\log
    this.paths = await invoke('app_paths').catch(() => ({}));
    this.logDir = this.paths.data_dir ? P.join(this.paths.data_dir, 'log') : '';
    this.useMouser = (await Settings.get('UseMouser')) !== '0';

    if (await FirstRun.needed()) await FirstRun.defaults();
    Overview.build();
    await Tools.build();
    await Parts.build();
    this.buildReports();
    this.buildDocs();

    await listen('tool-output', e => Tools.onOutput(e.payload));
    await listen('tool-exit', e => Tools.onExit(e.payload));
    await Tools.resume();
    await listen('close-requested', async () => {
      const prices = Tools.runTitle === 'Preise & Lager prüfen';
      const text = prices
        ? 'Die Preisprüfung (Update der Preise und Lagerbestände) läuft noch.\n\nWird das Programm jetzt beendet, wird sie abgebrochen und verworfen – in der Bibliothek ändert sich nichts.\n\nTrotzdem beenden?'
        : Tools.runTitle + ' läuft noch. Abbrechen und beenden?';
      if (await dialog({ kind: 'warning', title: prices ? 'Preisprüfung läuft noch' : 'Es läuft noch etwas', text,
        buttons: [{ label: 'Abbrechen und beenden', value: true, danger: true }, { label: 'Weiterlaufen lassen', value: false, primary: true }], defaultValue: false })) invoke('quit_app');
    });
    this.initDrop();
    // KiCad inzwischen installiert? Bei der Rückkehr ins Fenster neu suchen, damit die Knöpfe wieder aktiv werden
    window.addEventListener('focus', () => { if (this.ready && !KiCad.ok() && !Tools.running) this.refreshOverview().catch(() => {}); });

    // erster Start nach der Installation: Bibliotheks- und Projektordner festlegen (Pflicht)
    const firstRun = await FirstRun.needed();
    if (firstRun) this.applyInit(await FirstRun.show(info));
    else if (!this.lib) {
      await msg.warn('Der Bibliotheksordner wurde nicht gefunden (Ordner mit „symbols“ und „footprints“).\n\nBitte im nächsten Fenster wählen.');
      await this.changeLibRoot(true);
    }
    this.go(MODE_PAGES[this.mode][0]);
    // Bibliothek in KiCad noch nicht eingetragen: zuerst einrichten, damit danach alles fertig geladen wird
    await this.refreshOverview().catch(e => console.warn(e));
    await SetupPopup.run().catch(e => console.warn(e));
    await this.refreshAll();
    if (firstRun) await FirstRun.fit();
    this.ready = true;
    if (LIB_PAGES.includes(this.page)) LibDesk.show(this.page).catch(e => console.warn(e));
    await this.legacyCleanup();
    AutoPrices.start().catch(() => {});
    Updates.restore().catch(() => {});
    if ((await Settings.get('TauriUpdateCheck')) === '1') setTimeout(() => Updates.check(false), 4000);
    // Datei als Startparameter (z. B. auf die .exe gezogen)
    for (const a of info.args || []) {
      if (/\.(kicad_sch|kicad_pro)$/i.test(a)) Tools.takeBom(a);
    }
  },

  applyInit(info) {
    this.lib = info.library_root;
    this.projectsRoot = info.projects_root;
    this.scriptsDir = info.scripts_dir;
    this.scriptsEmbedded = info.scripts_embedded;
    this.scriptsError = info.scripts_error;
  },

  // liefert ein Promise, das erfüllt ist, wenn die Seite sichtbar und eingelesen ist
  go(page) {
    // ungespeicherte Änderungen im Bauteil-Editor des Library Desktop
    if (this.page === 'libparts' && page !== 'libparts' && LibDesk.dirty) {
      return LibDesk.confirmLeave().then(ok => { if (ok) return this.go(page); });
    }
    // Seite gehört zum anderen Programmbereich: mit Überblendung dorthin wechseln
    if (!MODE_PAGES[this.mode].includes(page)) {
      if (this.ready) return this.setMode(LIB_PAGES.includes(page) ? 'lib' : 'eng', page);
      this.applyMode(LIB_PAGES.includes(page) ? 'lib' : 'eng');
    }
    if (this.ready) ActionHistory.nav(this.page, page);
    this.page = page;
    $$('#nav .nav-item').forEach(b => b.classList.toggle('active', b.dataset.page === page));
    $$('.page').forEach(p => p.classList.toggle('active', p.id === 'page-' + page));
    $('#pageTitle').textContent = PAGE_TITLES[page];
    $('#btnRefresh').disabled = !['overview', 'design', 'reports', 'docs', 'parts', 'settings', ...LIB_PAGES].includes(page);
    closeMenus();
    Updates.onPage(page);
    if (page === 'tools') { Tools.syncProject(); Tools.scrollLog(); }
    // beim Öffnen eines Reiters dessen Daten neu einlesen
    if (this.ready) return this.refreshOnShow(page).catch(e => console.warn(e));
    if (page === 'settings') return SettingsPage.build().catch(e => msg.warn(String(e)));
    return Promise.resolve();
  },

  async refreshOnShow(page) {
    if (!this.lib) return;
    if (this._refreshing === page) return this._refreshP;
    const p = this._refreshP = this.refreshPage(page);
    return p;
  },
  async refreshPage(page) {
    this._refreshing = page;
    try {
      if (page === 'overview') { await this.refreshOverview(); await Projects.reload(); }
      else if (page === 'design') await Design.show();
      else if (page === 'reports') await this.fillReports();
      else if (page === 'docs') await this.loadReadme();
      else if (page === 'parts') {
        await Lager.load();
        this.scan = await invoke('scan_library', { lib: this.lib, now: dateNow() });
        Parts.load(this.scan);
        Overview.render();
        Usage.map = null; Hist.data = null;
        if (Parts.detail) Parts.renderDetail(Parts.cur);
      }
      else if (page === 'settings') await SettingsPage.build();
      else if (LIB_PAGES.includes(page)) await LibDesk.show(page);
    } finally { this._refreshing = null; }
  },

  // ------------------------------------------------------------ Programmbereich (Engineering / Library Desktop)
  applyMode(mode) {
    this.mode = mode === 'lib' ? 'lib' : 'eng';
    const lib = this.mode === 'lib';
    document.documentElement.dataset.mode = this.mode;
    $$('#nav .nav-eng').forEach(b => { b.hidden = lib; });
    $$('#nav .nav-lib').forEach(b => { b.hidden = !lib; });
    $('#brandLogo').innerHTML = icon(lib ? 'library' : 'chip');
    $('#brandSub').textContent = MODE_NAMES[this.mode];
    const other = lib ? 'eng' : 'lib';
    $('#msLogo').className = 'ms-logo ms-' + other;
    $('#msLogo').innerHTML = icon(other === 'lib' ? 'library' : 'chip');
    $('#msName').textContent = MODE_NAMES[other];
    $('#modeSwitch').title = `Wechseln zu KiCad ${MODE_NAMES[other]} (Strg+Umschalt+L)`;
    document.title = 'KiCad ' + MODE_NAMES[this.mode];
  },
  async setMode(mode, page) {
    // läuft gerade eine Überblendung, wird der Wechsel danach ausgeführt (nicht ohne Animation)
    if (this._fading) { this._pendingMode = [mode, page]; return this._fading; }
    if (this.mode === 'lib' && mode !== 'lib' && !await LibDesk.confirmLeave()) return;
    LibDesk.dirty = false;
    const target = mode === 'lib' ? 'lib' : 'eng';
    const swap = () => {
      this.applyMode(target);
      // gemeinsame Seiten (Dokumentation, Einstellungen) bleiben offen
      return this.go(page || (['docs', 'settings'].includes(this.page) ? this.page : MODE_PAGES[this.mode][0]));
    };
    if (target === this.mode) { await swap(); return; }
    await this.modeFade(target, swap);
    const next = this._pendingMode;
    this._pendingMode = null;
    if (next) await this.setMode(next[0], next[1]);
  },
  // Überblendung beim Wechsel zwischen Engineering und Library Desktop: ein Schleier in der Farbe des
  // Zielbereichs blendet ein, darunter wird umgeschaltet und die Seite fertig aufgebaut, dann blendet er wieder aus.
  // Der Schleier wird erst gezeigt, wenn er sicher gezeichnet ist (zwei Frames), und die Seite wird erst
  // aufgebaut, wenn er ganz deckt – so ist die Animation bei jedem Wechsel zu sehen, auch wenn das Einlesen dauert.
  modeFade(target, swap) {
    const reduce = window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (reduce) return Promise.resolve(swap());
    const run = async () => {
      const veil = document.createElement('div');
      veil.className = 'mode-veil mv-' + target;
      veil.innerHTML = `<div class="mv-grain"></div><div class="mv-logo">${icon(target === 'lib' ? 'library' : 'chip')}</div><div class="mv-name">${esc(MODE_NAMES[target])}</div>`;
      document.body.appendChild(veil);
      const wait = ms => new Promise(r => setTimeout(r, ms));
      const frame = () => new Promise(r => requestAnimationFrame(() => r()));
      const anim = (from, to, ms, easing) => {
        const a = veil.animate([{ opacity: from }, { opacity: to }], { duration: ms, easing, fill: 'forwards' });
        // Sicherheitsnetz: endet die Animation nicht (z. B. Fenster verdeckt), nach der Dauer weitermachen
        return Promise.race([a.finished.catch(() => {}), wait(ms + 250)]);
      };
      try {
        await frame(); await frame();
        await anim(0, 1, 260, 'cubic-bezier(.4, 0, .2, 1)');
        veil.style.opacity = '1';
        // Seite des Zielbereichs aufbauen, solange der Schleier deckt (höchstens 1,5 s warten)
        await Promise.race([Promise.resolve(swap()).catch(e => console.warn(e)), wait(1500)]);
        await frame(); await frame();
        await wait(120);
        await anim(1, 0, 420, 'cubic-bezier(.4, 0, .2, 1)');
      } finally {
        veil.remove();
      }
    };
    const p = this._fading = run().finally(() => { this._fading = null; });
    return p;
  },

  // ------------------------------------------------------------ Darstellung
  async initTheme() {
    const m = await Settings.get('Theme');
    this.themeMode = ['Light', 'Dark', 'Auto'].includes(m) ? m : 'Auto';
    this.mq = window.matchMedia('(prefers-color-scheme: dark)');
    this.mq.addEventListener('change', () => this.applyTheme());
    this.applyTheme();
  },
  setTheme(m) {
    this.themeMode = m;
    Settings.set('Theme', m);
    this.applyTheme();
  },
  applyTheme() {
    const dark = this.themeMode === 'Dark' || (this.themeMode === 'Auto' && this.mq.matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    $$('#themeSwitch button').forEach(b => b.classList.toggle('on', b.dataset.themeMode === this.themeMode));
    // Auswahl unter Einstellungen → Darstellung → Farben mitführen (auch beim Umschalten unten links)
    $$('.theme-seg button').forEach(b => b.classList.toggle('on', b.dataset.k === this.themeMode));
  },

  // ------------------------------------------------------------ Laden
  async refreshOverview() {
    if (!this.lib) return;
    this.ov = await invoke('overview', { lib: this.lib, projectsRoot: this.projectsRoot });
    this.projectsRoot = this.ov.projects_root;
    this.projectsRootExists = (await invoke('path_info', { path: this.projectsRoot })).exists;
    Overview.render();
    KiCad.sync();
    if (!KiCadLibs.busy) await KiCadLibs.check();
  },

  async refreshAll() {
    if (!this.lib) return;
    status('Bibliothek wird gelesen …', true);
    $('#statusDot').classList.add('busy');
    try {
      await this.refreshOverview();
      await Lager.load();
      this.scan = await invoke('scan_library', { lib: this.lib, now: dateNow() });
      Parts.load(this.scan);
      Overview.render();
      if (!Projects.root || !P.same(Projects.root, this.projectsRoot)) await Projects.setRoot(this.projectsRoot);
      else await Projects.reload();
      if (Tools.current === 'KiCad einrichten' || Tools.current === 'Preise & Lager prüfen') Tools.show(Tools.current);
      await this.fillReports();
      await this.loadReadme();
      const t = new Date();
      if (!Tools.running) status(`${Parts.all.length} Bauteile geladen  –  ${pad2(t.getHours())}:${pad2(t.getMinutes())}:${pad2(t.getSeconds())}`);
    } catch (e) {
      msg.error('Fehler beim Lesen der Bibliothek:\n' + e);
    } finally {
      if (!Tools.running) $('#statusDot').classList.remove('busy');
    }
  },

  // alter Programmordner .misc\app (C#-Version) wird nicht mehr gebraucht
  async legacyCleanup() {
    if (!this.lib) return;
    const info = await invoke('legacy_app', { lib: this.lib, apply: false }).catch(() => null);
    if (!info || !info.exists) return;
    const r = await dialog({
      kind: 'question', title: 'Alten Programmordner entfernen?',
      text: `Der Ordner „${info.dir}“ gehört zur alten C#-Version und wird nicht mehr gebraucht: Skripte liegen jetzt im Programmordner, Berichte unter „%APPDATA%\\KiCadEngineeringDesktop\\log“.\n\nNoch fehlende Berichte werden übernommen, danach wandert der alte Ordner in den Papierkorb (in Git als gelöscht sichtbar – beim nächsten Hochladen mit übertragen).`,
      buttons: [{ label: 'In den Papierkorb', value: true, primary: true }, { label: 'Später', value: false }],
    });
    if (!r) return;
    try {
      const done = await invoke('legacy_app', { lib: this.lib, apply: true });
      toast('Alter Ordner .misc\\app entfernt' + (done.copied.length ? ` (${done.copied.length} Berichte übernommen)` : ''));
      await this.refreshOverview();
    } catch (e) { msg.warn(String(e)); }
  },

  async refreshCurrent() {
    if (this.page === 'overview') { await this.refreshOverview(); await Projects.reload(); status('Übersicht aktualisiert'); }
    else if (this.page === 'reports') { await this.fillReports(); status('Berichte aktualisiert'); }
    else if (this.page === 'docs') { await this.loadReadme(); status('Dokumentation neu geladen'); }
    else if (this.page === 'parts') { Parts.svgCache = {}; Usage.map = null; await this.refreshAll(); Parts.renderDetail(Parts.cur); }
    else if (this.page === 'settings') { await SettingsPage.build(); }
    else if (LIB_PAGES.includes(this.page)) {
      if (LibDesk.dirty && !await LibDesk.confirmLeave()) return;
      Parts.svgCache = {}; Usage.map = null; LibDesk.libFiles = null;
      await StockMeta.load(); await LibTrash.load();
      await LibDesk.refresh(this.page);
      await KiCadLibs.check();
      status(`${Parts.all.length} Bauteile neu eingelesen`);
    }
  },

  async changeLibRoot(mustChoose) {
    if (Tools.running) { msg.info('Bitte warten, bis das laufende Werkzeug fertig ist.'); return; }
    for (;;) {
      const d = await pickDialog('pick_folder', { title: 'Bibliotheksordner wählen (der Ordner, der „symbols“ und „footprints“ enthält)', start: this.lib });
      if (!d) return;
      try {
        let info;
        try { info = await invoke('set_library_root', { path: d }); }
        catch (e) {
          if (!String(e).startsWith('NOLIB')) throw e;
          // kein Bibliotheksordner: anbieten, „symbols“ und „footprints“ darin anzulegen
          const r = await dialog({
            kind: 'question', title: 'Kein Bibliotheksordner',
            text: `Im Ordner „${d}“ fehlen die Unterordner „symbols“ und „footprints“.\n\nSollen sie angelegt werden? Der Ordner wird dann als neue, leere Bibliothek verwendet.`,
            buttons: [{ label: 'Ordner anlegen', value: 'create', primary: true }, { label: 'Anderen Ordner wählen', value: 'other' }, { label: 'Abbrechen', value: 'cancel' }],
          });
          if (r === 'other') continue;
          if (r !== 'create') return;
          info = await invoke('set_library_root', { path: d, create: true });
        }
        this.applyInit(info);
        if (!mustChoose) await this.refreshAll();
        this.afterFolderChange();
        status('Bibliotheksordner: ' + d);
        return;
      } catch (e) { await msg.warn(String(e).replace(/^NOLIB: /, '')); }
    }
  },

  // nach einem Ordnerwechsel die gerade sichtbare Seite neu aufbauen, damit der neue Pfad sofort erscheint
  afterFolderChange() {
    Overview.render();
    if (this.page === 'settings') SettingsPage.build();
  },

  async changeProjRoot() {
    const d = await pickDialog('pick_folder', { title: 'Ordner mit den KiCad-Projekten wählen', start: this.projectsRoot });
    if (!d) return;
    await Settings.set('ProjectsRoot', d);
    this.projectsRoot = d;
    this.projectsRootExists = true;
    await Projects.setRoot(d);
    this.afterFolderChange();
    status('Projektordner: ' + d);
  },

  // ------------------------------------------------------------ Berichte
  buildReports() {
    const el = $('#page-reports');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card list-card">
      <div class="bar">
        <button class="btn" id="rpOpen" disabled><span data-icon="external"></span>Öffnen</button>
        <button class="btn" id="rpExplorer"><span data-icon="folder"></span>Im Explorer zeigen</button>
        <button class="btn primary" id="rpLatest"><span data-icon="chart"></span>Neuester Bericht im Browser</button>
      </div>
      <div class="changes" id="rpChanges" hidden></div>
      <div class="table-wrap" id="rpWrap" tabindex="0">
        <table class="grid" id="rpTable"><colgroup><col><col><col><col><col></colgroup>
        <thead><tr><th>Datei</th><th>Art</th><th style="text-align:right">Preisstaffel</th><th>Datum</th><th style="text-align:right">Größe</th></tr></thead><tbody id="rpBody"></tbody></table>
      </div></div>`));
    this.reportSel = null;          // zuletzt angeklickter Bericht (Anker für Umschalt-Klick)
    this.reportSet = new Set();     // markierte Berichte (Strg-/Umschalt-Klick, Strg+A)
    // Spaltenbreiten per Ziehen, gespeichert
    Settings.get('TauriReportCols4').then(v => {
      let w = [340, 200, 110, 150, 90];
      try { const s = JSON.parse(v || 'null'); if (Array.isArray(s) && s.length === 5) w = s.map(x => Math.max(40, +x || 100)); } catch { /* Standard */ }
      attachColResize($('#rpTable'), w, ww => Settings.set('TauriReportCols4', JSON.stringify(ww)));
    });
    $('#rpOpen').onclick = () => this.openReport();
    // ohne Auswahl den Berichtsordner öffnen; ist ein Bericht ausgewählt, ist er im Explorer markiert
    $('#rpExplorer').onclick = () => {
      const sel = this.selectedReports();
      if (sel.length) showInExplorer(sel[0].path);
      else if (this.logDir) showInExplorer(this.logDir);
      else if (this.reports && this.reports.length) showInExplorer(P.dir(this.reports[0].path));
    };
    $('#rpLatest').onclick = () => {
      const r = (this.reports || [])[0];
      if (r) openPath(r.path); else msg.info('Es gibt noch keinen Preisbericht.');
    };
    $('#rpWrap').addEventListener('keydown', e => {
      if (e.key === 'Enter') this.openReport();
      if (e.key === 'Delete') { const sel = this.selectedReports(); if (sel.length) this.deleteReports(sel); }
      if (e.ctrlKey && e.key.toLowerCase() === 'a') {
        e.preventDefault();
        this.reportSet = new Set((this.reports || []).map(r => r.path));
        this.markReports();
      }
    });
  },

  // Preisänderungen zwischen den beiden letzten Preisberichten (nur Infozeile, ohne Aufklappen)
  async fillChanges() {
    const el = $('#rpChanges');
    if (!el || !this.lib) return;
    const m = await Hist.load(true);
    const ch = Hist.changes();
    const n = Object.values(m).filter(p => p.length).length;
    if (!n) { el.hidden = true; return; }
    el.hidden = false;
    const up = ch.filter(c => c.dp > 0).length, down = ch.filter(c => c.dp < 0).length, st = ch.filter(c => c.ds).length;
    const t = Hist.times || [];
    const between = t.length >= 2
      ? `Verglichen: Preisbericht vom ${fmtDate(t[t.length - 2])} mit dem vom ${fmtDate(t[t.length - 1])}`
      : t.length === 1 ? `Erst ein Preisbericht vorhanden (${fmtDate(t[0])})` : '';
    el.innerHTML = `<div class="ch-head"><b>Änderungen seit dem vorigen Preisbericht</b>
        <span class="pill warn">${up} teurer</span><span class="pill ok">${down} günstiger</span><span class="pill info">${st} Lager stark verändert</span></div>
      ${between ? `<div class="ch-sub muted small">${esc(between)}</div>` : ''}`;
  },

  async fillReports() {
    if (!this.lib) return;
    // nur Preisberichte anzeigen, keine Protokolle oder sonstigen Dateien des log-Ordners
    this.reports = (await invoke('reports', { lib: this.lib })).filter(r => /^(prices|preise)_.*\.html$/i.test(r.name));
    if (this.page === 'reports') this.fillChanges();
    const kind = n => {
      const x = P.ext(n);
      return x === '.html' ? ['chart', /_partial(-\d+)?\.html$/i.test(n) ? 'Teilbericht (Browser)' : 'Bericht (Browser)'] : x === '.csv' ? ['file', 'Tabelle (Excel)'] : x === '.txt' ? ['file', 'Protokoll'] : ['file', x];
    };
    $('#rpBody').innerHTML = this.reports.map((r, i) => {
      const [ic, k] = kind(r.name);
      return `<tr class="item" data-i="${i}"><td><div class="fname">${icon(ic)}<span>${esc(r.name)}</span></div></td>
        <td>${esc(k)}</td><td class="num rp-tier">${esc(this.tierText(r))}</td><td>${esc(fmtDate(r.mtime))}</td><td class="num">${nf0.format(Math.max(1, Math.round(r.size / 1024)))} KB</td></tr>`;
    }).join('') || '<tr><td colspan="5" class="empty" style="max-width:none">Noch keine Berichte</td></tr>';
    this.fillTiers();
    // nicht mehr vorhandene Berichte aus der Markierung nehmen
    const have = new Set(this.reports.map(r => r.path));
    this.reportSet = new Set([...this.reportSet].filter(p => have.has(p)));
    if (this.reportSel && !have.has(this.reportSel)) this.reportSel = null;
    this.markReports();
    $$('#rpBody tr.item').forEach(tr => {
      const i = +tr.dataset.i, r = this.reports[i];
      tr.onmousedown = e => {
        if (e.button === 2 && this.reportSet.has(r.path)) return;   // Rechtsklick in die Markierung: Markierung bleibt
        if (e.button > 2) return;
        if (e.shiftKey && this.reportSel) {
          const a = this.reports.findIndex(x => P.same(x.path, this.reportSel));
          const [lo, hi] = a < 0 ? [i, i] : [Math.min(a, i), Math.max(a, i)];
          if (!e.ctrlKey) this.reportSet.clear();
          this.reports.slice(lo, hi + 1).forEach(x => this.reportSet.add(x.path));
        } else if (e.ctrlKey) {
          if (this.reportSet.has(r.path)) this.reportSet.delete(r.path); else this.reportSet.add(r.path);
          this.reportSel = r.path;
        } else {
          this.reportSet = new Set([r.path]);
          this.reportSel = r.path;
        }
        this.markReports();
      };
      tr.ondblclick = () => openPath(r.path);
      tr.oncontextmenu = e => {
        e.preventDefault();
        if (!this.reportSet.has(r.path)) { this.reportSet = new Set([r.path]); this.reportSel = r.path; this.markReports(); }
        this.reportMenu(r, e.clientX, e.clientY);
      };
    });
  },

  // Preisstaffel, mit der ein Bericht erstellt wurde (steht im Kopf der HTML-Datei; je Datei nur einmal gelesen)
  tiers: new Map(),
  tierText(r) {
    const n = this.tiers.get(r.path);
    return n === undefined ? '…' : n ? nf0.format(n) + ' Stück' : '–';
  },
  async fillTiers() {
    const list = this.reports;
    for (let i = 0; i < list.length; i++) {
      const r = list[i];
      if (this.tiers.has(r.path)) continue;
      let n = 0;
      try {
        const m = /Preisstaffel f(?:ü|&uuml;)r ([\d.]+) St/.exec(await invoke('read_text', { path: r.path }));
        if (m) n = parseInt(m[1].replace(/\./g, ''), 10) || 0;
      } catch { /* nicht lesbar: ohne Angabe */ }
      this.tiers.set(r.path, n);
      if (this.reports !== list) return;            // Liste wurde inzwischen neu aufgebaut
      const td = $(`#rpBody tr.item[data-i="${i}"] .rp-tier`);
      if (td) td.textContent = this.tierText(r);
    }
  },

  // Markierung der Berichtsliste anzeigen
  markReports() {
    $$('#rpBody tr.item').forEach(tr => {
      const r = (this.reports || [])[+tr.dataset.i];
      tr.classList.toggle('sel', !!r && this.reportSet.has(r.path));
    });
    // „Öffnen“ erst mit einem ausgewählten Bericht
    const ob = $('#rpOpen');
    if (ob) ob.disabled = !this.selectedReports().length;
  },
  selectedReports() { return (this.reports || []).filter(r => this.reportSet.has(r.path)); },

  // Rechtsklickmenü einer Berichtsdatei
  reportMenu(r, x, y) {
    const x2 = P.ext(r.name);
    const sel = this.selectedReports();
    if (sel.length > 1) {
      contextMenu(x, y, [
        { header: `${sel.length} Berichte markiert` },
        { label: `${sel.length} Berichte löschen (Papierkorb)`, icon: 'trash', key: 'Entf', danger: true, action: () => this.deleteReports(sel) },
        '-',
        { label: 'Pfade kopieren', icon: 'clipboard', action: async () => { if (await copyText(sel.map(q => q.path).join('\r\n'))) toast(`${sel.length} Pfade kopiert`); } },
        '-',
        { label: 'Aktualisieren', icon: 'refresh', key: 'F5', action: async () => { await this.fillReports(); status('Berichte aktualisiert'); } },
      ]);
      return;
    }
    contextMenu(x, y, [
      { label: x2 === '.html' ? 'Im Browser öffnen' : 'Öffnen', icon: x2 === '.html' ? 'chart' : 'external', bold: true, key: 'Eingabe', action: () => openPath(r.path) },
      { label: 'Im Explorer zeigen', icon: 'folder', action: () => showInExplorer(r.path) },
      '-',
      { label: 'Pfad kopieren', icon: 'clipboard', action: async () => { if (await copyText(r.path)) toast('Pfad kopiert'); } },
      { label: 'Dateiname kopieren', icon: 'clipboard', action: async () => { if (await copyText(r.name)) toast('Dateiname kopiert'); } },
      '-',
      { label: 'Löschen (Papierkorb)', icon: 'trash', key: 'Entf', danger: true, action: () => this.deleteReports([r]) },
      '-',
      { label: 'Aktualisieren', icon: 'refresh', key: 'F5', action: async () => { await this.fillReports(); status('Berichte aktualisiert'); } },
    ]);
  },

  // markierte Berichte in den Papierkorb (mit Rückfrage)
  async deleteReports(list) {
    if (!list.length) return;
    const text = list.length === 1 ? '„' + list[0].name + '“ in den Papierkorb verschieben?' : `${list.length} Berichte in den Papierkorb verschieben?`;
    if (!await msg.ask(text, { kind: 'question', yes: 'In den Papierkorb' })) return;
    const errors = await invoke('delete_paths', { paths: list.map(r => r.path) });
    if (errors.length) msg.warn('Löschen nicht möglich:\n' + errors.join('\n'));
    list.forEach(r => this.reportSet.delete(r.path));
    if (list.some(r => P.same(this.reportSel, r.path))) this.reportSel = null;
    Hist.data = null;
    await this.fillReports();
    status(list.length === 1 ? 'Gelöscht: ' + list[0].name : `${list.length - errors.length} Berichte gelöscht`);
  },

  openReport() {
    const sel = this.selectedReports();
    if (sel.length) openPath(sel[0].path);
  },

  // ------------------------------------------------------------ Dokumentation
  buildDocs() {
    const el = $('#page-docs');
    el.innerHTML = '';
    el.appendChild(h(`<div class="card doc-card">
      <div class="bar"><button class="btn" id="dcEdit"><span data-icon="pencil"></span>README im Editor öffnen</button>
        <span class="muted small" id="dcPath" style="margin-left:auto"></span></div>
      <div class="doc-layout"><nav class="doc-toc" id="dcToc"></nav><article class="markdown" id="dcBody"></article></div></div>`));
    $('#dcEdit').onclick = () => {
      if (this.readmeExists) openPath(this.readmePath);
      else msg.info('README.md nicht gefunden: ' + (this.readmePath || ''));
    };
    // Rechtsklick: nur den markierten Text als reinen Text kopieren (ohne Formatierung)
    const body = $('#dcBody');
    const plain = () => String(getSelection()).replace(/\u00a0/g, ' ').trim();
    body.addEventListener('contextmenu', e => {
      e.preventDefault();
      e.stopPropagation();
      const t = plain();
      contextMenu(e.clientX, e.clientY, [
        { label: 'Kopieren', icon: 'clipboard', key: 'Strg+C', disabled: !t, action: async () => { if (await copyText(t)) status('Text kopiert'); } },
      ]);
    });
    // auch Strg+C liefert nur reinen Text
    body.addEventListener('copy', e => {
      const t = plain();
      if (!t) return;
      e.preventDefault();
      e.clipboardData.setData('text/plain', t);
    });
  },

  // README des Programms (Programmordner; fehlt sie, die in die .exe eingebettete Fassung)
  async loadReadme() {
    try {
      const rd = await invoke('readme');
      this.readmePath = rd.path;
      this.readmeExists = rd.exists;
      $('#dcPath').textContent = rd.exists ? rd.path : '';
      $('#dcEdit').disabled = !rd.exists;
      const r = Markdown.render(rd.text);
      $('#dcBody').innerHTML = r.html;
      $('#dcToc').innerHTML = r.toc.map(t => `<a href="#" data-href="#${esc(t.id)}" class="l${t.lvl}">${esc(t.text)}</a>`).join('');
    } catch (e) {
      $('#dcBody').innerHTML = `<p class="warn-text">README.md nicht gefunden: ${esc(this.readmePath || String(e))}</p>`;
      $('#dcToc').innerHTML = '';
    }
  },

  // ------------------------------------------------------------ Ziehen und Ablegen
  async initDrop() {
    const hint = $('#dropHint');
    const ok = paths => (paths || []).find(p => /\.(kicad_sch|kicad_pro)$/i.test(p));
    // Ist die Eingabe von „Bauteil mit KI anlegen“ offen, gehören die Dateien dorthin
    const own = () => AiPart.view === 'form' && $('#modalLayer').lastElementChild === AiPart.win;
    const text = hint.firstElementChild.lastChild, bom = text.textContent;
    await listen('tauri://drag-enter', e => {
      const paths = e.payload && e.payload.paths || [];
      text.textContent = own() ? 'Dateien hier ablegen, die KI wertet sie für das Bauteil aus' : bom;
      hint.hidden = own() ? !paths.length : !ok(paths);
    });
    await listen('tauri://drag-leave', () => { hint.hidden = true; });
    await listen('tauri://drag-drop', e => {
      hint.hidden = true;
      if (own()) { AiPart.addFiles(e.payload && e.payload.paths); return; }
      const f = ok(e.payload && e.payload.paths);
      if (f) Tools.takeBom(f);
    });
  },
};

// Feines Rauschen gegen sichtbare Farbstufen (Banding) in den weichen Verläufen: Hintergrundlicht der Seitenleiste,
// Logo und Überblendung. Graue Pixel um 50 % mit dem Mischmodus „overlay“ verändern helle und dunkle Flächen nur um
// etwa eine Farbstufe – genug, um die Stufenkanten aufzulösen, ohne dass das Rauschen sichtbar wird.
const Grain = {
  init() {
    try {
      const n = 128, c = document.createElement('canvas');
      c.width = c.height = n;
      const g = c.getContext('2d'), img = g.createImageData(n, n);
      for (let i = 0; i < n * n; i++) {
        // dreieckförmig verteiltes Rauschen (Summe zweier Zufallszahlen) ist gleichmäßiger als gleichverteiltes
        const v = 128 + Math.round((Math.random() + Math.random() - 1) * 11);
        img.data[i * 4] = img.data[i * 4 + 1] = img.data[i * 4 + 2] = v;
        img.data[i * 4 + 3] = 255;
      }
      g.putImageData(img, 0, 0);
      document.documentElement.style.setProperty('--grain', `url(${c.toDataURL('image/png')})`);
    } catch (e) { console.warn(e); }
  },
};

window.addEventListener('DOMContentLoaded', () => {
  App.start().catch(e => msg.error('Start fehlgeschlagen:\n' + (e && e.stack ? e.stack : e)));
});
