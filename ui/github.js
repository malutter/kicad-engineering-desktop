// Library über GitHub laden und hochladen: Karte in den Einstellungen, Fenster und das automatische Hochladen.
// Die Arbeit macht src-tauri/src/libsync.rs. Einstellungen: GitHubLibUrl (Quelle zum Laden), GitHubUploadRepo (Ziel),
// GitHubAutoUpload, dazu GitHubUser, GitHubAuth, GitHubToken (verschlüsselt) und GitHubSync vom Rust-Teil.
const GitHubLib = {
  AUTO_DELAY: 60000,     // so lange muss die Library unverändert sein, bevor sie von selbst hochgeladen wird
  AUTO_MAX_DELETE: 20,   // mehr gelöschte Dateien lädt das Programm nie ohne Rückfrage hoch
  account: null,
  repos: null,
  win: null,
  auto: false,
  timer: null,
  busy: false,           // Laden, Hochladen oder Anmelden läuft
  warned: '',

  cancelled(e) { return String(e) === 'CANCELLED'; },

  async init() {
    this.auto = (await Settings.get('GitHubAutoUpload')) === '1';
    this.touch();
  },

  // ------------------------------------------------------------ Einstellungen
  async settings(ui) {
    const { srow, wide, say, group, btn, chk } = ui;
    const url = ((await Settings.get('GitHubLibUrl')) || '').trim();
    const target = ((await Settings.get('GitHubUploadRepo')) || '').trim();
    this.auto = (await Settings.get('GitHubAutoUpload')) === '1';
    const acc = this.account = await invoke('github_account').catch(() => ({ user: '', method: '', git: false }));

    const src = h(`<input class="field gh-url" id="ghUrl" value="${esc(url)}" placeholder="https://github.com/malutter/kicad-component-library" spellcheck="false" autocomplete="off">`);
    const load = btn('download', 'Library laden …', () => this.load(src.value));
    const upd = () => { load.disabled = !src.value.trim(); };
    src.addEventListener('input', upd);
    src.addEventListener('change', () => Settings.set('GitHubLibUrl', src.value.trim()));
    src.addEventListener('keydown', e => { if (e.key === 'Enter' && !load.disabled) this.load(src.value); });
    upd();

    const who = acc.user ? [h('<span class="pill ok">angemeldet</span>'), h(`<b data-no-i18n>${esc(acc.user)}</b>`)] : [h('<span class="pill">nicht angemeldet</span>'), say('nur zum Hochladen und für private Repositories nötig')];
    const log = acc.user ? btn('x', 'Abmelden', () => this.logout()) : btn('key', 'Bei GitHub anmelden …', () => this.login(), 'primary');

    const sel = h('<select class="field gh-repo" id="ghRepo"></select>');
    const up = btn('upload', 'Hochladen …', () => this.upload(sel.value));
    const cmp = btn('duplicate', 'Unterschiede anzeigen …', () => this.showDiff(sel.value));
    const neu = btn('plus', 'Neues Repository …', () => this.create());
    const fill = () => {
      const list = this.repos || [];
      const names = target && !list.some(r => r.name === target) ? [{ name: target }, ...list] : list;
      sel.innerHTML = `<option value="">Repository auswählen …</option>${names.map(r => `<option value="${esc(r.name)}" data-no-i18n${r.name === target ? ' selected' : ''}>${esc(r.name)}</option>`).join('')}`;
      up.disabled = cmp.disabled = !sel.value;
    };
    fill();
    sel.onchange = async () => {
      up.disabled = cmp.disabled = $('input', auto).disabled = !sel.value;
      await Settings.set('GitHubUploadRepo', sel.value);
      // für ein neues Ziel gilt die Erlaubnis zum automatischen Hochladen nicht weiter
      if (this.auto) { await this.setAuto(false); this.redraw(); }
    };
    if (acc.user && !this.repos) {
      invoke('github_repos').then(l => { this.repos = l; if (sel.value === target) fill(); }).catch(e => { note.textContent = String(e); note.hidden = false; });
    }
    const note = h('<div class="warn-text small gh-note" hidden></div>');
    const auto = chk('Änderungen von selbst hochladen', this.auto, async on => {
      if (!on) { await this.setAuto(false); return; }
      // einschalten erst nach einem Hochladen von Hand, damit Ziel und Umfang einmal bestätigt sind
      if (await this.upload(sel.value)) { await this.setAuto(true); toast('Automatisches Hochladen eingeschaltet'); }
      this.redraw();
    });
    $('input', auto).disabled = !target;

    ui.sec('Library auf GitHub', 'laden und hochladen', [
      group(srow('Library von GitHub:', src, load)),
      group(
        srow('GitHub-Konto:', who, log),
        ...(acc.user ? [srow('Hochladen nach:', sel, up), srow('Vergleichen:', say('neue, geänderte und fehlende Bauteile gegenüber GitHub'), cmp), srow('', [], neu), wide(srow('', auto))] : []),
      ),
      note,
      h(`<div class="hint-text">${paras('Das Repository kann beliebig aufgebaut sein: Das Programm sucht Symbole, Footprints, 3D-Modelle und Datenblätter selbst heraus und ordnet sie zu.', 'Beim Laden wählst du, ob die Library von GitHub die lokale ersetzt oder ob deine eigenen Bauteile dabei erhalten bleiben.', 'Hochgeladen werden Symbole, Footprints, 3D-Modelle, Datenblätter, Vorlagen und Zeichnungsblätter. Preise und Lagerbestände bleiben auf diesem PC.')}</div>`),
    ]).id = 'ghCard';
  },
  redraw() { if (App.page === 'settings') SettingsPage.build().catch(e => console.warn(e)); },
  async setAuto(on) {
    this.auto = on;
    await Settings.set('GitHubAutoUpload', on ? '1' : '0');
  },

  // ------------------------------------------------------------ Fortschritt
  // Aufruf mit Fenster und „Abbrechen“; Ergebnis: { r } oder { e }
  async run(title, text, call) {
    const w = h(`<div class="backdrop"><div class="dialog gh-run" role="dialog"><div class="d-body"><div class="d-icon info">${icon('git')}</div>
      <div style="flex:1;min-width:0"><div class="d-title">${esc(title)}</div><div class="gh-line"><span class="gh-t">${esc(text)}</span><span class="gh-n muted small" data-no-i18n></span></div><div class="gh-bar"><i></i></div></div></div>
      <div class="d-buttons"><button class="btn">Abbrechen</button></div></div></div>`);
    const b = $('.btn', w);
    b.onclick = () => { b.disabled = true; b.textContent = 'Wird abgebrochen …'; invoke('library_sync_cancel'); };
    const keys = e => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); } };
    document.addEventListener('keydown', keys, true);
    $('#modalLayer').appendChild(w);
    b.focus();
    this.win = w;
    this.busy = true;
    try { return { r: await call() }; }
    catch (e) { return { e }; }
    finally { this.busy = false; this.win = null; document.removeEventListener('keydown', keys, true); w.remove(); }
  },
  onProgress(p) {
    if (!this.win) return;
    const t = $('.gh-t', this.win), bar = $('.gh-bar', this.win);
    if (t.dataset.t !== p.text) { t.dataset.t = p.text; t.textContent = p.text; }
    const mb = ['Library wird heruntergeladen', 'Dateien werden gepackt', 'Dateien werden übertragen'].includes(p.text);
    $('.gh-n', this.win).textContent = p.total ? (mb ? `${sizeText(p.done)} / ${sizeText(p.total)}` : `${p.done} / ${p.total}`) : p.done ? sizeText(p.done) : '';
    bar.classList.toggle('open', !p.total);
    $('i', bar).style.width = p.total ? `${Math.min(100, p.done / p.total * 100)}%` : '';
  },
  async blocked() {
    if (!App.lib) { msg.warn('Es ist noch kein Bibliotheksordner eingestellt.'); return true; }
    if (Tools.running) { msg.warn('Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'); return true; }
    if (this.busy) { msg.warn('Es läuft schon ein Abgleich mit GitHub.'); return true; }
    return !await LibDesk.confirmLeave();
  },

  // ------------------------------------------------------------ Anmeldung
  async login() {
    const acc = this.account || {};
    let how = 'token';
    if (acc.git) {
      how = await dialog({
        kind: 'question', title: 'Bei GitHub anmelden', html: paras('Die Anmeldung im Browser läuft über Git für Windows. Ist Git auf diesem PC schon bei GitHub angemeldet, übernimmt das Programm dieses Konto.', 'Danach darf das Programm die Library in ein Repository hochladen, das du auswählst.'),
        buttons: [{ label: 'Im Browser anmelden', value: 'browser', primary: true }, { label: 'Mit Zugriffstoken …', value: 'token' }, { label: 'Abbrechen', value: null }],
      });
      if (!how) return;
    }
    let token = '';
    if (how === 'token') {
      const link = 'https://github.com/settings/personal-access-tokens/new?name=KiCad%20Engineering%20Desktop&description=Library&contents=write';
      const v = await formDialog({
        title: 'Mit Zugriffstoken anmelden', ok: 'Anmelden', kind: 'info', ic: 'key',
        fields: [
          { id: 'note', type: 'note', html: `${paras('Auf GitHub einen Token anlegen: unter „Repository access“ nur das Library-Repository auswählen, bei „Permissions“ für „Contents“ die Stufe „Read and write“.', 'Der Token wird verschlüsselt für dein Windows-Benutzerkonto auf diesem PC gespeichert.')}<div class="d-p"><a href="#" data-href="${esc(link)}">Token auf GitHub anlegen</a></div>` },
          { id: 'token', label: 'Zugriffstoken', type: 'password', placeholder: 'github_pat_…' },
        ],
        validate: x => x.token.trim() ? null : 'Bitte den Zugriffstoken einfügen.',
      });
      if (!v) return;
      token = v.token.trim();
    }
    const x = await this.run('Bei GitHub anmelden', token ? 'Der Token wird geprüft' : 'Bitte die Anmeldung im Browser abschließen', () => invoke('github_login', { token }));
    this.repos = null;
    if (x.e) { if (!this.cancelled(x.e)) msg.error('Die Anmeldung bei GitHub hat nicht geklappt:\n' + x.e); return; }
    toast(`Bei GitHub angemeldet als ${x.r}`);
    this.redraw();
  },
  async logout() {
    await invoke('github_logout');
    this.repos = null;
    await this.setAuto(false);
    toast('Von GitHub abgemeldet');
    this.redraw();
  },

  // ------------------------------------------------------------ Laden
  async load(text) {
    const url = text.trim();
    if (!url || await this.blocked()) return;
    await Settings.set('GitHubLibUrl', url);
    const how = await dialog({
      kind: 'question', title: 'Library von GitHub laden', wide: true,
      html: `<div class="d-p" data-no-i18n><b>${esc(url)}</b></div>${paras('Integrieren: Die Library von GitHub wird geladen. Bauteile und Dateien, die es nur auf diesem PC gibt, kommen dazu. Gibt es ein Bauteil oder eine Datei auf beiden Seiten, gilt der Stand von GitHub.',
        'Ersetzen: Auf diesem PC liegt danach genau die Library von GitHub. Alle bisherigen Bauteile und Dateien der Library werden gelöscht.',
        'In beiden Fällen kommt der bisherige Stand in den Windows-Papierkorb. Eigenes Lager und Projekte bleiben unverändert.')}`,
      buttons: [{ label: 'Integrieren', value: 'merge', primary: true }, { label: 'Ersetzen', value: 'replace', danger: true }, { label: 'Abbrechen', value: null }],
    });
    if (!how) return;
    if (how === 'replace' && !await askHtml(`<div class="d-p"><b>${esc('Alle Library-Daten auf diesem PC werden gelöscht und durch die Daten von GitHub ersetzt.')}</b></div>${paras('Das betrifft Symbole, Footprints, 3D-Modelle, Datenblätter, Vorlagen und Zeichnungsblätter. Bauteile, die es nur auf diesem PC gibt, sind danach nicht mehr in der Library.',
      'Der bisherige Stand kommt in den Windows-Papierkorb. Ist er dafür zu groß, bleibt er in einem Ordner in der Library liegen.')}<div class="d-p" data-no-i18n><span class="mono small">${esc(App.lib)}</span></div>`,
      { title: 'Lokale Library wirklich ersetzen?', yes: 'Löschen und ersetzen', no: 'Abbrechen', kind: 'warning', danger: true, defaultNo: true })) return;
    const x = await this.run('Library von GitHub laden', 'Stand auf GitHub wird abgefragt', () => invoke('library_import', { lib: App.lib, url, merge: how === 'merge' }));
    if (x.e) {
      if (this.cancelled(x.e)) status('Laden abgebrochen, nichts geändert');
      else msg.error('Die Library konnte nicht geladen werden:\n' + x.e);
      return;
    }
    const r = x.r;
    // Rückgängig-Schritte beziehen sich auf den bisherigen Stand
    ActionHistory.back = []; ActionHistory.fwd = []; ActionHistory.update();
    await ActionHistory.reload().catch(e => console.warn(e));
    await App.refreshOverview().catch(() => {});
    KiCadLibs.check(true).catch(() => {});
    const open = await invoke('running_kicad').catch(() => []);
    const lines = [`${nf0.format(r.parts)} Bauteile und ${nf0.format(r.files)} Dateien sind jetzt in der lokalen Library.`];
    if (how === 'merge') lines.push(`Eigene Bauteile übernommen: ${r.kept_parts}`, `Eigene Dateien übernommen: ${r.kept_files}`, `Durch den Stand von GitHub ersetzt: ${r.replaced}`);
    if (r.database) lines.push(`Bauteile aus der Datenbank des Repositories: ${nf0.format(r.database)}`);
    if (r.converted) lines.push(`Bibliotheken aus anderen Formaten umgewandelt: ${nf0.format(r.converted)}`);
    if (r.linked) lines.push(`Footprints, Datenblätter und 3D-Modelle neu zugeordnet: ${nf0.format(r.linked)}`);
    const more = [];
    if (r.skipped.length) more.push(`Nicht übernommen: ${r.skipped.slice(0, 8).map(tr).join(' · ')}${r.skipped.length > 8 ? ' …' : ''}`);
    if (r.doubles.length) more.push(`Diese eigenen Bauteile haben eine LCSC-Nummer, die es in der geladenen Library schon gibt: ${r.doubles.slice(0, 10).join(', ')}${r.doubles.length > 10 ? ' …' : ''}`);
    more.push(r.left ? `Der bisherige Stand passt nicht in den Papierkorb und liegt in: ${r.left}` : 'Der bisherige Stand liegt im Papierkorb von Windows.');
    if (r.parts > 5000) more.push('Die Library ist sehr groß. Das Einlesen und der erste Start von KiCad dauern dadurch länger.');
    more.push('GitHub enthält keine Preise und Lagerbestände. „Preise & Lager prüfen“ trägt sie ein.');
    if (open.length) more.push('KiCad ist geöffnet. Die Bauteile erscheinen dort nach einem Neustart von KiCad.');
    status('Library von GitHub geladen');
    dialog({ kind: 'success', title: 'Library von GitHub geladen', wide: true, html: `${lines.map(t => `<div>${esc(t)}</div>`).join('')}${more.map(t => `<div class="d-p gh-more">${esc(t)}</div>`).join('')}` });
  },

  // ------------------------------------------------------------ Neues Repository
  // anlegen, als Ziel auswählen und gleich die Vorschau zum Hochladen zeigen
  async create() {
    if (await this.blocked()) return;
    let text = await invoke('library_describe', { lib: App.lib, lang: I18N.lang === 'en' ? 'en' : 'de' }).catch(e => { console.warn(e); return ''; });
    let v = { name: 'kicad-library', description: text, access: 'private' };
    for (;;) {
      v = await formDialog({
        title: 'Neues Repository auf GitHub', ok: 'Anlegen und hochladen …', kind: 'info', ic: 'plus',
        fields: [
          { id: 'name', label: 'Name', value: v.name, placeholder: 'kicad-library' },
          { id: 'description', label: 'Beschreibung', value: v.description },
          { id: 'access', label: 'Sichtbarkeit', type: 'select', value: v.access, options: [['private', 'privat'], ['public', 'öffentlich']] },
          { id: 'note', type: 'note', html: paras('Die Beschreibung ist aus dem Inhalt deiner Library erzeugt, du kannst sie ändern.', 'Vor dem Hochladen siehst du noch die Liste der Dateien.') },
        ],
        validate: x => !/^(?!\.)[A-Za-z0-9._-]{1,100}$/.test(x.name.trim()) ? 'Der Name darf nur Buchstaben ohne Umlaute, Ziffern, „-“, „_“ und „.“ enthalten.' : x.description.length > 350 ? 'Die Beschreibung darf höchstens 350 Zeichen haben.' : null,
      });
      if (!v) return;
      const x = await this.run('Neues Repository auf GitHub', 'Repository wird angelegt', () => invoke('github_create_repo', { name: v.name.trim(), description: v.description.trim(), private: v.access !== 'public' }));
      if (!x.e) {
        await Settings.set('GitHubUploadRepo', x.r);
        await this.setAuto(false);
        this.repos = [{ name: x.r, private: v.access !== 'public' }, ...(this.repos || [])];
        this.redraw();
        await this.upload(x.r);
        return;
      }
      if (this.cancelled(x.e)) return;
      await msg.error('Das Repository konnte nicht angelegt werden:\n' + x.e);
    }
  },

  // ------------------------------------------------------------ Unterschiede
  async showDiff(repo) {
    if (!repo || await this.blocked()) return;
    const x = await this.run('Unterschiede anzeigen', 'Stand auf GitHub wird abgefragt', () => invoke('library_diff', { lib: App.lib, repo }));
    if (x.e) {
      if (!this.cancelled(x.e)) msg.error('Der Vergleich mit GitHub hat nicht geklappt:\n' + x.e);
      return;
    }
    const d = x.r, p = d.plan;
    const isSt = f => /^Lifecycle( [23])?$/.test(f.name);
    const has = { new: r => r.kind === 'new', missing: r => r.kind === 'missing', changed: r => r.kind === 'changed', status: r => r.fields.some(isSt) };
    const tabs = [['all', 'Alle', d.rows.length + d.files.length], ['new', 'Neu', d.rows.filter(has.new).length], ['missing', 'Fehlt', d.rows.filter(has.missing).length], ['changed', 'Geändert', d.rows.filter(has.changed).length],
      ['status', 'Status geändert', d.rows.filter(has.status).length], ['files', 'Weitere Dateien', d.files.length]];
    const KIND = { new: ['ok', 'neu'], missing: ['warn', 'fehlt'], changed: ['info', 'geändert'] };
    const WHAT = { symbols: 'Symbolbibliothek', footprint: 'Footprint', model: '3D-Modell', datasheet: 'Datenblatt', other: 'Datei' };
    const pill = k => `<span class="pill ${KIND[k][0]}">${esc(KIND[k][1])}</span>`;
    const file = f => `<div class="gh-df">${pill(f.kind)}<span>${esc(WHAT[f.what] || WHAT.other)}</span><span class="mono small" data-no-i18n>${esc(f.path)}</span>${f.used.length > 3 ? `<span class="muted small">${esc(`verwendet von ${f.used.length} Bauteilen`)}</span>` : ''}</div>`;
    // Status zuerst, in der Schreibweise des Programms
    const val = (f, v) => isSt(f) ? (v ? lcLabel(lcNorm(v)) || v : 'unbekannt') : v;
    const name = f => f.name === 'Lifecycle' ? 'Status' : isSt(f) ? `Status ${f.name.slice(-1)}. Quelle` : f.name;
    const row = r => {
      const fields = r.fields.slice().sort((a, b) => isSt(b) - isSt(a));
      const info = [r.value !== r.symbol ? r.value : '', r.mpn !== r.symbol ? r.mpn : '', r.lcsc].filter(Boolean).join(' · ');
      return `<div class="gh-dr"><div class="gh-dh">${pill(r.kind)}<b data-no-i18n>${esc(r.symbol)}</b><span class="muted small" data-no-i18n>${esc(r.library)}</span><span class="muted small gh-di" data-no-i18n>${esc(info)}</span></div>
        ${r.from ? `<div class="gh-dn"><span>Umbenannt oder verschoben, auf GitHub:</span> <span data-no-i18n>${esc(r.from)}</span></div>` : ''}
        ${fields.length ? `<table class="gh-dt"><thead><tr><th>Merkmal</th><th>auf GitHub</th><th>auf diesem PC</th></tr></thead><tbody>${fields.map(f => `<tr${isSt(f) ? ' class="st"' : ''}><td${isSt(f) ? '' : ' data-no-i18n'}>${esc(name(f))}</td>${[f.old, f.new].map(v => { const t = val(f, v); return t ? `<td${isSt(f) ? '' : ' data-no-i18n'}>${esc(t)}</td>` : '<td class="muted">leer</td>'; }).join('')}</tr>`).join('')}</tbody></table>` : ''}
        ${r.drawing ? '<div class="gh-dn">Zeichnung oder Pins des Symbols geändert</div>' : ''}${r.files.map(file).join('')}</div>`;
    };
    const nothing = !d.rows.length && !d.files.length;
    const el = h(`<div class="gh-plan gh-diff">
      ${p.moved_on || !p.known && p.changed.length + p.deleted.length ? `<div class="ai-chk warn">${icon('alert')}<span>Auf GitHub liegt ein Stand, den dieser PC noch nicht geladen hat. „Fehlt“ kann deshalb auch heißen, dass ein Bauteil auf GitHub neu dazugekommen ist.</span></div>` : ''}
      <div class="gh-tabs"><div class="seg">${tabs.map(([k, t, n]) => `<button data-k="${k}"${n || k === 'all' ? '' : ' disabled'}><span>${esc(t)}</span> <span class="muted" data-no-i18n>${n}</span></button>`).join('')}</div>
        <div class="search-field"><span data-icon="search"></span><input class="field" placeholder="Suchen …" spellcheck="false"></div></div>
      <div class="gh-list" tabindex="0"></div>
      ${d.dates_only ? `<div class="muted small">${esc(d.dates_only === 1 ? 'Bei 1 Bauteil unterscheiden sich nur „Erstellt am“ oder „Geändert am“.' : `Bei ${d.dates_only} Bauteilen unterscheiden sich nur „Erstellt am“ oder „Geändert am“.`)}</div>` : ''}
      ${p.too_big.length ? `<div class="muted small"><span>GitHub nimmt keine Datei über 100 MB an. Diese Dateien bleiben nur auf diesem PC:</span> <span class="mono" data-no-i18n>${p.too_big.map(esc).join(', ')}</span></div>` : ''}</div>`);
    let tab = 'all', find = '';
    const list = $('.gh-list', el);
    const text = new Map([...d.rows, ...d.files].map(r => [r, JSON.stringify(r).toLowerCase()]));
    const MAX = 400;
    const draw = () => {
      $$('.gh-tabs button', el).forEach(b => b.classList.toggle('on', b.dataset.k === tab));
      const ok = r => !find || find.split(/\s+/).every(w => text.get(r).includes(w));
      const rows = tab === 'files' ? [] : d.rows.filter(r => (tab === 'all' || has[tab](r)) && ok(r));
      const files = tab === 'files' || tab === 'all' ? d.files.filter(ok) : [];
      const all = [...rows.map(r => [row, r]), ...files.map(f => [file, f])];
      list.innerHTML = all.length ? `${rows.slice(0, MAX).map(row).join('')}${files.length && rows.length < MAX ? `<div class="gh-h"><b>Weitere Dateien</b></div>${files.slice(0, MAX - rows.length).map(file).join('')}` : ''}${all.length > MAX ? `<div class="muted small">${esc(`und ${all.length - MAX} weitere`)}</div>` : ''}`
        : `<div class="empty">${esc(nothing ? 'Keine Unterschiede: Auf GitHub liegt der Stand dieses PCs.' : 'Nichts gefunden')}</div>`;
      list.scrollTop = 0;
    };
    $$('.gh-tabs button', el).forEach(b => { b.onclick = () => { tab = b.dataset.k; draw(); }; });
    $('input', el).oninput = e => { find = e.target.value.trim().toLowerCase(); draw(); };
    draw();
    const n = p.added.length + p.changed.length + p.deleted.length;
    const go = await dialog({
      kind: 'info', title: 'Unterschiede zwischen GitHub und diesem PC', wide: true, extra: el, cls: 'gh-dlg gh-diffdlg', defaultValue: false,
      html: `<div><span>Repository:</span> <b data-no-i18n>${esc(p.repo)}</b> <span class="muted small" data-no-i18n>${esc(p.branch)}</span></div><div class="muted small">„Neu“ gibt es nur auf diesem PC, „Fehlt“ gibt es nur auf GitHub. Preise und Lagerbestände werden nicht verglichen.</div>`,
      buttons: [...(n ? [{ label: 'Hochladen …', value: true }] : []), { label: 'Schließen', value: false, primary: true }],
    });
    if (go) await this.upload(repo);
  },

  // ------------------------------------------------------------ Hochladen
  // true: auf GitHub ist danach der Stand dieses PCs
  async upload(repo) {
    if (!repo || await this.blocked()) return false;
    const x = await this.run('Library hochladen', 'Stand auf GitHub wird abgefragt', () => invoke('library_upload_plan', { lib: App.lib, repo }));
    if (x.e) {
      if (!this.cancelled(x.e)) msg.error('Der Vergleich mit GitHub hat nicht geklappt:\n' + x.e);
      return false;
    }
    const p = x.r, n = p.added.length + p.changed.length + p.deleted.length;
    if (!n && p.too_big.length) {
      dialog({ kind: 'warning', title: 'Library hochladen', html: `${paras('Auf GitHub liegt schon der aktuelle Stand.', 'GitHub nimmt keine Datei über 100 MB an. Diese Dateien bleiben nur auf diesem PC:')}<div class="d-p mono small" data-no-i18n>${p.too_big.map(esc).join('<br>')}</div>` });
      return true;
    }
    if (!n) {
      await invoke('library_upload', { lib: App.lib, repo, id: p.id, message: '' }).catch(e => console.warn(e));
      msg.info('Auf GitHub liegt schon der aktuelle Stand.');
      return true;
    }
    const text = await this.confirm(p);
    if (text == null) return false;
    const y = await this.run('Library hochladen', 'Dateien werden hochgeladen', () => invoke('library_upload', { lib: App.lib, repo, id: p.id, message: text }));
    if (y.e) {
      if (this.cancelled(y.e)) status('Hochladen abgebrochen, auf GitHub ist nichts geändert');
      else msg.error('Die Library konnte nicht hochgeladen werden:\n' + y.e);
      return false;
    }
    this.warned = '';
    status('Library hochgeladen');
    await dialog({ kind: 'success', title: 'Library hochgeladen', html: `<div>${esc(`${y.r.files} Dateien auf GitHub aktualisiert.`)}</div><div class="d-p"><a href="#" data-href="${esc(y.r.url)}">Änderungen auf GitHub ansehen</a></div>` });
    return true;
  },
  message(p) {
    const part = (l, w) => l.length ? `${l.length} ${w}` : '';
    return `Library update: ${[part(p.added, 'added'), part(p.changed, 'changed'), part(p.deleted, 'deleted')].filter(Boolean).join(', ')}`;
  },
  // Liste der Änderungen zeigen; Ergebnis: Beschreibung für GitHub oder null
  async confirm(p) {
    const list = (t, l, cls) => l.length ? `<div class="gh-h"><span class="pill ${cls}">${esc(`${l.length} ${t}`)}</span></div>${l.slice(0, 300).map(f => `<div class="mono small gh-f" data-no-i18n>${esc(f)}</div>`).join('')}${l.length > 300 ? `<div class="muted small">${esc(`und ${l.length - 300} weitere`)}</div>` : ''}` : '';
    const warn = [
      p.moved_on || !p.known && p.changed.length + p.deleted.length ? 'Auf GitHub liegt ein Stand, den dieser PC noch nicht geladen hat. Das Hochladen ersetzt ihn bei den unten genannten Dateien. Sollen diese Änderungen erhalten bleiben, bitte zuerst laden und integrieren.' : '',
      p.too_big.length ? 'GitHub nimmt keine Datei über 100 MB an. Diese Dateien bleiben nur auf diesem PC:' : '',
      p.foreign ? 'In diesem Repository gibt es noch keine Library, aber andere Dateien. Ist es das richtige?' : '',
    ].filter(Boolean);
    const el = h(`<div class="gh-plan">${warn.map(t => `<div class="ai-chk warn">${icon('alert')}<span>${esc(t)}${/über 100 MB/.test(t) ? `<br><span class="mono small" data-no-i18n>${p.too_big.map(esc).join('<br>')}</span>` : ''}</span></div>`).join('')}
      <div class="gh-list">${list('gelöscht', p.deleted, 'warn')}${list('geändert', p.changed, 'info')}${list('neu', p.added, 'ok')}</div>
      <label class="gh-msg"><span class="muted small">Beschreibung der Änderung</span><input class="field" maxlength="200" spellcheck="false" data-no-i18n value="${esc(this.message(p))}"></label></div>`);
    const ok = await dialog({
      kind: warn.length ? 'warning' : 'question', title: 'Library hochladen', wide: true, extra: el, cls: 'gh-dlg',
      html: `<div><span>Ziel:</span> <b data-no-i18n>${esc(p.repo)}</b> <span class="muted small" data-no-i18n>${esc(p.branch)}</span> <span class="pill">${p.private ? 'privat' : 'öffentlich'}</span></div>${p.private ? '' : '<div class="muted small">Das Repository ist öffentlich, jeder kann die Dateien sehen.</div>'}`,
      defaultValue: warn.length ? false : true,
      buttons: [{ label: 'Hochladen', value: true, primary: !warn.length, danger: !!warn.length }, { label: 'Abbrechen', value: false }],
    });
    return ok ? $('input', el).value.trim() || this.message(p) : null;
  },

  // ------------------------------------------------------------ automatisch hochladen
  // nach jedem Einlesen der Library (Parts.load); hochgeladen wird erst, wenn eine Weile nichts mehr passiert
  touch() {
    clearTimeout(this.timer);
    if (this.auto) this.timer = setTimeout(() => this.autoRun().catch(e => console.warn(e)), this.AUTO_DELAY);
  },
  async autoRun() {
    if (!this.auto || !App.lib) return;
    if (Tools.running || this.busy || $('#modalLayer').children.length) { this.touch(); return; }
    const repo = ((await Settings.get('GitHubUploadRepo')) || '').trim();
    if (!repo) return;
    this.busy = true;
    try {
      const p = await invoke('library_upload_plan', { lib: App.lib, repo });
      const n = p.added.length + p.changed.length + p.deleted.length;
      if (!n || !this.auto) return;
      const why = !p.known || p.foreign ? 'mit diesem Bibliotheksordner wurde dorthin noch nicht hochgeladen'
        : p.moved_on ? 'auf GitHub liegt ein neuerer Stand'
          : p.deleted.length > this.AUTO_MAX_DELETE ? `es würden ${p.deleted.length} Dateien gelöscht` : '';
      if (why) { this.warn(`Nicht automatisch hochgeladen: ${tr(why)}. Bitte in den Einstellungen von Hand hochladen.`, p.id); return; }
      const r = await invoke('library_upload', { lib: App.lib, repo, id: p.id, message: this.message(p) });
      this.warned = '';
      status(`Library hochgeladen: ${r.files} Dateien`);
    } catch (e) { if (!this.cancelled(e)) this.warn(`Automatisches Hochladen fehlgeschlagen: ${tr(String(e))}`, String(e)); }
    finally { this.busy = false; }
  },
  // denselben Grund nur einmal melden
  warn(text, key) {
    status(text);
    if (this.warned !== key) { this.warned = key; toast(text, true); }
  },
};
listen('library-sync', e => GitHubLib.onProgress(e.payload));
