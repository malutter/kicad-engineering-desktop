// Erweiterungen: Einstellungen, Schnellsuche, Preisverlauf, eigenes Lager, Verwendung,
// Bibliothek prüfen, Projekt prüfen mit Kosten, Fertigungspaket, neues Bauteil, Revision, Platinenbild,
// Git-Änderungen, Update-Prüfung, automatische Preisprüfung

// ================================================================== kleine Hilfen
function deNum(s) {
  s = String(s || '').trim();
  if (!s || s === '-') return NaN;
  return parseFloat(s.replace(/[^\d.,-]/g, '').replace(/\./g, '').replace(',', '.'));
}
function deStock(s) { const d = String(s || '').replace(/\D/g, ''); return d ? parseInt(d, 10) : -1; }
function euro(v, d = 2) { return isNaN(v) ? '–' : v.toLocaleString('de-DE', { minimumFractionDigits: d, maximumFractionDigits: d }) + ' €'; }
function partKey(p) { return p.library + ':' + p.symbol; }
function dot(level) { return `<span class="amp amp-${level}"></span>`; }

// Verlaufslinie als SVG (Werte über die Zeit)
function sparkline(points, key, opts = {}) {
  const pts = points.filter(p => !isNaN(p[key]) && p[key] >= 0);
  if (pts.length < 2) return `<div class="muted small">${pts.length ? 'erst ein Messpunkt' : 'keine Daten'}</div>`;
  const W = opts.w || 240, H = opts.h || 54, pad = 4;
  const xs = pts.map(p => p.t), ys = pts.map(p => p[key]);
  const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
  const sx = t => pad + (x1 === x0 ? 0 : (t - x0) / (x1 - x0)) * (W - 2 * pad);
  const sy = v => H - pad - (y1 === y0 ? 0.5 : (v - y0) / (y1 - y0)) * (H - 2 * pad);
  const d = pts.map((p, i) => (i ? 'L' : 'M') + sx(p.t).toFixed(1) + ' ' + sy(p[key]).toFixed(1)).join(' ');
  const last = pts[pts.length - 1];
  return `<svg class="spark" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}"><path d="${d}" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/>`
    + `<circle cx="${sx(last.t).toFixed(1)}" cy="${sy(last[key]).toFixed(1)}" r="3" fill="currentColor"/></svg>`;
}

// ================================================================== Preisverlauf aus den gespeicherten Berichten
const Hist = {
  data: null,
  loading: null,
  async load(force) {
    if (this.data && !force) return this.data;
    if (this.loading) return this.loading;
    this.loading = (async () => {
      const map = {}, times = [];
      try {
        const reps = (await invoke('reports', { lib: App.lib }))
          .filter(r => /^(prices|preise)_\d{4}-\d{2}-\d{2}_\d{4}\.html$/i.test(r.name)).slice(0, 60).reverse();
        for (const r of reps) {
          const m = r.name.match(/(\d{4})-(\d{2})-(\d{2})_(\d{2})(\d{2})/);
          const t = new Date(+m[1], +m[2] - 1, +m[3], +m[4], +m[5]).getTime();
          let html;
          try { html = await invoke('read_text', { path: r.path }); } catch { continue; }
          const doc = new DOMParser().parseFromString(html, 'text/html');
          const ths = [...doc.querySelectorAll('thead th')].map(x => x.textContent.trim());
          const ix = re => ths.findIndex(x => re.test(x));
          const iB = ix(/^Bibliothek$/), iS = ix(/^Symbol$/), iP = ix(/^LCSC (EUR|€|USD)/i), iSt = ix(/^LCSC Lager/i),
            iMP = ix(/^Mouser (EUR|€)/i), iMS = ix(/^Mouser Lager/i);
          if (iS < 0) continue;
          times.push(t);
          doc.querySelectorAll('tbody tr').forEach(tr => {
            const td = [...tr.children].map(x => x.textContent.trim());
            if (!td[iS]) return;
            const key = (iB >= 0 ? td[iB] : '') + ':' + td[iS];
            (map[key] = map[key] || []).push({
              t, price: iP >= 0 ? deNum(td[iP]) : NaN, stock: iSt >= 0 ? deStock(td[iSt]) : -1,
              mprice: iMP >= 0 ? deNum(td[iMP]) : NaN, mstock: iMS >= 0 ? deStock(td[iMS]) : -1,
            });
          });
        }
      } catch (e) { console.warn(e); }
      this.data = map;
      this.times = times;    // Zeitpunkte der gelesenen Preisberichte, älteste zuerst
      this.loading = null;
      return map;
    })();
    return this.loading;
  },
  // Änderungen zwischen den beiden letzten Berichten
  changes() {
    const out = [];
    for (const [key, pts] of Object.entries(this.data || {})) {
      if (pts.length < 2) continue;
      const a = pts[pts.length - 2], b = pts[pts.length - 1];
      const dp = !isNaN(a.price) && !isNaN(b.price) && a.price > 0 ? (b.price - a.price) / a.price : 0;
      const ds = a.stock >= 0 && b.stock >= 0 ? b.stock - a.stock : 0;
      if (Math.abs(dp) >= 0.005 || (a.stock > 0 && Math.abs(ds) / a.stock >= 0.25)) out.push({ key, a, b, dp, ds });
    }
    return out.sort((x, y) => Math.abs(y.dp) - Math.abs(x.dp));
  },
};

// ================================================================== eigenes Lager (%APPDATA%\KiCadEngineeringDesktop\stock.json, LCSC-Nummer -> Stück)
// liegt neben settings.txt; fehlt die Datei, legt lager_path sie an (einmalig mit dem Inhalt der früheren
// Ablagen <Bibliothek>\.misc\app-tauri\lager.json bzw. <Bibliothek>\.misc\lager.json, die unverändert liegen bleiben)
const Lager = {
  data: {},
  path: '',
  file() { return this.path; },
  async load() {
    try { this.path = (await invoke('lager_path')).path; } catch { this.path = ''; }
    try { this.data = this.path ? JSON.parse(await invoke('read_text', { path: this.path })) || {} : {}; } catch { this.data = {}; }
  },
  key(p) { return prop(p, 'LCSC').trim() || partKey(p); },
  get(p) { const v = this.data[this.key(p)]; return v == null ? -1 : +v; },
  async set(p, n) {
    const k = this.key(p);
    if (n == null || n < 0) delete this.data[k]; else this.data[k] = Math.round(n);
    await invoke('write_text', { path: this.file(), text: JSON.stringify(this.data, null, 2) + '\n' });
  },
  async edit(p) {
    const cur = this.get(p);
    const v = await formDialog({
      title: 'Eigener Bestand', text: p.symbol + (prop(p, 'LCSC') ? '  ·  ' + prop(p, 'LCSC') : ''), ok: 'Speichern', kind: 'info',
      fields: [{ id: 'n', label: 'Stück im eigenen Lager (leer = nicht erfasst)', type: 'number', value: cur >= 0 ? String(cur) : '' },
        { id: 'note', type: 'note', label: 'Gespeichert in %APPDATA%\\KiCadEngineeringDesktop\\stock.json (neben settings.txt). „BOM exportieren“ und „Projekt prüfen“ ziehen den Bestand auf Wunsch von der Bestellmenge ab.' }],
      validate: v => v.n === '' || /^\d+$/.test(v.n.trim()) ? null : 'Bitte eine ganze Zahl eingeben.',
    });
    if (!v) return;
    await this.set(p, v.n.trim() === '' ? -1 : parseInt(v.n, 10));
    Parts.render();
    Parts.showDetails(p);
    toast('Eigener Bestand gespeichert');
  },
};

// ================================================================== Verwendung in Projekten
const Usage = {
  map: null,
  loading: null,
  async load(force) {
    if (this.map && !force) return this.map;
    if (this.loading) return this.loading;
    this.loading = invoke('symbol_usage', { root: App.projectsRoot }).then(m => { this.map = m || {}; this.loading = null; return this.map; });
    return this.loading;
  },
  async of(p) { const m = await this.load(); return m[partKey(p)] || []; },
};

// Alternativen bei LCSC und JLCPCB suchen (Wert + Gehäuse)
function altQuery(p) { return [prop(p, 'Value'), prop(p, 'Package')].filter(Boolean).join(' ').trim() || p.symbol; }
function searchAlternatives(p, where) {
  const q = encodeURIComponent(altQuery(p));
  if (where === 'mouser') openPath('https://www.mouser.de/c/?q=' + q);
  else openPath('https://www.lcsc.com/search?q=' + q);
}

// ================================================================== Schnellsuche (Strg+K)
const Palette = {
  open() {
    if ($('.palette')) return;
    const back = h(`<div class="backdrop pal-back"><div class="palette">
      <div class="pal-in">${icon('search')}<input class="pal-q" placeholder="Bauteile, Projekte, Werkzeuge, Berichte, Seiten …" spellcheck="false"></div>
      <div class="pal-list"></div><div class="pal-foot muted small">↑ ↓ wählen · Eingabe öffnen · Esc schließen</div></div></div>`);
    $('#modalLayer').appendChild(back);
    const q = $('.pal-q', back), list = $('.pal-list', back);
    let items = [], sel = 0;
    const close = () => back.remove();
    back.addEventListener('mousedown', e => { if (e.target === back) close(); });
    const projects = invoke('find_projects', { root: App.projectsRoot }).catch(() => []);
    const render = async () => {
      const s = q.value.toLowerCase().trim();
      const words = s.split(/\s+/).filter(Boolean);
      const hit = t => words.every(w => t.toLowerCase().includes(w));
      const res = [];
      const pages = [['overview', 'Übersicht', 'home'], ['tools', 'Werkzeuge', 'wrench'], ['parts', 'Bauteile', 'chip'], ['reports', 'Berichte', 'chart'], ['docs', 'Dokumentation', 'book'], ['settings', 'Einstellungen', 'gear']];
      pages.forEach(([k, t, ic]) => { if (!s || hit(t)) res.push({ ic, t, sub: 'Seite', run: () => App.go(k) }); });
      TOOL_ORDER.forEach(t => { if (!s || hit(t + ' werkzeug')) res.push({ ic: TOOL_ICONS[t], t, sub: 'Werkzeug', run: () => { App.go('tools'); Tools.show(t); } }); });
      if (s) {
        (await projects).forEach(pr => { if (hit(pr.name + ' ' + pr.dir)) res.push({ ic: 'project', t: pr.name, sub: 'Projekt · ' + pr.dir, run: () => { App.go('overview'); Projects.navigateTo(pr.dir); } }); });
        let n = 0;
        for (const p of Parts.all) {
          if (n >= 30) break;
          if (hit(p._search)) { n++; res.push({ ic: 'chip', t: p.symbol, sub: [p.library, prop(p, 'Value'), prop(p, 'MPN'), prop(p, 'LCSC')].filter(Boolean).join(' · '), run: () => Parts.reveal(p) }); }
        }
        (App.reports || []).forEach(r => { if (hit(r.name)) res.push({ ic: 'chart', t: r.name, sub: 'Bericht · ' + fmtDate(r.mtime), run: () => openPath(r.path) }); });
      }
      items = res.slice(0, 60);
      sel = 0;
      list.innerHTML = items.map((it, i) => `<div class="pal-it${i === sel ? ' on' : ''}" data-i="${i}">${icon(it.ic)}<div><div class="pt">${esc(it.t)}</div><div class="ps">${esc(it.sub)}</div></div></div>`).join('')
        || '<div class="empty">nichts gefunden</div>';
      $$('.pal-it', list).forEach(el => { el.onmousemove = () => mark(+el.dataset.i); el.onclick = () => go(+el.dataset.i); });
    };
    const mark = i => { sel = i; $$('.pal-it', list).forEach((el, k) => el.classList.toggle('on', k === i)); const el = $(`.pal-it[data-i="${i}"]`, list); if (el) el.scrollIntoView({ block: 'nearest' }); };
    const go = i => { const it = items[i]; close(); if (it) it.run(); };
    q.addEventListener('input', render);
    q.addEventListener('keydown', e => {
      if (e.key === 'Escape') { e.preventDefault(); close(); }
      else if (e.key === 'ArrowDown') { e.preventDefault(); mark(Math.min(items.length - 1, sel + 1)); }
      else if (e.key === 'ArrowUp') { e.preventDefault(); mark(Math.max(0, sel - 1)); }
      else if (e.key === 'Enter') { e.preventDefault(); go(sel); }
    });
    render();
    q.focus();
  },
};

// ================================================================== Einstellungen
const SettingsPage = {
  async build() {
    const el = $('#page-settings');
    el.innerHTML = '';
    const sec = (title, sub, body) => {
      const c = h(`<div class="card set-card"><div class="card-head"><h2>${esc(title)}</h2><span class="sub">${esc(sub || '')}</span></div><div class="card-body set-body"></div></div>`);
      $('.set-body', c).append(...body);
      el.appendChild(c);
      return c;
    };
    const row = (label, ...ctl) => { const r = h(`<div class="form-row"><label>${esc(label)}</label><div class="ctl"></div></div>`); r.lastElementChild.append(...ctl); return r; };
    const btn = (ic, t, fn, cls) => { const b = h(`<button class="btn${cls ? ' ' + cls : ''}">${icon(ic)}<span>${esc(t)}</span></button>`); b.onclick = fn; return b; };
    const chk = (t, val, fn) => { const c = h(`<label class="check"><input type="checkbox" ${val ? 'checked' : ''}><span>${esc(t)}</span></label>`); c.querySelector('input').onchange = e => fn(e.target.checked); return c; };
    // Pfade: Umbruch nur nach einem „\“, damit ganze Ordnernamen in die nächste Zeile rutschen
    const txt = v => h(`<span class="selectable mono small path-wrap">${esc(v || '–').replace(/\\/g, '\\<wbr>')}</span>`);
    // gleichmäßige Zeile: Beschriftung | Inhalt | Knopf rechts (gleich breit)
    const srow = (label, main, right) => {
      const r = h(`<div class="srow"><label>${esc(label)}</label><div class="s-main"></div><div class="s-right"></div></div>`);
      [].concat(main || []).forEach(x => $('.s-main', r).appendChild(x));
      if (right) $('.s-right', r).appendChild(right);
      return r;
    };

    // Ordner
    const folderCard = sec('Ordner', 'Bibliothek und Projekte', [
      srow('Bibliothek:', txt(App.lib), btn('library', 'Wechseln …', () => App.changeLibRoot())),
      srow('Projekte:', txt(App.projectsRoot), btn('folder', 'Wechseln …', () => App.changeProjRoot())),
    ]);
    folderCard.classList.add('folders');

    // Darstellung
    const th = h(`<div class="seg">${[['Light', 'Hell'], ['Auto', 'Automatisch'], ['Dark', 'Dunkel']].map(([k, t]) => `<button data-k="${k}" class="${App.themeMode === k ? 'on' : ''}">${t}</button>`).join('')}</div>`);
    $$('button', th).forEach(b => b.onclick = () => { App.setTheme(b.dataset.k); $$('button', th).forEach(x => x.classList.toggle('on', x === b)); });
    sec('Darstellung', '', [row('Farben:', th), h('<div class="hint-text">„Automatisch“ übernimmt die Windows-Einstellung (Einstellungen → Personalisierung → Farben → Hell/Dunkel) und wechselt mit ihr.</div>')]);

    // Preise und Lager
    const lm = h(`<input class="field" type="number" min="0" value="${Tools.v.lagerMin}">`);
    lm.onchange = () => { Tools.v.lagerMin = Math.max(0, parseInt(lm.value || '0', 10)); Settings.set('TauriLagerMin', Tools.v.lagerMin); Parts.render(); Overview.render(); };
    const keyBtn = btn('key', 'Mouser-API-Key …', () => Tools.editMouserKey());
    const mouserRow = srow('Mouser:', chk('Mouser-Datensätze bei „Preise prüfen“ abfragen', Tools.v.mouser, v => { Tools.v.mouser = v; Settings.set('UseMouser', v ? '1' : '0'); App.useMouser = v; }), keyBtn);
    mouserRow.classList.add('mouser-row');
    sec('Preise und Lager', 'Grenzwerte, Lieferanten', [
      srow('Kritischer Lagerbestand:', [lm, h('<span class="muted">Stück</span>')]),
      mouserRow,
    ]);

    // automatische Preisprüfung (im Programm)
    const cfg = await AutoPrices.config();
    const day = h(`<select class="field" style="width:150px">${AutoPrices.DAYS.map(([k, t]) => `<option value="${k}">${t}</option>`).join('')}</select>`);
    day.value = cfg.day;
    const time = h(`<input class="field" type="time" style="width:120px" value="${esc(cfg.time)}">`);
    let daily = cfg.daily;
    const freq = h(`<div class="seg"><button data-k="daily">täglich</button><button data-k="weekly">wöchentlich</button></div>`);
    const setFreq = d => {
      daily = d;
      $$('button', freq).forEach(b => b.classList.toggle('on', (b.dataset.k === 'daily') === d));
      day.disabled = d;                 // täglich: Wochentag nur anzeigen
      day.title = d ? 'Bei „täglich“ ohne Bedeutung' : '';
    };
    $$('button', freq).forEach(b => b.onclick = () => setFreq(b.dataset.k === 'daily'));
    setFreq(daily);
    const next = cfg.on ? AutoPrices.nextDue(cfg) : null;
    const state = h(`<span class="pill ${cfg.on ? 'ok' : ''}">${cfg.on ? 'eingeschaltet' : 'aus'}</span>`);
    const nextTxt = h(`<span class="muted small">${next ? 'nächste Prüfung: ' + esc(AutoPrices.fmt(next)) : ''}</span>`);
    const apply = async on => {
      await AutoPrices.save({ on, daily, day: day.value, time: time.value || '07:30' });
      toast(on ? 'Automatische Preisprüfung eingeschaltet' : 'Automatische Preisprüfung ausgeschaltet');
      this.build();
    };
    sec('Preise automatisch prüfen', 'im Programm, wie „Werkzeuge → Preise prüfen“', [
      row('Status:', state, nextTxt),
      row('Häufigkeit:', freq),
      row('Wann:', day, time),
      row('', btn('check', cfg.on ? 'Zeit übernehmen' : 'Einschalten', () => apply(true), 'primary'), btn('x', 'Ausschalten', () => apply(false))),
      h('<div class="hint-text">Ist das Programm zur geplanten Zeit geöffnet, startet die Prüfung von selbst im Reiter Werkzeuge. War es geschlossen, fragt es beim nächsten Start, ob die Preise jetzt aktualisiert werden sollen. Wird das Fenster während der Prüfung geschlossen, wird sie verworfen – in der Bibliothek ändert sich dann nichts.</div>'),
    ]);

    // Version und Updates
    const auto = (await Settings.get('TauriUpdateCheck')) === '1';
    const upd = h('<div class="upd-state"><span class="muted small">wird geprüft …</span></div>');
    const updBtn = h('<div class="upd-btn"></div>');
    // „Nach Updates suchen“: beide Sprachen übereinander, die jeweils andere unsichtbar -> gleiche Breite in DE und EN
    const checkBtn = h(`<button class="btn btn-fit">${icon('refresh')}<span class="lbl-both" data-no-i18n><span lang="de">Nach Updates suchen</span><span lang="en">Check for updates</span></span></button>`);
    checkBtn.onclick = () => this.fillUpdate(upd, updBtn, true);
    // Reihenfolge: Diese Version, Auf GitHub, Updates; darunter ohne Beschriftung die Knöpfe
    // („Update installieren …“ erscheint rechts neben „Nach Updates suchen“, wenn eine neuere Version da ist)
    let verRow, btnRow;
    const verCard = sec('Version', 'Updates', [
      verRow = srow('Diese Version:', h(`<span class="pill info">${esc(App.version)}</span>`)),
      srow('Auf GitHub:', upd),
      srow('Updates:', chk('beim Start auf GitHub nach einer neueren Version suchen', auto, v => Settings.set('TauriUpdateCheck', v ? '1' : '0'))),
      btnRow = srow('', [checkBtn, updBtn]),
      h('<div class="hint-text upd-hint">„Nach Updates suchen“ fragt das neueste Release auf GitHub ab. Ist eine neuere Version da, lädt „Update installieren …“ das Setup und startet es; es schließt das Programm, aktualisiert es im selben Ordner und startet es danach wieder.</div>'),
    ]);
    verCard.classList.add('folders');
    btnRow.classList.add('upd-row');
    this.fillUpdate(upd, updBtn, false);
  },

  // Stand auf GitHub anzeigen; ist eine neuere Version da, Knopf „Update installieren“
  async fillUpdate(el, slot, manual) {
    el.innerHTML = '<span class="muted small">wird geprüft …</span>';
    slot.innerHTML = '';
    try {
      const r = await Updates.info(manual);
      if (r.newer) {
        el.innerHTML = `<span class="pill warn">Version ${esc(r.remote_version)} verfügbar</span>`;
        const b = h(`<button class="btn primary">${icon('download')}Update installieren …</button>`);
        b.onclick = () => installUpdate(r);
        slot.appendChild(b);
      } else {
        el.innerHTML = `<span class="pill ok">aktuell</span><span class="muted small">${r.remote_version ? 'Neueste Version: ' + esc(r.remote_version) : 'keine Version auf GitHub gefunden'}</span>`;
      }
    } catch (e) {
      el.innerHTML = `<span class="muted small">Prüfung nicht möglich: ${esc(String(e)).slice(0, 160)}</span>`;
      if (manual) msg.warn('Die Update-Prüfung ist fehlgeschlagen:\n' + e);
    }
  },
};

// ================================================================== Neu bauen / Update installieren
// Bau im laufenden Programm (Ausgabe unter Werkzeuge); danach Neustart anbieten.
// Klappt das nicht, Ausweichweg: Programm schließen und in einem eigenen Fenster bauen.
async function buildInApp(noAsk) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (!noAsk && !await msg.ask('Das Programm wird jetzt mit build\\build.cmd neu gebaut. Es bleibt dabei geöffnet; die Ausgabe erscheint unter Werkzeuge. Danach kann die neue Version gestartet werden.\n\nFortfahren?', { yes: 'Neu bauen' })) return;
  const code = await Tools.runWait('Programm neu bauen', 'Build.ps1', [['-LibraryRoot', App.lib]]);
  if (code === 0) {
    const r = await dialog({
      kind: 'success', title: 'Neue Version gebaut',
      text: 'Die neue Version ist fertig. Sie wird beim nächsten Start benutzt.\n\nJetzt neu starten?',
      buttons: [{ label: 'Jetzt neu starten', value: true, primary: true }, { label: 'Später', value: false }],
    });
    if (r) restartApp();
  } else if (code !== -2) {
    const r = await dialog({
      kind: 'warning', title: 'Bauen im laufenden Programm fehlgeschlagen',
      text: 'Die Meldungen stehen unter Werkzeuge.\n\nAlternativ das Programm schließen und in einem eigenen Fenster bauen lassen (danach startet die neue Version von selbst)?',
      buttons: [{ label: 'Schließen und im eigenen Fenster bauen', value: true }, { label: 'Abbrechen', value: false, primary: true }],
    });
    if (r) rebuild(true);
  }
}

// neue Version starten (wartet, bis diese Instanz beendet ist: nur eine Instanz erlaubt) und diese beenden
async function restartApp() {
  try { await invoke('restart_app'); } catch (e) { msg.warn('Die neue Version konnte nicht gestartet werden:\n' + e); }
}

// Update: Setup des neuesten Releases von GitHub laden und starten; das Setup schließt das Programm,
// aktualisiert im selben Ordner und startet die neue Version, wenn es geschlossen wird
async function installUpdate(r) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (!r.asset) { openPath(r.url); return; }
  if (!await msg.ask(`Version ${r.remote_version} installieren?\n\nDas Setup wird von GitHub geladen und gestartet. Es schließt das Programm und aktualisiert es im selben Ordner.`, { yes: 'Installieren' })) return;
  status('Setup wird geladen …');
  try { await invoke('install_release', { url: r.asset, name: r.name, repo: await Updates.repo() }); status('Setup gestartet'); }
  catch (e) { msg.warn('Das Setup konnte nicht geladen werden:\n' + e); }
}

// Programm schließen, build.cmd in einem eigenen Fenster bauen lassen und die neue Version starten
async function rebuild(noAsk) {
  if (Tools.running) { msg.info('Es läuft gerade: ' + Tools.runTitle + '. Bitte warten, bis es fertig ist.'); return; }
  if (!noAsk && !await msg.ask('Das Programm wird jetzt geschlossen und neu gebaut (Fenster „KiCad Engineering Desktop bauen“). Nach einem erfolgreichen Bau startet die neue Version von selbst.\n\nFortfahren?', { yes: 'Neu bauen' })) return;
  try { await invoke('start_build', { restart: true }); }
  catch (e) { msg.warn('build.cmd konnte nicht gestartet werden:\n' + e); }
}

// ================================================================== Preise automatisch prüfen (im Programm)
const AutoPrices = {
  DAYS: [['MON', 'Montag'], ['TUE', 'Dienstag'], ['WED', 'Mittwoch'], ['THU', 'Donnerstag'], ['FRI', 'Freitag'], ['SAT', 'Samstag'], ['SUN', 'Sonntag']],
  timer: null,
  asking: false,
  async config() {
    const g = async (k, d) => { const v = await Settings.get(k); return v == null || v === '' ? d : v; };
    return {
      on: (await g('TauriAutoOn', '0')) === '1',
      daily: (await g('TauriAutoFreq', 'weekly')) === 'daily',
      day: await g('TauriAutoDay', 'MON'),
      time: await g('TauriAutoTime', '07:30'),
      handled: +(await g('TauriAutoHandled', '0')) || 0,     // letzter geplanter Zeitpunkt, der erledigt/abgelehnt ist
    };
  },
  async save(c) {
    await Settings.set('TauriAutoOn', c.on ? '1' : '0');
    await Settings.set('TauriAutoFreq', c.daily ? 'daily' : 'weekly');
    await Settings.set('TauriAutoDay', c.day);
    await Settings.set('TauriAutoTime', c.time);
    // ab jetzt zählen (vergangene Termine nicht nachholen)
    if (c.on) await Settings.set('TauriAutoHandled', String(this.lastDue({ ...c }, Date.now()) || Date.now()));
    // frühere Windows-Aufgabe entfernen
    invoke('schedule_prices', { enable: false, day: 'MON', time: '07:30', lib: App.lib, daily: false }).catch(() => {});
  },
  // letzter geplanter Zeitpunkt <= now
  lastDue(c, now) {
    const [hh, mm] = String(c.time || '07:30').split(':').map(x => +x || 0);
    const d = new Date(now);
    d.setHours(hh, mm, 0, 0);
    if (c.daily) { if (d.getTime() > now) d.setDate(d.getDate() - 1); return d.getTime(); }
    const want = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'].indexOf(c.day);
    let back = (d.getDay() - (want < 0 ? 1 : want) + 7) % 7;
    d.setDate(d.getDate() - back);
    if (d.getTime() > now) d.setDate(d.getDate() - 7);
    return d.getTime();
  },
  nextDue(c) {
    const last = this.lastDue(c, Date.now());
    const d = new Date(last);
    d.setDate(d.getDate() + (c.daily ? 1 : 7));
    return d.getTime();
  },
  fmt(t) {
    const d = new Date(t);
    return ['So', 'Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa'][d.getDay()] + ', ' + fmtDate(t) + ' Uhr';
  },
  // letzte Preisprüfung (neuester Bericht) – eine manuelle Prüfung zählt auch
  lastRun() { return (App.ov && App.ov.last_report && App.ov.last_report.mtime) || 0; },
  async start() {
    // früher lief die Prüfung über die Windows-Aufgabenplanung: Aufgabe entfernen, Einstellung übernehmen
    if (await invoke('schedule_exists').catch(() => false)) {
      await invoke('schedule_prices', { enable: false, day: 'MON', time: '07:30', lib: App.lib, daily: false }).catch(() => {});
      if ((await Settings.get('TauriAutoOn')) == null || (await Settings.get('TauriAutoOn')) === '') {
        const c = await this.config();
        await this.save({ ...c, on: true });
      }
    }
    await this.check(true);
    clearInterval(this.timer);
    this.timer = setInterval(() => this.check(false), 30000);
  },
  async check(atStart) {
    if (this.asking || !App.lib) return;
    const c = await this.config();
    if (!c.on) return;
    const due = this.lastDue(c, Date.now());
    if (due <= c.handled || this.lastRun() >= due) return;
    if (Tools.running) return;                // später noch einmal
    if (!atStart) {
      // Programm ist offen: Prüfung zur geplanten Zeit selbst starten
      await Settings.set('TauriAutoHandled', String(due));
      toast('Automatische Preisprüfung startet');
      Tools.autoPrices();
      return;
    }
    // Programm war zur geplanten Zeit geschlossen: nachfragen
    this.asking = true;
    const r = await dialog({
      kind: 'question', title: 'Preise aktualisieren?',
      text: `Für ${this.fmt(due)} war die automatische Preisprüfung geplant – das Programm war da nicht geöffnet.\n\nSollen die Preise und Lagerbestände jetzt aktualisiert werden? (läuft unter Werkzeuge, wie „Preise prüfen“)`,
      buttons: [{ label: 'Jetzt aktualisieren', value: true, primary: true }, { label: 'Nicht jetzt', value: false }],
    });
    this.asking = false;
    await Settings.set('TauriAutoHandled', String(due));
    if (r) Tools.autoPrices();
  },
};

// ================================================================== Updates über GitHub
const Updates = {
  DEFAULT_REPO: 'https://github.com/malutter/kicad-engineering-desktop',
  async repo() { return ((await Settings.get('UpdateRepo')) || '').trim() || this.DEFAULT_REPO; },
  cmp(a, b) {
    const x = String(a || '0').split('.').map(Number), y = String(b || '0').split('.').map(Number);
    for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) - (y[i] || 0); }
    return 0;
  },
  // force = false: Ergebnis der letzten Abfrage wiederverwenden (10 min), damit das Neuaufbauen der
  // Einstellungsseite (z. B. nach „Einschalten“) nicht jedes Mal GitHub abfragt
  async info(force) {
    if (!force && this.cache && Date.now() - this.cache.t < 600000) return this.cache.r;
    // die Verbindung zu GitHub bricht gelegentlich ab („connection was reset“): bis zu dreimal versuchen
    // neuestes Release auf GitHub (Tag v<Version>, Setup-.exe als Download)
    let r, err;
    for (let i = 0; i < 3; i++) {
      try { r = JSON.parse(await invoke('latest_release', { repo: await this.repo() })); err = null; break; }
      catch (e) { err = e; await new Promise(ok => setTimeout(ok, 1500 * (i + 1))); }
    }
    if (err) throw err;
    r.remote_version = String(r.tag || '').replace(/^v/i, '') || null;
    r.newer = !!r.remote_version && this.cmp(r.remote_version, App.version) > 0;
    this.cache = { t: Date.now(), r };
    return r;
  },
  async check(manual) {
    if (manual) status('Suche nach Updates …');
    try {
      const r = await this.info(manual);
      if (r.newer) {
        const go = await dialog({
          kind: 'info', title: 'Neue Version verfügbar', wide: true,
          html: `Auf GitHub liegt Version <b>${esc(r.remote_version)}</b> (diese: ${esc(App.version)}).<div class="muted" style="margin-top:8px">„Update installieren“ lädt das Setup und startet es; es aktualisiert das Programm im selben Ordner. Auch später möglich unter Einstellungen → Version.</div>`,
          buttons: [{ label: 'Update installieren …', value: 'go', primary: true }, { label: 'Später', value: 'later' }],
        });
        if (go === 'go') installUpdate(r);
      } else if (manual) {
        msg.info(`Kein Update: Version ${App.version} ist aktuell.`);
      }
      status('Update-Prüfung: ' + (r.remote_version || 'keine Version auf GitHub gefunden'));
    } catch (e) {
      if (manual) msg.warn('Die Update-Prüfung ist fehlgeschlagen:\n' + e);
    }
  },
};

// ================================================================== Bibliothek prüfen (läuft in der App)
async function lintLibrary(log) {
  const lib = App.lib;
  log('Cyan', 'Bibliothek: ' + lib + '\n\n');
  const files = await invoke('library_files', { lib });
  const usage = await Usage.load(true).catch(() => ({}));
  const fps = new Set(files.footprints.map(x => x.toLowerCase()));
  const models = new Set(files.models.map(x => x.toLowerCase()));
  const sheets = new Set(files.datasheets.map(x => x.toLowerCase()));
  const libPath = v => String(v || '').replace('${KICAD_LIBRARY}/', '').replace(/\\/g, '/').toLowerCase();
  const issues = { err: [], warn: [], info: [] };
  const add = (lvl, p, t) => issues[lvl].push((p ? partKey(p) + ': ' : '') + t);
  const seenL = {};
  const usedFp = new Set();
  for (const p of Parts.all) {
    for (const f of ['Value', 'Manufacturer', 'MPN', 'LCSC', 'Package', 'Description']) if (!prop(p, f).trim()) add(f === 'LCSC' || f === 'MPN' ? 'err' : 'warn', p, 'Feld „' + f + '“ fehlt');
    const fp = prop(p, 'Footprint').trim();
    if (!fp) add('err', p, 'kein Footprint');
    else if (!fps.has(fp.toLowerCase())) add('err', p, 'Footprint nicht in der Bibliothek: ' + fp);
    else {
      usedFp.add(fp.toLowerCase());
      const ms = files.fp_models[files.footprints.find(x => x.toLowerCase() === fp.toLowerCase())] || [];
      if (!ms.length) add('warn', p, 'Footprint ohne 3D-Modell: ' + fp);
      ms.forEach(m => { if (m.includes('${KICAD_LIBRARY}') && !models.has(libPath(m))) add('err', p, '3D-Modell fehlt: ' + m.replace('${KICAD_LIBRARY}/', '')); });
    }
    const ds = prop(p, 'Datasheet').trim();
    if (!ds || ds === '~') add('warn', p, 'kein Datenblatt eingetragen');
    else if (ds.includes('${KICAD_LIBRARY}') && !sheets.has(libPath(ds))) add('err', p, 'Datenblatt-Datei fehlt: ' + ds.replace('${KICAD_LIBRARY}/', '') + ' (→ „Bibliothek laden“)');
    const l = prop(p, 'LCSC').trim();
    if (l) { (seenL[l] = seenL[l] || []).push(partKey(p)); if (isNaN(p._price)) add('warn', p, 'kein LCSC-Preis (→ „Preise prüfen“)'); }
    if (p._stock >= 0 && p._stock < Parts.lagerMin() && !(p._mstock >= Parts.lagerMin())) add('warn', p, 'knapp am Lager: ' + nf0.format(p._stock) + ' Stück bei LCSC');
    if (usage && !usage[partKey(p)]) add('info', p, 'in keinem Projekt verwendet');
  }
  Object.entries(seenL).forEach(([l, ks]) => { if (ks.length > 1) add('warn', null, 'LCSC-Nummer ' + l + ' mehrfach: ' + ks.join(', ')); });
  files.footprints.forEach(f => { if (!usedFp.has(f.toLowerCase())) add('info', null, 'Footprint von keinem Symbol benutzt: ' + f); });

  const show = (lvl, color, title) => {
    log(color, `${title}: ${issues[lvl].length}\n`);
    issues[lvl].slice(0, lvl === 'info' ? 60 : 400).forEach(x => log(lvl === 'info' ? 'DarkGray' : color, '   ' + x + '\n'));
    if (issues[lvl].length > (lvl === 'info' ? 60 : 400)) log('DarkGray', '   …\n');
    log('', '\n');
  };
  show('err', 'Red', 'Fehler');
  show('warn', 'Yellow', 'Hinweise');
  show('info', 'Gray', 'Information');
  const verdict = issues.err.length ? 'error' : issues.warn.length ? 'warn' : 'ok';
  return {
    kind: verdict === 'error' ? 'warning' : 'success',
    lines: [['Bauteile geprüft', String(Parts.all.length)], ['Footprints', String(files.footprints.length)], ['Fehler', String(issues.err.length)], ['Hinweise', String(issues.warn.length)], ['Information', String(issues.info.length)]],
    note: issues.err.length ? 'Die Details stehen im Protokoll.' : '',
  };
}

// ================================================================== Projekt prüfen: Ampel und Kosten
function evaluateCheck(j, opts) {
  const rows = [];
  const lvl = (bad, warn) => bad ? 'red' : warn ? 'yellow' : 'green';
  if (j.erc.ran) rows.push([lvl(j.erc.errors, j.erc.warnings), 'Schaltplan (ERC)', `${j.erc.errors} Fehler, ${j.erc.warnings} Warnungen`]);
  else rows.push(['grey', 'Schaltplan (ERC)', 'nicht geprüft']);
  if (j.drc.ran) {
    rows.push([lvl(j.drc.errors || j.drc.unconnected, j.drc.warnings), 'Leiterplatte (DRC)', `${j.drc.errors} Fehler, ${j.drc.warnings} Warnungen, ${j.drc.unconnected} nicht verbunden`]);
    rows.push([lvl(0, j.drc.parity), 'Abgleich Schaltplan ↔ Layout', j.drc.parity ? j.drc.parity + ' Abweichungen' : 'stimmt überein']);
  } else rows.push(['grey', 'Leiterplatte (DRC)', j.pcb ? 'nicht geprüft' : 'noch keine Leiterplatte']);
  const byL = {};
  Parts.all.forEach(p => { const l = prop(p, 'LCSC').trim(); if (l) byL[l] = p; });
  const n = opts.platinen;
  let noL = 0, noPrice = 0, short = [], total = 0, ownUsed = 0;
  const lines = (j.bom || []).map(b => {
    const p = byL[b.lcsc];
    const need = b.qty * n;
    const own = opts.useOwn && p ? Math.max(0, Lager.get(p)) : 0;
    const order = Math.max(0, need - own);
    if (own) ownUsed++;
    const price = p ? p._price : NaN;
    const stock = p ? Math.max(p._stock, p._mstock) : -1;
    if (!b.lcsc) noL++;
    else if (isNaN(price)) noPrice++;
    if (order > 0 && stock >= 0 && stock < order) short.push(`${b.ref} (${b.lcsc}): braucht ${order}, Lager ${nf0.format(stock)}`);
    const sum = isNaN(price) ? NaN : price * order;
    if (!isNaN(sum)) total += sum;
    return { b, need, own, order, price, sum };
  });
  rows.push([lvl(noL, 0), 'LCSC-Nummern', noL ? noL + ' Positionen ohne LCSC-Nummer' : 'alle Positionen haben eine']);
  rows.push([lvl(0, noPrice), 'Preise', noPrice ? noPrice + ' Positionen ohne Preis in der Bibliothek' : 'für alle vorhanden']);
  rows.push([lvl(short.length, 0), `Lager für ${n} Platine${n === 1 ? '' : 'n'}`, short.length ? short.length + ' Positionen reichen nicht' : 'reicht bei allen Positionen' + (ownUsed ? ` (eigenes Lager bei ${ownUsed} berücksichtigt)` : '')]);
  rows.push([j.gerber.exists && !j.gerber.outdated ? 'green' : 'yellow', 'Gerber-Daten', !j.gerber.exists ? 'noch nicht erzeugt' : j.gerber.outdated ? 'älter als die Leiterplatte – neu erzeugen' : 'aktuell']);
  // Bauteilstatus: aus der Prüfung (Bibliothek + Schaltplan), bei älteren Ergebnissen aus der Stückliste
  let st = Array.isArray(j.status) ? j.status.map(x => ({ ref: x.ref, status: lcNorm(x.status) })) : null;
  if (!st) {
    st = [];
    (j.bom || []).forEach(b => { const p = byL[b.lcsc]; const s = p && lcNorm(prop(p, 'Lifecycle')); if (s && s !== 'Mass Production') String(b.ref).split(/,\s*/).forEach(r => st.push({ ref: r, status: s })); });
  }
  st = st.filter(x => x.status && x.status !== 'Mass Production');
  if (st.length) {
    const parts = ['Gesperrt', 'EOL', 'NRND'].map(k => { const r = st.filter(x => x.status === k).map(x => x.ref); return r.length ? `${r.length} ${k} (${r.slice(0, 8).join(', ')}${r.length > 8 ? ', …' : ''})` : ''; }).filter(Boolean);
    rows.push([st.some(x => x.status !== 'NRND') ? 'red' : 'yellow', 'Bauteilstatus', parts.join(' · ')]);
  } else rows.push(['green', 'Bauteilstatus', 'keine Bauteile mit EOL, NRND oder Gesperrt']);
  const worst = rows.some(r => r[0] === 'red') ? 'red' : rows.some(r => r[0] === 'yellow') ? 'yellow' : 'green';
  const pcb = opts.pcbCost || 0, asm = opts.asmCost || 0;
  const all = total + pcb + asm;
  const html = `<div class="ampel-head">${dot(worst)}<b>${worst === 'green' ? 'Bereit für die Fertigung' : worst === 'yellow' ? 'Fertigung möglich – Hinweise beachten' : 'Noch nicht fertigungsbereit'}</b></div>
    <div class="ampel">${rows.map(r => `<div class="ar">${dot(r[0])}<span class="k">${esc(r[1])}</span><span class="v">${esc(r[2])}</span></div>`).join('')}</div>
    <div class="cost"><div class="ch">Kosten für ${n} Platine${n === 1 ? '' : 'n'}</div>
      <div class="cr"><span>Bauteile (Preise laut Bibliothek)</span><b>${euro(total)}</b></div>
      ${pcb ? `<div class="cr"><span>Leiterplatten</span><b>${euro(pcb)}</b></div>` : ''}${asm ? `<div class="cr"><span>Bestückung / Sonstiges</span><b>${euro(asm)}</b></div>` : ''}
      <div class="cr sum"><span>Gesamt</span><b>${euro(all)}</b></div><div class="cr"><span>pro Platine</span><b>${euro(all / n)}</b></div>
      ${noPrice ? `<div class="muted small">${noPrice} Positionen ohne Preis sind nicht enthalten.</div>` : ''}</div>`;
  return { worst, rows, lines, short, total, all, html };
}

// ================================================================== Projektaktionen: Revision, Platinenbild
// Bild (SVG/PNG) in einem Rahmen zoomen: Mausrad = zoomen um den Mauszeiger, ziehen = verschieben,
// Doppelklick = wieder einpassen. Die Größe wird über width/height gesetzt, damit SVGs scharf bleiben.
function makeZoomable(box, img) {
  box.classList.add('zoombox');
  box.title = 'Mausrad: zoomen · Ziehen: verschieben · Doppelklick: einpassen';
  let s = 1, x = 0, y = 0, base = null;
  const apply = () => {
    if (!base) return;
    img.style.width = base.w * s + 'px';
    img.style.height = base.h * s + 'px';
    img.style.left = x + 'px';
    img.style.top = y + 'px';
    box.classList.toggle('zoomed', s > 1.001);
  };
  const fit = () => {
    const bw = box.clientWidth, bh = box.clientHeight;
    if (!bw || !bh) return;
    const iw = img.naturalWidth || bw, ih = img.naturalHeight || bh;
    const r = Math.min((bw - 8) / iw, (bh - 8) / ih);
    base = { w: iw * r, h: ih * r };
    s = 1; x = (bw - base.w) / 2; y = (bh - base.h) / 2;
    apply();
  };
  box.addEventListener('wheel', e => {
    if (!base) return;
    e.preventDefault();
    const r = box.getBoundingClientRect();
    const mx = e.clientX - r.left, my = e.clientY - r.top;
    const ns = Math.min(40, Math.max(1, s * (e.deltaY < 0 ? 1.25 : 0.8)));
    if (ns === 1) { fit(); return; }
    const k = ns / s;
    x = mx - (mx - x) * k; y = my - (my - y) * k; s = ns;
    apply();
  }, { passive: false });
  box.addEventListener('mousedown', e => {
    if (e.button !== 0 || !base) return;
    e.preventDefault();
    const x0 = e.clientX - x, y0 = e.clientY - y;
    box.classList.add('dragging');
    const mv = ev => { x = ev.clientX - x0; y = ev.clientY - y0; apply(); };
    const up = () => { box.classList.remove('dragging'); document.removeEventListener('mousemove', mv); document.removeEventListener('mouseup', up); };
    document.addEventListener('mousemove', mv);
    document.addEventListener('mouseup', up);
  });
  box.addEventListener('dblclick', fit);
  // Rahmen ändert die Größe (z. B. Detailbereich breiter gezogen): nicht gezoomt -> neu einpassen
  if (window.ResizeObserver) new ResizeObserver(() => { if (s <= 1.001) fit(); }).observe(box);
  if (img.complete && img.naturalWidth) requestAnimationFrame(fit); else img.addEventListener('load', fit, { once: true });
  return { fit };
}

async function showBoard(pcbPath) {
  const box = h(`<div class="board-view"><div class="board-tabs"><button class="btn on" data-s="top" data-no-i18n>Top</button><button class="btn" data-s="bottom" data-no-i18n>Bottom</button><span class="muted small" style="margin-left:auto;align-self:center">Mausrad: zoomen · ziehen: verschieben · Doppelklick: einpassen</span></div><div class="board-img"><div class="muted">Bild wird berechnet …</div></div></div>`);
  const load = async side => {
    $$('.board-tabs .btn', box).forEach(b => b.classList.toggle('on', b.dataset.s === side));
    $('.board-img', box).innerHTML = '<div class="muted">Bild wird berechnet …</div>';
    try {
      const url = await invoke('render_board', { pcb: pcbPath, side });
      $('.board-img', box).innerHTML = `<img src="${url}" alt="" draggable="false">`;
      makeZoomable($('.board-img', box), $('.board-img img', box));
    }
    catch (e) { $('.board-img', box).innerHTML = `<div class="warn-text">${esc(String(e))}</div>`; }
  };
  $$('.board-tabs .btn', box).forEach(b => b.onclick = () => load(b.dataset.s));
  load('top');
  dialog({ kind: 'info', title: 'Platinenbild – ' + P.stem(pcbPath), html: '', extra: box, wide: true });
}

// ================================================================== Git-Änderungen ansehen und auswählen
async function gitChangesDialog() {
  let ch;
  try { ch = await invoke('git_changes', { lib: App.lib }); } catch (e) { msg.warn(String(e)); return; }
  if (!ch.length) { msg.info('Keine Änderungen – alles ist auf dem Stand des letzten Commits.'); return; }
  const kind = s => s.includes('?') ? ['neu', 'ok'] : s.includes('D') ? ['gelöscht', 'warn'] : s.includes('A') ? ['neu', 'ok'] : s.includes('R') ? ['umbenannt', 'info'] : ['geändert', 'info'];
  const box = h(`<div class="git-box"><div class="row" style="margin-bottom:8px"><label class="check"><input type="checkbox" class="all" checked><span>alle auswählen</span></label><span class="muted small" style="margin-left:auto">${ch.length} Dateien</span></div><div class="git-list"></div></div>`);
  const list = $('.git-list', box);
  list.innerHTML = ch.map((c, i) => {
    const [t, cls] = kind(c.status);
    return `<div class="git-it"><label class="check"><input type="checkbox" data-i="${i}" checked><span class="mono small">${esc(c.path)}</span></label><span class="pill ${cls}">${t}</span>${/\.kicad_sym$/i.test(c.path) && !c.status.includes('?') ? `<button class="btn ghost small-btn" data-d="${i}">${icon('search')}Details</button>` : ''}<div class="git-diff" data-o="${i}" hidden></div></div>`;
  }).join('');
  $('.all', box).onchange = e => $$('input[data-i]', list).forEach(c => { c.checked = e.target.checked; });
  $$('button[data-d]', list).forEach(b => b.onclick = async () => {
    const i = +b.dataset.d, out = $(`.git-diff[data-o="${i}"]`, list);
    if (!out.hidden) { out.hidden = true; return; }
    out.hidden = false;
    out.innerHTML = '<span class="muted">wird verglichen …</span>';
    try {
      const d = await invoke('git_symbol_diff', { lib: App.lib, path: ch[i].path });
      const parts = [];
      d.added.forEach(s => parts.push(`<div class="ok-text">+ ${esc(s)}</div>`));
      d.removed.forEach(s => parts.push(`<div class="warn-text">− ${esc(s)}</div>`));
      d.changed.forEach(c => parts.push(`<div><b>${esc(c.symbol)}</b>${c.fields.slice(0, 12).map(([k, a, b2]) => `<div class="gd-f"><span>${esc(k)}</span><span class="warn-text">${esc(a || '–')}</span>→<span class="ok-text">${esc(b2 || '–')}</span></div>`).join('')}</div>`));
      out.innerHTML = parts.join('') || '<span class="muted">nur Formatierung geändert</span>';
    } catch (e) { out.textContent = String(e); }
  });
  const msgIn = h(`<textarea class="field" rows="2" placeholder="Commit-Nachricht (leer = „Bibliothek aktualisiert (Datum Uhrzeit)“)" style="width:100%;margin-top:10px"></textarea>`);
  msgIn.value = Tools.v.commit || '';
  box.appendChild(msgIn);
  const r = await dialog({ kind: 'info', title: 'Änderungen in der Bibliothek', wide: true, html: 'Ausgewählte Dateien werden committet und auf GitHub hochgeladen.', extra: box,
    buttons: [{ label: 'Ausgewählte hochladen', value: 'up', primary: true }, { label: 'Abbrechen', value: 'no' }] });
  if (r !== 'up') return;
  const files = $$('input[data-i]', list).filter(c => c.checked).map(c => ch[+c.dataset.i].path);
  if (!files.length) { msg.info('Keine Datei ausgewählt.'); return; }
  Tools.v.commit = msgIn.value;
  Tools.runGit('Hochladen', files);
}

// ================================================================== Ersteinrichtung (erster Start)
// Pflichtfenster: Bibliotheks- und Projektordner festlegen. Lässt sich nur mit gültigen Pfaden schließen;
// fehlende Ordner legt das Programm an.
const FirstRun = {
  async needed() { return (await Settings.get('FirstRunDone')) !== '1'; },

  show(info) {
    const docs = (App.paths && App.paths.documents) || '';
    const libDef = info.library_root || (docs ? P.join(docs, 'KiCad', 'LIBRARY') : '');
    const prjDef = info.projects_root || (docs ? P.join(docs, 'KiCad', 'Projekte') : '');
    return new Promise(resolve => {
      const back = h(`<div class="backdrop"><div class="dialog wide" role="dialog">
        <div class="d-body"><div class="d-icon info">${icon('folderOpen')}</div>
        <div style="flex:1;min-width:0"><div class="d-title">Willkommen bei KiCad Engineering Desktop</div>
        <div class="d-text">Bitte lege fest, wo deine Bauteilbibliothek und deine KiCad-Projekte liegen.
        Ordner, die es noch nicht gibt, werden angelegt.</div>
        <div class="fr-row"><label>Bibliotheksordner <span class="muted small">(mit „symbols“ und „footprints“)</span></label>
          <div class="fr-ctl"><input class="field" id="frLib" spellcheck="false"><button class="btn" id="frLibB">${icon('folderOpen')}<span class="lbl">Durchsuchen …</span></button></div></div>
        <div class="fr-row"><label>Projektordner</label>
          <div class="fr-ctl"><input class="field" id="frPrj" spellcheck="false"><button class="btn" id="frPrjB">${icon('folderOpen')}<span class="lbl">Durchsuchen …</span></button></div></div>
        <div class="fr-err" id="frErr"></div>
        </div></div>
        <div class="d-buttons"><button class="btn primary" id="frOk">Übernehmen</button></div></div></div>`);
      const q = s => back.querySelector(s);
      const lib = q('#frLib'), prj = q('#frPrj'), ok = q('#frOk'), err = q('#frErr');
      lib.value = libDef; prj.value = prjDef;
      const abs = v => /^[A-Za-z]:\\/.test(v.trim()) || /^\\\\[^\\]+\\[^\\]+/.test(v.trim());
      const check = () => { ok.disabled = !(abs(lib.value) && abs(prj.value)); };
      lib.oninput = prj.oninput = () => { err.textContent = ''; check(); };
      q('#frLibB').onclick = async () => { const d = await pickDialog('pick_folder', { title: 'Bibliotheksordner wählen', start: lib.value }); if (d) { lib.value = d; err.textContent = ''; check(); } };
      q('#frPrjB').onclick = async () => { const d = await pickDialog('pick_folder', { title: 'Projektordner wählen', start: prj.value }); if (d) { prj.value = d; err.textContent = ''; check(); } };
      // kein Schließen mit Escape: das Fenster lässt sich nur mit gültigen Pfaden beenden
      const onKey = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); } };
      document.addEventListener('keydown', onKey, true);
      ok.onclick = async () => {
        ok.disabled = true;
        try {
          const r = await invoke('first_run_setup', { lib: lib.value.trim(), projects: prj.value.trim() });
          document.removeEventListener('keydown', onKey, true);
          back.remove();
          resolve(r);
        } catch (e) { err.textContent = String(e); check(); }
      };
      check();
      $('#modalLayer').appendChild(back);
      lib.focus();
    });
  },

  // Fenster so groß machen, dass die Seite ohne Scrollbalken passt (nur beim ersten Start)
  async fit() {
    await new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)));
    let dw = 0, dh = 0;
    for (const el of [document.querySelector('.page.active'), document.documentElement, document.querySelector('#app')]) {
      if (!el) continue;
      dw = Math.max(dw, el.scrollWidth - el.clientWidth);
      dh = Math.max(dh, el.scrollHeight - el.clientHeight);
    }
    if (dw > 0 || dh > 0) await invoke('fit_window', { dw, dh }).catch(() => {});
  },
};
