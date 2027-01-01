// Seite „PCB-Design“: Schaltplan und Layout nach einem Auftrag in Worten. Ablauf, Verlauf und Prüfung stecken in
// src-tauri/src/design.rs. In das Projekt geschrieben wird erst mit „Ins Projekt übernehmen“.
const DESIGN_TEXT_MAX = 4000;
const DESIGN_LAYERS = [2, 4, 6, 8, 10];

const Design = {
  el: null,
  pro: '',           // .kicad_pro des geöffneten Projekts
  list: [],          // alle Projekte
  mode: 'sch',       // sch | pcb
  tab: 'order',      // order | hist
  v: null,           // Stand aus dem Programm (design::View)
  error: '',         // Projekt lässt sich nicht öffnen
  page: '',          // angezeigte Seite
  sel: new Set(),    // angeklickte Bauteile
  texts: {},         // angefangene Eingaben
  files: [],         // eigene Dateien
  source: 'first',
  checks: false,     // Prüfung statt Plan
  marks: true,       // Änderungen markieren
  side: 'top',
  setup: false,      // Auftrag für das Layout zeigen, obwohl es schon eine Platzierung gibt
  form: { width: '', height: '', layers: 2, house: 'jlcpcb', tracks: 'auto', own: null },
  basis: null,
  busy: null,        // laufender Auftrag: { title, wish, logs, t0, spent, ask, cancel }
  pics: new Map(),   // Bilder je Stand und Seite
  gen: 0,

  build() {
    this.el = $('#page-design');
    this.el.innerHTML = '';
    this.el.appendChild(h('<div class="card kd"><div class="kd-top"></div><div class="kd-m"><div class="kd-l"></div><div class="kd-v"></div></div></div>'));
  },
  lang() { return I18N.lang === 'en' ? 'en' : 'de'; },
  num(v, d = 2) { return Number(v).toLocaleString(I18N.lang === 'en' ? 'en-US' : 'de-DE', { maximumFractionDigits: d }); },
  read(t) { const n = Number(String(t).trim().replace(',', '.')); return String(t).trim() && isFinite(n) ? n : NaN; },

  // ------------------------------------------------------------ Laden
  // pro: dieses Projekt öffnen (aus der Projektliste)
  async show(pro) {
    if (!this.el) this.build();
    if (this.busy) { this.render(); return; }
    const gen = ++this.gen;
    if (pro) this.pro = pro;
    const [st, list, houses] = await Promise.all([
      invoke('ai_status', { now: fmtDate(Date.now()) }).catch(() => null),
      invoke('find_projects', { root: App.projectsRoot }).catch(() => []),
      this.houses ? this.houses : invoke('design_houses').catch(() => []),
    ]);
    if (gen !== this.gen) return;
    if (st) AiPart.status = st;
    this.houses = houses || [];
    this.list = list || [];
    if (this.pro && !this.list.some(p => P.same(p.pro, this.pro))) this.list.push({ name: P.stem(this.pro), dir: P.dir(this.pro), pro: this.pro });
    if (!this.pro) {
      const last = await Settings.get('DesignProject').catch(() => '');
      const hit = this.list.find(p => last && P.same(p.pro, last)) || this.list[0];
      this.pro = hit ? hit.pro : '';
    }
    await this.load(gen);
  },
  // Projekt über die Projektliste öffnen
  async openProject(pro) {
    if (this.busy && !P.same(pro, this.pro)) { msg.info('Im PCB-Design läuft gerade ein Auftrag. Bitte warten, bis er fertig ist.'); return; }
    if (!P.same(pro, this.pro)) this.reset();
    this.pro = pro;
    await App.go('design');
  },
  reset() {
    Object.assign(this, { v: null, error: '', page: '', texts: {}, files: [], checks: false, setup: false, basis: null, tab: 'order' });
    Object.assign(this.form, { width: '', height: '' });
    this.sel.clear();
    this.pics.clear();
  },
  async load(gen = ++this.gen) {
    if (!this.pro || !KiCad.ok()) { this.render(); return; }
    if (!this.v) this.render();
    try {
      const v = await invoke('design_open', { lib: App.lib || '', pro: this.pro, now: fmtDate(Date.now()) });
      if (gen !== this.gen) return;
      this.error = '';
      this.take(v);
      Settings.set('DesignProject', this.pro).catch(() => {});
    } catch (e) {
      if (gen !== this.gen) return;
      this.v = null; this.error = String(e);
      this.render();
    }
  },
  take(v) {
    this.v = v;
    const pages = (v.proposal || v.sch).pages;
    if (!pages.some(p => p.id === this.page)) { this.page = pages.length ? pages[0].id : ''; this.sel.clear(); }
    if (this.mode === 'pcb' && !this.basis) this.loadBasis();
    this.render();
  },
  async loadBasis() {
    const pro = this.pro;
    this.basis = { wait: true };
    const b = await invoke('design_basis', { lib: App.lib || '', pro }).catch(e => ({ error: String(e) }));
    if (pro !== this.pro) return;
    this.basis = b;
    if (b.need && !this.form.width) { this.form.width = this.num(Math.ceil(b.need[0] * 1.15)); this.form.height = this.num(Math.ceil(b.need[1] * 1.15)); }
    if (this.mode === 'pcb' && !this.busy) this.render();
  },

  // ------------------------------------------------------------ Hilfen zum Stand
  task(id) { return ((AiPart.status || {}).tasks || []).find(t => t.id === id) || { model: '', usual: 0, has_key: false }; },
  model(id) { const t = this.task(id); return (((AiPart.status || {}).models || []).find(m => m.id === t.model) || {}).name || t.model; },
  price(id) { const u = this.task(id).usual; return u > 0 ? `, etwa ${AiPart.about(u)}` : ''; },
  line() { return this.v ? this.v[this.mode] : null; },
  step() { const l = this.line(); return l ? l.steps[l.current] : null; },
  // die oberste Seite hat in KiCad keinen Namen
  pageName(p) { return p.name === 'Hauptseite' ? I18N.tr(p.name) : p.name; },
  preview() { const l = this.line(); return !!l && l.steps.length > 0 && l.current !== l.adopted; },

  // ------------------------------------------------------------ Aufbau
  render() {
    if (!this.el) return;
    const focus = document.activeElement && document.activeElement.id;
    this.drawTop();
    const l = $('.kd-l', this.el), r = $('.kd-v', this.el), top = l.scrollTop;
    l.innerHTML = ''; r.innerHTML = '';
    if (!this.pro || !KiCad.ok() || this.error || !this.v) {
      l.hidden = true;
      $('.kd-m', this.el).classList.add('one');
      r.appendChild(this.emptyView());
      return;
    }
    l.hidden = false;
    $('.kd-m', this.el).classList.remove('one');
    l.appendChild(this.tabs());
    if (this.busy) l.appendChild(this.busyView());
    else if (this.tab === 'hist') this.histView(l);
    else if (this.mode === 'sch') this.schLeft(l);
    else this.pcbLeft(l);
    if (this.mode === 'sch') this.schRight(r); else this.pcbRight(r);
    l.scrollTop = top;
    if (focus && /^kd/.test(focus)) { const f = $('#' + focus, this.el); if (f) f.focus(); }
  },
  emptyView() {
    const [ic, title, text] = !KiCad.ok() ? ['kicad', 'KiCad ist nicht installiert', 'PCB-Design braucht KiCad ab Version 9 zum Zeichnen und Prüfen.']
      : this.error ? ['alert', 'Das Projekt lässt sich nicht öffnen', this.error]
      : !this.pro ? ['ai', 'Noch kein Projekt', 'Lege in der Übersicht zuerst ein Projekt an.'] : ['', 'Projekt wird gelesen …', ''];
    return h(`<div class="kd-e"><div>${ic ? icon(ic) : '<span class="spin"></span>'}<b>${esc(title)}</b><div class="selectable">${esc(text)}</div></div></div>`);
  },
  seg(items, on, fn, cls = '') {
    const s = h(`<div class="seg ${cls}" role="tablist">${items.map(([id, t, off, tip, raw]) => `<button data-v="${esc(id)}"${id === on ? ' class="on"' : ''}${off ? ' disabled' : ''}${tip ? ` title="${esc(tip)}"` : ''}${raw ? ' data-no-i18n' : ''}>${t}</button>`).join('')}</div>`);
    $$('button', s).forEach(b => b.onclick = () => { if (b.dataset.v !== on) fn(b.dataset.v); });
    return s;
  },
  btn(label, ic, fn, cls = '', off = false, title = '') {
    const b = h(`<button class="btn ${cls}"${title ? ` title="${esc(title)}"` : ''}>${ic ? icon(ic) : ''}<span>${esc(label)}</span></button>`);
    b.disabled = off;
    b.onclick = fn;
    return b;
  },
  select(id, options, value, fn) {
    const s = h(`<select class="field" id="${id}">${options.map(([v, t, raw]) => `<option value="${esc(v)}"${String(v) === String(value) ? ' selected' : ''}${raw ? ' data-no-i18n' : ''}>${esc(t)}</option>`).join('')}</select>`);
    s.onchange = () => fn(s.value);
    return s;
  },
  label(p) { const rel = App.projectsRoot && P.win(p.dir).toLowerCase().startsWith(P.win(App.projectsRoot).toLowerCase() + '\\') ? P.win(p.dir).slice(P.win(App.projectsRoot).length + 1) : P.name(p.dir); return rel.toLowerCase().split('\\').includes(P.stem(p.pro).toLowerCase()) ? rel : `${rel}\\${P.stem(p.pro)}`; },
  drawTop() {
    const t = $('.kd-top', this.el), task = this.mode === 'sch' ? 'sch' : 'pcb';
    t.innerHTML = '';
    const sel = this.select('kdPro', this.list.length ? this.list.map(p => [p.pro, this.label(p), true]) : [['', 'kein Projekt']], this.pro, v => { this.reset(); this.pro = (this.list.find(p => p.pro === v) || {}).pro || ''; this.load(); });
    sel.disabled = !!this.busy || !this.list.length;
    const hit = this.list.find(p => P.same(p.pro, this.pro));
    if (hit) sel.value = hit.pro;
    const mode = this.seg([['sch', 'Schaltplan'], ['pcb', 'Layout']], this.mode, v => { this.mode = v; this.tab = 'order'; this.checks = false; this.sel.clear(); if (v === 'pcb') this.basis = null; if (v === 'pcb' && this.v) this.loadBasis(); this.render(); });
    if (this.busy) $$('button', mode).forEach(b => b.disabled = true);
    const r = h(`<div class="r"><span class="muted">Modell:</span><b data-no-i18n>${esc(this.model(task))}</b><a href="#">In den Einstellungen ändern</a></div>`);
    $('a', r).onclick = e => { e.preventDefault(); AiPart.toSettings(); };
    t.append(h('<span class="muted">Projekt:</span>'), sel, mode, r);
  },
  tabs() {
    const n = this.line().steps.length;
    const s = this.seg([['order', 'Auftrag'], ['hist', n ? `Verlauf ${n}` : 'Verlauf', !n]], this.tab, v => { this.tab = v; this.render(); }, 'wide');
    if (this.busy) $$('button', s).forEach(b => b.disabled = true);
    return s;
  },
  // Textfeld samt Zähler der Eingabe je Zweck
  area(key, ph, rows) {
    const a = h(`<textarea class="field" id="kd_${key}" rows="${rows}" maxlength="${DESIGN_TEXT_MAX}" placeholder="${esc(ph)}" spellcheck="true"></textarea>`);
    a.value = this.texts[key] || '';
    a.oninput = () => { this.texts[key] = a.value; };
    a.addEventListener('keydown', e => { if (e.key === 'Enter' && e.ctrlKey) { e.preventDefault(); const b = $('.kd-go', this.el); if (b && !b.disabled) b.click(); } });
    return a;
  },
  pageNo(id) { const p = (this.v.proposal || this.v.sch).pages; return p.findIndex(x => x.id === id) + 1; },

  // ------------------------------------------------------------ laufender Auftrag
  busyView() {
    const b = this.busy;
    const el = h(`<div class="kd-busy">${b.wish ? `<div class="kd-msg selectable" data-no-i18n>${esc(b.wish)}</div>` : ''}<div class="kd-now"><span class="spin"></span><b>${esc(b.title)}</b></div><div class="ai-log"></div><div class="kd-ask"></div><div class="muted small kd-meter"><span class="t"></span><span class="c"></span></div></div>`);
    if (b.ask) this.askView($('.kd-ask', el), b.ask);
    const stop = this.btn(b.cancel ? 'Wird abgebrochen …' : 'Abbrechen', '', () => { b.cancel = true; b.ask = null; invoke('ai_cancel'); this.render(); }, '', b.cancel || b.fixed);
    el.appendChild(h('<div class="kd-foot"></div>')).appendChild(stop);
    requestAnimationFrame(() => this.tick());
    return el;
  },
  tick() {
    const b = this.busy, el = this.el && $('.kd-busy', this.el);
    if (!b || !el) return;
    const s = Math.floor((Date.now() - b.t0) / 1000), log = $('.ai-log', el);
    $('.t', el).textContent = `Dauer: ${Math.floor(s / 60)}:${pad2(s % 60)}`;
    $('.c', el).textContent = b.spent ? `Kosten bisher: etwa ${AiPart.usd(b.spent)}` : '';
    $('.spin', el).hidden = !!b.ask;
    if (log.childElementCount !== b.logs.length || b.route) {
      log.innerHTML = b.logs.map(t => `<div>${esc(t)}</div>`).join('') + (b.route ? `<div>${esc(`${b.route[0]} von ${b.route[1]} Verbindungen verlegt`)}</div>` : '');
      log.scrollTop = log.scrollHeight;
    }
    log.hidden = !log.childElementCount;
  },
  askView(box, a) {
    const el = h(`<div class="kd-q"><b>Rückfrage</b><div class="selectable" data-no-i18n>${esc(a.question)}</div><div class="row"></div><div class="row kd-free"><input class="field" id="kdFree" maxlength="500" placeholder="Eigene Antwort" autocomplete="off"></div></div>`);
    const send = t => { if (!t.trim()) return; invoke('ai_answer', { id: a.id, text: t.trim() }); this.busy.ask = null; this.render(); };
    (a.options || []).forEach((o, i) => { const b = this.btn(o, '', () => send(o), i ? '' : 'primary'); $('span', b).dataset.noI18n = ''; $('.row', el).appendChild(b); });
    const inp = $('input', el);
    inp.onkeydown = e => { if (e.key === 'Enter') { e.preventDefault(); send(inp.value); } };
    $('.kd-free', el).appendChild(this.btn('Antworten', '', () => send(inp.value)));
    box.appendChild(el);
  },
  onProgress(p) {
    const b = this.busy;
    if (!b || !p) return;
    if (p.usd) b.spent = p.usd;
    if (p.step === 'route') b.route = [p.done, p.of];
    else if (p.state === 'log' && p.text && b.logs[b.logs.length - 1] !== p.text) b.logs.push(p.text);
    this.tick();
  },
  async onConfirm(a) {
    const b = this.busy;
    if (!b || !a || b.cancel) return;
    if (a.kind === 'design') {
      b.ask = a;
      this.render();
      if (App.page !== 'design') { toast('PCB-Design hat eine Rückfrage', true); status('PCB-Design wartet auf eine Antwort'); }
      return;
    }
    // vorher oder nachher angezeigte Rückfrage zu den Kosten, auf jeder Seite
    const ok = await AiPart.askCost(a);
    if (this.busy !== b) return;
    if (ok) invoke('ai_answer', { id: a.id, text: 'yes' });
    else { b.cancel = true; invoke('ai_cancel'); this.render(); }
  },
  // Auftrag ausführen; liefert true, wenn er fertig wurde
  async run(title, wish, call, fixed) {
    if (this.busy) return false;
    const b = this.busy = { title, wish, logs: [], t0: Date.now(), spent: 0, ask: null, cancel: false, fixed };
    const timer = setInterval(() => this.tick(), 500);
    this.render();
    let v = null, bad = null;
    try { v = await call(); } catch (e) { bad = AiPart.error(e); }
    clearInterval(timer);
    this.busy = null;
    const st = await invoke('ai_status', { now: fmtDate(Date.now()) }).catch(() => null);
    if (st) AiPart.status = st;
    if (bad) {
      await invoke('design_open', { lib: App.lib || '', pro: this.pro, now: fmtDate(Date.now()) }).then(x => { this.v = x; }).catch(() => {});
      this.render();
      if (bad.code === 'cancelled') { status('Auftrag abgebrochen, am Projekt wurde nichts geändert'); return false; }
      const body = AiPart.errorBody(bad), set = ((AI_ERRORS[bad.code] || [])[2] || []).includes('settings');
      const go = await dialog({ kind: 'warning', title: body.title, html: `${body.html}<div class="d-p muted">${esc('Am Projekt wurde nichts geändert.')}</div>${b.spent ? `<div class="muted small">${esc(`Kosten bisher: etwa ${AiPart.usd(b.spent)}`)}</div>` : ''}`, buttons: set ? [{ label: 'KI-Zugriff öffnen', value: true }, { label: 'Schließen', value: false, primary: true }] : [{ label: 'Schließen', value: false, primary: true }] });
      if (go) AiPart.toSettings();
      return false;
    }
    this.take(v);
    if (App.page !== 'design') toast(`PCB-Design: ${I18N.tr(title)} ${I18N.tr('fertig')}`);
    return true;
  },
  async canStart(task, key) {
    if (!App.lib) { msg.warn('Es ist noch kein Bibliotheksordner eingestellt.'); return false; }
    if (!(this.texts[key] || '').trim() && key !== 'layout') { const a = $('#kd_' + key, this.el); if (a) a.focus(); toast('Bitte zuerst beschreiben, was entstehen soll', true); return false; }
    const t = this.task(task);
    if (!t.has_key) { const m = ((AiPart.status || {}).models || []).find(x => x.id === t.model) || {}; AiPart.shortError('no_key', '', (AI_PROVIDERS[m.provider] || {}).name); return false; }
    return true;
  },
  order(key) {
    return { lib: App.lib, pro: this.pro, wish: (this.texts[key] || '').trim(), page: this.page, selected: [...this.sel], files: this.files.map(f => f.path), source: this.source, now: fmtDate(Date.now()), lang: this.lang() };
  },
  async ai(kind, task, key, title, extra) {
    if (!await this.canStart(task, key)) return;
    const order = { ...this.order(key), ...(extra || {}) };
    if (await this.run(title, order.wish, () => invoke('design_ai', { kind, order }))) {
      this.texts[key] = '';
      if (kind !== 'place') { this.files = []; }
      this.sel.clear();
      this.setup = false;
      this.render();
    }
  },

  // ------------------------------------------------------------ Schaltplan links
  schLeft(l) {
    const p = this.v.proposal, s = this.step();
    const talk = (wish, sum, raw = true) => { if (wish) l.appendChild(h(`<div class="kd-msg selectable"${raw ? ' data-no-i18n' : ''}>${esc(wish)}</div>`)); if (sum) l.appendChild(h(`<div class="kd-ans selectable" data-no-i18n>${esc(sum)}</div>`)); };
    if (p) {
      talk(p.wish, p.summary);
      const miss = p.rows.filter(r => r.source === 'missing');
      if (miss.length) l.appendChild(h(`<div class="kd-box"><b>${esc(miss.length === 1 ? 'Ein Bauteil fehlt' : `${miss.length} Bauteile fehlen`)}</b><div>${esc('Lege es mit KI an oder wähle per Text ein anderes. Gezeichnet werden kann erst, wenn alle Bauteile da sind.')}</div></div>`));
      this.foot(l, 'proposal', 'Etwas am Vorschlag ändern?', 'Zum Beispiel: Kondensatoren in 0805', `Ändern${this.price('change')}`, () => this.ai('proposal', 'change', 'proposal', 'Vorschlag ändern'), !miss.length);
      return;
    }
    const pg = this.v.sch.pages.find(x => x.id === this.page) || {};
    if (this.preview() && (pg.parts || !pg.id)) {
      talk(s.wish, s.summary, s.by === 'ai');
      this.changeList(l, s);
      const hints = this.v.sch.points.filter(x => x.state !== 'ok');
      if (hints.length) l.appendChild(h(`<div class="kd-box"><b>Bitte selbst prüfen</b>${hints.slice(0, 4).map(x => `<div class="selectable">${x.ref ? `<span data-no-i18n>${esc(x.ref)}:</span> ` : ''}<span>${esc(x.text || x.point)}</span></div>`).join('')}</div>`));
      this.foot(l, 'change', 'Was soll geändert werden?', 'Zum Beispiel: LED heller, Sicherung am Eingang', `Ändern${this.price('change')}`, () => this.ai('change', 'change', 'change', 'Schaltplan ändern'));
      return;
    }
    l.append(h(`<label class="kd-h" for="kd_order">${esc('Was soll gezeichnet werden?')} <span class="muted">· ${esc(`Seite ${this.pageNo(this.page)}`)}</span></label>`),
      this.area('order', 'Zum Beispiel: Netzteil von 12 V auf 3,3 V mit 2 A, Ein- und Ausgang als Schraubklemme, grüne LED am Ausgang', 7),
      h('<div class="kd-row"><span>Bauteile:</span></div>'));
    l.lastChild.appendChild(this.select('kdSource', [['first', 'Zuerst Bibliothek'], ['own', 'Nur Bibliothek'], ['kicad', 'Nur KiCad']], this.source, v => { this.source = v; }));
    l.appendChild(this.filesRow());
    if (pg.parts && !pg.own) l.appendChild(h(`<div class="kd-box">${esc('Diese Seite ist von Hand gezeichnet. Die KI ändert dort nur Werte und Footprints und lässt deine Zeichnung stehen. Neue Teile kommen auf eine eigene Seite.')}</div>`));
    this.chips(l);
    l.appendChild(h(`<div class="muted small">${esc('Du siehst zuerst einen Vorschlag mit allen Bauteilen. Gezeichnet wird erst danach, und ins Projekt kommt der Schaltplan erst mit „Ins Projekt übernehmen“.')}</div>`));
    const f = l.appendChild(h('<div class="kd-foot"><div class="row kd-end"></div></div>')).firstChild;
    if (pg.parts) f.appendChild(this.btn(`Direkt ändern${this.price('change')}`, 'pencil', () => this.ai('change', 'change', 'order', 'Schaltplan ändern'), '', false, 'Für kleine Änderungen an Vorhandenem, ohne Vorschlag dazwischen'));
    f.appendChild(this.btn(`Vorschlag erstellen${this.price('sch')}`, 'ai', () => this.ai('propose', 'sch', 'order', 'Vorschlag erstellen'), 'primary kd-go'));
  },
  // Änderungen je Seite, mit Sprung dorthin
  changeList(l, s) {
    const by = new Map();
    (s.changes || []).filter(c => c.kind !== 'net').forEach(c => { if (!by.has(c.page)) by.set(c.page, []); by.get(c.page).push(c); });
    if (!by.size || [...by.values()].reduce((n, c) => n + c.length, 0) > 24) return;
    const box = h('<div class="kd-ch"></div>');
    by.forEach((list, id) => {
      const p = this.v.sch.pages.find(x => x.id === id);
      const g = h(`<div><a href="#" data-no-i18n>${esc(p ? `${this.pageNo(id)} ${this.pageName(p)}` : '–')}</a>${list.map(c => `<div class="small"><b data-no-i18n>${esc(c.ref)}</b> <span>${esc(this.changeText(c))}</span></div>`).join('')}</div>`);
      $('a', g).onclick = e => { e.preventDefault(); if (p) { this.page = id; this.render(); } };
      box.appendChild(g);
    });
    l.appendChild(box);
  },
  changeText(c) {
    return c.kind === 'new' ? `neu, ${c.after}` : c.kind === 'removed' ? 'entfernt' : c.field === 'Value' ? `von ${c.before || '–'} auf ${c.after}` : `${c.field}: ${c.after}`;
  },
  chips(l) {
    if (!this.sel.size) return;
    const b = h('<div class="kd-sel"><span class="muted">Ausgewählt:</span></div>');
    this.sel.forEach(r => { const c = h(`<button class="pill info" title="Auswahl aufheben"><span data-no-i18n>${esc(r)}</span> ×</button>`); c.onclick = () => { this.sel.delete(r); this.render(); }; b.appendChild(c); });
    l.appendChild(b);
  },
  foot(l, key, title, ph, label, go, soft) {
    const f = h('<div class="kd-foot"></div>');
    this.chips(f);
    const sch = this.mode === 'sch';
    f.append(h(`<label class="kd-h" for="kd_${key}">${esc(title)}${sch ? ` <span class="muted">· ${esc(`Seite ${this.pageNo(this.page)}`)}</span>` : ''}</label>`), this.area(key, ph, 4),
      h(`<div class="muted small">${esc(!sch ? 'Feste Bauteile verschiebt die KI nicht.' : this.sel.size ? 'Geändert werden nur die ausgewählten Bauteile.' : key === 'proposal' ? 'Gilt für die gewählte Seite, andere Seiten nur, wenn du sie nennst.' : 'Gilt für die angezeigte Seite. Klicke Bauteile im Plan an, um nur diese zu ändern.')}</div>`),
      this.btn(label, 'ai', go, soft ? 'kd-go' : 'primary kd-go'));
    l.appendChild(f);
  },
  filesRow() {
    const el = h('<div class="kd-row kd-files"><span>Eigene Dateien:</span><div><div class="ai-files"></div></div></div>'), box = $('.ai-files', el);
    this.files.forEach(x => {
      const n = h(`<div class="ai-file">${icon('file')}<span class="ai-fn" data-no-i18n title="${esc(x.path)}">${esc(x.name)}</span><button class="icon-btn" title="Datei entfernen">${icon('x')}</button></div>`);
      $('button', n).onclick = () => { this.files = this.files.filter(y => y !== x); this.render(); };
      box.appendChild(n);
    });
    box.parentElement.appendChild(this.btn('Hinzufügen …', 'plus', async () => {
      const paths = await invoke('pick_files', { title: 'Dateien für die KI wählen', filter: 'PDF, Bilder und Text', exts: AI_FILES });
      const add = (paths || []).filter(p => !this.files.some(x => P.same(x.path, p)));
      if (!add.length) return;
      const bad = [];
      (await invoke('ai_files', { paths: add }).catch(e => { bad.push(String(e)); return []; })).forEach(x => {
        if (x.error) bad.push(`${x.name}: ${I18N.tr(x.error)}`);
        else if (this.files.length < AI_FILES_MAX) this.files.push(x);
        else bad.push(I18N.tr(`Es sind höchstens ${AI_FILES_MAX} eigene Dateien möglich.`));
      });
      this.render();
      if (bad.length) msg.warn([...new Set(bad)].join('\n'));
    }, '', this.files.length >= AI_FILES_MAX));
    return el;
  },

  // ------------------------------------------------------------ Verlauf
  histView(l) {
    const v = this.line(), box = h('<div class="kd-hist"></div>');
    const first = (t, n) => { const x = t.split('\n')[0]; return x.length > n ? x.slice(0, n - 1) + '…' : x; };
    v.steps.map((s, i) => [s, i]).reverse().forEach(([s, i]) => {
      const title = s.by === 'start' ? 'Stand vor der KI' : s.by === 'kicad' ? 'In KiCad geändert' : s.wish ? first(s.wish, 70) : 'Platzierung';
      const ch = (s.changes || []).filter(c => c.kind !== 'net');
      const parts = [s.by === 'start' ? 'aus dem Projekt, automatisch gesichert' : ch.length && ch.length <= 3 ? ch.map(c => `${c.ref} ${I18N.tr(this.changeText(c))}`).join(', ') : ch.length ? `${ch.length} Änderungen` : '', this.mode === 'pcb' && s.by !== 'start' && s.by !== 'kicad' ? (s.tracks ? 'mit Leiterbahnen' : 'ohne Leiterbahnen') : '', s.at, s.usd ? `etwa ${AiPart.usd(s.usd)}` : ''].filter(Boolean);
      const on = i === v.current;
      const row = h(`<div class="kd-hi${on ? ' on' : ''}"><div><b${s.by === 'ai' ? ' data-no-i18n' : ''} title="${esc(s.wish)}">${esc(title)}</b><div class="muted small">${parts.map(t => `<span>${esc(t)}</span>`).join(' · ')}</div></div><div class="kd-hr">${i === v.adopted && s.by !== 'start' ? '<span class="pill ok">im Projekt</span>' : ''}${on ? '<span class="pill info">angezeigt</span>' : ''}</div></div>`);
      if (!on) $('.kd-hr', row).appendChild(this.btn('Zurück hierhin', '', () => this.quick(() => invoke('design_goto', { lib: App.lib || '', pro: this.pro, pcb: this.mode === 'pcb', n: i })), 'small', !!this.v.proposal && this.mode === 'sch'));
      box.appendChild(row);
    });
    l.appendChild(box);
    if (this.mode === 'sch') l.appendChild(this.seg([['on', 'Änderungen markieren'], ['off', 'Aus']], this.marks ? 'on' : 'off', x => { this.marks = x === 'on'; this.render(); }));
  },
  // kurze Schritte ohne KI
  async quick(call) {
    if (this.busy || this.waiting) return false;
    this.waiting = true;
    this.el.classList.add('wait');
    try { this.take(await call()); return true; }
    catch (e) { msg.warn(e && e.detail ? e.detail : String(e)); return false; }
    finally { this.waiting = false; this.el.classList.remove('wait'); }
  },

  // ------------------------------------------------------------ Schaltplan rechts
  schRight(r) {
    const p = this.v.proposal, pages = (p || this.v.sch).pages, lock = !!this.busy || !!p;
    const bar = h('<div class="kd-bar"><span class="muted">Seiten:</span><div class="kd-pages"></div><div class="r"></div></div>');
    $('.kd-pages', bar).append(this.seg(pages.map((x, i) => [x.id, `${i + 1}&nbsp; ${esc(this.pageName(x))}${x.changed && (p || this.preview()) ? '<i class="kd-dot"></i>' : ''}`, false, x.changed && (p || this.preview()) ? 'geändert' : '', false]), this.page, id => { this.page = id; this.sel.clear(); this.render(); }));
    const tip = p ? 'Bitte zuerst den Vorschlag zeichnen oder verwerfen.' : '';
    bar.insertBefore(this.btn('Neue Seite', 'plus', () => this.newPage(), '', lock, tip), $('.r', bar));
    const at = pages.findIndex(x => x.id === this.page);
    const ren = this.btn('', 'pencil', () => this.renamePage(pages[at]), 'icon-btn ghost', lock, tip || 'Seite umbenennen');
    const del = this.btn('', 'trash', () => this.removePage(pages[at]), 'icon-btn ghost', lock || at < 1, tip || (at < 1 ? 'Die erste Seite lässt sich nicht löschen' : 'Seite löschen'));
    $('.r', bar).append(ren, del);
    r.appendChild(bar);
    if (p) { this.proposalView(r, p); return; }
    const pre = this.preview(), s = this.step(), ran = ['ai', 'user'].includes(s.by);
    const b2 = h('<div class="kd-bar"><div class="kd-pills"></div><div class="r"></div></div>'), pills = $('.kd-pills', b2);
    if (ran) {
      const err = this.v.sch.findings.filter(f => f.severity === 'error').length;
      pills.appendChild(h(`<span class="pill ${err ? 'warn' : 'ok'}">${esc(err === 1 ? 'ERC: 1 Fehler' : `ERC: ${err} Fehler`)}</span>`));
    }
    pills.appendChild(h(pre ? '<span class="pill info">Vorschau, noch nicht gespeichert</span>' : '<span class="pill">Stand im Projekt</span>'));
    const n = this.v.sch.points.length + this.v.sch.findings.length + this.v.sch.faults.length;
    if (n) pills.appendChild(this.seg([['plan', 'Plan'], ['checks', `Prüfung ${n}`]], this.checks ? 'checks' : 'plan', x => { this.checks = x === 'checks'; this.render(); }));
    if (pre) $('.r', b2).append(this.btn('Verwerfen', '', () => this.discard('sch'), '', !!this.busy), this.btn('Ins Projekt übernehmen', 'check', () => this.adopt(), 'primary', !!this.busy || this.v.sch.faults.length > 0));
    r.appendChild(b2);
    if (this.checks && n) this.checkView(r); else this.picView(r, this.page, pages[at]);
  },
  proposalView(r, p) {
    const b = h('<div class="kd-bar"><b>Vorschlag prüfen</b><div class="r"></div></div>');
    $('.r', b).append(this.btn('Verwerfen', '', () => this.discard('proposal'), '', !!this.busy), this.btn('Schaltplan zeichnen', 'schematic', () => this.drawSch(), 'primary', !!this.busy || !p.ready, p.ready ? '' : 'Es fehlen noch Bauteile'));
    r.appendChild(b);
    const box = h('<div class="kd-p"></div>');
    // zuerst die Bauteile der gewählten Seite, neue und geänderte vor den übrigen
    const st = { own: ['ok', 'in der Bibliothek'], kicad: ['info', 'aus KiCad'], missing: ['warn', 'fehlt'] };
    const rows = p.rows.filter(x => x.page === this.page), some = rows.some(x => x.kind);
    const tab = (title, list) => {
      if (!list.length) return;
      const t = h(`<div><div class="kd-h">${esc(title)}</div><table><thead><tr><th>Referenz</th><th>Bauteil</th><th>Aufgabe</th><th>Status</th></tr></thead><tbody></tbody></table></div>`);
      list.forEach(x => {
        const row = document.createElement('tr');
        row.innerHTML = `<td data-no-i18n><b>${esc(x.ref)}</b></td><td data-no-i18n class="selectable">${esc(x.value)}<div class="muted small">${esc([x.symbol, x.footprint.split(':').pop()].filter(Boolean).join(' · ') || x.search)}</div></td><td data-no-i18n class="kd-role">${esc(x.role || x.reason)}</td><td><span class="row"><span class="pill ${st[x.source][0]}">${esc(st[x.source][1])}</span></span></td>`;
        if (x.source === 'missing') $('.row', row).appendChild(this.btn('Mit KI anlegen …', 'ai', () => this.createPart(x), 'small', !!this.busy));
        $('tbody', t).appendChild(row);
      });
      box.appendChild(t);
    };
    tab(some && rows.some(x => !x.kind) ? 'Neue und geänderte Bauteile' : 'Bauteile', some ? rows.filter(x => x.kind) : rows);
    if (some) tab('Unverändert', rows.filter(x => !x.kind));
    if (!rows.length) box.appendChild(h('<div class="muted">Auf dieser Seite sind keine Bauteile vorgesehen.</div>'));
    if (p.removed.length) box.appendChild(h(`<div><span class="kd-h">Entfällt:</span> <span data-no-i18n>${esc(p.removed.join(', '))}</span></div>`));
    this.pointTable(box, p.points);
    r.appendChild(box);
  },
  pointTable(box, points) {
    if (!points.length) return;
    const st = { ok: ['ok', 'passt'], hint: ['slow', 'Hinweis'], self: ['', 'selbst prüfen'] };
    const t = h('<div><div class="kd-h">Auslegung</div><table class="kd-pt"><thead><tr><th>Punkt</th><th>Ergebnis</th><th>Status</th><th></th></tr></thead><tbody></tbody></table></div>');
    points.forEach(x => {
      const row = document.createElement('tr');
      row.innerHTML = `<td><b>${esc(x.point)}</b>${x.ref ? `<div class="muted small" data-no-i18n>${esc(x.ref)}</div>` : ''}</td><td class="selectable"><b>${esc(I18N.lang === 'en' ? x.result : x.result.replace(/(\d)\.(\d)/g, '$1,$2'))}</b><div class="muted small">${esc(x.text)}</div></td><td><span class="pill ${(st[x.state] || st.self)[0]}">${esc((st[x.state] || st.self)[1])}</span></td><td class="kd-act"></td>`;
      const act = $('.kd-act', row), part = this.libPart(x.ref);
      if (x.state === 'hint' && !this.busy) act.appendChild(this.btn('Ergänzen', '', () => { const k = this.v.proposal ? 'proposal' : this.preview() ? 'change' : 'order'; this.texts[k] = `${this.texts[k] ? this.texts[k].trim() + '\n' : ''}${I18N.tr('Bitte ergänzen:')} ${x.ref ? x.ref + ', ' : ''}${I18N.tr(x.text || x.point)}`; this.tab = 'order'; this.render(); const a = $('#kd_' + k, this.el); if (a) a.focus(); }, 'small'));
      if (part && Parts.datasheetFile(part)) act.appendChild(this.btn('Datenblatt öffnen', '', () => Parts.openDatasheet(part), 'small'));
      $('tbody', t).appendChild(row);
    });
    box.appendChild(t);
  },
  libPart(ref) { const id = ref && this.v.sch.libs[ref]; return id ? Parts.all.find(p => partKey(p) === id) : null; },
  checkView(r) {
    const s = this.v.sch, box = h('<div class="kd-p"></div>');
    if (s.faults.length) box.appendChild(h(`<div class="kd-box bad"><b>Die Zeichnung stimmt nicht mit der Planung überein</b>${s.faults.map(t => `<div class="selectable">${esc(t)}</div>`).join('')}</div>`));
    this.pointTable(box, s.points);
    this.findTable(box, s.findings, 'Meldungen von KiCad (ERC)');
    box.appendChild(h(`<div class="muted small">${esc('Die Rechnungen prüft das Programm nach, die Annahmen dahinter stammen von der KI. Das ersetzt nicht deine eigene Prüfung mit dem Datenblatt.')}</div>`));
    r.appendChild(box);
  },
  findTable(box, list, title) {
    if (!list.length) return;
    box.appendChild(h(`<div><div class="kd-h">${esc(title)}</div><table><thead><tr><th>Meldung</th><th>Stelle</th><th>Art</th></tr></thead><tbody>${list.slice(0, 100).map(f => `<tr><td class="selectable" data-no-i18n>${esc(f.text)}</td><td class="selectable small" data-no-i18n>${f.items.slice(0, 3).map(esc).join('<br>')}</td><td><span class="pill ${f.severity === 'error' ? 'warn' : 'slow'}">${f.severity === 'error' ? (I18N.lang === 'en' ? 'Error' : 'Fehler') : 'Warnung'}</span></td></tr>`).join('')}</tbody></table></div>`));
  },

  // ------------------------------------------------------------ Bild mit Zoom, Auswahl und Ziehen
  async picView(r, what, page) {
    const box = h('<div class="kd-pic"><div class="kd-e"><div><span class="spin"></span></div></div></div>');
    box.classList.toggle('board', this.mode === 'pcb');
    r.appendChild(box);
    if (page && !page.parts && !this.busy && this.mode === 'sch') {
      box.innerHTML = `<div class="kd-e"><div>${icon('schematic')}<b>${esc('Diese Seite ist noch leer')}</b><div>${esc('Beschreibe links, was entstehen soll.')}</div></div></div>`;
      return;
    }
    const l = this.line(), key = [this.pro, this.mode, l.steps.length, l.current, this.step().at, this.step().wish, what].join('|'), gen = this.gen;
    let pic = this.pics.get(key);
    if (!pic) {
      try { pic = await invoke('design_picture', { lib: App.lib || '', pro: this.pro, what }); }
      catch (e) { if (box.isConnected) box.innerHTML = `<div class="kd-e"><div>${icon('alert')}<b>${esc('Kein Bild')}</b><div class="selectable">${esc(String(e))}</div></div></div>`; return; }
      if (this.pics.size > 30) this.pics.clear();
      this.pics.set(key, pic);
    }
    if (!box.isConnected || gen !== this.gen) return;
    this.canvas(box, pic);
  },
  canvas(box, pic) {
    const vb = (/viewBox="([^"]+)"/.exec(pic.svg) || [])[1];
    if (!vb) { box.innerHTML = ''; return; }
    const [vx, vy, vw, vh] = vb.trim().split(/\s+/).map(Number), pcb = this.mode === 'pcb';
    const NS = 'http://www.w3.org/2000/svg', mk = (n, a, p) => { const e = document.createElementNS(NS, n); Object.entries(a).forEach(([k, v]) => e.setAttribute(k, v)); if (p) p.appendChild(e); return e; };
    box.innerHTML = '';
    const wrap = h(`<div class="kd-in"><img src="${svgUrl(pic.svg)}" alt="" draggable="false"></div>`);
    const over = mk('svg', { viewBox: vb, class: 'kd-over' }, wrap);
    box.appendChild(wrap);
    // Ausschnitt: bei Schaltplänen die belegte Fläche, sonst die ganze Platine
    let f = [vx, vy, vx + vw, vy + vh];
    if (!pcb && pic.spots.length) { const m = 14; f = [Math.min(...pic.spots.map(s => s.rect[0])) - m, Math.min(...pic.spots.map(s => s.rect[1])) - m, Math.max(...pic.spots.map(s => s.rect[2])) + m, Math.max(...pic.spots.map(s => s.rect[3])) + m]; }
    else if (pcb) { const m = Math.max(vw, vh) * 0.06; f = [f[0] - m, f[1] - m, f[2] + m, f[3] + m]; }
    const key = `${this.pro}|${this.mode}|${pcb ? '' : this.page}`;
    let k, x, y;
    const apply = () => { wrap.style.width = vw * k + 'px'; wrap.style.height = vh * k + 'px'; wrap.style.transform = `translate(${x}px, ${y}px)`; };
    const fit = () => {
      const w = box.clientWidth, hh = box.clientHeight;
      if (!w || !hh) return;
      k = Math.min(w / (f[2] - f[0]), hh / (f[3] - f[1]), pcb ? 60 : 9);
      x = (w - (f[2] - f[0]) * k) / 2 - (f[0] - vx) * k; y = (hh - (f[3] - f[1]) * k) / 2 - (f[1] - vy) * k;
      this.zoom = null;
      apply();
    };
    const keep = () => { this.zoom = { key, k, x, y }; };
    if (this.zoom && this.zoom.key === key) { ({ k, x, y } = this.zoom); apply(); } else fit();
    if (window.ResizeObserver) new ResizeObserver(() => { if (!this.zoom || this.zoom.key !== key) fit(); }).observe(box);
    box.onwheel = e => {
      e.preventDefault();
      const r = box.getBoundingClientRect(), mx = e.clientX - r.left, my = e.clientY - r.top, n = Math.min(200, Math.max(1, k * (e.deltaY < 0 ? 1.2 : 1 / 1.2)));
      x = mx - (mx - x) * n / k; y = my - (my - y) * n / k; k = n;
      keep(); apply();
    };
    box.ondblclick = e => { if (!e.target.closest('.kd-s')) fit(); };
    box.onmousedown = e => {
      if (e.button !== 0 && e.button !== 1 || e.target.closest('.kd-s') || e.target.closest('.kd-tool')) return;
      e.preventDefault();
      const x0 = e.clientX - x, y0 = e.clientY - y;
      this.drag(ev => { x = ev.clientX - x0; y = ev.clientY - y0; keep(); apply(); });
    };
    // Markierung der letzten Änderung
    if (!pcb && this.marks && this.preview()) {
      (this.step().changes || []).filter(c => c.kind !== 'net' && c.kind !== 'removed').forEach((c, i, all) => {
        const s = pic.spots.find(q => q.ref === c.ref);
        if (!s || all.length > 24 || all.findIndex(q => q.ref === c.ref) !== i) return;
        mk('rect', { class: 'kd-mark', x: s.rect[0] - 1, y: s.rect[1] - 1, width: s.rect[2] - s.rect[0] + 2, height: s.rect[3] - s.rect[1] + 2, rx: 0.8 }, over);
        mk('text', { class: 'kd-mt', x: s.rect[0] - 1, y: s.rect[1] - 1.8, 'data-no-i18n': '' }, over).textContent = I18N.tr(c.kind === 'new' ? 'neu' : c.field === 'Value' ? `vorher ${c.before || '–'}` : 'geändert');
      });
    }
    const fixed = pcb ? new Set((this.v.pcb.job ? this.v.pcb.job.spots : []).filter(s => s.fixed).map(s => s.ref)) : null;
    const moving = pcb && !this.busy && !(this.step() || {}).tracks && this.v.pcb.job;
    pic.spots.forEach(s => {
      const q = mk('rect', { class: `kd-s${this.sel.has(s.ref) ? ' on' : ''}${fixed && fixed.has(s.ref) ? ' fix' : ''}`, x: s.rect[0], y: s.rect[1], width: s.rect[2] - s.rect[0], height: s.rect[3] - s.rect[1], rx: 0.3 }, over);
      mk('title', {}, q).textContent = `${s.ref} · ${s.value}`;
      q.onmousedown = e => {
        if (e.button !== 0 || this.busy) return;
        e.preventDefault(); e.stopPropagation();
        const sx = e.clientX, sy = e.clientY;
        let dx = 0, dy = 0, far = false;
        this.drag(ev => {
          dx = (ev.clientX - sx) / k; dy = (ev.clientY - sy) / k;
          far = far || Math.hypot(ev.clientX - sx, ev.clientY - sy) > 4;
          if (moving && far) q.setAttribute('transform', `translate(${dx} ${dy})`);
        }, () => {
          if (moving && far) { const j = this.v.pcb.job.spots.find(o => o.ref === s.ref); if (j) this.pin(s.ref, j.x + dx, j.y + dy, j.rot); return; }
          if (far) return;
          if (pcb) { const had = this.sel.has(s.ref); this.sel.clear(); if (!had) this.sel.add(s.ref); } else if (!this.sel.delete(s.ref)) this.sel.add(s.ref);
          this.render();
        });
      };
    });
    if (moving && this.sel.size) {
      const ref = [...this.sel][0], j = this.v.pcb.job.spots.find(o => o.ref === ref);
      if (j) {
        const t = h(`<div class="kd-tool"><b data-no-i18n>${esc(ref)}</b></div>`);
        t.append(this.btn('Drehen', 'refresh', () => this.pin(ref, j.x, j.y, (j.rot + 90) % 360), 'small'),
          this.btn(j.fixed ? 'Freigeben' : 'Festlegen', j.fixed ? 'x' : 'lock', () => j.fixed ? this.free(ref) : this.pin(ref, j.x, j.y, j.rot), 'small'));
        if (j.y > this.v.pcb.job.height / 2) t.classList.add('up');
        box.appendChild(t);
      }
    }
    box.appendChild(h('<div class="kd-hint muted small">Mausrad: zoomen · ziehen: verschieben · Doppelklick: einpassen</div>'));
  },
  drag(move, done) {
    const up = () => { document.removeEventListener('mousemove', move); document.removeEventListener('mouseup', up); if (done) done(); };
    document.addEventListener('mousemove', move);
    document.addEventListener('mouseup', up);
  },

  // ------------------------------------------------------------ Seiten
  pageCall(op, id, name) { return this.quick(() => invoke('design_page', { lib: App.lib || '', pro: this.pro, now: fmtDate(Date.now()), op, id, name })); },
  async newPage() {
    const f = await formDialog({ title: 'Neue Seite', text: 'Die Seite kommt als Unterblatt in den Schaltplan.', ok: 'Anlegen', fields: [
      { id: 'name', label: 'Name:', value: '', placeholder: 'z. B. Schnittstelle' },
      { id: 'how', label: 'Inhalt:', type: 'select', value: 'ai', options: [['ai', 'Mit KI zeichnen'], ['empty', 'Leere Seite']] }],
      validate: v => v.name.trim() ? null : 'Bitte einen Namen eingeben.' });
    if (!f || !await this.pageCall('add', '', f.name.trim())) return;
    this.page = this.v.sch.pages[this.v.sch.pages.length - 1].id;
    this.tab = 'order'; this.checks = false;
    this.render();
    if (f.how === 'ai') { const a = $('#kd_change, #kd_order', this.el); if (a) a.focus(); }
  },
  async renamePage(p) {
    const f = await formDialog({ title: 'Seite umbenennen', ok: 'Umbenennen', ic: 'pencil', fields: [{ id: 'name', label: 'Name:', value: p.name }], validate: v => v.name.trim() ? null : 'Bitte einen Namen eingeben.' });
    if (f && f.name.trim() !== p.name) await this.pageCall('rename', p.id, f.name.trim());
  },
  async removePage(p) {
    const ok = await dialog({ kind: 'warning', title: `Seite „${p.name}“ löschen?`, text: `${p.parts === 1 ? 'Auf der Seite ist 1 Bauteil.' : `Auf der Seite sind ${p.parts} Bauteile.`}\n\nIm Projekt verschwindet die Seite erst mit „Ins Projekt übernehmen“. Über den Verlauf kommst du zurück.`,
      buttons: [{ label: 'Seite löschen', value: true, danger: true }, { label: 'Abbrechen', value: false, primary: true }], defaultValue: false });
    if (ok) await this.pageCall('remove', p.id, '');
  },

  // ------------------------------------------------------------ Zeichnen, verwerfen, übernehmen
  async drawSch() {
    if (await this.run('Schaltplan zeichnen', this.v.proposal.wish, () => invoke('design_draw', { lib: App.lib, pro: this.pro, now: fmtDate(Date.now()) }), true)) { this.texts.proposal = ''; this.zoom = null; this.render(); }
  },
  async discard(what) {
    if (what !== 'proposal' && !await msg.ask(what === 'pcb' ? 'Die Vorschau des Layouts verwerfen? Das Projekt bleibt, wie es ist.' : 'Alle Änderungen seit der letzten Übernahme verwerfen? Das Projekt bleibt, wie es ist.', { title: 'Vorschau verwerfen', yes: 'Verwerfen', no: 'Abbrechen', defaultNo: true })) return;
    if (await this.quick(() => invoke('design_discard', { lib: App.lib || '', pro: this.pro, what }))) { this.setup = false; this.sel.clear(); this.checks = false; this.render(); }
  },
  async adopt() {
    const pcb = this.mode === 'pcb';
    const errs = this.line().findings.filter(f => f.severity === 'error').length, open = pcb && this.v.pcb.report ? this.v.pcb.report.open.length : 0;
    if ((errs || open) && !await msg.ask([errs ? `KiCad meldet noch ${errs} Fehler.` : '', open ? `Es fehlen noch ${open} Verbindungen.` : '', 'Trotzdem ins Projekt übernehmen?'].filter(Boolean).join('\n'), { title: 'Ins Projekt übernehmen', yes: 'Übernehmen', no: 'Abbrechen', defaultNo: true, kind: 'warning' })) return;
    let backup = '';
    if (!await this.quick(async () => { const r = await invoke('design_adopt', { lib: App.lib || '', pro: this.pro, pcb, now: fmtDate(Date.now()) }); backup = r.backup; return r.view; })) return;
    this.basis = null;
    Projects.reload().catch(() => {});
    status(`Ins Projekt übernommen, vorheriger Stand gesichert in ${backup}`);
    const next = await dialog({ kind: 'success', title: pcb ? 'Layout übernommen' : 'Schaltplan übernommen', text: `Der vorherige Stand ist gesichert:\n${backup}`, buttons: [{ label: pcb ? 'Layout in KiCad öffnen' : 'Schaltplan in KiCad öffnen', value: 'open' }, ...(pcb ? [] : [{ label: 'Weiter mit dem Layout', value: 'pcb' }]), { label: 'Schließen', value: '', primary: true }] });
    const base = this.pro.replace(/\.kicad_pro$/i, '');
    if (next === 'open') Projects.runKiCad(pcb ? 'pcbnew' : 'eeschema', [base + (pcb ? '.kicad_pcb' : '.kicad_sch')]);
    if (next === 'pcb') { this.mode = 'pcb'; this.tab = 'order'; this.loadBasis(); }
    this.render();
  },
  // fehlendes Bauteil mit KI anlegen; danach steht der Wunsch zum Einsetzen schon im Textfeld
  async createPart(x) {
    AiPart.after = s => {
      this.texts.proposal = I18N.tr(`${x.ref} ist jetzt als ${s.library}:${s.symbol} in der Bibliothek. Bitte einsetzen.`);
      this.render();
    };
    await AiPart.open(null, '', x.search || x.value);
    if (!AiPart.win) AiPart.after = null;
  },

  // ------------------------------------------------------------ Layout
  stage() { const s = this.step(); return !this.v.pcb.job || this.setup ? 1 : s && s.tracks ? 3 : 2; },
  pcbLeft(l) {
    const n = this.stage();
    if (n === 1) { this.pcbForm(l); return; }
    const v = this.v.pcb, s = this.step();
    if (v.stale) l.appendChild(h(`<div class="kd-box bad"><b>Der Schaltplan hat sich geändert</b><div>${esc('Diese Platzierung gehört zu einem älteren Schaltplan. Bitte unter „1 Auftrag“ neu platzieren.')}</div></div>`));
    if (s.by === 'ai' && s.summary) l.appendChild(h(`<div class="kd-ans selectable" data-no-i18n>${esc(s.summary)}</div>`));
    const w = h('<div><div class="kd-h">Ströme und Breiten</div><table class="kd-t"><thead><tr><th>Netz</th><th>Strom</th><th>Breite</th></tr></thead><tbody></tbody></table></div>');
    invoke('design_widths', { pro: this.pro }).then(list => {
      const mm = v => `${this.num(v)} mm`;
      $('tbody', w).innerHTML = (list || []).slice(0, 14).map(x => `<tr><td data-no-i18n><b>${esc(x.net.split('/').pop())}</b></td><td data-no-i18n>${esc(`${this.num(x.amps)} A`)}</td><td>${x.plane ? 'Fläche' : `<span data-no-i18n>${esc(mm(x.width))}</span>`}</td></tr>`).join('') + `<tr><td>Signale</td><td></td><td data-no-i18n>${esc(mm(v.job.rules.track))}</td></tr>`;
    }).catch(() => {});
    l.appendChild(w);
    if (n === 3) { const r = v.report || { open: [] }; l.appendChild(h(`<div class="muted small">${esc(`${r.tracks} Leiterbahnstücke, ${r.vias} Durchkontaktierungen, zusammen ${this.num(r.length, 0)} mm`)}</div>`)); if (r.open.length) l.appendChild(h(`<div class="kd-box bad"><b>${esc(r.open.length === 1 ? '1 offene Verbindung' : `${r.open.length} offene Verbindungen`)}</b><div data-no-i18n class="selectable">${esc(r.open.slice(0, 20).join(', '))}</div><div>${esc('Mehr Platz, mehr Lagen oder ein Verschieben der Bauteile hilft meist. Der Rest lässt sich in KiCad von Hand verlegen.')}</div></div>`)); }
    const fx = v.job.spots.filter(o => o.fixed);
    const fb = h('<div><div class="kd-h">Feste Positionen</div><div class="kd-sel"></div></div>');
    if (!fx.length) $('.kd-sel', fb).appendChild(h('<span class="muted">keine</span>'));
    fx.forEach(o => { const c = h(`<button class="pill info"${n === 3 ? ' disabled' : ' title="Freigeben"'}><span data-no-i18n>${esc(o.ref)}</span>${n === 3 ? '' : ' ×'}</button>`); c.onclick = () => this.free(o.ref); $('.kd-sel', fb).appendChild(c); });
    if (n === 2) {
      fb.appendChild(h(`<div class="muted small">${esc('Feste Bauteile verschiebt die KI nicht. Ziehen in der Vorschau legt ein Bauteil fest.')}</div>`));
      if (fx.length) fb.appendChild(this.btn('Übrige neu anordnen', 'refresh', () => this.move('Bauteile anordnen', { op: 'again' }), 'small'));
    }
    l.appendChild(fb);
    this.foot(l, 'place', 'Was soll geändert werden?', 'Zum Beispiel: LED näher an den Ausgang', `Ändern${this.price('change')}`, () => this.ai('place_change', 'change', 'place', 'Platzierung ändern', { layers: v.job.layers, width: 0, height: 0, rules: v.job.rules }), n === 3);
  },
  rules() {
    const f = this.form, o = (this.houses || []).find(x => x.id === f.house);
    return f.house === 'own' ? f.own : f.house === 'project' ? this.v.rules : o && o.rules[f.layers];
  },
  pcbForm(l) {
    const f = this.form, b = this.basis || { wait: true }, job = this.v.pcb.job;
    const row = (t, ...c) => { const r = h(`<div class="kd-row"><span>${esc(t)}</span><div class="row"></div></div>`); $('.row', r).append(...c); l.appendChild(r); return r; };
    l.append(h(`<label class="kd-h" for="kd_layout">${esc('Worauf kommt es an?')}</label>`), this.area('layout', 'Zum Beispiel: Eingang links, Ausgang rechts, Befestigungslöcher M3 in den Ecken', 4));
    const inp = k => { const i = h(`<input class="field kd-n" id="kd_${k}" value="${esc(f[k])}" inputmode="decimal" autocomplete="off">`); i.oninput = () => { f[k] = i.value; }; return i; };
    row('Größe:', inp('width'), h('<span>×</span>'), inp('height'), h('<span class="muted">mm</span>'));
    row('Lagen:', this.select('kdLayers', DESIGN_LAYERS.map(n => [n, String(n)]), f.layers, v => { f.layers = Number(v); this.render(); }));
    const own = () => { f.house = 'own'; f.own = f.own || { ...((this.houses[0] || {}).rules || {})[f.layers] }; };
    row('Designregeln:', this.select('kdHouse', [...(this.houses || []).map(x => [x.id, x.name]), ...(this.v.rules ? [['project', 'Aus dem Projekt']] : []), ['own', 'Eigene Werte']], f.house, v => { if (v === 'own') own(); else f.house = v; this.render(); }));
    const r = this.rules();
    if (f.house === 'own') {
      const g = h('<div class="kd-own"></div>');
      [['clearance', 'Abstand'], ['track', 'Breite'], ['drill', 'Bohrung'], ['via', 'Via-Durchmesser'], ['edge', 'Abstand zum Rand']].forEach(([k, t]) => { const n = h(`<label><span>${esc(t)}</span><input class="field kd-n" value="${esc(this.num(r[k], 3))}" inputmode="decimal" autocomplete="off"><span class="muted">mm</span></label>`); $('input', n).onchange = e => { const v = this.read(e.target.value); if (isNaN(v) || v < 0) { e.target.value = this.num(r[k], 3); return; } r[k] = v; }; g.appendChild(n); });
      l.appendChild(g);
    } else if (r) {
      const o = this.houses.find(x => x.id === f.house);
      l.appendChild(h(`<div class="muted small">${esc(`Abstand ${this.num(r.clearance, 3)} mm, Breite ab ${this.num(r.track, 3)} mm, Bohrung ${this.num(r.drill, 3)} mm.`)}${o ? ` <span>${esc('Mit etwas Reserve zu den Mindestwerten.')}</span> <a href="#" data-href="${esc(o.url)}">${esc(`Quelle, Stand ${o.date}`)}</a>` : ''}</div>`));
    }
    row('Leiterbahnen:', this.select('kdTracks', [['auto', 'Mit Autorouter'], ['power', 'Nur Versorgung verlegen'], ['none', 'Nur platzieren']], f.tracks, v => { f.tracks = v; }));
    if (b.error) l.appendChild(h(`<div class="kd-box bad selectable">${esc(b.error)}</div>`));
    else if (!b.wait) {
      const none = b.none || [];
      l.appendChild(h(`<div class="kd-box${none.length || !b.parts ? ' bad' : ''}">${esc(!b.parts ? 'Der gespeicherte Schaltplan enthält noch keine Bauteile.' : `Grundlage ist der gespeicherte Schaltplan: ${b.parts} Bauteile, ${b.nets} Netze, ${b.pages === 1 ? '1 Seite' : `${b.pages} Seiten`}.`)}${none.length ? `<div>${esc('Ohne Footprint:')} <span data-no-i18n>${esc(none.slice(0, 20).join(', '))}</span></div>` : ''}${this.v.sch.current !== this.v.sch.adopted ? `<div>${esc('Die offene Vorschau des Schaltplans zählt erst nach dem Übernehmen.')}</div>` : ''}</div>`));
      const first = this.v.pcb.steps[this.v.pcb.adopted];
      if (!job && first) l.appendChild(h(`<div class="kd-box">${esc('Im Projekt gibt es schon ein Layout. Die Platzierung beginnt neu, ersetzt wird es erst beim Übernehmen. Der alte Stand wird gesichert.')}</div>`));
    }
    const go = this.btn(`Platzierung vorschlagen${this.price('pcb')}`, 'ai', () => this.place(), 'primary kd-go', b.wait || !!b.error || !b.parts || !!(b.none || []).length);
    l.appendChild(h('<div class="kd-foot"></div>')).appendChild(go);
  },
  async place() {
    const f = this.form, w = this.read(f.width), hh = this.read(f.height), r = this.rules();
    if ([w, hh].some(v => isNaN(v) || v < 5 || v > 500)) { msg.warn('Bitte Breite und Höhe zwischen 5 und 500 mm eintragen.'); return; }
    await this.ai('place', 'pcb', 'layout', 'Platzierung vorschlagen', { width: w, height: hh, layers: f.layers, rules: r, tracks: f.tracks });
  },
  // Schritte ohne KI: fest, frei, neu anordnen, verlegen
  move(title, step) { return this.run(title, '', () => invoke('design_layout', { lib: App.lib || '', pro: this.pro, now: fmtDate(Date.now()), step })); },
  async pin(ref, x, y, rot) { await this.move('Bauteil festlegen', { op: 'pin', ref, x, y, rot }); },
  async free(ref) { this.sel.delete(ref); await this.move('Bauteil freigeben', { op: 'free', ref }); },
  pcbRight(r) {
    const v = this.v.pcb, n = this.stage(), s = this.step();
    // fertig verlegter Stand, der aus dieser Platzierung entstanden ist
    const routed = n === 2 ? v.steps.map((x, i) => [x, i]).filter(([x]) => x.tracks && x.from === v.current).pop() : null;
    const bar = h('<div class="kd-bar"><span class="muted">Schritte:</span></div>');
    const lay = this.seg([['1', '1&nbsp; Auftrag'], ['2', '2&nbsp; Platzierung', !v.job], ['3', '3&nbsp; Leiterbahnen', n !== 3 && !routed]], String(n), x => {
      if (x === '1') { this.setup = true; const j = v.job; if (j) { Object.assign(this.form, { width: this.num(j.width), height: this.num(j.height), layers: j.layers }); } this.render(); }
      else if (x === '2') { this.setup = false; if (s.tracks) this.quick(() => invoke('design_goto', { lib: App.lib || '', pro: this.pro, pcb: true, n: s.from })); else this.render(); }
      else { this.setup = false; if (s.tracks) this.render(); else if (routed) this.quick(() => invoke('design_goto', { lib: App.lib || '', pro: this.pro, pcb: true, n: routed[1] })); }
    });
    if (this.busy) $$('button', lay).forEach(b => b.disabled = true);
    bar.appendChild(lay);
    r.appendChild(bar);
    if (!v.steps.length) {
      r.appendChild(h(`<div class="kd-e"><div>${icon('board')}<b>${esc('Noch kein Layout')}</b><div>${esc('Lege links Größe, Lagen und Designregeln fest.')}</div></div></div>`));
      return;
    }
    const b2 = h('<div class="kd-bar"><div class="kd-pills"></div><div class="r"></div></div>'), pills = $('.kd-pills', b2), act = $('.r', b2), pre = this.preview();
    const errs = v.findings.filter(f => f.severity === 'error').length;
    if (v.job && n !== 1) {
      if (n === 2) pills.append(h('<b>Platzierung prüfen</b>'), h('<span class="pill info">noch keine Leiterbahnen</span>'));
      pills.appendChild(h(`<span class="pill ${errs ? 'warn' : 'ok'}">${esc(errs === 1 ? 'DRC: 1 Fehler' : `DRC: ${errs} Fehler`)}</span>`));
      if (n === 3) { const o = v.report ? v.report.open.length : 0; pills.appendChild(h(`<span class="pill ${o ? 'warn' : 'ok'}">${esc(o ? (o === 1 ? '1 offene Verbindung' : `${o} offene Verbindungen`) : 'keine offenen Verbindungen')}</span>`)); }
      if (n === 3) pills.appendChild(h(pre ? '<span class="pill info">Vorschau, noch nicht gespeichert</span>' : '<span class="pill">Stand im Projekt</span>'));
    } else pills.appendChild(h(pre ? '<span class="pill info">Vorschau, noch nicht gespeichert</span>' : '<span class="pill">Stand im Projekt</span>'));
    const sw = bar.appendChild(h('<div class="r"></div>'));
    sw.appendChild(this.seg([['top', 'Oben'], ['bottom', 'Unten']], this.side, x => { this.side = x; this.render(); }));
    if (v.findings.length && n !== 1) sw.appendChild(this.seg([['plan', 'Bild'], ['checks', `Prüfung ${v.findings.length}`]], this.checks ? 'checks' : 'plan', x => { this.checks = x === 'checks'; this.render(); }));
    act.appendChild(this.btn('3D-Ansicht', '', () => showBoard(v.file), '', !!this.busy));
    if (n !== 1 && v.job) {
      if (pre) act.appendChild(this.btn('Verwerfen', '', () => this.discard('pcb'), '', !!this.busy));
      const only = this.form.tracks === 'none';
      if (n === 2) act.appendChild(this.btn('Leiterbahnen verlegen', 'board', () => this.move('Leiterbahnen verlegen', { op: 'route', tracks: this.form.tracks === 'power' ? 'power' : 'auto' }), only ? '' : 'primary', !!this.busy || v.stale));
      if (pre && (n === 3 || only)) act.appendChild(this.btn('Ins Projekt übernehmen', 'check', () => this.adopt(), 'primary', !!this.busy || v.stale));
    }
    r.appendChild(b2);
    if (this.checks && v.findings.length && n !== 1) { const box = h('<div class="kd-p"></div>'); this.findTable(box, v.findings, 'Meldungen von KiCad (DRC)'); r.appendChild(box); }
    else this.picView(r, this.side);
  },
};
