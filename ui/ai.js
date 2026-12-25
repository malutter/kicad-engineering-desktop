// Bauteil mit KI anlegen: Fenster (Eingabe, Fortschritt, Rückfrage, Vorschau, Ergebnis) und der Bereich „KI-Zugriff“ in den Einstellungen.
// Der Ablauf selbst steckt in src-tauri/src/ai.rs. In die Bibliothek geschrieben wird erst nach „Speichern“ in der Vorschau.
const AI_KEYS_URL = 'https://platform.claude.com/settings/keys';
const AI_BILLING_URL = 'https://platform.claude.com/settings/billing';

// Fehlercode -> [Titel, Hinweis, Knöpfe]; Knöpfe: settings (KI-Zugriff öffnen), billing (Abrechnung öffnen), show (vorhandenes Bauteil zeigen)
const AI_ERRORS = {
  no_key: ['Kein API-Schlüssel hinterlegt', 'Für die Neuanlage mit KI braucht das Programm einen API-Schlüssel von Claude. Er wird in den Einstellungen unter „KI-Zugriff“ eingetragen.', ['settings']],
  key_read: ['Der API-Schlüssel ist nicht lesbar', 'Der gespeicherte Schlüssel lässt sich mit diesem Windows-Benutzerkonto nicht entschlüsseln. Bitte neu eintragen.', ['settings']],
  key: ['Der API-Schlüssel ist ungültig', 'Claude hat den Schlüssel abgelehnt. Wurde er gelöscht oder nicht vollständig kopiert? Bitte neu eintragen.', ['settings']],
  credit: ['Das Nutzungsguthaben ist aufgebraucht', 'Das Konto bei Claude hat kein Guthaben mehr. Nach dem Aufladen geht es sofort weiter.', ['billing']],
  limit: ['Das Ausgabenlimit ist erreicht', 'Im Konto bei Claude ist ein Ausgabenlimit gesetzt und erreicht. Es lässt sich dort anheben oder läuft mit dem nächsten Zeitraum ab.', ['billing']],
  rate: ['Zu viele Anfragen', 'Claude nimmt von diesem Konto gerade keine weiteren Anfragen an. Bitte in einigen Minuten erneut versuchen.', []],
  denied: ['Kein Zugriff', 'Der Schlüssel darf dieses Modell oder diese Funktion nicht verwenden. Bitte die Rechte des Schlüssels im Konto bei Claude prüfen oder ein anderes Modell wählen.', ['settings']],
  model: ['Das Modell ist nicht verfügbar', 'Das gewählte Modell steht diesem Konto nicht zur Verfügung. Bitte in den Einstellungen ein anderes wählen.', ['settings']],
  too_large: ['Die Anfrage ist zu groß', 'Datenblatt und Bibliothek passen zusammen nicht in eine Anfrage.', []],
  overloaded: ['Claude ist überlastet', 'Der Dienst ist gerade ausgelastet. Bitte in einigen Minuten erneut versuchen.', []],
  api: ['Claude meldet einen Fehler', 'Die Anfrage konnte nicht verarbeitet werden. Die Meldung steht unten.', []],
  timeout: ['Keine Antwort von Claude', 'Die Verbindung wurde wegen Zeitüberschreitung beendet. Bitte erneut versuchen.', []],
  offline: ['Keine Verbindung zu Claude', 'Bitte die Internetverbindung, Firewall und Proxy prüfen.', []],
  cancelled: ['Abgebrochen', 'Die Neuanlage wurde abgebrochen.', []],
  md_missing: ['Die MD-Dateien fehlen', 'Der eingestellte Ordner mit den MD-Dateien kann nicht gelesen werden. Bitte den Pfad prüfen oder auf die mitgelieferten Dateien zurücksetzen.', ['settings']],
  bad_number: ['Keine gültige LCSC-Nummer', 'Eine LCSC-Nummer beginnt mit C, danach folgen nur Ziffern, zum Beispiel C25744.', []],
  duplicate: ['Das Bauteil ist schon in der Bibliothek', 'Die LCSC-Nummer oder Herstellernummer gehört schon zu diesem Bauteil:', ['show']],
  slot: ['Das vorhandene Bauteil passt nicht', 'Bei diesem Bauteil lässt sich die Quelle nicht eintragen.', []],
  lcsc_unknown: ['LCSC kennt die Nummer nicht', 'Bitte die Nummer auf der Produktseite von LCSC prüfen.', []],
  lcsc: ['Keine Daten von LCSC', 'Die Abfrage bei LCSC ist fehlgeschlagen. Bitte erneut versuchen.', []],
  rejected: ['Die KI hat das Bauteil abgelehnt', 'Begründung:', []],
  cost_cap: ['Die Kostengrenze ist erreicht', 'Der Auftrag wurde beendet, weil er die Kostengrenze pro Bauteil erreicht hat.', []],
  no_result: ['Kein vollständiges Ergebnis', 'Die KI hat den Auftrag nicht zu Ende geführt. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  refusal: ['Claude hat die Anfrage nicht bearbeitet', 'Die Anfrage wurde aus Sicherheitsgründen abgelehnt. Bitte erneut versuchen oder ein anderes Modell wählen.', ['settings']],
  file: ['Datei nicht lesbar oder schreibbar', 'Der Zugriff auf eine Datei ist fehlgeschlagen.', []],
};
// Einzelheiten, die nur der Fehlersuche dienen und nicht angezeigt werden
const AI_QUIET = ['no_key', 'key_read', 'cancelled', 'cost_cap', 'no_result', 'too_large', 'bad_number'];

const AI_STEPS = [
  ['access', 'KI-Zugriff und MD-Dateien'],
  ['duplicate', 'Duplikate in der Bibliothek'],
  ['lcsc', 'Daten von LCSC'],
  ['mouser', 'Daten von Mouser'],
  ['datasheet', 'Datenblatt'],
  ['ai', 'Vorlage, Footprint und fehlende Felder'],
  ['check', 'Ergebnis geprüft'],
];

const AiPart = {
  win: null,       // offenes Fenster
  job: 0,          // Nummer des laufenden Auftrags
  view: '',        // form | run | ask | error | preview | saving | done
  form: null,      // letzte Eingaben

  usd(v) { const n = Number(v || 0); return '$' + (n > 0 && n < 0.01 ? Math.max(n, 0.0001).toFixed(4) : n.toFixed(2)); },   // Haiku kostet oft unter einem Cent
  error(e) { return e && e.code ? e : { code: 'api', detail: String((e && e.message) || e || '') }; },
  parseNo(t) { const m = String(t || '').trim().match(/^(?:https?:\/\/\S*?[_/])?(C\d{2,10})(?:\.html\S*)?$/i); return m ? m[1].toUpperCase() : ''; },
  modelName(s) { return s.model === 'auto' ? 'Automatisch' : (s.models.find(x => x.id === s.model) || {}).name || s.model; },
  // Ab der 2. Quelle: belegt, wenn eines der Felder gefüllt ist
  used(p, n) { return altSources(p).some(a => a.n === n); },

  // ------------------------------------------------------------ Fenster
  async open(p) {
    if (this.win) return;
    if (!App.lib) { msg.warn('Es ist noch kein Bibliotheksordner eingestellt.'); return; }
    if (!await LibDesk.confirmLeave()) return;
    if (LibDesk.cur) LibDesk.select(LibDesk.cur, true);
    let st;
    try { st = await invoke('ai_status', { now: fmtDate(Date.now()) }); }
    catch (e) { msg.error(String(e)); return; }
    if (!st.has_key || !st.md_ok) { this.shortError(st.has_key ? 'md_missing' : 'no_key', st.has_key ? st.md_path : ''); return; }
    this.status = st;
    this.form = { lcsc: '', slot: 1, part: p || null };
    const w = h(`<div class="backdrop"><div class="dialog ai-dlg" role="dialog"><div class="ai-head"><span class="ai-ic">${icon('ai')}</span><div><div class="d-title">Bauteil mit KI anlegen</div><div class="ai-sub muted small"></div></div></div><div class="ai-body"></div><div class="d-buttons"></div></div></div>`);
    this.win = w;
    this.onKey = e => {
      if (e.key !== 'Escape' || $('#modalLayer').lastElementChild !== w) return;
      e.preventDefault(); e.stopPropagation();
      if (this.view === 'form' || this.view === 'error' || this.view === 'done') this.close();
      else if (this.view === 'preview') this.discard();
    };
    document.addEventListener('keydown', this.onKey, true);
    $('#modalLayer').appendChild(w);
    this.showForm();
  },
  close() {
    clearInterval(this.timer);
    document.removeEventListener('keydown', this.onKey, true);
    if (this.win) this.win.remove();
    this.win = null; this.view = ''; this.job = 0; this.result = null;
  },
  // Inhalt wechseln; buttons: [{label, fn, primary, danger, left, disabled}]
  show(view, sub, body, buttons, wide) {
    this.view = view;
    $('.dialog', this.win).classList.toggle('ai-wide', !!wide);
    $('.ai-sub', this.win).textContent = sub || '';
    const b = $('.ai-body', this.win);
    b.innerHTML = '';
    b.append(...[].concat(body));
    b.scrollTop = 0;
    const bar = $('.d-buttons', this.win);
    bar.innerHTML = '';
    let first = null;
    buttons.forEach(x => {
      const n = h(`<button class="btn${x.primary ? ' primary' : ''}${x.danger ? ' danger' : ''}"${x.left ? ' style="margin-right:auto"' : ''}>${esc(x.label)}</button>`);
      n.disabled = !!x.disabled;
      n.onclick = x.fn;
      bar.appendChild(n);
      if (x.primary) first = n;
    });
    // In der Vorschau ist „Speichern“ nicht vorgewählt, damit die Eingabetaste nicht aus Versehen speichert
    if (view === 'preview') { b.tabIndex = -1; b.focus(); } else if (first && !first.disabled) first.focus();
    return b;
  },
  toSettings() { this.close(); App.go('settings'); setTimeout(() => { const c = $('#aiCard'); if (c) c.scrollIntoView({ block: 'start' }); }, 150); },

  // ------------------------------------------------------------ Eingabe
  showForm() {
    const f = this.form;
    const el = h(`<div class="ai-form">
      <label class="ai-l"><span>LCSC-Nummer:</span><input class="field" id="aiNo" value="${esc(f.lcsc)}" placeholder="z. B. C25744" spellcheck="false" autocomplete="off"></label>
      <div class="ai-l"><span>Art:</span><div class="seg" id="aiSlot"><button data-n="1">Neuanlage</button><button data-n="2">2. Quelle</button><button data-n="3">3. Quelle</button></div></div>
      <div class="ai-pick" id="aiPick"><label class="ai-l"><span>Vorhandenes Bauteil:</span><input class="field" id="aiFind" placeholder="Name, Wert, MPN oder LCSC-Nummer suchen" spellcheck="false" autocomplete="off"></label><div class="ai-list" id="aiList" role="listbox"></div></div>
      <div class="info-box" id="aiInfo"></div>
      <div class="warn-text small ai-err" id="aiErr"></div></div>`);
    const no = $('#aiNo', el), find = $('#aiFind', el), list = $('#aiList', el), err = $('#aiErr', el);
    const problem = part => f.slot === 1 ? '' : this.used(part, f.slot) ? `${f.slot}. Quelle belegt` : f.slot === 3 && !this.used(part, 2) ? 'noch keine 2. Quelle' : '';
    const rows = () => {
      const q = find.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      const hay = p => [p.symbol, p.library, prop(p, 'Value'), prop(p, 'MPN'), prop(p, 'LCSC'), prop(p, 'Manufacturer'), prop(p, 'Description')].join(' ').toLowerCase();
      let ps = Parts.all.filter(p => { const t = hay(p); return q.every(x => t.includes(x)); });
      const n = ps.length;
      ps = ps.slice(0, 60);
      if (f.part && !q.length && !ps.includes(f.part)) ps.unshift(f.part);
      list.innerHTML = '';
      ps.forEach(p => {
        const bad = problem(p);
        const r = h(`<div class="ai-it${f.part === p ? ' on' : ''}${bad ? ' off' : ''}" role="option"><span class="ai-n"><b data-no-i18n>${esc(p.symbol)}</b><span class="muted small" data-no-i18n>${esc([p.library, prop(p, 'Manufacturer'), prop(p, 'MPN')].filter(Boolean).join(' · '))}</span></span>${bad ? `<span class="muted small">${esc(bad)}</span>` : ''}</div>`);
        if (!bad) { r.onclick = () => { f.part = p; $$('.ai-it', list).forEach(x => x.classList.toggle('on', x === r)); err.textContent = ''; }; r.ondblclick = start; }
        list.appendChild(r);
      });
      if (!n) list.appendChild(h('<div class="muted small ai-none">Keine Bauteile gefunden</div>'));
      else if (n > 60) list.appendChild(h(`<div class="muted small ai-none">${esc(`${n - 60} weitere, bitte die Suche eingrenzen`)}</div>`));
    };
    const setSlot = n => {
      f.slot = n;
      if (f.part && problem(f.part)) f.part = null;
      $$('#aiSlot button', el).forEach(b => b.classList.toggle('on', Number(b.dataset.n) === n));
      $('#aiPick', el).hidden = n === 1;
      $('#aiInfo', el).innerHTML = paras(n === 1
        ? 'Das Programm prüft auf Duplikate, holt die Daten von LCSC und Mouser und lädt das Datenblatt. Gibt es ein ähnliches Bauteil, übernimmt es dessen Symbol und füllt die Felder selbst. Die KI ergänzt nur, was fehlt. Muss sie zeichnen oder wird es teurer als eingestellt, fragt das Programm vorher.'
        : 'Die KI vergleicht Gehäuse und Pinbelegung beider Datenblätter. Passen sie, kommen nur die Felder der weiteren Quelle zum vorhandenen Symbol dazu.',
      'Gespeichert wird erst, wenn du die Vorschau bestätigst.', `Modell: ${this.modelName(this.status)} · Kostengrenze ${this.usd(this.status.max_cost)} pro Bauteil`);
      err.textContent = '';
      if (n !== 1) { rows(); const on = $('.ai-it.on', list); if (on) on.scrollIntoView({ block: 'nearest' }); }
    };
    const start = () => {
      f.lcsc = this.parseNo(no.value);
      if (!f.lcsc) { err.textContent = no.value.trim() ? 'Eine LCSC-Nummer beginnt mit C, danach folgen nur Ziffern, zum Beispiel C25744.' : 'Bitte die LCSC-Nummer eintragen.'; no.focus(); return; }
      if (f.slot !== 1 && !f.part) { err.textContent = 'Bitte das vorhandene Bauteil auswählen.'; find.focus(); return; }
      if (Tools.running) { err.textContent = 'Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'; return; }
      this.run();
    };
    $$('#aiSlot button', el).forEach(b => b.onclick = () => setSlot(Number(b.dataset.n)));
    find.addEventListener('input', rows);
    no.addEventListener('input', () => { err.textContent = ''; });
    [no, find].forEach(i => i.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); start(); } }));
    this.show('form', 'Aus einer LCSC-Nummer entstehen Symbol, Footprint und Felder', el, [{ label: 'Starten', primary: true, fn: start }, { label: 'Abbrechen', fn: () => this.close() }]);
    setSlot(f.slot);
    no.focus(); no.select();
  },

  // ------------------------------------------------------------ Ablauf
  async run() {
    const f = this.form;
    this.steps = {}; this.logs = []; this.spent = 0; this.cancelling = false;
    this.t0 = Date.now();
    this.job = 0;
    this.showRun();
    const w = this.win;
    let r, bad;
    try {
      r = await invoke('ai_start', { req: {
        lib: App.lib, lcsc: f.lcsc, slot: f.slot, library: f.slot === 1 ? '' : f.part.library, symbol: f.slot === 1 ? '' : f.part.symbol,
        qty: Tools.priceQty(), now: fmtDate(Date.now()), lang: I18N.lang === 'en' ? 'en' : 'de',
      } });
    } catch (e) { bad = this.error(e); }
    clearInterval(this.timer);
    if (this.win !== w) return;
    if (bad) { if (bad.code === 'cancelled') { this.showForm(); status('Neuanlage mit KI abgebrochen, nichts gespeichert'); } else this.showError(bad); return; }
    this.result = r;
    this.showPreview();
  },
  runSub() {
    const f = this.form;
    return f.slot === 1 ? `${f.lcsc} · Neuanlage` : `${f.lcsc} · ${f.slot}. Quelle für ${f.part.symbol}`;
  },
  showRun() {
    const el = h(`<div class="ai-run"><div class="ai-steps">${AI_STEPS.map(([k, t]) => `<div class="ai-step" data-s="${k}"><span class="ai-st"></span><span class="ai-t">${esc(t)}</span><span class="ai-x muted small"></span></div>`).join('')}</div>
      <div class="ai-log" id="aiLog" hidden></div><div class="ai-meter muted small"><span id="aiTime"></span><span id="aiCost"></span></div></div>`);
    this.show('run', this.runSub(), el, [{ label: 'Abbrechen', fn: e => {
      this.cancelling = true;
      e.target.disabled = true; e.target.textContent = 'Wird abgebrochen …';
      invoke('ai_cancel');
    } }]);
    if (this.cancelling) $('.d-buttons .btn', this.win).disabled = true;
    AI_STEPS.forEach(([k]) => this.drawStep(k));
    this.drawLog();
    const tick = () => {
      const s = Math.floor((Date.now() - this.t0) / 1000), t = $('#aiTime', el);
      t.textContent = `Dauer: ${Math.floor(s / 60)}:${pad2(s % 60)}`;
      $('#aiCost', el).textContent = this.spent ? `Kosten bisher: etwa ${this.usd(this.spent)}` : '';
    };
    clearInterval(this.timer);
    this.timer = setInterval(tick, 500);
    tick();
  },
  drawStep(k) {
    const r = this.win && $(`.ai-step[data-s="${k}"]`, this.win);
    if (!r) return;
    const s = this.steps[k] || {};
    r.className = 'ai-step' + (s.state ? ' ' + s.state : '');
    $('.ai-st', r).innerHTML = s.state === 'ok' ? icon('check') : s.state === 'warn' ? icon('alert') : s.state === 'run' ? '<span class="spin"></span>' : '';
    $('.ai-x', r).textContent = s.text || '';
  },
  drawLog() {
    const l = this.win && $('#aiLog', this.win);
    if (!l) return;
    l.hidden = !this.logs.length;
    l.innerHTML = this.logs.map(t => `<div>${esc(t)}</div>`).join('');
    l.scrollTop = l.scrollHeight;
  },
  onProgress(p) {
    if (!this.win || !p) return;
    if (p.step === 'start') { this.job = p.id; return; }
    if (p.id !== this.job) return;
    if (p.usd) this.spent = p.usd;
    if (p.state === 'log') { if (this.logs[this.logs.length - 1] !== p.text) this.logs.push(p.text); this.drawLog(); return; }
    if (p.state === 'busy') return;
    this.steps[p.step] = { state: p.state, text: p.text };
    this.drawStep(p.step);
  },

  // ------------------------------------------------------------ Rückfrage: Bibliothek
  onAsk(a) {
    if (!this.win || !a || a.id !== this.job || this.cancelling) return;
    clearInterval(this.timer);
    const sug = (a.suggestions || []).filter(x => a.libraries.includes(x));
    const others = a.libraries.filter(x => !sug.includes(x));
    const opt = (v, t, on) => `<label class="ai-opt"><input type="radio" name="aiLib" value="${esc(v)}"${on ? ' checked' : ''}><span>${t}</span></label>`;
    const el = h(`<div class="ai-ask"><div class="ai-reason" data-no-i18n>${esc(a.reason)}</div>
      ${sug.map((x, i) => opt('=' + x, `<span data-no-i18n>${esc(x)}</span>`, !i)).join('')}
      ${opt('other', 'Andere Bibliothek:', !sug.length && !a.new_library)}<select class="field ai-ind" id="aiOther">${others.map(x => `<option data-no-i18n>${esc(x)}</option>`).join('')}</select>
      ${opt('new', 'Neue Bibliothek anlegen:', !sug.length && !!a.new_library)}<input class="field ai-ind" id="aiNew" value="${esc(a.new_library || '')}" spellcheck="false" autocomplete="off">
      <div class="warn-text small ai-err" id="aiErr"></div></div>`);
    const mark = v => { $$('input[name="aiLib"]', el).forEach(i => { if (i.value === v) i.checked = true; }); };
    $('#aiOther', el).onchange = () => mark('other');
    $('#aiNew', el).oninput = () => mark('new');
    this.show('ask', 'Keine vorhandene Bibliothek passt. In welche soll das Bauteil?', el, [
      { label: 'Weiter', primary: true, fn: () => {
        const v = ($('input[name="aiLib"]:checked', el) || {}).value || '';
        const n = v === 'new' ? $('#aiNew', el).value.trim() : v === 'other' ? $('#aiOther', el).value : v.slice(1);
        if (!n) { $('#aiErr', el).textContent = 'Bitte einen Namen eingeben.'; return; }
        if (v === 'new' && /[\s":/\\]/.test(n)) { $('#aiErr', el).textContent = 'Bitte keine Leerzeichen und keine " : / \\ verwenden.'; return; }
        invoke('ai_answer', { id: a.id, text: n });
        this.showRun();
      } },
      { label: 'Abbrechen', fn: () => { this.cancelling = true; invoke('ai_cancel'); this.showRun(); } },
    ]);
  },

  // ------------------------------------------------------------ Rückfrage: Zeichnen, Kosten, Footprint von EasyEDA/LCSC
  onConfirm(a) {
    if (!this.win || !a || a.id !== this.job || this.cancelling) return;
    clearInterval(this.timer);
    const cost = a.usd ? `Geschätzte Kosten für dieses Bauteil: etwa ${this.usd(a.usd)}` : '';
    const spent = a.spent > 0 ? `Kosten bisher: etwa ${this.usd(a.spent)}` : '';
    const answer = v => { invoke('ai_answer', { id: a.id, text: v }); this.showRun(); };
    const stop = { label: 'Abbrechen', fn: () => { this.cancelling = true; invoke('ai_cancel'); this.showRun(); } };
    const page = (title, texts, buttons, extra) => {
      const el = h(`<div class="ai-error"><div class="d-icon warning">${icon('alert')}</div><div class="ai-et"><div class="d-title">${esc(title)}</div>${paras(...texts.filter(Boolean))}${extra || ''}${[cost, spent].filter(Boolean).map(t => `<div class="muted small ai-c">${esc(t)}</div>`).join('')}</div></div>`);
      this.show('ask', this.runSub(), el, buttons);
    };
    if (a.kind === 'easyeda') {
      page('Footprint von EasyEDA/LCSC übernehmen?', [
        'Weder die Bibliothek noch KiCad haben einen passenden Footprint. Das Programm kann nachsehen, ob es bei EasyEDA/LCSC einen zu dieser LCSC-Nummer gibt.',
        'Quelle und Links stehen danach im Footprint. EasyEDA erlaubt die Nutzung ausdrücklich nur in EasyEDA selbst, zur Nutzung in KiCad gibt es keine Aussage. Ohne EasyEDA zeichnet die KI den Footprint, davor kommt noch ein Hinweis mit den Kosten.',
      ], [{ label: 'Bei EasyEDA/LCSC suchen', primary: true, fn: () => answer('yes') }, { label: 'Ohne EasyEDA weiter', fn: () => answer('no') }, stop],
      '<div class="d-p"><a href="#" data-href="https://easyeda.com">easyeda.com</a> · <a href="#" data-href="https://lceda.cn/">lceda.cn</a></div>');
    } else if (a.kind === 'draw') {
      const what = a.symbol && a.footprint ? 'Symbol und Footprint gibt es noch nicht' : a.symbol ? 'Das Symbol gibt es noch nicht' : 'Den Footprint gibt es noch nicht';
      page(what, [
        a.symbol ? 'In der Bibliothek ist kein passendes Symbol. Die KI liest die Pins aus dem Datenblatt, das Programm zeichnet daraus das Symbol.' : '',
        a.footprint ? 'Weder in der Bibliothek noch in KiCad oder online wurde ein passender Footprint übernommen. Die KI zeichnet ihn nach dem Datenblatt.' : '',
        'Vor dem Speichern siehst du wie immer die Vorschau.',
      ], [{ label: 'Von der KI erstellen lassen', primary: true, fn: () => answer('yes') }, stop]);
    } else {
      page(a.usd ? 'Das Bauteil wird teurer als eingestellt' : 'Das Bauteil ist schon teurer als eingestellt', [`In den Einstellungen steht: ab ${this.usd(this.status.warn_cost)} nachfragen.`],
        [{ label: 'Trotzdem weiter', primary: true, fn: () => answer('yes') }, stop]);
    }
  },

  // ------------------------------------------------------------ Fehler
  errorBody(e) {
    const [title, text] = AI_ERRORS[e.code] || AI_ERRORS.api;
    const cap = e.code === 'cost_cap' && this.status ? ` (${this.usd(this.status.max_cost)})` : '';
    const own = ['duplicate', 'slot', 'rejected'].includes(e.code);   // Text für den Nutzer statt technischer Meldung
    return { title: title + cap, html: paras(text) + (e.detail && !AI_QUIET.includes(e.code) ? `<div class="${own ? 'ai-why' : 'ai-raw mono small'} selectable"${e.code === 'slot' ? '' : ' data-no-i18n'}>${esc(e.detail)}</div>` : '') };
  },
  acts(code, detail) {
    const k = String(detail || '').replace(/ \([^()]*\)$/, '');
    return ((AI_ERRORS[code] || [])[2] || []).map(a => a === 'settings' ? { label: 'KI-Zugriff öffnen', fn: () => this.toSettings() }
      : a === 'billing' ? { label: 'Abrechnung öffnen', fn: () => openPath(AI_BILLING_URL) }
        : { label: 'Bauteil zeigen', fn: () => { this.close(); this.showPart(k); } });
  },
  // Fehler vor dem Start, als kleiner Dialog
  async shortError(code, detail) {
    const b = this.errorBody({ code, detail });
    const go = await dialog({ kind: 'warning', title: b.title, html: b.html, buttons: [{ label: 'KI-Zugriff öffnen', value: true, primary: true }, { label: 'Abbrechen', value: false }] });
    if (go) this.toSettings();
  },
  showError(e) {
    const b = this.errorBody(e);
    const el = h(`<div class="ai-error"><div class="d-icon ${['duplicate', 'slot', 'rejected'].includes(e.code) ? 'warning' : 'error'}">${icon('alert')}</div><div class="ai-et"><div class="d-title">${esc(b.title)}</div>${b.html}<div class="d-p muted">In der Bibliothek wurde nichts geändert.</div>${this.spent ? `<div class="muted small ai-c">${esc(`Kosten bisher: etwa ${this.usd(this.spent)}`)}</div>` : ''}</div></div>`);
    const acts = this.acts(e.code, e.detail).map(a => Object.assign(a, { left: true }));
    this.show('error', this.runSub(), el, [...acts.slice(0, 1), { label: 'Zurück zur Eingabe', primary: true, fn: () => this.showForm() }, { label: 'Schließen', fn: () => this.close() }]);
  },

  // ------------------------------------------------------------ Vorschau
  showPreview() {
    const r = this.result, d = r.draft, f = this.form;
    const neu = d.slot === 1;
    const pins = d.pins || [];
    const line = (ic, cls, t, raw) => `<div class="ai-chk ${cls}">${icon(ic)}<span${raw ? ' data-no-i18n' : ''}>${esc(t)}</span></div>`;
    const el = h(`<div class="ai-prev">
      <div class="ai-name"><b data-no-i18n>${esc(d.symbol)}</b><span class="muted" data-no-i18n>${esc(d.library)}</span>${d.new_library ? '<span class="pill info">neue Bibliothek</span>' : ''}${neu ? '' : `<span class="pill info">${d.slot}. Quelle</span>`}</div>
      ${(d.uncertain || []).length ? `<div class="ai-unsure"><div class="ai-h">Unsichere Werte, bitte prüfen</div>${d.uncertain.map(t => line('alert', 'warn', t, true)).join('')}</div>` : ''}
      <div class="ed-pv ai-pv"><div class="ed-pv-c"><div class="ed-pv-l">Symbol</div><div class="pd-img" id="aiSym"><span class="muted small">Symbol wird gezeichnet …</span></div></div>
        <div class="ed-pv-c"><div class="ed-pv-l">Footprint<span class="muted" data-no-i18n>${esc(d.footprint)}</span></div><div class="pd-img" id="aiFp"><span class="muted small">Footprint wird gezeichnet …</span></div></div></div>
      <div class="ai-cols"><div><div class="ai-h">${neu ? 'Felder' : 'Neue Felder am vorhandenen Bauteil'}</div>
        <table class="ai-tab"><tbody>${d.fields.map(x => `<tr><td data-no-i18n>${esc(x.name)}</td><td class="selectable" data-no-i18n>${esc(x.value)}</td></tr>`).join('')}</tbody></table></div>
        <div><div class="ai-h">Prüfergebnis</div>${d.checks.map(c => line(c.state === 'ok' ? 'check' : 'alert', c.state, c.text)).join('')}
          ${(d.origin || []).length ? `<div class="ai-h">Herkunft</div><table class="ai-tab"><tbody>${d.origin.map(x => `<tr><td>${esc(x.name)}</td><td>${esc(x.value)}</td></tr>`).join('')}</tbody></table>` : ''}
          ${pins.length ? `<details class="ai-pins"><summary>${esc(`Pinbelegung (${pins.length} Pins)`)}</summary><table class="ai-tab"><thead><tr><th>Pin</th><th>Symbol</th><th>Datenblatt</th></tr></thead><tbody>${pins.map(p => `<tr><td data-no-i18n>${esc(p.number)}</td><td data-no-i18n>${esc(p.symbol)}</td><td data-no-i18n>${esc(p.datasheet)}</td></tr>`).join('')}</tbody></table></details>` : ''}
          ${d.report ? `<div class="ai-h">Bericht der KI</div><div class="ai-rep selectable" data-no-i18n>${esc(d.report)}</div>` : ''}</div></div></div>`);
    this.show('preview', `${this.runSub()} · ${this.costText(r)}`, el, [{ label: 'Speichern', primary: true, fn: () => this.save() }, { label: 'Verwerfen', fn: () => this.discard() }], true);
    const put = (id, svg, none) => {
      const b = $('#' + id, el);
      if (!svg) { b.innerHTML = `<span class="muted small">${esc(none || 'Keine Vorschau')}</span>`; return; }
      b.innerHTML = `<img src="${svg}" alt="" draggable="false">`;
      makeZoomable(b, $('img', b));
    };
    if (neu) {
      put('aiSym', svgUrl(d.symbol_svg)); put('aiFp', svgUrl(d.footprint_svg));
    } else {
      Parts.svg('sym', d.library + ':' + d.symbol, () => invoke('render_symbol', { lib: App.lib, library: d.library, symbol: d.symbol })).then(u => put('aiSym', u)).catch(e => put('aiSym', '', 'Keine Vorschau: ' + e));
      Parts.svg('fp', d.footprint, () => invoke('render_footprint', { lib: App.lib, fp: d.footprint })).then(u => put('aiFp', u)).catch(e => put('aiFp', '', 'Keine Vorschau: ' + e));
    }
  },
  costText(r) { return `Dauer: ${Math.floor(r.seconds / 60)}:${pad2(r.seconds % 60)} · Kosten: etwa ${this.usd(r.usd)}`; },
  async discard() {
    if (!await msg.ask('Den Entwurf verwerfen? Die Kosten der KI sind trotzdem entstanden. In der Bibliothek ändert sich nichts.', { title: 'Entwurf verwerfen', yes: 'Verwerfen', no: 'Zurück zur Vorschau', defaultNo: true, danger: true })) return;
    invoke('ai_discard');
    this.close();
    status('Entwurf verworfen, nichts gespeichert');
  },
  async save() {
    const r = this.result, d = r.draft;
    if (Tools.running) { msg.warn('Im Reiter Werkzeuge läuft gerade eine Aufgabe. Bitte warten, bis sie fertig ist.'); return; }
    this.view = 'saving';
    const btns = $$('.d-buttons .btn', this.win);
    btns.forEach(b => { b.disabled = true; });
    let s;
    try { s = await invoke('ai_commit', { id: r.id }); }
    catch (e) {
      this.view = 'preview';
      btns.forEach(b => { b.disabled = false; });
      msg.error('Das Bauteil konnte nicht gespeichert werden:\n' + e);
      return;
    }
    if (d.new_library && !LibDesk.symLibs().includes(s.library)) LibDesk.extraLibs = [...(LibDesk.extraLibs || []), s.library];
    this.remember(s, d);
    Object.keys(Parts.svgCache || {}).filter(k => k.includes(s.library + ':' + s.symbol)).forEach(k => delete Parts.svgCache[k]);
    await LibDesk.afterChange(d.slot === 1 ? `${s.symbol} angelegt` : `${d.slot}. Quelle für ${s.symbol} eingetragen`, s.library + ':' + s.symbol);
    this.showDone(s);
  },
  // Eintrag für „Zurück“ und „Vor“ (Footprint, 3D-Modell und Datenblatt bleiben beim Zurücknehmen liegen)
  remember(s, d) {
    if (d.slot === 1) {
      ActionHistory.push({
        label: `${s.symbol} angelegt`, data: true,
        undo: async () => {
          await invoke('delete_symbols', { lib: App.lib, items: [[s.library, s.symbol]] });
          await LibTrash.load();
          LibTrash.items.unshift({ t: nowIso(), library: s.library, symbol: s.symbol, block: s.block });
          await LibTrash.save();
        },
        redo: async () => {
          await invoke('restore_symbol', { lib: App.lib, library: s.library, block: s.block });
          await LibTrash.load();
          LibTrash.items = LibTrash.items.filter(t => !(t.library === s.library && t.symbol === s.symbol && t.block === s.block));
          await LibTrash.save();
        },
      });
      return;
    }
    const call = { items: [[s.library, s.symbol]] };
    ActionHistory.push({
      label: `${d.slot}. Quelle für ${s.symbol} eingetragen`, data: true,
      undo: () => invoke('set_symbol_props', { lib: App.lib, ...call, props: [], remove: d.fields.map(x => x.name) }),
      redo: () => invoke('set_symbol_props', { lib: App.lib, ...call, props: d.fields.map(x => [x.name, x.value]), remove: [] }),
    });
  },
  showDone(s) {
    const r = this.result, d = r.draft;
    const row = (l, v, raw) => v ? `<tr><td>${esc(l)}</td><td class="selectable"${raw ? ' data-no-i18n' : ''}>${v}</td></tr>` : '';
    const hints = [
      d.new_library ? 'Die Bibliothek ist neu. Bitte einmal „KiCad einrichten“ im Reiter Werkzeuge ausführen, damit KiCad sie kennt.' : '',
      s.kicad_running ? 'KiCad ist geöffnet. Das Bauteil erscheint dort nach dem Neuladen der Bibliotheken oder einem Neustart von KiCad.' : '',
    ].filter(Boolean);
    const el = h(`<div class="ai-error"><div class="d-icon success">${icon('check')}</div><div class="ai-et"><div class="d-title">${esc(d.slot === 1 ? `${s.symbol} angelegt` : `${d.slot}. Quelle für ${s.symbol} eingetragen`)}</div>
      <table class="ai-tab"><tbody>${row('Bibliothek', esc(s.library), true)}${row('Footprint', esc(d.footprint), true)}${row('Neue Dateien', s.files.map(esc).join('<br>'), true)}${row('Sicherung', esc(s.backup), true)}${row('Aufwand', esc(this.costText(r)))}</tbody></table>
      ${(d.uncertain || []).length ? `<div class="ai-h">Unsichere Werte, bitte prüfen</div>${d.uncertain.map(t => `<div class="ai-chk warn">${icon('alert')}<span data-no-i18n>${esc(t)}</span></div>`).join('')}` : ''}
      ${hints.map(t => `<div class="info-box">${esc(t)}</div>`).join('')}</div></div>`);
    this.show('done', this.runSub(), el, [
      { label: 'Weiteres Bauteil', left: true, fn: () => { this.form = { lcsc: '', slot: 1, part: null }; this.showForm(); } },
      { label: 'Bauteil zeigen', primary: true, fn: () => { this.close(); this.showPart(s.library + ':' + s.symbol); } },
      { label: 'Schließen', fn: () => this.close() },
    ]);
  },
  showPart(key) {
    const p = Parts.all.find(x => partKey(x) === key);
    if (!p) return;
    LibDesk.libFilter = '';
    LibDesk.select(p, true);
    App.go('libparts');
    setTimeout(() => LibDesk.select(p, true), 100);
  },

  // ------------------------------------------------------------ Einstellungen: KI-Zugriff
  async settings({ sec, srow, btn }) {
    const box = h('<div class="ai-set"></div>');
    const card = sec('KI-Zugriff', 'Claude-API für „Bauteil mit KI anlegen“', [box]);
    card.id = 'aiCard';
    card.classList.add('folders');
    const draw = async () => {
      let s;
      try { s = await invoke('ai_status', { now: fmtDate(Date.now()) }); }
      catch (e) { box.innerHTML = `<div class="warn-text">${esc(String(e))}</div>`; return; }
      const err = s.usage.last_error && s.usage.last_error.code ? s.usage.last_error : null;
      const [cls, text] = !s.has_key ? ['warn', 'Kein API-Schlüssel hinterlegt'] : !s.md_ok ? ['warn', 'Die MD-Dateien fehlen']
        : err ? ['warn', (AI_ERRORS[err.code] || AI_ERRORS.api)[0]] : s.usage.last_ok ? ['ok', 'Verbunden'] : ['info', 'Noch nicht geprüft'];
      const when = err ? s.usage.last_error_at : s.usage.last_ok;
      const wide = r => { r.classList.add('ai-wr'); return r; };   // ohne Knopf rechts: ganze Breite
      const say = t => h(`<span class="muted small">${esc(t)}</span>`);
      const test = btn('refresh', 'Verbindung prüfen', async () => {
        test.disabled = true; $('span', test).textContent = 'wird geprüft …';
        try { await invoke('ai_test', { now: fmtDate(Date.now()) }); toast('Die Verbindung zu Claude funktioniert'); }
        catch (e) { const b = this.errorBody(this.error(e)); dialog({ kind: 'error', title: b.title, html: b.html }); }
        draw();
      });
      test.disabled = !s.has_key;
      const sel = h(`<select class="field" style="width:220px"><option value="auto">Automatisch (empfohlen)</option>${s.models.map(m => `<option value="${esc(m.id)}"${m.id === s.model ? ' selected' : ''}>${esc(m.name)}</option>`).join('')}</select>`);
      sel.onchange = async () => { await Settings.set('AiModel', sel.value); status(`Modell für die Neuanlage: ${sel.selectedOptions[0].textContent}`); draw(); };
      const m = s.models.find(x => x.id === s.model);
      const cap = h(`<input class="field" style="width:90px" value="${esc(String(s.max_cost))}" inputmode="decimal" spellcheck="false" autocomplete="off">`);
      cap.addEventListener('keydown', e => { if (e.key === 'Enter') cap.blur(); });
      cap.addEventListener('change', async () => {
        const v = Number(cap.value.trim().replace(',', '.').replace(/^\$\s*/, ''));
        if (!cap.value.trim() || !(v >= 0.1 && v <= 100)) { cap.value = String(s.max_cost); msg.warn('Bitte einen Betrag zwischen 0.10 und 100 US-Dollar eintragen.'); return; }
        await Settings.set('AiMaxCost', String(v));
        status(`Kostengrenze pro Bauteil: ${this.usd(v)}`);
        draw();
      });
      const warn = h(`<input class="field" style="width:90px" value="${esc(String(s.warn_cost))}" inputmode="decimal" spellcheck="false" autocomplete="off">`);
      warn.addEventListener('keydown', e => { if (e.key === 'Enter') warn.blur(); });
      warn.addEventListener('change', async () => {
        const v = Number(warn.value.trim().replace(',', '.').replace(/^\$\s*/, ''));
        if (!warn.value.trim() || !(v >= 0 && v <= 100)) { warn.value = String(s.warn_cost); msg.warn('Bitte einen Betrag zwischen 0 und 100 US-Dollar eintragen.'); return; }
        await Settings.set('AiWarnCost', String(v));
        status(`Nachfragen ab: ${this.usd(v)}`);
        draw();
      });
      const md = h(`<input class="field ai-md" value="${esc(s.md_path)}" placeholder="mitgelieferte Dateien" spellcheck="false" autocomplete="off">`);
      const setMd = async p => {
        if (p === s.md_path) return;
        try { await invoke('ai_set_md', { path: p }); status(p ? 'Ordner mit MD-Dateien gewählt' : 'Mitgelieferte MD-Dateien werden verwendet'); }
        catch (e) { await msg.error('Der Ordner kann nicht verwendet werden:\n' + e); }
        draw();
      };
      md.addEventListener('keydown', e => { if (e.key === 'Enter') md.blur(); });
      md.addEventListener('change', () => setMd(md.value.trim().replace(/^"|"$/g, '')));
      const pick = btn('folderOpen', 'Auswählen …', async () => { const p = await pickDialog('pick_folder', { title: 'Ordner mit eigenen MD-Dateien wählen', start: s.md_path }); if (p) setMd(p); });
      const copy = btn('save', 'Kopie speichern …', async () => {
        const p = await pickDialog('pick_folder', { title: 'Ordner für die Kopie der MD-Dateien wählen', start: s.md_path });
        if (!p) return;
        try { const n = await invoke('ai_export_md', { path: p }); toast(`${n} MD-Dateien gespeichert`); }
        catch (e) { msg.error('Die MD-Dateien konnten nicht gespeichert werden:\n' + e); }
      }, 'small');
      copy.title = 'Mitgelieferte MD-Dateien zum Anpassen in einen Ordner schreiben, vorhandene bleiben unverändert';
      const reset = btn('refresh', 'Zurücksetzen', () => setMd(''), 'small');
      reset.disabled = !s.md_path;
      reset.title = 'Wieder die mitgelieferten Dateien verwenden';
      const view = btn('file', 'Anzeigen', () => this.showMd(), 'small');
      const cnt = (n, one, many) => n === 1 ? `1 ${one}` : `${nf0.format(n)} ${many}`;
      const cost = u => [cnt(u.parts, 'Auftrag', 'Aufträge'), `${nf0.format(u.input + u.output)} Token`, u.searches ? cnt(u.searches, 'Websuche', 'Websuchen') : ''].filter(Boolean).join(' · ');
      const amount = v => h(`<b>${esc('etwa ' + this.usd(v))}</b>`);
      box.innerHTML = '';
      box.append(
        srow('Status:', [h(`<span class="pill ${cls}">${esc(text)}</span>`), ...(when && s.has_key ? [say(`Stand: ${when}`)] : [])], test),
        srow('API-Schlüssel:', say(s.has_key ? 'hinterlegt, verschlüsselt auf diesem PC' : 'nicht hinterlegt'), btn('key', 'API-Schlüssel …', () => this.editKey(s.has_key, draw))),
        wide(srow('Modell:', [sel, say(m ? `$${m.input} / $${m.output} je Million Token Eingabe / Ausgabe${m.long ? `, über ${nf0.format(m.long[0])} Token je Anfrage das ${m.long[1]}-Fache` : ''}` : 'Haiku für fehlende Felder, Opus für selbst gezeichnete Footprints, sonst Sonnet')])),
        wide(srow('Kostengrenze:', [cap, say('US-Dollar pro Bauteil')])),
        wide(srow('Nachfragen ab:', [warn, say('US-Dollar geschätzt pro Bauteil, vor dem Start der KI')])),
        srow('MD-Dateien:', md, pick),
        wide(srow('', [view, copy, reset, say(s.md_path ? 'Gleichnamige Dateien im Ordner ersetzen die mitgelieferten.' : 'Eine Hauptdatei, je Kategorie eine Datei und Regeln zum Zeichnen.')])),
        srow('Dieser Monat:', [amount(s.usage.this_month.usd), say(cost(s.usage.this_month))], btn('external', 'Abrechnung öffnen', () => openPath(AI_BILLING_URL))),
        wide(srow(s.usage.since ? 'Insgesamt:' : 'Verbrauch:', [amount(s.usage.total.usd), say(s.usage.since ? `${cost(s.usage.total)} · seit ${s.usage.since}` : 'noch keine Anfragen')])),
      );
      if (err) {
        const b = this.errorBody(err);
        box.appendChild(wide(srow('Letzter Fehler:', h(`<div class="ai-last">${b.html}</div>`))));
      }
      box.appendChild(h(`<div class="hint-text">${paras('Die Beträge sind aus den Token dieses Programms geschätzt. Das Guthaben selbst zeigt nur die Abrechnung bei Claude, ein API-Schlüssel kann es nicht abfragen.',
        `Sobald ein Bauteil ${this.usd(s.max_cost)} gekostet hat, bricht der Auftrag ab. Braucht das Programm die KI, gehen die passenden MD-Dateien, Seiten des Datenblatts, die Daten von LCSC und Mouser und ähnliche Bauteile der Bibliothek an Claude.`,
        s.model === 'auto' ? 'Anfragen an Claude Opus 5.6 bewahrt Anthropic 30 Tage auf.' : /opus-5-6|fable/.test(s.model) ? 'Für dieses Modell bewahrt Anthropic Anfragen 30 Tage auf.' : /haiku/.test(s.model) ? 'Claude Haiku übernimmt damit auch ICs und das Zeichnen. Bitte dort Pinbelegung und Footprint in der Vorschau besonders genau mit dem Datenblatt vergleichen.' : '')}</div>`));
    };
    await draw();
  },
  async editKey(has, done) {
    const v = await formDialog({
      title: 'Claude-API-Schlüssel', text: 'Mit dem Schlüssel legt „Bauteil mit KI anlegen“ neue Bauteile an. Bezahlt wird über das Nutzungsguthaben des Kontos bei Claude.', kind: 'info', ok: 'Speichern',
      fields: [
        { id: 'key', label: has ? 'Neuer API-Schlüssel:' : 'API-Schlüssel:', type: 'password', value: '', placeholder: 'sk-ant-…' },
        { id: 'show', type: 'check', label: 'Schlüssel anzeigen', value: false, onInit: form => { const c = $('[data-id="show"]', form), k = $('[data-id="key"]', form); c.onchange = () => { k.type = c.checked ? 'text' : 'password'; }; } },
        { id: 'note', type: 'note', html: `${paras('Der Schlüssel wird nur auf diesem PC gespeichert, verschlüsselt für dein Windows-Benutzerkonto. Er kommt nie in die Bibliothek oder das Git-Repository.')}<a href="#" data-href="${AI_KEYS_URL}">API-Schlüssel bei Claude erstellen</a>` },
      ],
      extraButtons: has ? [{ label: 'Schlüssel entfernen', value: 'remove', danger: true }] : [],
      validate: x => !x.key.trim() ? 'Bitte den Schlüssel eintragen.' : /\s/.test(x.key.trim()) ? 'Der Schlüssel darf keine Leerzeichen enthalten.' : null,
    });
    if (!v) return;
    const rm = v.__button === 'remove';
    try { await invoke('ai_set_key', { key: rm ? '' : v.key.trim() }); }
    catch (e) { msg.error('Der Schlüssel konnte nicht gespeichert werden:\n' + e); return; }
    status(rm ? 'API-Schlüssel entfernt' : 'API-Schlüssel gespeichert');
    done();
  },
  async showMd() {
    try {
      const files = await invoke('ai_md');
      const el = h(`<div class="ai-mdfiles"><select class="field" data-no-i18n>${files.map((f, i) => `<option value="${i}">${esc(f[0])}</option>`).join('')}</select><div class="ai-mdview markdown selectable"></div></div>`);
      const sel = $('select', el), view = $('.ai-mdview', el);
      sel.onchange = () => { view.innerHTML = Markdown.render(files[sel.value][1]).html; view.scrollTop = 0; };
      sel.onchange();
      dialog({ title: 'MD-Dateien für die Neuanlage', extra: el, wide: true, cls: 'ai-mddlg', buttons: [{ label: 'Schließen', value: true, primary: true }] });
    } catch (e) { msg.error(String(e)); }
  },
};
function svgUrl(svg) { return svg ? 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg) : ''; }

listen('ai-progress', e => AiPart.onProgress(e.payload));
listen('ai-ask', e => AiPart.onAsk(e.payload));
listen('ai-confirm', e => AiPart.onConfirm(e.payload));
