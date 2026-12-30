// Sprache der Oberfläche: Deutsch (Quelltext) oder Englisch (Standard)
// Die Oberfläche wird weiterhin mit deutschen Texten aufgebaut. Ist Englisch gewählt, übersetzt ein
// MutationObserver jeden angezeigten Text (Textknoten sowie title/placeholder/aria-label) über das
// Wörterbuch I18N_EN. Die Programmlogik arbeitet dadurch unverändert mit den deutschen Bezeichnungen.
// Einträge mit {0}, {1} … sind Muster; die eingesetzten Teile werden ihrerseits übersetzt.

const I18N = {
  lang: 'en',
  exact: new Map(),
  byHead: new Map(),     // Muster mit festem Anfang, nach den ersten 3 Zeichen
  byTail: new Map(),     // Muster, die mit {0} beginnen, nach den letzten 3 Zeichen
  loose: [],             // übrige Muster
  orig: new WeakMap(),   // Textknoten -> { de, shown }
  attrs: new WeakMap(),  // Element -> { attr: { de, shown } }
  observer: null,
  ATTRS: ['title', 'placeholder', 'aria-label'],

  norm(s) {
    return String(s).replace(/[ \t\u00a0\u202f]+/g, ' ').replace(/ ?\n ?/g, '\n').trim();
  },

  build(dict) {
    for (const [de, en] of Object.entries(dict)) {
      const k = this.norm(de);
      if (!/\{\d+\}/.test(k)) { this.exact.set(k, en); continue; }
      const parts = k.split(/(\{\d+\})/);
      // Platzhalter umfassen keinen Zeilenumbruch (außer der Eintrag selbst ist mehrzeilig)
      const wild = k.includes('\n') ? '([\\s\\S]+?)' : '([^\\n]+?)';
      const src = parts.map(p => /^\{\d+\}$/.test(p) ? wild : p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('');
      const order = parts.filter(p => /^\{\d+\}$/.test(p)).map(p => +p.slice(1, -1));
      const pat = { re: new RegExp('^' + src + '$'), en, order, len: k.replace(/\{\d+\}/g, '').length };
      const head = parts[0];
      const tail = parts[parts.length - 1];
      if (head.length >= 3) this.add(this.byHead, head.slice(0, 3), pat);
      else if (tail.length >= 3) this.add(this.byTail, tail.slice(-3), pat);
      else this.loose.push(pat);
    }
  },
  add(map, key, pat) { if (!map.has(key)) map.set(key, []); map.get(key).push(pat); },

  // einen deutschen Text in die aktuelle Sprache übersetzen (unbekannte Texte bleiben, wie sie sind)
  tr(s, depth = 0) {
    if (this.lang === 'de' || s == null) return s;
    s = String(s);
    if (!/[A-Za-zÄÖÜäöüß]/.test(s)) return s;
    const k = this.norm(s);
    const r = this.lookup(k, depth);
    if (r != null) {
      const lead = s.match(/^\s*/)[0], trail = s.match(/\s*$/)[0];
      return lead + r + trail;
    }
    return s;
  },

  lookup(k, depth) {
    if (!k) return null;
    const hit = this.exact.get(k);
    if (hit != null) return hit;
    if (depth > 3) return null;
    // vorangestelltes Trennzeichen („ · in 3 Bibliotheken“) zuerst abtrennen, sonst greift ein Muster wie
    // „{0} Stück“ mit dem Trennzeichen im Platzhalter und der Rest bleibt deutsch („· unter 1.000 pcs“)
    const lead = /^([·–•|] ?)(.+)$/s.exec(k);
    if (lead) { const t = this.lookup(lead[2], depth + 1); if (t != null) return lead[1] + t; }
    const cands = (this.byHead.get(k.slice(0, 3)) || []).concat(this.byTail.get(k.slice(-3)) || [], this.loose).sort((a, b) => b.len - a.len);
    for (const p of cands) {
      const m = p.re.exec(k);
      if (!m) continue;
      const vals = [];
      p.order.forEach((n, i) => { vals[n] = m[i + 1]; });
      return p.en.replace(/\{(\d+)\}/g, (_, n) => this.tr(vals[+n] ?? '', depth + 1));
    }
    // mehrzeilig: Absätze bzw. Zeilen einzeln übersetzen
    if (k.includes('\n')) {
      const sep = k.includes('\n\n') ? '\n\n' : '\n';
      const parts = k.split(sep);
      let changed = false;
      const out = parts.map(p => { const t = this.lookup(this.norm(p), depth + 1); if (t != null) { changed = true; return t; } return p; });
      if (changed) return out.join(sep);
    }
    // „A – B“ bzw. „A · B“: Teile einzeln übersetzen
    for (const s of [' – ', ' · ']) {
      if (!k.includes(s)) continue;
      let changed = false;
      const out = k.split(s).map(p => { const t = this.lookup(p, depth + 1); if (t != null) { changed = true; return t; } return p; });
      if (changed) return out.join(s);
    }
    // „Bezeichnung: Wert“ – nur die Bezeichnung übersetzen
    const c = /^([^:\n]{2,40}):\s(.+)$/s.exec(k);
    if (c) {
      const lab = this.exact.get(c[1] + ':');
      if (lab != null) return lab + ' ' + (this.lookup(c[2], depth + 1) ?? c[2]);
    }
    return null;
  },

  skip(node) {
    const el = node.nodeType === 1 ? node : node.parentElement;
    return !el || !!el.closest('script, style, textarea, .markdown, [data-no-i18n]');
  },

  doText(n) {
    if (this.skip(n)) return;
    let o = this.orig.get(n);
    if (!o || n.data !== o.shown) { o = { de: n.data }; this.orig.set(n, o); }
    const t = this.lang === 'de' ? o.de : this.tr(o.de);
    o.shown = t;
    if (n.data !== t) n.data = t;
  },

  doAttr(el, a) {
    // Der Inhalt von Textfeldern bleibt, ihr Platzhalter wird übersetzt
    if (!el.hasAttribute(a) || this.skip(el.localName === 'textarea' && !el.hasAttribute('data-no-i18n') ? el.parentElement : el)) return;
    let m = this.attrs.get(el);
    if (!m) { m = {}; this.attrs.set(el, m); }
    const v = el.getAttribute(a);
    let o = m[a];
    if (!o || v !== o.shown) { o = { de: v }; m[a] = o; }
    const t = this.lang === 'de' ? o.de : this.tr(o.de);
    o.shown = t;
    if (v !== t) el.setAttribute(a, t);
  },

  walk(root) {
    if (!root) return;
    if (root.nodeType === 3) { this.doText(root); return; }
    if (root.nodeType !== 1 && root.nodeType !== 11) return;
    if (root.nodeType === 1) this.ATTRS.forEach(a => this.doAttr(root, a));
    const it = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    let n;
    while ((n = it.nextNode())) {
      if (n.nodeType === 3) this.doText(n);
      else this.ATTRS.forEach(a => this.doAttr(n, a));
    }
  },

  start() {
    this.observer = new MutationObserver(recs => {
      for (const r of recs) {
        if (r.type === 'characterData') this.doText(r.target);
        else if (r.type === 'attributes') this.doAttr(r.target, r.attributeName);
        else r.addedNodes.forEach(n => this.walk(n));
      }
    });
    this.observer.observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: this.ATTRS });
    this.walk(document.body);
  },

  set(lang) {
    this.lang = lang === 'de' ? 'de' : 'en';
    document.documentElement.lang = this.lang;
    $$('.lang-switch button').forEach(b => b.classList.toggle('on', b.dataset.lang === this.lang));
    this.walk(document.body);
  },
};

const tr = s => I18N.tr(s);

const I18N_EN = {
  // ------------------------------------------------------------ Navigation, Rahmen
  'Übersicht': 'Overview', 'Werkzeuge': 'Tools', 'Bauteile': 'Parts', 'Berichte': 'Reports', 'Dokumentation': 'Documentation', 'Einstellungen': 'Settings',
  'Darstellung': 'Appearance', 'Hell': 'Light', 'Dunkel': 'Dark', 'Automatisch': 'Automatic', 'Automatisch (wie Windows)': 'Automatic (like Windows)',
  'Bibliotheksordner wechseln …': 'Change library folder …', 'Projektordner wechseln …': 'Change project folder …',
  'Schnellsuche (Strg+F)': 'Quick search (Ctrl+F)', 'Suchen': 'Search', 'Strg+F': 'Ctrl+F', 'Aktualisieren (F5)': 'Refresh (F5)',
  'Bereit': 'Ready', 'Sprache': 'Language', 'Language / Sprache': 'Language / Sprache',
  'Schaltplan oder Projekt hier ablegen – wird für „BOM erzeugen“ übernommen': 'Drop a schematic or project here – it will be used for “Generate BOM”',
  'Version {0}': 'Version {0}', 'Bibliothek: {0}': 'Library: {0}', 'kein Bibliotheksordner gewählt': 'no library folder selected',
  'Projektordner: {0}': 'Project folder: {0}',

  // ------------------------------------------------------------ allgemeine Knöpfe
  'OK': 'OK', 'Ja': 'Yes', 'Nein': 'No', 'Abbrechen': 'Cancel', 'Speichern': 'Save', 'Speichern …': 'Save …', 'Öffnen': 'Open', 'öffnen': 'open',
  'Schließen': 'Close', 'Übernehmen': 'Apply', 'Anlegen': 'Create', 'Ändern': 'Change', 'Löschen': 'Delete', 'Umbenennen': 'Rename', 'Duplizieren': 'Duplicate',
  'Kopieren': 'Copy', 'Aktualisieren': 'Refresh', 'Anzeigen': 'Show', 'Später': 'Later', 'Nicht jetzt': 'Not now', 'Fertig': 'Done', 'Installieren': 'Install',
  'Einschalten': 'Turn on', 'Ausschalten': 'Turn off', 'Wechseln …': 'Change …', 'Durchsuchen …': 'Browse …', 'Prüfen': 'Check', 'Eintragen': 'Apply',
  'Leeren': 'Clear', 'Sperren': 'Lock', 'Entsperren': 'Unlock', 'Hochladen': 'Upload', 'Details': 'Details',
  'Strg+C': 'Ctrl+C', 'Strg+D': 'Ctrl+D', 'Strg+Umschalt+C': 'Ctrl+Shift+C', 'Entf': 'Del', 'Eingabe': 'Enter', 'Leertaste': 'Space',
  'Im Explorer zeigen': 'Show in Explorer', 'Im Browser öffnen': 'Open in browser', 'Datei öffnen': 'Open file', 'Ordner öffnen': 'Open folder',
  'Pfad kopieren': 'Copy path', 'Pfad kopiert': 'Path copied', '{0} Pfade kopiert': '{0} paths copied', 'Dateiname kopieren': 'Copy file name', 'Dateiname kopiert': 'File name copied',
  'Text kopiert': 'Text copied', 'Kopiert: {0}': 'Copied: {0}', 'In den Papierkorb': 'Move to Recycle Bin', 'Löschen (Papierkorb)': 'Delete (Recycle Bin)',
  'Breite ändern (ziehen, Doppelklick = an Inhalt anpassen)': 'Resize (drag; double-click = fit to content)',
  'Breite ändern (ziehen, Doppelklick = Standard)': 'Resize (drag; double-click = default)',
  'Auswahlfenster ist geöffnet – bitte dort eine Datei bzw. einen Ordner wählen oder „Abbrechen“ klicken.': 'A selection window is open – please choose a file or folder there or click “Cancel”.',
  'Konnte nicht geöffnet werden:': 'Could not be opened:',

  // ------------------------------------------------------------ Start, Beenden
  'Preisprüfung läuft noch': 'Price check still running', 'Es läuft noch etwas': 'Something is still running',
  'Die Preisprüfung (Update der Preise und Lagerbestände) läuft noch.': 'The price check (update of prices and stock levels) is still running.',
  'Wird das Programm jetzt beendet, wird sie abgebrochen und verworfen – in der Bibliothek ändert sich nichts.': 'If you quit now, it will be cancelled and discarded – nothing in the library changes.',
  'Trotzdem beenden?': 'Quit anyway?',
  '{0} läuft noch. Abbrechen und beenden?': '{0} is still running. Cancel and quit?',
  'Abbrechen und beenden': 'Cancel and quit', 'Weiterlaufen lassen': 'Keep running',
  'Der Bibliotheksordner wurde nicht gefunden (Ordner mit „symbols“ und „footprints“).': 'The library folder was not found (folder with “symbols” and “footprints”).',
  'Bitte im nächsten Fenster wählen.': 'Please choose it in the next window.',
  'Bibliothek wird gelesen …': 'Reading library …', '{0} Bauteile geladen – {1}:{2}:{3}': '{0} parts loaded – {1}:{2}:{3}',
  'Fehler beim Lesen der Bibliothek:': 'Error reading the library:',
  'Alten Programmordner entfernen?': 'Remove old program folder?',
  'Der Ordner „{0}“ gehört zur alten C#-Version und wird nicht mehr gebraucht: Skripte liegen jetzt im Programmordner, Berichte unter „%APPDATA%\\KiCadEngineeringDesktop\\log“.': 'The folder “{0}” belongs to the old C# version and is no longer needed: scripts are now in the program folder, reports in “%APPDATA%\\KiCadEngineeringDesktop\\log”.',
  'Noch fehlende Berichte werden übernommen, danach wandert der alte Ordner in den Papierkorb (in Git als gelöscht sichtbar – beim nächsten Hochladen mit übertragen).': 'Missing reports are copied over, then the old folder is moved to the Recycle Bin (shown as deleted in Git – included in the next upload).',
  'Alter Ordner .misc\\app entfernt': 'Old folder .misc\\app removed', 'Alter Ordner .misc\\app entfernt ({0} Berichte übernommen)': 'Old folder .misc\\app removed ({0} reports copied)',
  '({0} Berichte übernommen)': '({0} reports copied)',
  'Übersicht aktualisiert': 'Overview refreshed', 'Berichte aktualisiert': 'Reports refreshed', 'Dokumentation neu geladen': 'Documentation reloaded',
  'Bitte warten, bis das laufende Werkzeug fertig ist.': 'Please wait until the running tool has finished.',
  'Bibliotheksordner wählen (der Ordner, der „symbols“ und „footprints“ enthält)': 'Choose library folder (the folder that contains “symbols” and “footprints”)',
  'Ordner mit den KiCad-Projekten wählen': 'Choose the folder with the KiCad projects',
  'Start fehlgeschlagen:': 'Start failed:',

  // ------------------------------------------------------------ Berichte
  'Neuester Bericht im Browser': 'Latest report in browser', 'Datei': 'File', 'Art': 'Type', 'Datum': 'Date', 'Größe': 'Size',
  'Es gibt noch keinen Preisbericht.': 'There is no price report yet.',
  'Bauteil': 'Part', 'Preis': 'Price', 'Änderung': 'Change', 'Lager': 'Stock', 'Änderungen seit dem vorigen Preisbericht': 'Changes since the previous price report',
  '{0} teurer': '{0} more expensive', '{0} günstiger': '{0} cheaper', '{0} Lager stark verändert': '{0} stock changed significantly',
  'Keine nennenswerten Änderungen (Preis ab 0,5 %, Lager ab 25 %).': 'No significant changes (price from 0.5 %, stock from 25 %).',
  'Verglichen: Preisbericht vom {0} mit dem vom {1}': 'Compared: price report of {0} with the one of {1}',
  'Erst ein Preisbericht vorhanden ({0})': 'Only one price report so far ({0})',
  'Protokoll': 'Log', 'Bericht (Browser)': 'Report (browser)', 'Tabelle (Excel)': 'Table (Excel)', 'Noch keine Berichte': 'No reports yet',
  '„{0}“ merkt sich, wann die Preise zuletzt abgefragt wurden und mit welcher Preisstaffel. Ohne diese Datei zeigt das Programm den Stand nur noch aus den Lagerfeldern an.': '“{0}” remembers when prices were last queried and with which price break. Without this file the program only shows the state from the stock fields.',
  'Trotzdem in den Papierkorb verschieben?': 'Move to Recycle Bin anyway?',
  '„{0}“ in den Papierkorb verschieben?': 'Move “{0}” to the Recycle Bin?',
  'Löschen nicht möglich:': 'Could not delete:', 'Gelöscht: {0}': 'Deleted: {0}',

  // ------------------------------------------------------------ Dokumentation
  'README im Editor öffnen': 'Open README in editor', 'README.md nicht gefunden: {0}': 'README.md not found: {0}',

  // ------------------------------------------------------------ Eigener Bestand, Schnellsuche
  'Eigener Bestand': 'Own stock', 'Eigener Bestand gespeichert': 'Own stock saved',
  'Stück im eigenen Lager (leer = nicht erfasst)': 'Pieces in own stock (empty = not tracked)',
  'Gespeichert in %APPDATA%\\KiCadEngineeringDesktop\\stock.json (neben settings.txt). „BOM erzeugen“ und „Projekt prüfen“ ziehen den Bestand auf Wunsch von der Bestellmenge ab.': 'Saved in %APPDATA%\\KiCadEngineeringDesktop\\stock.json (next to settings.txt). “Generate BOM” and “Check project” can subtract this stock from the order quantity.',
  'Bitte eine ganze Zahl eingeben.': 'Please enter a whole number.',
  'erst ein Messpunkt': 'only one data point', 'keine Daten': 'no data',
  'Bauteile, Projekte, Werkzeuge, Berichte, Seiten …': 'Parts, projects, tools, reports, pages …',
  '↑ ↓ wählen · Eingabe öffnen · Esc schließen': '↑ ↓ select · Enter open · Esc close',
  'Seite': 'Page', 'Werkzeug': 'Tool', 'Projekt · {0}': 'Project · {0}', 'Bericht · {0}': 'Report · {0}', 'nichts gefunden': 'nothing found',

  // ------------------------------------------------------------ Einstellungen
  'Ordner': 'Folders', 'Bibliothek und Projekte': 'Library and projects', 'Bibliothek:': 'Library:', 'Projekte:': 'Projects:', 'Skripte:': 'Scripts:',
  '{0} (aus der .exe entpackt)': '{0} (unpacked from the .exe)', 'Farben:': 'Colors:',
  '„Automatisch“ übernimmt die Windows-Einstellung (Einstellungen → Personalisierung → Farben → Hell/Dunkel) und wechselt mit ihr.': '“Automatic” follows the Windows setting (Settings → Personalization → Colors → Light/Dark) and changes with it.',
  'Mouser-API-Key …': 'Mouser API key …', 'Mouser-API-Key': 'Mouser API key', 'Preise und Lager': 'Prices and stock', 'Grenzwerte, Lieferanten, eigenes Lager': 'Thresholds, suppliers, own stock',
  'Kritischer Lagerbestand:': 'Critical stock level:', 'Grenzwerte, Lieferanten': 'Thresholds, suppliers', 'Mouser-Datensätze bei „Preise & Lager prüfen“ abfragen': 'Query Mouser data during “Check prices & stock”', 'Stück': 'pcs', '{0} Stück': '{0} pcs', 'Mouser:': 'Mouser:', 'bei „Preise & Lager prüfen“ mit abfragen': 'also query during “Check prices & stock”',
  'Eigenes Lager:': 'Own stock:', '{0} Bauteile erfasst': '{0} parts tracked', 'täglich': 'daily', 'wöchentlich': 'weekly',
  'Bei „täglich“ ohne Bedeutung': 'Not used with “daily”', 'Automatische Preisprüfung eingeschaltet': 'Automatic price check turned on', 'Automatische Preisprüfung ausgeschaltet': 'Automatic price check turned off',
  'Preise automatisch prüfen': 'Check prices automatically', 'im Programm, wie „Werkzeuge → Preise & Lager prüfen“': 'in the program, like “Tools → Check prices & stock”',
  'Status:': 'Status:', 'eingeschaltet': 'on', 'aus': 'off', 'nächste Prüfung: {0}': 'next check: {0}', 'Wann:': 'When:', 'Häufigkeit:': 'Frequency:', 'Zeit übernehmen': 'Apply time',
  'Ist das Programm zur geplanten Zeit geöffnet, startet die Prüfung von selbst im Reiter Werkzeuge. War es geschlossen, fragt es beim nächsten Start, ob die Preise jetzt aktualisiert werden sollen. Wird das Fenster während der Prüfung geschlossen, wird sie verworfen – in der Bibliothek ändert sich dann nichts.': 'If the program is open at the scheduled time, the check starts by itself in the Tools tab. If it was closed, it asks at the next start whether the prices should be updated now. If the window is closed during the check, it is discarded – nothing in the library changes.',
  'wird geprüft …': 'checking …', 'Version': 'Version', 'Updates': 'Updates', 'Diese Version:': 'This version:', 'Updates:': 'Updates:', 'Auf GitHub:': 'On GitHub:',
  'beim Start auf GitHub nach einer neueren Version suchen': 'check GitHub for a newer version at startup', 'Jetzt prüfen': 'Check now',
  'Neu bauen:': 'Rebuild:', 'baut den aktuellen Stand im Programmordner, das Programm bleibt offen': 'builds the current state into the program folder, the program stays open',
  'Neu bauen …': 'Rebuild …', 'Neu bauen': 'Rebuild', 'Version {0} verfügbar': 'Version {0} available', '{0} neue Änderung(en)': '{0} new change(s)',
  'Update installieren …': 'Install update …', 'Im Bibliotheksordner liegt schon {0}': 'The library folder already contains {0}', 'Jetzt bauen …': 'Build now …',
  'Prüfung nicht möglich: {0}': 'Check not possible: {0}', 'aktuell': 'up to date', 'keine neuere Version': 'no newer version',
  '{0} neue Änderung(en) ohne neue Programmversion': '{0} new change(s) without a new program version',
  'Die Update-Prüfung ist fehlgeschlagen:': 'The update check failed:',
  'Es läuft gerade: {0}. Bitte warten, bis es fertig ist.': 'Currently running: {0}. Please wait until it has finished.',
  'Das Programm wird jetzt mit build\\build.cmd neu gebaut. Es bleibt dabei geöffnet; die Ausgabe erscheint unter Werkzeuge. Danach kann die neue Version gestartet werden.': 'The program will now be rebuilt with build\\build.cmd. It stays open; the output appears under Tools. Afterwards the new version can be started.',
  'Fortfahren?': 'Continue?', 'Programm neu bauen': 'Rebuild program', 'Neue Version gebaut': 'New version built',
  'Die neue Version ist fertig. Sie wird beim nächsten Start benutzt.': 'The new version is ready. It will be used at the next start.',
  'Jetzt neu starten?': 'Restart now?', 'Jetzt neu starten': 'Restart now', 'Bauen im laufenden Programm fehlgeschlagen': 'Building inside the running program failed',
  'Die Meldungen stehen unter Werkzeuge.': 'The messages are shown under Tools.',
  'Alternativ das Programm schließen und in einem eigenen Fenster bauen lassen (danach startet die neue Version von selbst)?': 'Alternatively, close the program and build in a separate window (the new version then starts by itself)?',
  'Schließen und im eigenen Fenster bauen': 'Close and build in a separate window', 'Die neue Version konnte nicht gestartet werden:': 'The new version could not be started:',
  'Version {0} installieren?': 'Install version {0}?',
  '1. Änderungen von GitHub holen ({0} neue Änderung(en))\n2. Programm neu bauen – das Programm bleibt geöffnet\n3. neu starten': '1. Fetch changes from GitHub ({0} new change(s))\n2. Rebuild the program – the program stays open\n3. Restart',
  'Die Ausgabe erscheint unter Werkzeuge.': 'The output appears under Tools.',
  'Update: von GitHub holen': 'Update: fetch from GitHub', 'Die Änderungen konnten nicht von GitHub geholt werden. Details unter Werkzeuge.': 'The changes could not be fetched from GitHub. Details under Tools.',
  'Das Programm wird jetzt geschlossen und neu gebaut (Fenster „KiCad Engineering Desktop bauen“). Nach einem erfolgreichen Bau startet die neue Version von selbst.': 'The program will now close and be rebuilt (window “KiCad Engineering Desktop bauen”). After a successful build the new version starts by itself.',
  'build.cmd konnte nicht gestartet werden:': 'build.cmd could not be started:',
  'Montag': 'Monday', 'Dienstag': 'Tuesday', 'Mittwoch': 'Wednesday', 'Donnerstag': 'Thursday', 'Freitag': 'Friday', 'Samstag': 'Saturday', 'Sonntag': 'Sunday',
  'So': 'Sun', 'Mo': 'Mon', 'Di': 'Tue', 'Mi': 'Wed', 'Do': 'Thu', 'Fr': 'Fri', 'Sa': 'Sat', '{0} Uhr': '{0}', '{0} {1} Uhr': '{0} {1}',
  'Automatische Preisprüfung startet': 'Automatic price check is starting', 'Preise aktualisieren?': 'Update prices?',
  'Für {0} war die automatische Preisprüfung geplant – das Programm war da nicht geöffnet.': 'The automatic price check was scheduled for {0} – the program was not open at that time.',
  'Sollen die Preise und Lagerbestände jetzt aktualisiert werden? (läuft unter Werkzeuge, wie „Preise & Lager prüfen“)': 'Update prices and stock levels now? (runs under Tools, like “Check prices & stock”)',
  'Jetzt aktualisieren': 'Update now', 'Suche nach Updates …': 'Checking for updates …', 'Neue Version verfügbar': 'New version available',
  'Auf GitHub liegt Version': 'GitHub has version', '(diese: {0}).': '(this one: {0}).', 'Zweig': 'Branch', 'Neue Änderungen': 'New changes',
  '„Update installieren“ holt die Änderungen, baut die neue Version (das Programm bleibt dabei offen) und startet sie danach. Auch später möglich unter Einstellungen → Version.': '“Install update” fetches the changes, builds the new version (the program stays open) and then starts it. Also possible later under Settings → Version.',
  'Im Bibliotheksordner liegt schon Version {0}, gebaut ist aber noch {1}.': 'The library folder already contains version {0}, but {1} is still the built version.',
  'Unter Einstellungen → Version → „Jetzt bauen“.': 'Under Settings → Version → “Build now”.',
  'Kein Update: Version {0} ist aktuell.': 'No update: version {0} is up to date.',
  'Kein Update: Version {0} ist aktuell (auf GitHub gibt es {1} neue Änderung(en) ohne neue Programmversion).': 'No update: version {0} is up to date (GitHub has {1} new change(s) without a new program version).',
  'Update-Prüfung: {0}': 'Update check: {0}', 'keine Version auf GitHub gefunden': 'no version found on GitHub',

  // ------------------------------------------------------------ Bibliothek prüfen
  'Feld „{0}“ fehlt': 'Field “{0}” missing', 'kein Footprint': 'no footprint', 'Footprint nicht in der Bibliothek: {0}': 'Footprint not in library: {0}',
  'Footprint ohne 3D-Modell: {0}': 'Footprint without 3D model: {0}', '3D-Modell fehlt: {0}': '3D model missing: {0}', 'kein Datenblatt eingetragen': 'no datasheet entered',
  'Datenblatt-Datei fehlt: {0} (→ „Bibliothek laden“)': 'Datasheet file missing: {0} (→ “Load library”)', 'kein LCSC-Preis (→ „Preise & Lager prüfen“)': 'no LCSC price (→ “Check prices & stock”)',
  'knapp am Lager: {0} Stück bei LCSC': 'low stock: {0} pcs at LCSC', 'in keinem Projekt verwendet': 'not used in any project',
  'LCSC-Nummer {0} mehrfach: {1}': 'LCSC number {0} used more than once: {1}', 'Footprint von keinem Symbol benutzt: {0}': 'Footprint not used by any symbol: {0}',
  'Fehler': 'Errors', 'Hinweise': 'Notes', 'Information': 'Information', 'Bauteile geprüft': 'Parts checked', 'Footprints': 'Footprints',
  'Die Details stehen im Protokoll.': 'The details are in the log.',
  'Die Prüfung liest nur und ändert nichts. Fehler sind Dinge, die beim Bestellen oder in KiCad stören (fehlende Footprints, 3D-Modelle, Datenblätter, LCSC-Nummern); Hinweise und Informationen helfen beim Aufräumen.': 'The check only reads and changes nothing. Errors are things that get in the way when ordering or in KiCad (missing footprints, 3D models, datasheets, LCSC numbers); notes and information help with tidying up.',

  // ------------------------------------------------------------ Projekt prüfen (Ampel)
  'Schaltplan (ERC)': 'Schematic (ERC)', 'Leiterplatte (DRC)': 'PCB (DRC)', '{0} Fehler, {1} Warnungen': '{0} errors, {1} warnings', 'nicht geprüft': 'not checked',
  '{0} Fehler, {1} Warnungen, {2} nicht verbunden': '{0} errors, {1} warnings, {2} unconnected', 'Abgleich Schaltplan ↔ Layout': 'Schematic ↔ layout sync',
  'stimmt überein': 'matches', '{0} Abweichungen': '{0} differences', 'noch keine Leiterplatte': 'no PCB yet',
  '{0} ({1}): braucht {2}, Lager {3}': '{0} ({1}): needs {2}, stock {3}', 'LCSC-Nummern': 'LCSC numbers', '1 Position ohne LCSC-Nummer: {0}': '1 line without LCSC number: {0}', '{0} Positionen ohne LCSC-Nummer: {1}': '{0} lines without LCSC number: {1}',
  'bei LCSC nicht gelistet: {0}': 'not listed at LCSC: {0}',
  '1 Position ohne LCSC-Nummer: {0} · bei LCSC nicht gelistet: {1}': '1 line without LCSC number: {0} · not listed at LCSC: {1}',
  '{0} Positionen ohne LCSC-Nummer: {1} · bei LCSC nicht gelistet: {2}': '{0} lines without LCSC number: {1} · not listed at LCSC: {2}',
  'alle Positionen haben eine': 'all lines have one', 'Preise': 'Prices', '1 Position ohne Preis: {0}': '1 line without price: {0}', '{0} Positionen ohne Preis: {1}': '{0} lines without price: {1}',
  '1 Position ohne Preis: {0} (weder bei LCSC noch bei Mouser)': '1 line without price: {0} (neither at LCSC nor at Mouser)',
  '{0} Positionen ohne Preis: {1} (weder bei LCSC noch bei Mouser)': '{0} lines without price: {1} (neither at LCSC nor at Mouser)', 'für alle vorhanden': 'available for all',
  'Lager für {0} Platine': 'Stock for {0} board', 'Lager für {0} Platinen': 'Stock for {0} boards', '{0} Positionen reichen nicht': '{0} lines are short', '1 Position reicht nicht': '1 line is short',
  'reicht bei allen Positionen': 'sufficient for all lines', 'reicht bei allen Positionen (eigenes Lager bei {0} berücksichtigt)': 'sufficient for all lines (own stock used for {0})',
  'Gerber-Daten': 'Gerber files', 'noch nicht erzeugt': 'not generated yet', 'älter als die Leiterplatte – neu erzeugen': 'older than the PCB – regenerate',
  'Gesperrt': 'Blocked', 'Bauteilstatus': 'Part status', 'keine Bauteile mit EOL, NRND oder Gesperrt': 'no parts with EOL, NRND or Blocked',
  'Bereit für die Fertigung': 'Ready for manufacturing', 'Fertigung möglich – Hinweise beachten': 'Manufacturing possible – check the notes', 'Noch nicht fertigungsbereit': 'Not ready for manufacturing yet',
  'Kosten für {0} Platine': 'Cost for {0} board', 'Kosten für {0} Platinen': 'Cost for {0} boards', 'Bauteile (Preise laut Bibliothek)': 'Parts (prices from library)',
  'Leiterplatten': 'PCBs', 'Bestückung / Sonstiges': 'Assembly / other', 'Gesamt': 'Total', 'pro Platine': 'per board',
  '{0} mit Mouser-Preis gerechnet.': '{0} calculated with the Mouser price.',
  '{0} hat keinen Preis und ist nicht enthalten.': '{0} has no price and is not included.', '{0} haben keinen Preis und sind nicht enthalten.': '{0} have no price and are not included.',

  // ------------------------------------------------------------ Platinenbild
  'Mausrad: zoomen · Ziehen: verschieben · Doppelklick: einpassen': 'Mouse wheel: zoom · Drag: pan · Double-click: fit',
  'Mausrad: zoomen · ziehen: verschieben · Doppelklick: einpassen': 'Mouse wheel: zoom · drag: pan · double-click: fit',
  'Oben': 'Top', 'Unten': 'Bottom', 'Bild wird berechnet …': 'Calculating image …',
  '{0} – in KiCad {1} nicht eingetragen – bitte unter Werkzeuge „KiCad einrichten“ ausführen': '{0} – not set up in KiCad {1} – please run “Set up KiCad” under Tools',
  '{0} – KiCad zeigt auf {1} – bitte „KiCad einrichten“ ausführen': '{0} – KiCad points to {1} – please run “Set up KiCad”',
  'Projektordner nicht gefunden: {0} – bitte unter Einstellungen → Ordner wechseln': 'Project folder not found: {0} – please change it under Settings → Folders',
  'Unter Einstellungen → Ordner einen anderen Ordner wählen.': 'Choose a different folder under Settings → Folders.',
  'Neueste Version: {0}': 'Latest version: {0}',
  'Version {0} installieren?\n\nDas Setup wird von GitHub geladen und gestartet. Es schließt das Programm und aktualisiert es im selben Ordner.': 'Install version {0}?\n\nThe setup is downloaded from GitHub and started. It closes the program and updates it in the same folder.',
  'Das Setup wird von GitHub geladen und gestartet. Es schließt das Programm und aktualisiert es im selben Ordner.': 'The setup is downloaded from GitHub and started. It closes the program and updates it in the same folder.',
  'Alle Ordner zuklappen': 'Collapse all folders', 'Ist eine neuere Version da und wird sie hier nicht gleich installiert, erscheint nach dem Verlassen der Einstellungen unten links „Update bereit“. Das Programm wird dann aktualisiert und neu gestartet; Bibliothek, Einstellungen und Lager bleiben erhalten.': 'When a newer version is available and is not installed here right away, “Update ready” appears at the bottom left after leaving the settings. The program is then updated and restarted; library, settings and stock are kept.',
  'Update bereit': 'Update ready',
  'Skalierung:': 'Scaling:', 'Skalierung: {0} %': 'Scaling: {0} %',
  'Animation:': 'Animation:', 'Platine': 'Circuit board', 'Oszilloskop': 'Oscilloscope', 'Netzwerk': 'Network', 'Datenregen': 'Data rain', 'Aus': 'Off',
  'Weichzeichnung:': 'Blur:',
'Kein Bibliotheksordner': 'Not a library folder', 'Ordner anlegen': 'Create folders', 'Anderen Ordner wählen': 'Choose another folder',
  'Im Ordner „{0}“ fehlen die Unterordner „symbols“ und „footprints“.': 'The folder “{0}” has no subfolders “symbols” and “footprints”.',
  'Sollen sie angelegt werden? Der Ordner wird dann als neue, leere Bibliothek verwendet.': 'Create them? The folder is then used as a new, empty library.',
  'Bibliotheksordner: {0}': 'Library folder: {0}',
  'Auf GitHub wurde kein Release gefunden (Repository-Adresse prüfen; private Repositories werden nicht unterstützt).': 'No release found on GitHub (check the repository address; private repositories are not supported).',
  'Ungültige Repository-Adresse: {0} (erwartet: https://github.com/<Besitzer>/<Repository>)': 'Invalid repository address: {0} (expected: https://github.com/<owner>/<repository>)',
  'Setup wird geladen …': 'Downloading setup …', 'Setup gestartet': 'Setup started', 'Das Setup konnte nicht geladen werden:': 'The setup could not be downloaded:',
  '„Update installieren“ lädt das Setup und startet es; es aktualisiert das Programm im selben Ordner. Auch später möglich unter Einstellungen → Version.': '“Install update” downloads and starts the setup; it updates the program in the same folder. Also possible later under Settings → Version.', 'Platinenbild – {0}': 'Board image – {0}',
  'kein Bild erzeugt': 'no image generated',

  // ------------------------------------------------------------ Git
  'Keine Änderungen – alles ist auf dem Stand des letzten Commits.': 'No changes – everything matches the last commit.',
  'neu': 'new', 'gelöscht': 'deleted', 'geändert': 'modified', 'umbenannt': 'renamed', 'alle auswählen': 'select all', '{0} Dateien': '{0} files',
  'wird verglichen …': 'comparing …', 'nur Formatierung geändert': 'only formatting changed',
  'Commit-Nachricht (leer = „Bibliothek aktualisiert (Datum Uhrzeit)“)': 'Commit message (empty = “Bibliothek aktualisiert (date time)”)',
  'Änderungen in der Bibliothek': 'Changes in the library', 'Ausgewählte Dateien werden committet und auf GitHub hochgeladen.': 'Selected files are committed and uploaded to GitHub.',
  'Ausgewählte hochladen': 'Upload selected', 'Keine Datei ausgewählt.': 'No file selected.',

  // ------------------------------------------------------------ Ersteinrichtung
  'Willkommen bei KiCad Engineering Desktop': 'Welcome to KiCad Engineering Desktop',
  'Bitte lege fest, wo deine Bauteilbibliothek und deine KiCad-Projekte liegen.': 'Please specify where your parts library and your KiCad projects are located.',
  'Ordner, die es noch nicht gibt, werden angelegt.': 'Folders that do not exist yet will be created.',
  'Bitte lege fest, wo deine Bauteilbibliothek und deine KiCad-Projekte liegen.\nOrdner, die es noch nicht gibt, werden angelegt.': 'Please specify where your parts library and your KiCad projects are located.\nFolders that do not exist yet will be created.',
  'Bibliotheksordner': 'Library folder', '(mit „symbols“ und „footprints“)': '(with “symbols” and “footprints”)',
  'Projektordner': 'Project folder', 'Bibliotheksordner wählen': 'Choose library folder', 'Projektordner wählen': 'Choose project folder', 'Projekte': 'Projects',

  // ------------------------------------------------------------ Übersicht
  'Allgemein': 'General', 'KiCad starten': 'Start KiCad', 'Bibliotheksordner öffnen': 'Open library folder', 'Projektordner öffnen': 'Open project folder', 'Skriptordner öffnen': 'Open scripts folder',
  'Der Projektordner wurde nicht gefunden:': 'The project folder was not found:',
  'Über „Projektordner wechseln …“ einen anderen Ordner wählen.': 'Choose a different folder via “Change project folder …”.',
  'KiCad wurde nicht gefunden.': 'KiCad was not found.', 'KiCad wird gestartet …': 'Starting KiCad …', 'KiCad konnte nicht gestartet werden:': 'KiCad could not be started:',
  'nicht gefunden': 'not found', 'Skriptordner': 'Scripts folder', 'nicht verfügbar': 'not available', 'nicht gefunden – bitte KiCad installieren (kicad.org)': 'not found – please install KiCad (kicad.org)',
  'in KiCad {0} nicht gesetzt – bitte unter Werkzeuge „KiCad einrichten“ ausführen': 'not set in KiCad {0} – please run “Set up KiCad” under Tools',
  '{0} – OK, KiCad {1} ist eingerichtet': '{0} – OK, KiCad {1} is set up', '{0} – zeigt nicht auf diesen Ordner – bitte „KiCad einrichten“ ausführen': '{0} – does not point to this folder – please run “Set up KiCad”',
  'kein API-Key – unter Werkzeuge → Preise & Lager prüfen eintragen': 'no API key – enter it under Tools → Check prices & stock',
  'API-Key eingetragen, wird bei „Preise & Lager prüfen“ mit abgefragt': 'API key entered, queried during “Check prices & stock”', 'API-Key eingetragen, Abfrage ist ausgeschaltet': 'API key entered, query is turned off',
  '(knapp bei LCSC: {0})': '(low at LCSC: {0})', '(knapp bei LCSC: {0}, Mouser: {1})': '(low at LCSC: {0}, Mouser: {1})',
  '(unter {0} Stück bei LCSC: {1}, bei Mouser: {2}, bei beiden: {3} – im Bauteile-Reiter rot)': '(below {0} pcs at LCSC: {1}, at Mouser: {2}, at both: {3} – red in the Parts tab)',
  '{0} Bauteile in {1} Bibliotheken · {2} mit LCSC-Nummer · {3} mit Mouser-Nummer': '{0} parts in {1} libraries · {2} with LCSC number · {3} with Mouser number',
  '{0} Bauteile in {1} Bibliotheken · {2} mit LCSC-Nummer · {3} mit Mouser-Nummer (noch keine Mouser-Abfrage)': '{0} parts in {1} libraries · {2} with LCSC number · {3} with Mouser number (no Mouser query yet)',
  'alle Bauteile ab {0} Stück verfügbar': 'all parts available with {0} pcs or more',
  'alle Bauteile ab {0} Stück verfügbar {1}': 'all parts available with {0} pcs or more {1}',
  '{0} Bauteile unter {1} Stück': '{0} parts below {1} pcs',
  '{0} Bauteile unter {1} Stück {2}': '{0} parts below {1} pcs {2}',
  '{0} Bauteile mit LCSC-Nummer ohne Preis – „Preise & Lager prüfen“ ausführen': '{0} parts with LCSC number but no price – run “Check prices & stock”',
  'Lesefehler': 'Read errors', 'in {0} Bibliotheken': 'in {0} libraries', 'Knapp am Lager': 'Low stock', 'unter {0} Stück': 'below {0} pcs',
  'Letzter Preisbericht': 'Last price report', 'noch keiner': 'none yet', '{0} · älter als eine Woche': '{0} · older than a week', 'KiCad {0}': 'KiCad {0}',

  // ------------------------------------------------------------ Bauteile
  'Serienproduktion, uneingeschränkt lieferbar': 'Mass production, fully available', 'nicht für Neuentwicklungen empfohlen': 'not recommended for new designs',
  'abgekündigt / End of Life': 'discontinued / end of life', 'darf nicht verwendet werden': 'must not be used', 'Status unbekannt': 'Status unknown', 'unbekannt': 'unknown',
  'Quelle: {0}': 'Source: {0}', 'Status (Ampel)': 'Status (traffic light)', 'Bibliothek': 'Library', 'Symbol': 'Symbol', 'Wert': 'Value', 'Hersteller': 'Manufacturer',
  'LCSC Lager': 'LCSC stock', 'Mouser Lager': 'Mouser stock', 'Eigenes Lager': 'Own stock', 'Beschreibung': 'Description', 'Gehäuse': 'Package',
  'Spalten ein- und ausblenden (auch per Rechtsklick auf die Spaltenköpfe)': 'Show and hide columns (also via right-click on the column headers)',
  'Alle Kategorien auf-/zuklappen': 'Expand/collapse all categories',
  'Kategorien aus: alle Bauteile als flache Liste': 'Categories off: all parts as a flat list',
  'Kategorien an: Bauteile nach Bibliothek gruppieren': 'Categories on: group parts by library',
  'Details: Vorschau, Lagerverlauf, eigenes Lager, Verwendung (Leertaste)': 'Details: preview, stock history, own stock, usage (Space)',
  'Vorschau, Lagerverlauf, eigenes Lager, Verwendung (Leertaste)': 'Preview, stock history, own stock, usage (Space)',
  'Suchen in allen Feldern …': 'Search in all fields …', 'Datenblatt öffnen': 'Open datasheet', 'LCSC-Seite öffnen': 'Open LCSC page', 'Mouser-Seite öffnen': 'Open Mouser page',
  'Alle auf-/zuklappen': 'Expand/collapse all', 'Spalten': 'Columns', 'Preise und Lager in der Bibliothek': 'Prices and stock in the library',
  'Preisstaffel:': 'Price break:', 'noch nicht abgefragt': 'not queried yet', 'Spalten anzeigen': 'Show columns', '{0} (nur ohne Kategorien)': '{0} (only without categories)',
  'Alle Bauteile einklappen': 'Collapse all parts', 'Alle Spalten anzeigen': 'Show all columns', 'Kategorien aus': 'Categories off', 'Kategorien an': 'Categories on', '{0} – sortieren': '{0} – sort',
  '{0} Bauteile': '{0} parts', 'Keine Bauteile gefunden': 'No parts found', '{0} von {1} Bauteilen': '{0} of {1} parts', 'Bauteil in der Liste markieren': 'Select part in the list',
  'Symbol wird gezeichnet …': 'Drawing symbol …', 'Footprint wird gezeichnet …': 'Drawing footprint …', 'Daten': 'Data', 'nicht erfasst': 'not tracked',
  'Eigenen Bestand …': 'Own stock …', 'Lagerverlauf': 'Stock history', 'wird aus den Berichten gelesen …': 'reading from the reports …', 'Wo verwendet': 'Where used',
  'Projekte werden durchsucht …': 'Searching projects …', 'Alternativen': 'Alternatives', 'Bei LCSC suchen': 'Search at LCSC', 'Bei Mouser suchen': 'Search at Mouser',
  'Suche nach „{0}“': 'Search for “{0}”', 'Keine Vorschau: {0}': 'No preview: {0}', 'Noch keine Preisberichte mit diesem Bauteil.': 'No price reports with this part yet.',
  '{0} Berichte, {1} bis {2}': '{0} reports, {1} to {2}', 'In keinem Projekt unter dem Projektordner.': 'Not used in any project under the project folder.',
  'Projekte konnten nicht durchsucht werden.': 'Projects could not be searched.',
  'Für dieses Bauteil ist kein Datenblatt vorhanden.': 'There is no datasheet for this part.',
  'Tipp: Werkzeuge → Entwicklungswerkzeuge → „Bibliothek laden“ lädt fehlende Datenblätter nach.': 'Tip: Tools → Developer tools → “Load library” downloads missing datasheets.',
  'Dieses Bauteil hat keine LCSC-Nummer.': 'This part has no LCSC number.', 'Dieses Bauteil hat weder eine Mouser- noch eine Herstellernummer.': 'This part has neither a Mouser nor a manufacturer part number.',
  'Benutzer ({0}.{1}.{2})': 'User ({0}.{1}.{2})', 'Der Status konnte nicht gespeichert werden:': 'The status could not be saved:',
  'Status von {0}: {1}': 'Status of {0}: {1}', '{0}: Status {1}': '{0}: status {1}', 'Details anzeigen': 'Show details', 'Eigenen Bestand eintragen …': 'Enter own stock …',
  'Status setzen': 'Set status', 'Automatisch (Mouser/LCSC bei „Preise & Lager prüfen“)': 'Automatic (Mouser/LCSC during “Check prices & stock”)', 'Alternativen suchen': 'Search alternatives',
  'LCSC-Seite öffnen ({0})': 'Open LCSC page ({0})', 'LCSC-Seite öffnen (keine LCSC-Nummer)': 'Open LCSC page (no LCSC number)', 'Mouser-Seite öffnen ({0})': 'Open Mouser page ({0})',
  'Bei Mouser suchen ({0})': 'Search at Mouser ({0})', 'Mouser-Seite öffnen (keine Nummer)': 'Open Mouser page (no number)', 'Bei LCSC ({0})': 'At LCSC ({0})', 'Bei Mouser': 'At Mouser',
  'Herstellernummer': 'Manufacturer part number', 'Datenblatt im Explorer zeigen': 'Show datasheet in Explorer', 'Symbolbibliothek im Explorer zeigen': 'Show symbol library in Explorer',
  'Symbolname {0}': 'Symbol name {0}', 'LCSC-Nummer': 'LCSC number', 'Mouser-Nummer': 'Mouser number', 'LCSC-Lager': 'LCSC stock', 'Mouser-Lager': 'Mouser stock', 'automatisch': 'automatic',

  // ------------------------------------------------------------ Projekte
  'KiCad-Projektdateien': 'KiCad project files', 'Gerber- und Bohrdaten': 'Gerber and drill files', 'Fertigung (Bestückung, BOM)': 'Production (assembly, BOM)', 'Dokumente (Datenblätter, Guidelines)': 'Documents (datasheets, guidelines)', 'Sonstiges': 'Other',
  'Revision': 'Revision', 'Revision {0}': 'Revision {0}', 'KiCad-Projekt': 'KiCad project', 'Schaltplan': 'Schematic', 'Leiterplatte (Layout)': 'PCB (layout)', 'Projekt-Einstellungen': 'Project settings',
  'Symbolbibliothek': 'Symbol library', 'Zeichnungsrahmen': 'Drawing sheet', 'Designregeln': 'Design rules', 'Netzliste': 'Netlist', 'CSV-Tabelle': 'CSV table',
  '3D-Modell (STEP)': '3D model (STEP)', '3D-Modell (VRML)': '3D model (VRML)', 'ZIP-Archiv': 'ZIP archive', 'Sperrdatei': 'Lock file', 'Sicherung': 'Backup', 'SVG-Grafik': 'SVG image',
  'Bild': 'Image', 'Text': 'Text', 'HTML-Seite': 'HTML page', 'Bohrdaten': 'Drill file', '{0}-Datei': '{0} file',
  'Nächsten Revisionsordner (02, 03, …) neben dem aktuellen anlegen und alle Dateien hineinkopieren. Aktiv, wenn der Projektordner oder der neueste Revisionsordner gewählt ist.': 'Create the next revision folder (02, 03, …) next to the current one and copy all files into it. Active when the project folder or the newest revision folder is selected.',
  'Ampel vor dem Bestellen: ERC, DRC, LCSC, Preise, Lager, Gerber, Kosten': 'Traffic light before ordering: ERC, DRC, LCSC, prices, stock, Gerber, cost',
  'Gerber, Bestückung, BOM, PDF und STEP in einem Ordner mit Revision und als ZIP': 'Gerber, assembly, BOM, PDF and STEP in one folder with revision and as ZIP',
  '3D-Bild der Leiterplatte (oben/unten)': '3D image of the PCB (top/bottom)',
  'Neues Projekt anlegen': 'Create a new project',
  'Neue Revision: nächsten Revisionsordner (02, 03, …) anlegen und alle Dateien hineinkopieren (Projektordner oder neuesten Revisionsordner wählen)': 'New revision: create the next revision folder (02, 03, …) and copy all files into it (select the project folder or the latest revision folder)',
  'Projekt in KiCad öffnen': 'Open project in KiCad',
  'Layout öffnen (fehlt es, wird es angelegt)': 'Open layout (created if missing)',
  'Projekt prüfen: Ampel vor dem Bestellen (ERC, DRC, LCSC, Preise, Lager, Gerber, Kosten)': 'Check project: traffic light before ordering (ERC, DRC, LCSC, prices, stock, Gerber, cost)',
  'Fertigungspaket: Gerber, Bestückung, BOM, PDF und STEP in einem Ordner mit Revision und als ZIP': 'Manufacturing package: Gerber, assembly, BOM, PDF and STEP in one folder with revision and as ZIP',
  'Platinenbild: 3D-Bild der Leiterplatte (oben/unten)': 'Board image: 3D image of the PCB (top/bottom)', 'Eine Ebene nach oben (Rücktaste)': 'Up one level (Backspace)',
  'Neuer Ordner': 'New folder', 'Umbenennen (F2)': 'Rename (F2)', 'Duplizieren – Kopie im selben Ordner anlegen (Strg+D)': 'Duplicate – create a copy in the same folder (Ctrl+D)',
  'Löschen – in den Papierkorb (Entf)': 'Delete – to the Recycle Bin (Del)', 'Pfad in die Zwischenablage kopieren (Strg+Umschalt+C)': 'Copy path to clipboard (Ctrl+Shift+C)',
  'Als ZIP sichern – mit Datum, im selben Ordner': 'Back up as ZIP – with date, in the same folder', 'Neues Projekt …': 'New project …', 'Neue Revision …': 'New revision …',
  'Projekt öffnen': 'Open project', 'Schaltplan öffnen': 'Open schematic', 'Layout öffnen': 'Open layout', 'Fertigungspaket': 'Manufacturing package', 'Platinenbild': 'Board image',
  'Name': 'Name', 'Typ': 'Type', 'Geändert': 'Modified', 'kein Projektordner': 'no project folder', 'Dieser Ordner ist leer': 'This folder is empty',
  'Projektordner nicht gefunden: {0} – bitte „Projektordner wechseln …“': 'Project folder not found: {0} – please use “Change project folder …”',
  'Welche Revision?': 'Which revision?', '„{0}“ hat mehrere Revisionen ({1}). Für welche Platine soll das gelten?': '“{0}” has several revisions ({1}). Which board should this apply to?',
  'Revision {0} (neueste)': 'Revision {0} (newest)', '1 Element markiert': '1 item selected', '{0} Elemente markiert': '{0} items selected', 'Ordner: {0}': 'Folder: {0}',
  'Neues Layout anlegen': 'Create new layout', 'Zu „{0}“ gibt es noch kein Layout. Angelegt wird „{1}“ mit diesem Aufbau:': 'There is no layout for “{0}” yet. “{1}” will be created with this stackup:',
  'Anlegen und öffnen': 'Create and open', 'Kupferlagen': 'Copper layers', '2 Lagen': '2 layers', '4 Lagen': '4 layers', '6 Lagen': '6 layers', '8 Lagen': '8 layers',
  'Leiterplattendicke': 'Board thickness', '0,6 mm': '0.6 mm', '0,8 mm': '0.8 mm', '1,0 mm': '1.0 mm', '1,2 mm': '1.2 mm', '1,6 mm': '1.6 mm', '2,0 mm': '2.0 mm',
  'Kupfer außen': 'Outer copper', 'Oberfläche': 'Surface finish', 'HASL bleifrei': 'HASL lead-free', 'HASL mit Blei': 'HASL with lead', 'ENIG (chemisch Gold)': 'ENIG (immersion gold)',
  'Lötstopplack': 'Solder mask', 'Grün': 'Green', 'Rot': 'Red', 'Gelb': 'Yellow', 'Blau': 'Blue', 'Violett': 'Purple', 'Schwarz': 'Black', 'Weiß': 'White',
  'Platinengröße B × H in mm (leer = kein Umriss)': 'Board size W × H in mm (empty = no outline)',
  'Der Umriss (Edge.Cuts) wird als Rechteck ab der Position (100 mm, 80 mm) gezeichnet. Die Bauteile holt man danach in Pcbnew über „Werkzeuge → Leiterplatte aus Schaltplan aktualisieren“ (F8); Lagenaufbau und Farben lassen sich unter „Datei → Platinen-Einstellungen“ ändern.': 'The outline (Edge.Cuts) is drawn as a rectangle starting at position (100 mm, 80 mm). Afterwards bring in the parts in Pcbnew via “Tools → Update PCB from Schematic” (F8); stackup and colors can be changed under “File → Board Setup”.',
  'Größe bitte als „Breite x Höhe“ in mm, z. B. 50 x 30.': 'Please enter the size as “width x height” in mm, e.g. 50 x 30.',
  'Layout „{0}“ angelegt': 'Layout “{0}” created', 'Das Layout konnte nicht angelegt werden:': 'The layout could not be created:',
  'KiCad ist geöffnet. Nicht gespeicherte Änderungen landen nicht in der neuen Revision.': 'KiCad is open. Unsaved changes will not end up in the new revision.', 'Trotzdem fortfahren?': 'Continue anyway?',
  'Neue Revision für „{0}“ anlegen?': 'Create a new revision for “{0}”?', '• Neuer Ordner: {0} (neben {1})': '• New folder: {0} (next to {1})',
  '• Alle Dateien aus {0} werden hineinkopiert': '• All files from {0} are copied into it', '• Im Schriftfeld von Schaltplan und Layout steht danach Revision {0}': '• The title block of schematic and layout then shows revision {0}',
  '{0} bleibt unverändert.': '{0} remains unchanged.', 'Revision {0} angelegt ({1} Dateien kopiert)': 'Revision {0} created ({1} files copied)', 'Neue Revision {0}: {1}': 'New revision {0}: {1}',
  'Die Revision konnte nicht angelegt werden:': 'The revision could not be created:',
  '1 Projekt hat noch die alte Ordnerstruktur': '1 project still has the old folder structure', '{0} Projekte haben noch die alte Ordnerstruktur': '{0} projects still have the old folder structure',
  '1 Projekt hat': '1 project has', '{0} Projekte haben': '{0} projects have', 'noch die alte Ordnerstruktur': 'still the old folder structure',
  'Neu: Projekt\\01\\ mit cad-data, cam-data, production, documents und .misc. {0}': 'New: Project\\01\\ with cad-data, cam-data, production, documents and .misc. {0}', 'Umstellen …': 'Convert …',
  'Bitte zuerst KiCad schließen – geöffnete Projekte können nicht verschoben werden.': 'Please close KiCad first – open projects cannot be moved.',
  'Projekte auf die neue Ordnerstruktur umstellen': 'Convert projects to the new folder structure', 'Im Revisionsordner (01, 02 …) entstehen fünf Ordner:': 'Five folders are created in the revision folder (01, 02 …):',
  '(KiCad-Projekt mit Schaltplan, Layout, Bibliothekstabellen und lokaler Historie),': '(KiCad project with schematic, layout, library tables and local history),',
  '(Gerber- und Bohrdaten),': '(Gerber and drill files),', '(Bestückungsdaten, BOM, Fertigungspakete),': '(assembly data, BOM, manufacturing packages),', '(Hilfsdateien für das Design wie spezielle Datenblätter und Guidelines) und': '(helper files for the design such as special datasheets and guidelines) and',
  '(alles andere). Ordner, auf die das Projekt über ${KIPRJMOD} verweist, kommen mit nach cad-data.': '(everything else). Folders the project references via ${KIPRJMOD} are moved to cad-data as well.',
  'Vorher jedes Projekt als ZIP sichern (unter „_Sicherung_Umstellung“ im Projektordner)': 'Back up each project as ZIP first (under “_Sicherung_Umstellung” in the project folder)',
  '1 Projekt umstellen': 'Convert 1 project', '{0} Projekte umstellen': 'Convert {0} projects', 'Stelle um: {0}': 'Converting: {0}', '{0} Projekt(e) umgestellt': '{0} project(s) converted',
  'Umstellung mit Fehlern': 'Conversion finished with errors', 'Umstellung fertig': 'Conversion finished', 'Umgestellt:': 'Converted:',
  '. Eine Liste der Verschiebungen steht jeweils in „.misc\\umstellung.txt“.': '. A list of the moves is in “.misc\\umstellung.txt” in each project.', 'Sicherungen: {0}': 'Backups: {0}',
  'Neues KiCad-Projekt': 'New KiCad project', 'Wird angelegt in: {0}': 'Will be created in: {0}', 'Projektname': 'Project name', 'z. B. Netzteil_24V': 'e.g. PowerSupply_24V',
  'Angelegt wird <Name>\\01\\ mit den Ordnern cad-data (Projektdatei und leerer Schaltplan aus der Vorlage „Standard“: Zeichnungsrahmen, Textgrößen, Schriftfeld mit Titel, Datum und Revision 01), cam-data (Gerber), production (Bestückung, BOM), documents (Hilfsdateien wie spezielle Datenblätter und Guidelines) und .misc.': 'Creates <Name>\\01\\ with the folders cad-data (project file and empty schematic from the “Standard” template: drawing sheet, text sizes, title block with title, date and revision 01), cam-data (Gerber), production (assembly, BOM), documents (helper files such as special datasheets and guidelines) and .misc.',
  'Danach in KiCad öffnen': 'Open in KiCad afterwards', 'Bitte einen Namen eingeben.': 'Please enter a name.',
  'Der Name enthält unzulässige Zeichen ( \\ / : * ? " < > | ).': 'The name contains invalid characters ( \\ / : * ? " < > | ).',
  'Einen Ordner mit diesem Namen gibt es hier schon.': 'A folder with this name already exists here.', 'Projekt „{0}“ angelegt': 'Project “{0}” created',
  'Das Projekt konnte nicht angelegt werden:': 'The project could not be created:',
  '„{0}“ ist ein Revisionsordner. Nach dem Umbenennen in „{1}“:': '“{0}” is a revision folder. After renaming it to “{1}”:',
  '• steht im Schriftfeld von Schaltplan und Layout weiterhin Revision {0}': '• the title block of schematic and layout still shows revision {0}',
  '• ändert sich die Reihenfolge der Revisionen („Neue Revision“ legt den Ordner nach der höchsten Nummer an)': '• the order of the revisions changes (“New revision” creates the folder after the highest number)',
  '• passen ältere Fertigungspakete (paket_…_Rev{0}_…) nicht mehr zum Ordnernamen': '• older manufacturing packages (paket_…_Rev{0}_…) no longer match the folder name',
  'Trotzdem umbenennen?': 'Rename anyway?',
  '„{0}“ ist ein Revisionsordner. Revisionen erkennt das Programm nur an Ordnernamen aus Ziffern (01, 02 …).': '“{0}” is a revision folder. The program only recognizes revisions by folder names made of digits (01, 02 …).',
  'Heißt der Ordner „{0}“, ist er für das Programm keine Revision mehr:': 'If the folder is named “{0}”, the program no longer treats it as a revision:',
  '• „Neue Revision“, die Revisionsauswahl und die Werkzeuge finden das Projekt darin nicht mehr': '• “New revision”, the revision selection and the tools no longer find the project in it',
  '• der Ordner erscheint unter „Umstellen …“ als Projekt mit alter Struktur': '• the folder appears under “Convert …” as a project with the old structure',
  '• die Unterordner cad-data, cam-data und production werden nicht mehr zugeordnet': '• the subfolders cad-data, cam-data and production are no longer assigned',
  'Der Ordner ist damit für das Programm praktisch unbrauchbar. Trotzdem umbenennen?': 'The folder is then practically unusable for the program. Rename anyway?',
  '• das KiCad-Projekt dieser Revision wird nicht mehr gefunden: Projekt/Schaltplan/Layout öffnen, „Neue Revision“, „Prüfen“, „Fertigungspaket“ und alle Werkzeuge funktionieren für diese Revision nicht mehr': '• the KiCad project of this revision is no longer found: open project/schematic/layout, “New revision”, “Check”, “Manufacturing package” and all tools no longer work for this revision',
  '• die Revision wird unter „Umstellen …“ als alte Struktur angezeigt': '• the revision is shown under “Convert …” as old structure',
  '• Gerber- und Bohrdaten werden nicht mehr gefunden („Projekt prüfen“ meldet fehlende Gerber-Daten, das Fertigungspaket erzeugt sie neu)': '• Gerber and drill files are no longer found (“Check project” reports missing Gerber files, the manufacturing package regenerates them)',
  '• beim nächsten Erzeugen legt das Programm wieder einen Ordner „cam-data“ an': '• the next time files are generated, the program creates a “cam-data” folder again',
  '• Bestückungsdaten, Stücklisten und Fertigungspakete werden nicht mehr gefunden': '• assembly data, BOMs and manufacturing packages are no longer found',
  '• beim nächsten Erzeugen legt das Programm wieder einen Ordner „production“ an': '• the next time files are generated, the program creates a “production” folder again',
  '• die Hilfsdateien (Datenblätter, Guidelines) liegen nicht mehr im Ordner „documents“ der Revision': '• the helper files (datasheets, guidelines) are no longer in the revision’s “documents” folder',
  '• beim nächsten Start legt das Programm wieder einen leeren Ordner „documents“ an': '• at the next start the program creates an empty “documents” folder again',
  '• Prüfberichte (HTML) werden nicht mehr gefunden': '• check reports (HTML) are no longer found',
  '• beim nächsten „Projekt prüfen“ legt das Programm wieder einen Ordner „.misc“ an': '• the next “Check project” creates a “.misc” folder again',
  '„{0}“ gehört zur festen Ordnerstruktur der Revision {1}. Nach dem Umbenennen in „{2}“:': '“{0}” is part of the fixed folder structure of revision {1}. After renaming it to “{2}”:',
  'KiCad-Dateien gehören zusammen (Projekt, Schaltplan, Layout und Unterblätter verweisen aufeinander).': 'KiCad files belong together (project, schematic, layout and sub-sheets reference each other).',
  'Zum Umbenennen eines Projekts besser in KiCad „Datei → Projekt speichern unter …“ benutzen.': 'To rename a project, better use “File → Save Project As …” in KiCad.',
  'Trotzdem nur diese Datei umbenennen?': 'Rename only this file anyway?',
  'Damit wird der Projektordner umbenannt; die Dateien darin behalten ihren Namen. Das ist für KiCad unproblematisch.': 'This renames the project folder; the files inside keep their names. That is no problem for KiCad.',
  'Damit wird der Projektordner umbenannt; die Dateien darin (z. B. „{0}.kicad_pro“) behalten ihren Namen. Das ist für KiCad unproblematisch.': 'This renames the project folder; the files inside (e.g. “{0}.kicad_pro”) keep their names. That is no problem for KiCad.',
  'Umbenennen nicht möglich:': 'Could not rename:', '… und {0} weitere': '… and {0} more', '{0} Elemente': '{0} items',
  'Achtung: Die Auswahl enthält KiCad-Projektdateien bzw. Projektordner:': 'Warning: the selection contains KiCad project files or project folders:',
  'Ohne diese Dateien lässt sich das Projekt nicht mehr vollständig öffnen.': 'Without these files the project can no longer be opened completely.',
  '„{0}“ trotzdem in den Papierkorb verschieben?': 'Move “{0}” to the Recycle Bin anyway?', '{0} Elemente trotzdem in den Papierkorb verschieben?': 'Move {0} items to the Recycle Bin anyway?',
  '{0} Elemente in den Papierkorb verschieben?': 'Move {0} items to the Recycle Bin?',
  'Soll das Projekt „{0}“ mit allem Inhalt in den Papierkorb verschoben werden?': 'Move the project “{0}” with all its contents to the Recycle Bin?',
  'Soll den Ordner „{0}“ mit allem Inhalt in den Papierkorb verschoben werden?': 'Move the folder “{0}” with all its contents to the Recycle Bin?',
  'Dupliziere …': 'Duplicating …', 'Nichts dupliziert': 'Nothing duplicated', 'Duplizieren nicht möglich:': 'Could not duplicate:',
  'Kopie angelegt: {0}': 'Copy created: {0}', '{0} Kopien angelegt': '{0} copies created',
  'ZIP-Datei wird erstellt …': 'Creating ZIP file …', 'ZIP erstellt': 'ZIP created', 'ZIP erstellt: {0} ({1} Dateien)': 'ZIP created: {0} ({1} files)',
  '{0} Datei(en) konnten nicht gelesen werden (z. B. gerade in KiCad geöffnet) und fehlen im ZIP:': '{0} file(s) could not be read (e.g. currently open in KiCad) and are missing from the ZIP:',
  'ZIP fehlgeschlagen': 'ZIP failed', 'ZIP-Datei konnte nicht erstellt werden:': 'ZIP file could not be created:',
  'Projekt in KiCad öffnen': 'Open project in KiCad', 'Layout anlegen und öffnen …': 'Create and open layout …', 'Im Gerber-Viewer öffnen': 'Open in Gerber viewer',
  'BOM erzeugen …': 'Generate BOM …', 'Gerber-Daten erzeugen …': 'Generate Gerber files …', 'Bestückungsdaten erzeugen …': 'Generate pick & place …',
  'Fertigungspaket …': 'Manufacturing package …', 'Projekt prüfen …': 'Check project …', 'Neues KiCad-Projekt …': 'New KiCad project …', 'Als ZIP sichern': 'Back up as ZIP',
  'Neues Projekt hier …': 'New project here …', 'Projekt löschen (Papierkorb)': 'Delete project (Recycle Bin)', 'Ordner löschen (Papierkorb)': 'Delete folder (Recycle Bin)',

  // ------------------------------------------------------------ Werkzeuge
  'BOM erzeugen': 'Generate BOM', 'Gerber-Daten erzeugen': 'Generate Gerber files', 'Bestückungsdaten erzeugen': 'Generate pick & place', 'Projekt prüfen': 'Check project',
  'Preise & Lager prüfen': 'Check prices & stock', 'Neues Bauteil': 'New part', 'Bibliothek prüfen': 'Check library', 'Entwicklungswerkzeuge': 'Developer tools', 'KiCad einrichten': 'Set up KiCad',
  'Bibliothek laden': 'Load library',
  'Erzeugt aus einem Schaltplan (.kicad_sch oder .kicad_pro) im Unterordner „bom“ die Stückliste im gewählten Format und eine Kostenübersicht. Die Datei kann auch auf das Fenster gezogen werden.': 'Creates the bill of materials in the selected format and a cost overview from a schematic (.kicad_sch or .kicad_pro) in the subfolder “bom”. The file can also be dragged onto the window.',
  'Fertigungsdaten der Leiterplatte (.kicad_pcb) für den Leiterplattenhersteller.': 'Manufacturing data of the PCB (.kicad_pcb) for the PCB manufacturer.',
  'Pick-&-Place-Daten aller Bauteile der Leiterplatte.': 'Pick & place data of all parts on the PCB.',
  'Fragt Preis und Lagerbestand aller oder ausgewählter Bauteile ab, trägt sie in die Symbole ein und speichert einen Bericht (HTML) unter %APPDATA%\\KiCadEngineeringDesktop\\log.': 'Queries price and stock of all or selected parts, writes them into the symbols and saves a report (HTML) in %APPDATA%\\KiCadEngineeringDesktop\\log.',
  'Lädt fehlende Footprints und 3D-Modelle (KiCad 10.0.8) sowie die Datenblätter (LCSC/Hersteller) in den Bibliotheksordner. Vorhandene Dateien werden übersprungen.': 'Downloads missing footprints and 3D models (KiCad 10.0.8) as well as the datasheets (LCSC/manufacturer) into the library folder. Existing files are skipped.',
  'Versionsverwaltung der Bibliothek: Stand prüfen, Änderungen von GitHub holen und eigene Änderungen hochladen (Commit + Push). Braucht Git für Windows.': 'Version control of the library: check status, fetch changes from GitHub and upload your own changes (commit + push). Requires Git for Windows.',
  'Pflege der Bibliothek selbst: fehlende Footprints, 3D-Modelle und Datenblätter laden und den Stand mit GitHub abgleichen. Da hierüber die Dateien der Bibliothek und auf GitHub geändert werden, ist der Zugriff mit einem Passwort geschützt.': 'Maintenance of the library itself: download missing footprints, 3D models and datasheets and sync with GitHub. Since this changes the library files and GitHub, access is password protected.',
  'Alles für die Fertigung mit einem Klick: Gerber- und Bohrdaten, Bestückungsdaten, Stückliste, Schaltplan als PDF und 3D-Modell (STEP) – in einem Ordner mit Revision und Datum und als ZIP.': 'Everything for manufacturing in one click: Gerber and drill files, assembly data, BOM, schematic as PDF and 3D model (STEP) – in one folder with revision and date and as ZIP.',
  'Ampel vor dem Bestellen: Schaltplan (ERC), Leiterplatte (DRC und Abgleich mit dem Schaltplan), LCSC-Nummern, Preise, Lager für die gewünschte Platinenanzahl, aktuelle Gerber-Daten – dazu die Kosten.': 'Traffic light before ordering: schematic (ERC), PCB (DRC and sync with the schematic), LCSC numbers, prices, stock for the desired number of boards, up-to-date Gerber files – plus the cost.',
  'Legt eine Variante eines vorhandenen Bauteils an: LCSC-Nummer eingeben, die Daten (Hersteller, MPN, Gehäuse, Datenblatt, Preis, Lager) kommen von LCSC. Grafik und Pins stammen von einem Symbol, das schon in der Bibliothek steht, und der Footprint muss ebenfalls schon vorhanden sein – für Bauteile ohne passendes Symbol oder ohne Footprint geht das hier nicht (die zuerst in KiCad bzw. über „Bibliothek laden“ anlegen).': 'Creates a variant of an existing part: enter the LCSC number, the data (manufacturer, MPN, package, datasheet, price, stock) comes from LCSC. Graphics and pins come from a symbol already in the library, and the footprint must also exist already – this does not work for parts without a matching symbol or footprint (create those in KiCad or via “Load library” first).',
  'Sucht Fehler in der Bibliothek: fehlende Felder, Footprints, 3D-Modelle und Datenblätter, doppelte LCSC-Nummern, Bauteile ohne Preis oder knapp am Lager, unbenutzte Symbole und Footprints.': 'Looks for errors in the library: missing fields, footprints, 3D models and datasheets, duplicate LCSC numbers, parts without price or with low stock, unused symbols and footprints.',
  'Trägt KICAD_LIBRARY, alle Symbol- und Footprint-Bibliotheken, Vorlagen und Zeichnungsrahmen in KiCad ein (bestehende Einträge bleiben erhalten). KiCad muss dafür geschlossen sein.': 'Registers KICAD_LIBRARY, all symbol and footprint libraries, templates and drawing sheets in KiCad (existing entries are kept). KiCad must be closed for this.',
  'Werkzeug:': 'Tool:', 'Protokoll leeren': 'Clear log', 'Protokoll speichern': 'Save log', 'Noch keine Ausgabe – links ein Werkzeug wählen und starten.': 'No output yet – choose a tool on the left and start it.',
  'Standard': 'Standard', 'Schaltplan:': 'Schematic:', 'Schaltplan (.kicad_sch) oder Projekt (.kicad_pro)': 'Schematic (.kicad_sch) or project (.kicad_pro)', 'Format:': 'Format:',
  'LCSC – zum Hochladen im LCSC-BOM-Tool': 'LCSC – for upload in the LCSC BOM tool', 'Anzahl Platinen:': 'Number of boards:', 'Anzahl Platinen': 'Number of boards',
  'Für wie viele Platinen bestellt wird: Die Stückzahl jeder Position ist „Menge pro Platine × Anzahl Platinen“. Damit rechnen die Bestellmengen in der LCSC-Datei, die Kosten und die Lagerprüfung.': 'How many boards are ordered: the quantity of each line is “quantity per board × number of boards”. The order quantities in the LCSC file, the cost and the stock check use this.',
  'Eigenes Lager von der Bestellmenge abziehen': 'Subtract own stock from the order quantity', 'Zusätzlich Mouser-Bestellliste (CSV für das Mouser-BOM-Tool)': 'Additional Mouser order list (CSV for the Mouser BOM tool)',
  'Ausgabeordner danach öffnen': 'Open output folder afterwards', 'Projekt:': 'Project:', 'Projekt (.kicad_pro) oder Leiterplatte (.kicad_pcb)': 'Project (.kicad_pro) or PCB (.kicad_pcb)',
  'Noch kein {0} gewählt': 'No {0} selected yet', 'Noch kein Schaltplan gewählt': 'No schematic selected yet', 'Noch kein Projekt gewählt': 'No project selected yet',
  'Pfad eintragen, über den Ordner-Knopf wählen oder in der Übersicht per Rechtsklick übergeben': 'Enter a path, choose via the folder button or pass it from the overview via right-click',
  'Keine KiCad-Datei': 'Not a KiCad file', 'Erwartet wird .kicad_pro, .kicad_sch oder .kicad_pcb': 'Expected .kicad_pro, .kicad_sch or .kicad_pcb', 'Datei nicht gefunden': 'File not found',
  'Schaltplan fehlt: {0}': 'Schematic missing: {0}', 'Leiterplatte fehlt: {0}': 'PCB missing: {0}', 'Projekt: {0}': 'Project: {0}', 'Projekt: {0} · Revision {1}': 'Project: {0} · Revision {1}',
  'Standard – RS-274X mit X2-Attributen': 'Standard – RS-274X with X2 attributes', 'JLCPCB – nach JLCPCB-Empfehlung': 'JLCPCB – as recommended by JLCPCB',
  'Erzeugt alle Kupfer-, Lötstopp-, Pasten-, Bestückungsdruck- und Umrisslagen, die Bohrdaten (Excellon, PTH/NPTH getrennt) und den Bohrplan im Revisionsordner unter „cam-data“.': 'Generates all copper, solder mask, paste, silkscreen and outline layers, the drill files (Excellon, PTH/NPTH separate) and the drill map in the revision folder under “cam-data”.',
  'Vorher Designregeln prüfen (DRC), bei Fehlern abbrechen': 'Run design rule check (DRC) first, abort on errors', 'Alle Dateien zusätzlich als ZIP packen (zum Hochladen)': 'Also pack all files as ZIP (for upload)',
  'Allgemein – alle Bauteildaten (CSV)': 'General – all part data (CSV)', 'JLCPCB – CPL-Datei + passende BOM': 'JLCPCB – CPL file + matching BOM',
  'Je Bauteil: Referenz, Mittelpunkt X/Y in mm, Drehwinkel und Seite sowie Wert, Footprint, Hersteller, MPN, LCSC, Mouser und Beschreibung – zum Import beim Bestücker. Gespeichert im Revisionsordner unter „production\\bestueckung“.': 'Per part: reference, center X/Y in mm, rotation and side as well as value, footprint, manufacturer, MPN, LCSC, Mouser and description – for import at the assembler. Saved in the revision folder under “production\\bestueckung”.',
  'Nur SMD-Bauteile (ohne THT)': 'SMD parts only (no THT)', 'Nicht bestückte Bauteile (DNP) weglassen': 'Leave out unpopulated parts (DNP)',
  'Änderungen in die Bibliothek eintragen': 'Write changes to the library',
  'Andere Preisstaffel als in der Bibliothek ({0} Stück): alle Preise werden für {1} Stück neu eingetragen, die Felder werden umbenannt.': 'Different price break than in the library ({0} pcs): all prices are re-entered for {1} pcs, the fields are renamed.',
  'API-Key …': 'API key …', 'Lieferanten': 'Suppliers', 'für alle Bauteile mit LCSC-Nummer': 'for all parts with an LCSC number', 'abfragen, auch Bauteile ohne LCSC-Nummer (über die MPN)': 'query, including parts without an LCSC number (by MPN)', 'Ausgabe': 'Output',
  'Kritischer Lagerbestand: {0} Stück – Anzeigen und {1} Preisberichte aktualisiert': 'Critical stock level: {0} pcs – views and {1} price reports updated',
  'Kritischer Lagerbestand: {0} Stück – Anzeigen aktualisiert': 'Critical stock level: {0} pcs – views updated',
  'Diese Preisberichte konnten nicht angepasst werden:\n{0}': 'These price reports could not be updated:\n{0}',
  'Bericht im Browser öffnen': 'Open the report in the browser', 'Alles neu laden (vorhandene Dateien überschreiben)': 'Reload everything (overwrite existing files)',
  'Datenblätter': 'Datasheets', 'Modus': 'Mode', 'alles neu geladen': 'everything reloaded', 'nur fehlende Dateien geladen': 'only missing files loaded',
  'Passwort ändern …': 'Change password …', 'Festlegen und entsperren': 'Set and unlock',
  'Hierüber werden die Dateien der Bibliothek und auf GitHub geändert (Bibliothek laden, GitHub). Deshalb ist der Zugriff mit einem Passwort geschützt – bitte jetzt eins festlegen.': 'This changes the library files and GitHub (Load library, GitHub). Access is therefore password protected – please set one now.',
  'Hierüber werden die Dateien der Bibliothek und auf GitHub geändert (Bibliothek laden, GitHub). Bitte das Passwort eingeben.': 'This changes the library files and GitHub (Load library, GitHub). Please enter the password.',
  'Neues Passwort:': 'New password:', 'Passwort:': 'Password:', 'Wiederholen:': 'Repeat:', 'Bitte mindestens 4 Zeichen.': 'Please use at least 4 characters.',
  'Die beiden Eingaben stimmen nicht überein.': 'The two entries do not match.', 'Passwort für die Entwicklungswerkzeuge festgelegt': 'Password for the developer tools set', 'Falsches Passwort.': 'Wrong password.',
  'Passwort für die Entwicklungswerkzeuge ändern': 'Change password for the developer tools', 'Bisheriges Passwort': 'Current password', 'Neues Passwort': 'New password',
  'Neues Passwort wiederholen': 'Repeat new password', 'Das bisherige Passwort stimmt nicht.': 'The current password is wrong.', 'Passwort geändert': 'Password changed',
  'Der Bibliotheksordner ist (noch) kein Git-Repository.': 'The library folder is not a Git repository (yet).', 'Zweig: {0}': 'Branch: {0}', '{0} · kein GitHub-Remote': '{0} · no GitHub remote',
  'leer lassen = „Bibliothek aktualisiert (Datum Uhrzeit)“': 'leave empty = “Bibliothek aktualisiert (date time)”', 'Von GitHub holen': 'Fetch from GitHub', 'Auf GitHub hochladen': 'Upload to GitHub',
  'Beschreibung der Änderungen (Commit-Nachricht):': 'Description of the changes (commit message):',
  'Bei neuer Programmversion automatisch ein GitHub-Release erzeugen (Versionsnummer aus Cargo.toml, mit .exe)': 'Automatically create a GitHub release for a new program version (version number from Cargo.toml, with .exe)',
  'Alles hochladen': 'Upload everything', 'Verlauf': 'History', 'Auf GitHub öffnen': 'Open on GitHub', 'Für den Bibliotheksordner ist kein GitHub-Remote eingetragen.': 'No GitHub remote is configured for the library folder.',
  'Herunterladen (Pull)': 'Download (pull)', 'Änderungen ansehen und auswählen …': 'Review and select changes …', 'Konfigurationsordner': 'Configuration folder',
  'Git-Status': 'Git status', 'Git-Verlauf': 'Git history', 'Commit-Nachricht': 'Commit message', 'GitHub-Release': 'GitHub release', 'KiCad-Version': 'KiCad version', 'KiCad-Version:': 'KiCad version:',
  'KiCad-Schaltplan oder -Projekt wählen': 'Choose KiCad schematic or project', 'KiCad-Schaltplan/Projekt': 'KiCad schematic/project',
  'KiCad-Projekt oder Leiterplatte wählen': 'Choose KiCad project or PCB', 'KiCad-Projekt/Leiterplatte': 'KiCad project/PCB',
  'Schaltplan übernommen – Anzahl Platinen prüfen und „BOM erzeugen“ klicken': 'Schematic taken over – check the number of boards and click “Generate BOM”',
  'Projekt aus der Übersicht übernommen: {0}': 'Project taken over from the overview: {0}', 'Projekt übernommen – Einstellungen prüfen und starten': 'Project taken over – check the settings and start',
  'Datei nicht gefunden:': 'File not found:', 'Projekt': 'Project', 'nicht berücksichtigt': 'not considered', 'abgezogen': 'subtracted', 'Gespeichert in': 'Saved in', 'Dateien': 'Files',
  '{0}_LCSC.csv (zum Hochladen im LCSC-BOM-Tool)': '{0}_LCSC.csv (for upload in the LCSC BOM tool)', '{0}_BOM.csv (Kostenübersicht)': '{0}_BOM.csv (cost overview)',
  '{0}_Mouser.csv (für das Mouser-BOM-Tool)': '{0}_Mouser.csv (for the Mouser BOM tool)', 'Mouser-BOM-Tool öffnen': 'Open Mouser BOM tool', 'LCSC-BOM-Tool öffnen': 'Open LCSC BOM tool',
  'Format': 'Format', 'ZIP zum Hochladen': 'ZIP for upload', 'Designregeln (DRC)': 'Design rules (DRC)', 'geprüft, ohne Fehler': 'checked, no errors',
  '{0}_CPL_JLCPCB.csv (Bestückungsdatei)': '{0}_CPL_JLCPCB.csv (placement file)', '{0}_BOM_JLCPCB.csv (passende Stückliste)': '{0}_BOM_JLCPCB.csv (matching BOM)',
  'SMD und THT': 'SMD and THT', 'nur SMD': 'SMD only', 'ohne DNP': 'without DNP', 'mit DNP': 'with DNP', '{0}, ohne DNP': '{0}, without DNP', '{0}, mit DNP': '{0}, with DNP',
  '{0} fertig – {1}': '{0} finished – {1}', '{0} abgebrochen – {1}': '{0} cancelled – {1}', '{0} mit Fehlern beendet – {1}': '{0} finished with errors – {1}',
  'KiCad ist geöffnet': 'KiCad is open', 'Mit der neuen Preisstaffel ({0} Stück) müssen alle Preise in die Bibliothek eingetragen werden.': 'With the new price break ({0} pcs) all prices must be written into the library.',
  'Danach in KiCad die Bibliotheken neu laden.': 'Then reload the libraries in KiCad.', 'Nicht starten': 'Do not start', 'Nur Bericht': 'Report only',
  'Sollen die neuen Preise und Lagerbestände trotzdem in die Bibliothek eingetragen werden?': 'Write the new prices and stock levels into the library anyway?',
  'Für die Mouser-Abfrage fehlt noch der API-Key. Bitte im nächsten Fenster eintragen (oder das Häkchen bei Mouser entfernen).': 'The API key for the Mouser query is still missing. Please enter it in the next window (or untick Mouser).',
  'Preisstaffel': 'Price break', 'LCSC und Mouser': 'LCSC and Mouser', 'In die Bibliothek eingetragen': 'Written into the library', 'ja – in KiCad die Bibliotheken neu laden': 'yes – reload the libraries in KiCad',
  'nein (nur Bericht)': 'no (report only)', 'Bericht': 'Report', 'Bericht öffnen': 'Open report', 'API-Key (Search API):': 'API key (Search API):',
  'Mit dem Key fragt „Preise & Lager prüfen“ auch Preis und Lagerbestand bei Mouser ab, für alle Bauteile mit MPN (offizielle Mouser Search API).': 'With the key, “Check prices & stock” also queries price and stock at Mouser for all parts with an MPN (official Mouser Search API).',
  'Key anzeigen': 'Show key', 'Der Key wird nur auf diesem PC gespeichert – verschlüsselt für dein Windows-Benutzerkonto – und nie in die Bibliothek oder das Git-Repository geschrieben.': 'The key is only stored on this PC – encrypted for your Windows user account – and never written to the library or the Git repository.',
  'Search API bei Mouser beantragen bzw. Key nachsehen': 'Apply for the Search API at Mouser or look up the key', 'Key entfernen': 'Remove key', 'Bitte den Key eintragen.': 'Please enter the key.',
  'Mouser-API-Key entfernt': 'Mouser API key removed', 'Der Key konnte nicht gespeichert werden:': 'The key could not be saved:', 'Mouser-API-Key gespeichert': 'Mouser API key saved',
  'Die Entwicklungswerkzeuge sind gesperrt. Bitte unter Werkzeuge → Entwicklungswerkzeuge das Passwort eingeben.': 'The developer tools are locked. Please enter the password under Tools → Developer tools.',
  'Von GitHub herunterladen': 'Download from GitHub', 'Repository': 'Repository', 'Bibliothek aktualisiert (Datum Uhrzeit)': 'Bibliothek aktualisiert (date time)',
  '{0} ausgewählt': '{0} selected', 'alle Änderungen': 'all changes', 'bei neuer Programmversion': 'for a new program version', 'Ergebnis': 'Result', 'steht im Protokoll unter Werkzeuge': 'is in the log under Tools',
  'KiCad ist geöffnet ({0}).': 'KiCad is open ({0}).', 'Bitte KiCad vollständig schließen und dann erneut auf „KiCad einrichten“ klicken.': 'Please close KiCad completely and then click “Set up KiCad” again.',
  'Eingetragen in': 'Registered in', '{0} (kicad_common.json, sym-lib-table, fp-lib-table)': '{0} (kicad_common.json, sym-lib-table, fp-lib-table)', 'Nächster Schritt': 'Next step',
  'KiCad starten – Bibliotheken, Vorlagen und Zeichnungsrahmen sind verfügbar': 'Start KiCad – libraries, templates and drawing sheets are available',
  'Es läuft bereits: {0}': 'Already running: {0}', 'Die Skripte sind nicht verfügbar.': 'The scripts are not available.', 'FEHLER beim Start: {0}': 'ERROR at start: {0}',
  'Läuft: {0}': 'Running: {0}', '{0} läuft …': '{0} running …', '{0} min': '{0} min',
  '== {0} abgebrochen ({1}) ==': '== {0} cancelled ({1}) ==', '== {0} fertig ({1}) ==': '== {0} finished ({1}) ==', '== {0} beendet mit Fehlercode {1} ({2}) ==': '== {0} ended with error code {1} ({2}) ==',
  '{0} abgebrochen': '{0} cancelled', '{0} fertig': '{0} finished', '{0} mit Fehlern beendet': '{0} finished with errors', '{0} mit Fehler beendet': '{0} finished with an error',
  'Abgebrochen': 'Cancelled', '„{0}“ wurde abgebrochen. Bereits erzeugte Dateien können unvollständig sein.': '“{0}” was cancelled. Files already generated may be incomplete.',
  'Mit Fehlern beendet': 'Finished with errors', '„{0}“ ist mit Fehlern beendet.': '“{0}” finished with errors.', '„{0}“ ist mit Fehlern beendet. {1}': '“{0}” finished with errors. {1}',
  'Die Details stehen im Protokoll unter Werkzeuge.': 'The details are in the log under Tools.',
  '„{0}“ wurde abgeschlossen.': '“{0}” has completed.', '„{0}“ wurde erfolgreich abgeschlossen.': '“{0}” has completed successfully.',
  '„{0}“ wurde abgeschlossen. {1}': '“{0}” has completed. {1}', '„{0}“ wurde erfolgreich abgeschlossen. {1}': '“{0}” has completed successfully. {1}',
  '{0} wirklich abbrechen?': 'Really cancel {0}?', 'Textdatei': 'Text file', 'Protokoll gespeichert': 'Log saved', 'FEHLER: {0}': 'ERROR: {0}',
  '== {0} beendet mit Fehler ({1}) ==': '== {0} ended with an error ({1}) ==', '„{0}“ ist mit einem Fehler beendet:': '“{0}” ended with an error:',
  'JLCPCB – Gerber, CPL und BOM nach JLCPCB': 'JLCPCB – Gerber, CPL and BOM for JLCPCB', 'Standard – RS-274X X2, allgemeine Bestückungsdatei': 'Standard – RS-274X X2, general placement file',
  'Das Paket landet im Revisionsordner unter „production\\paket_<Projekt>_Rev<Revision>_<Datum>“ und als ZIP daneben: gerber\\, bestueckung\\, bom\\, Schaltplan als PDF und das 3D-Modell (STEP). Die Revision kommt aus dem Schriftfeld des Schaltplans.': 'The package is saved in the revision folder under “production\\paket_<Project>_Rev<Revision>_<Date>” and as ZIP next to it: gerber\\, bestueckung\\, bom\\, schematic as PDF and the 3D model (STEP). The revision is taken from the title block of the schematic.',
  'Das Paket landet im Revisionsordner unter „production\\paket_{0}“ und als ZIP daneben: gerber\\, bestueckung\\, bom\\, Schaltplan als PDF und das 3D-Modell (STEP). Die Revision kommt aus dem Schriftfeld des Schaltplans.': 'The package is saved in the revision folder under “production\\paket_{0}” and as ZIP next to it: gerber\\, bestueckung\\, bom\\, schematic as PDF and the 3D model (STEP). The revision is taken from the title block of the schematic.',
  '3D-Modell (STEP) mit erzeugen (dauert etwas länger)': 'Also generate 3D model (STEP) (takes a bit longer)', 'Zusätzlich Mouser-Bestellliste': 'Additional Mouser order list',
  'Paketordner danach öffnen': 'Open package folder afterwards', 'Fertigungspaket erzeugen': 'Generate manufacturing package', 'Inhalt': 'Contents',
  'gerber\\, bestueckung\\, bom\\, Schaltplan-PDF': 'gerber\\, bestueckung\\, bom\\, schematic PDF', 'gerber\\, bestueckung\\, bom\\, Schaltplan-PDF, STEP': 'gerber\\, bestueckung\\, bom\\, schematic PDF, STEP',
  'Kosten (optional)': 'Cost (optional)', 'Leiterplatten:': 'PCBs:', '€ gesamt, z. B. laut JLCPCB-Angebot': '€ total, e.g. from the JLCPCB quote', 'Bestückung:': 'Assembly:',
  '€ gesamt (Bestückung, Versand …)': '€ total (assembly, shipping …)', 'Eigenes Lager berücksichtigen': 'Take own stock into account',
  'Kosten Bauteile: {0} · gesamt: {1} · pro Platine: {2}': 'Parts cost: {0} · total: {1} · per board: {2}', 'FEHLER beim Auswerten: {0}': 'ERROR while evaluating: {0}', 'Prüfergebnis – {0}': 'Check result – {0}',
  'Abrufen': 'Fetch', 'LCSC-Nummer:': 'LCSC number:',
  'Nach dem Abrufen erscheinen hier die Daten von LCSC. Danach Bibliothek, Vorlage (ein vorhandenes Symbol mit passender Grafik und gleichen Pins) und einen vorhandenen Footprint wählen. Gibt es noch kein passendes Symbol oder keinen Footprint, lässt sich das Bauteil hier nicht anlegen.': 'After fetching, the LCSC data appears here. Then choose the library, a template (an existing symbol with matching graphics and the same pins) and an existing footprint. If there is no matching symbol or footprint yet, the part cannot be created here.',
  'Kategorie': 'Category', 'Preis ({0} Stück)': 'Price ({0} pcs)', 'Datenblatt': 'Datasheet', 'wird geladen …': 'loading …', '(wie in der Vorlage)': '(as in the template)',
  'Neues Symbol': 'New symbol', 'Vorlage:': 'Template:', 'Symbolname:': 'Symbol name:', 'Wert:': 'Value:', 'Footprint:': 'Footprint:', 'Beschreibung:': 'Description:',
  'Übernommen werden Grafik, Pins und alle übrigen Felder der Vorlage; ersetzt werden Wert, Footprint, Hersteller, MPN, LCSC, Gehäuse, Beschreibung, Datenblatt, Preis und Lager. Die Vorlage muss dieselbe Pinbelegung haben; Symbole und Footprints werden hier nicht neu gezeichnet. Danach in KiCad die Symbolbibliothek neu laden.': 'Graphics, pins and all other fields of the template are kept; value, footprint, manufacturer, MPN, LCSC, package, description, datasheet, price and stock are replaced. The template must have the same pinout; symbols and footprints are not redrawn here. Then reload the symbol library in KiCad.',
  'Bauteil anlegen': 'Create part', 'LCSC wird abgefragt …': 'Querying LCSC …', 'LCSC: {0}': 'LCSC: {0}', 'LCSC-Abfrage fehlgeschlagen:': 'LCSC query failed:',
  'Bitte einen Symbolnamen eingeben.': 'Please enter a symbol name.', 'Dieses Symbol gibt es in {0} schon.': 'This symbol already exists in {0}.',
  'KiCad ist geöffnet. Das Symbol wird trotzdem in die Datei geschrieben – danach in KiCad die Symbolbibliothek neu laden (oder KiCad neu starten).': 'KiCad is open. The symbol is written to the file anyway – afterwards reload the symbol library in KiCad (or restart KiCad).',
  'Das Symbol konnte nicht angelegt werden:': 'The symbol could not be created:', 'Bauteil angelegt': 'Part created', '„{0}“ steht jetzt in der Bibliothek': '“{0}” is now in the library',
  '(Vorlage: {0}).': '(template: {0}).', 'Tipp: „Bibliothek laden“ holt das Datenblatt, „Bibliothek prüfen“ zeigt, ob noch etwas fehlt.': 'Tip: “Load library” fetches the datasheet, “Check library” shows whether anything is still missing.',
  'Im Bauteile-Reiter zeigen': 'Show in Parts tab',

  // ------------------------------------------------------------ weitere Bezugsquellen, Vorschauhöhe, Lagerverlauf
  '2. Quelle': '2nd source', '3. Quelle': '3rd source', '2. Quelle von {0}': '2nd source of {0}', '3. Quelle von {0}': '3rd source of {0}',
  '1 weitere Quelle – auf-/zuklappen': '1 more source – expand/collapse', '{0} weitere Quellen – auf-/zuklappen': '{0} more sources – expand/collapse',
  'Weitere Quellen': 'More sources', 'Bearbeiten …': 'Edit …', 'Keine 2. oder 3. Quelle eingetragen.': 'No 2nd or 3rd source entered.', 'Lager {0}': 'Stock {0}',
  '{0}: LCSC-Seite öffnen ({1})': '{0}: open LCSC page ({1})', '{0}: Mouser-Seite öffnen ({1})': '{0}: open Mouser page ({1})', '{0}: bei Mouser suchen ({1})': '{0}: search at Mouser ({1})',
  'Weitere Quellen bearbeiten …': 'Edit more sources …', '2. / 3. Quelle eintragen …': 'Add 2nd / 3rd source …',
  'Weitere Bezugsquellen': 'Additional sources', '{0} · Hauptquelle: {1}': '{0} · primary source: {1}', 'Herstellernummer (MPN)': 'Manufacturer part number (MPN)',
  'z. B. C25744': 'e.g. C25744',
  'Preise und Lager der weiteren Quellen trägt „Preise & Lager prüfen“ ein (LCSC über die LCSC-Nummer, Mouser über die Herstellernummer). Ist nur die LCSC-Nummer bekannt, werden Hersteller und MPN beim Speichern von LCSC geholt.': 'Prices and stock of the additional sources are filled in by “Check prices & stock” (LCSC via the LCSC number, Mouser via the manufacturer part number). If only the LCSC number is known, manufacturer and MPN are fetched from LCSC when saving.',
  '{0}: Die LCSC-Nummer hat die Form C12345.': '{0}: The LCSC number has the form C12345.',
  'Die weiteren Quellen konnten nicht gespeichert werden:': 'The additional sources could not be saved:',
  '{0}: {1} weitere Quelle gespeichert': '{0}: {1} additional source saved', '{0}: {1} weitere Quellen gespeichert': '{0}: {1} additional sources saved', '{0}: keine weiteren Quellen': '{0}: no additional sources',
  'Höhe ändern (ziehen, Doppelklick = Standard)': 'Change height (drag, double-click = default)',
  'Datum des Preisberichts': 'Date of price report', 'Lager (Stück)': 'Stock (pcs)', '{0} seit dem Bericht davor': '{0} since the previous report',
  'festgehalten – erneut klicken zum Lösen': 'pinned – click again to release',
  'Punkt überfahren: Datum und Lagerbestand · Klick: Wert festhalten': 'Hover a point: date and stock · Click: pin value',
  '{0} Berichte, {1} bis {2} · Punkt überfahren oder anklicken für Datum und Bestand': '{0} reports, {1} to {2} · hover or click a point for date and stock',
  'Weitere Quellen Lager': 'Additional sources stock',

  // ------------------------------------------------------------ Meldungen aus dem Rust-Teil
  'Verschlüsselung fehlgeschlagen': 'Encryption failed', 'kicad-cli wurde nicht gefunden (KiCad installieren).': 'kicad-cli was not found (install KiCad).',
  'Footprint-Bibliothek nicht gefunden: {0}': 'Footprint library not found: {0}', 'Git wurde nicht gefunden ({0}). Bitte Git für Windows installieren.': 'Git was not found ({0}). Please install Git for Windows.',
  'Ungültiger Symbolname (keine " : / \\ verwenden).': 'Invalid symbol name (do not use " : / \\).', 'Das Symbol „{0}“ gibt es in {1} schon.': 'The symbol “{0}” already exists in {1}.',
  'Vorlage „{0}“ nicht gefunden.': 'Template “{0}” not found.', 'Der Pfad ist für die Windows-Aufgabenplanung zu lang.': 'The path is too long for the Windows Task Scheduler.',
  'Quellcode-Ordner mit build\\build.cmd nicht gefunden': 'Source folder with build\\build.cmd not found', 'Kein Projekt mit Revisionsordnern (01, 02, …) gefunden.': 'No project with revision folders (01, 02, …) found.',
  'Der Ordner „{0}“ existiert bereits.': 'The folder “{0}” already exists.', 'Der Ordner konnte nicht in den Papierkorb verschoben werden: {0}': 'The folder could not be moved to the Recycle Bin: {0}',
  'kein übergeordneter Ordner': 'no parent folder', 'Pfad nicht gefunden: {0}': 'Path not found: {0}',
  'Dieser Ordner enthält keine Unterordner „symbols“ und „footprints“.': 'This folder does not contain the subfolders “symbols” and “footprints”.',
  'Bitte für den {0} einen vollständigen Pfad angeben, z. B. C:\\Users\\…\\Documents\\KiCad\\…': 'Please enter a full path for the {0}, e.g. C:\\Users\\…\\Documents\\KiCad\\…',
  'Bibliotheks- und Projektordner müssen verschiedene Ordner sein.': 'Library and project folder must be different folders.',
  'Der Ordner {0} ist kein Bibliotheksordner (es fehlen die Unterordner „symbols“ und „footprints“) und ist nicht leer.': 'The folder {0} is not a library folder (the subfolders “symbols” and “footprints” are missing) and is not empty.',
  'Bitte einen vorhandenen Bibliotheksordner oder einen neuen bzw. leeren Ordner wählen.': 'Please choose an existing library folder or a new or empty folder.',
  'Es läuft bereits ein Werkzeug.': 'A tool is already running.', 'Skript nicht gefunden: {0}': 'Script not found: {0}', 'ungültiger Parameter: {0}': 'invalid parameter: {0}',
  // ------------------------------------------------------------ Über das Programm
  'Über KiCad Engineering Desktop': 'About KiCad Engineering Desktop', 'Windows 10/11 · 64 Bit': 'Windows 10/11 · 64-bit',
  'Copyright:': 'Copyright:', 'Lizenz:': 'License:', 'MIT-Lizenz': 'MIT License', 'Quellcode:': 'Source code:',
  'Versionen:': 'Releases:', 'Versionshinweise auf GitHub': 'Release notes on GitHub', 'Technik:': 'Built with:',
  'KiCad ist eine eigenständige Software des KiCad-Projekts. Dieses Programm ist ein unabhängiges Zusatzwerkzeug und steht in keiner Verbindung zum KiCad-Projekt.': 'KiCad is independent software by the KiCad project. This program is an independent add-on tool and is not affiliated with the KiCad project.',
};

I18N.build(I18N_EN);

// sofort beobachten (Standard Englisch), damit schon der erste Aufbau übersetzt erscheint
I18N.start();
