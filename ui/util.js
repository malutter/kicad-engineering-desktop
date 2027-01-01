// Hilfsfunktionen: Aufrufe ins Rust-Backend, Dialoge, Menüs, Formatierung
const T = window.__TAURI__;
// Aufrufe, die Bibliotheksdaten ändern, zeichnet ActionHistory (history.js) für Zurück / Vor auf
const invoke = (cmd, args) => {
  const run = () => T.core.invoke(cmd, args || {});
  return typeof ActionHistory !== 'undefined' ? ActionHistory.around(cmd, args || {}, run) : run();
};
const listen = (ev, fn) => T.event.listen(ev, fn);

const $ = (sel, root) => (root || document).querySelector(sel);
const $$ = (sel, root) => Array.from((root || document).querySelectorAll(sel));

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

// Lange Webadresse kurz anzeigen: „ti.com/…/lm358.pdf“. Gespeichert und geöffnet wird immer die volle Adresse.
function shortUrl(url, max = 44) {
  const cut = (s, n) => s.length > n ? s.slice(0, Math.ceil((n - 1) / 2)) + '…' + s.slice(-Math.floor((n - 1) / 2)) : s;
  let u;
  try { u = new URL(url); } catch { return cut(String(url), max); }
  const host = u.hostname.replace(/^www\./, '');
  const full = host + (u.pathname === '/' ? '' : u.pathname) + u.search + u.hash;
  if (full.length <= max) return full;
  const parts = u.pathname.split('/').filter(Boolean);
  let last = parts.pop() || '';
  try { last = decodeURIComponent(last); } catch { /* ungültige Kodierung: so zeigen */ }
  return host + (parts.length ? '/…/' : '/') + cut(last, Math.max(16, max - host.length - 3)) + (last ? '' : '…');
}
// Feldwert als HTML: eine Webadresse wird zum kurzen Link, alles andere bleibt Text
function valueHtml(v) {
  const s = String(v == null ? '' : v).trim();
  return /^https?:\/\/\S+$/i.test(s) ? `<a href="#" data-href="${esc(s)}" title="${esc(s)}" data-no-i18n>${esc(shortUrl(s))}</a>` : esc(v);
}

function h(html) {
  const t = document.createElement('template');
  t.innerHTML = html.trim();
  const el = t.content.firstElementChild;
  applyIcons(el);
  return el;
}

// ---------------------------------------------------------------- Pfade
const P = {
  join: (...a) => a.filter(Boolean).join('\\').replace(/(?!^)\\{2,}/g, '\\'),
  name: p => String(p || '').replace(/[\\/]+$/, '').split(/[\\/]/).pop(),
  dir: p => { const s = String(p || '').replace(/[\\/]+$/, ''); const i = Math.max(s.lastIndexOf('\\'), s.lastIndexOf('/')); return i > 0 ? s.slice(0, i) : s; },
  ext: p => { const n = P.name(p); const i = n.lastIndexOf('.'); return i > 0 ? n.slice(i).toLowerCase() : ''; },
  stem: p => { const n = P.name(p); const i = n.lastIndexOf('.'); return i > 0 ? n.slice(0, i) : n; },
  same: (a, b) => a != null && b != null && String(a).replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase() === String(b).replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase(),
  win: p => String(p || '').replace(/\//g, '\\'),
  inside: (p, root) => { const n = x => String(x || '').replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase(); return n(p) === n(root) || n(p).startsWith(n(root) + '\\'); },
};

// ---------------------------------------------------------------- Formatierung
const nf0 = new Intl.NumberFormat('de-DE', { maximumFractionDigits: 0 });
const nf4 = new Intl.NumberFormat('de-DE', { minimumFractionDigits: 4, maximumFractionDigits: 4 });
const collator = new Intl.Collator('de', { numeric: true, sensitivity: 'base' });

function pad2(n) { return String(n).padStart(2, '0'); }
function fmtDate(ms) {
  if (!ms) return '';
  const d = new Date(ms);
  return `${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}.${d.getFullYear()} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}
// „JJJJ-MM-TT HH:MM“ für die Felder „Created“ und „Modified“ der Symbole, und dasselbe zum Anzeigen
function dateNow() { const d = new Date(); return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`; }
function dateShow(v) {
  const m = /^(\d{4})-(\d\d)-(\d\d)[ T](\d\d:\d\d)/.exec(String(v || '').trim());
  return m ? `${m[3]}.${m[2]}.${m[1]} ${m[4]}` : String(v || '').trim();
}
function today() { const d = new Date(); return `${pad2(d.getDate())}.${pad2(d.getMonth() + 1)}.${d.getFullYear()}`; }
function stamp() { const d = new Date(); return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}_${pad2(d.getHours())}${pad2(d.getMinutes())}`; }
function sizeText(n) {
  if (n < 1024) return n + ' B';
  if (n < 1024 * 1024) return (n / 1024).toLocaleString('de-DE', { maximumFractionDigits: 1 }) + ' KB';
  return (n / 1048576).toLocaleString('de-DE', { maximumFractionDigits: 1 }) + ' MB';
}

// ---------------------------------------------------------------- Einstellungen (gleiche Datei wie die C#-App)
const Settings = {
  cache: {},
  async get(k) { if (k in this.cache) return this.cache[k]; const v = await invoke('get_setting', { key: k }); this.cache[k] = v; return v; },
  set(k, v) { this.cache[k] = String(v); return invoke('set_setting', { key: k, value: String(v) }); },
};

// ---------------------------------------------------------------- Statuszeile
// die letzte Meldung bleibt stehen (kein Zurücksetzen auf „Bereit“)
function status(text) {
  $('#statusText').textContent = text;
}

function toast(text, warn) {
  const el = h(`<div class="toast${warn ? ' warn' : ''}">${icon(warn ? 'alert' : 'check')}<span>${esc(text)}</span></div>`);
  $('#toastLayer').appendChild(el);
  setTimeout(() => { el.style.transition = 'opacity .3s'; el.style.opacity = '0'; setTimeout(() => el.remove(), 320); }, 2600);
}

// ---------------------------------------------------------------- Dialoge
// kind: success | error | warning | question | info; buttons: [{label, value, primary, danger}]
// onShow(Element, schließen): schließen(Wert) beendet den Dialog aus dem Programm; noEsc: Esc schließt nicht
function dialog({ title, text, html, kind = 'info', buttons, extra, wide, defaultValue, onShow, cls, noEsc }) {
  return new Promise(resolve => {
    const ic = { success: 'check', error: 'x', warning: 'alert', question: 'info', info: 'info' }[kind] || 'info';
    buttons = buttons || [{ label: 'OK', value: true, primary: true }];
    const back = h(`<div class="backdrop"><div class="dialog${wide ? ' wide' : ''}${cls ? ' ' + cls : ''}" role="dialog">
      <div class="d-body"><div class="d-icon ${kind}">${icon(ic)}</div>
      <div><div class="d-title">${esc(title || 'KiCad Engineering Desktop')}</div><div class="d-text">${html || esc(text || '')}</div></div></div>
      ${extra ? '<div class="d-extra"></div>' : ''}
      <div class="d-buttons"></div></div></div>`);
    if (extra) back.querySelector('.d-extra').appendChild(extra);
    const bar = back.querySelector('.d-buttons');
    const close = v => { back.remove(); document.removeEventListener('keydown', onKey, true); resolve(v); };
    let def = null;
    buttons.forEach(b => {
      const btn = h(`<button class="btn${b.primary ? ' primary' : ''}${b.danger ? ' danger' : ''}">${esc(b.label)}</button>`);
      btn.onclick = () => close(b.value);
      if (b.disabled) btn.disabled = true;
      bar.appendChild(btn);
      if (b.value === defaultValue || (defaultValue === undefined && b.primary)) def = btn;
    });
    const cancelValue = buttons.length > 1 ? buttons[buttons.length - 1].value : buttons[0].value;
    const onKey = e => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); if (!noEsc) close(cancelValue); }
    };
    document.addEventListener('keydown', onKey, true);
    $('#modalLayer').appendChild(back);
    if (onShow) onShow(back, close);
    (def && !def.disabled ? def : bar.lastElementChild).focus();
  });
}

const msg = {
  info: (text, title) => dialog({ title, text, kind: 'info' }),
  warn: (text, title) => dialog({ title, text, kind: 'warning' }),
  error: (text, title) => dialog({ title, text, kind: 'error' }),
  // true / false
  ask: (text, opts = {}) => dialog({
    title: opts.title, text, kind: opts.kind || 'question', defaultValue: opts.defaultNo ? false : true,
    buttons: [{ label: opts.yes || 'Ja', value: true, primary: !opts.defaultNo, danger: opts.danger }, { label: opts.no || 'Nein', value: false, primary: !!opts.defaultNo }],
  }),
};

// ---------------------------------------------------------------- KiCad vorhanden?
// Ohne KiCad sind alle Knöpfe ausgegraut, die KiCad oder kicad-cli brauchen (Projekt/Schaltplan/Layout öffnen,
// Platinenbild, BOM, Gerber, Bestückung, Fertigungspaket, Prüfung).
const KiCad = {
  URL: 'https://www.kicad.org/download/windows/',
  NONE: 'KiCad ist nicht installiert',
  titles: new WeakMap(),      // Knopf -> eigentlicher (deutscher) Hinweistext
  // solange die Übersicht noch nicht eingelesen ist, gilt KiCad als vorhanden
  ok() { return !App.ov || App.ov.kicads.length > 0; },
  // Hinweistext eines Knopfs: ohne KiCad der Grund, warum er ausgegraut ist
  hint(b) {
    if (!b) return;
    if (!this.titles.has(b)) { const o = I18N.attrs.get(b); this.titles.set(b, (o && o.title && o.title.de) || b.title); }
    const t = this.ok() ? this.titles.get(b) : this.NONE;
    const cur = I18N.attrs.get(b);
    if (((cur && cur.title && cur.title.de) || b.title) !== t) b.title = t;
  },
  sync() {
    const ok = this.ok();
    ['#ovKiCad', '#lpKicad'].forEach(id => { const b = $(id); if (b) { b.disabled = !ok; this.hint(b); } });
    Tools.syncRun();
    if (ok !== this.last && this.last !== undefined && Tools.current === 'KiCad einrichten' && !Tools.running) Tools.show(Tools.current);
    this.last = ok;
    if (Projects.card) Projects.updateButtons();
  },
  openDownload() { openPath(this.URL); status('Downloadseite von KiCad geöffnet'); },
  // Fenster „KiCad fehlt“ mit dem Vorschlag, die Downloadseite zu öffnen
  async offer() {
    const r = await dialog({
      kind: 'warning', title: 'KiCad ist nicht installiert',
      text: 'Auf diesem PC wurde kein KiCad gefunden. Soll die Downloadseite von KiCad geöffnet werden, um die aktuelle Version herunterzuladen?\n\nNach der Installation erkennt das Programm KiCad von selbst.',
      buttons: [{ label: 'Downloadseite öffnen', value: true, primary: true }, { label: 'Abbrechen', value: false }],
    });
    if (r) this.openDownload();
  },
};

// Formulardialog: fields = [{id, label, type, value, placeholder}] -> Werte oder null
function formDialog({ title, text, fields, ok = 'OK', kind = 'question', validate, extraButtons, cols, ic }) {
  return new Promise(resolve => {
    const form = h(`<div class="form${cols === 2 ? ' grid2' : ''}"></div>`);
    fields.forEach(f => {
      if (f.type === 'check') {
        form.appendChild(h(`<label class="check"><input type="checkbox" data-id="${f.id}" ${f.value ? 'checked' : ''}><span>${esc(f.label)}</span></label>`));
      } else if (f.type === 'note') {
        form.appendChild(h(`<div class="info-box">${f.html || esc(f.label)}</div>`));
      } else if (f.type === 'select') {
        const l = h(`<label style="display:flex;flex-direction:column;gap:5px"><span class="muted small">${esc(f.label)}</span>
          <select class="field" data-id="${f.id}">${f.options.map(([v, t]) => `<option value="${esc(v)}"${String(v) === String(f.value) ? ' selected' : ''}>${esc(t)}</option>`).join('')}</select></label>`);
        form.appendChild(l);
      } else {
        form.appendChild(h(`<label style="display:flex;flex-direction:column;gap:5px"><span class="muted small">${esc(f.label)}</span>
          <input class="field" data-id="${f.id}" type="${f.type || 'text'}" value="${esc(f.value || '')}" placeholder="${esc(f.placeholder || '')}" spellcheck="false" autocomplete="off"></label>`));
      }
    });
    const err = h('<div class="warn-text small" style="min-height:18px"></div>');
    form.appendChild(err);
    const back = h(`<div class="backdrop"><div class="dialog wide" role="dialog">
      <div class="d-body"><div class="d-icon ${kind}">${icon(ic || (kind === 'question' ? 'plus' : 'key'))}</div>
      <div style="flex:1;min-width:0"><div class="d-title">${esc(title)}</div><div class="d-text muted">${esc(text || '')}</div></div></div>
      <div class="d-buttons"></div></div></div>`);
    back.querySelector('.d-body').insertAdjacentElement('afterend', form);
    const bar = back.querySelector('.d-buttons');
    const values = () => { const v = {}; $$('[data-id]', form).forEach(i => { v[i.dataset.id] = i.type === 'checkbox' ? i.checked : i.value; }); return v; };
    const close = v => { back.remove(); resolve(v); };
    (extraButtons || []).forEach(b => {
      const btn = h(`<button class="btn${b.danger ? ' danger' : ''}" style="margin-right:auto">${esc(b.label)}</button>`);
      btn.onclick = () => close({ __button: b.value, ...values() });
      bar.appendChild(btn);
    });
    const okBtn = h(`<button class="btn primary">${esc(ok)}</button>`);
    const cancel = h('<button class="btn">Abbrechen</button>');
    okBtn.onclick = async () => {
      const v = values();
      const problem = validate ? await validate(v) : null;
      if (problem) { err.textContent = problem; return; }
      close(v);
    };
    cancel.onclick = () => close(null);
    bar.append(okBtn, cancel);
    back.addEventListener('keydown', e => {
      if (e.key === 'Enter' && e.target.tagName === 'INPUT' && e.target.type !== 'checkbox') { e.preventDefault(); okBtn.click(); }
      if (e.key === 'Escape') { e.preventDefault(); close(null); }
    });
    $('#modalLayer').appendChild(back);
    const first = $('input.field', form);
    if (first) { first.focus(); first.select(); } else okBtn.focus();
    fields.forEach(f => { if (f.onInit) f.onInit(form); });
  });
}

// ---------------------------------------------------------------- Kontextmenü
// items: [{label, icon, key, action, disabled, bold, danger, check, keepOpen}, '-' (Trenner), {header}]
// check: true/false zeigt ein Häkchen; mit keepOpen bleibt das Menü offen, action() liefert den neuen Zustand
function contextMenu(x, y, items) {
  closeMenus();
  const m = h('<div class="menu" role="menu"></div>');
  items.forEach(it => {
    if (it === '-') { m.appendChild(h('<div class="ms"></div>')); return; }
    if (it.header) { m.appendChild(h(`<div class="mh">${esc(it.header)}</div>`)); return; }
    const isCheck = it.check !== undefined;
    const el = h(`<div class="mi${it.disabled ? ' dis' : ''}${it.bold ? ' bold' : ''}${it.danger ? ' danger' : ''}">${icon(isCheck ? 'check' : (it.icon || 'file'))}<span>${esc(it.label)}</span>${it.key ? `<span class="key">${esc(it.key)}</span>` : ''}</div>`);
    if (isCheck ? !it.check : !it.icon) el.querySelector('.ico').style.visibility = 'hidden';
    if (!it.disabled) el.onclick = () => {
      // Häkchen-Einträge mit keepOpen: im offenen Menü umschalten (kein Schließen und Neuöffnen)
      if (isCheck && it.keepOpen) {
        const on = it.action ? it.action() : !it.check;
        it.check = !!on;
        el.querySelector('.ico').style.visibility = it.check ? '' : 'hidden';
        return;
      }
      closeMenus(); it.action && it.action();
    };
    m.appendChild(el);
  });
  $('#menuLayer').appendChild(m);
  // immer ganz im Fenster: Größe ohne die Einblend-Animation messen (offsetWidth/-Height),
  // reicht der Platz unten/rechts nicht, wie bei Windows nach oben/links aufklappen
  const W = window.innerWidth, H = window.innerHeight, M = 6;
  m.style.maxHeight = (H - 2 * M) + 'px';
  m.style.overflowY = 'auto';
  const w = m.offsetWidth, hh = m.offsetHeight;
  let left = x + w + M > W ? x - w : x;
  let top = y + hh + M > H ? y - hh : y;
  left = Math.max(M, Math.min(left, W - w - M));
  top = Math.max(M, Math.min(top, H - hh - M));
  m.style.left = left + 'px';
  m.style.top = top + 'px';
  m.style.transformOrigin = (left < x ? 'right' : 'left') + ' ' + (top < y ? 'bottom' : 'top');
}
function closeMenus() { $('#menuLayer').innerHTML = ''; }
document.addEventListener('mousedown', e => { if (!e.target.closest('.menu')) closeMenus(); }, true);
window.addEventListener('blur', closeMenus);
document.addEventListener('keydown', e => { if (e.key === 'Escape') closeMenus(); });

// ---------------------------------------------------------------- Spaltenbreiten per Ziehen
// Wie im Windows-Explorer: Ziehen am rechten Rand ändert nur diese eine Spalte, alle Spalten rechts
// davon wandern mit. Die Tabelle ist so breit wie die Summe der Spalten (rechts bleibt ggf. Platz frei,
// bei zu breiter Tabelle wird waagrecht geblättert). Doppelklick auf den Griff: Breite an den Inhalt anpassen.
// widths: Array in px (wird geändert), save(widths) nach dem Loslassen
function attachColResize(table, widths, save) {
  const MIN = 36;
  const cols = $$('col', table), ths = $$('thead th', table);
  const apply = () => {
    table.style.tableLayout = 'fixed';
    cols.forEach((c, i) => { c.style.width = (widths[i] || 100) + 'px'; });
    const sum = widths.reduce((a, b) => a + b, 0);
    table.style.width = sum + 'px';
    table.style.minWidth = '';
  };
  apply();
  ths.forEach((th, i) => {
    if (i >= widths.length) return;
    const rz = document.createElement('span');
    rz.className = 'col-rz';
    rz.title = 'Breite ändern (ziehen, Doppelklick = an Inhalt anpassen)';
    th.appendChild(rz);
    rz.addEventListener('click', e => e.stopPropagation());
    rz.addEventListener('dblclick', e => {
      e.stopPropagation();
      // breitesten Inhalt der Spalte messen
      const m = document.createElement('span');
      m.style.cssText = 'position:absolute;visibility:hidden;white-space:nowrap;left:-9999px;top:0';
      document.body.appendChild(m);
      let best = 0;
      const measure = cell => {
        const cs = getComputedStyle(cell);
        m.style.font = cs.font;
        m.innerHTML = cell.innerHTML;
        $$('.col-rz', m).forEach(x => x.remove());
        best = Math.max(best, m.getBoundingClientRect().width + parseFloat(cs.paddingLeft) + parseFloat(cs.paddingRight) + 4);
      };
      measure(th);
      $$('tbody tr', table).slice(0, 800).forEach(tr => { const td = tr.children[i]; if (td && !td.colSpan || (td && td.colSpan === 1)) measure(td); });
      m.remove();
      widths[i] = Math.max(MIN, Math.min(900, Math.ceil(best)));
      apply();
      save(widths);
    });
    rz.addEventListener('mousedown', e => {
      if (e.button !== 0) return;
      e.preventDefault();
      e.stopPropagation();
      const x0 = e.clientX;
      const w0 = widths[i];
      document.body.classList.add('col-resizing');
      rz.classList.add('on');
      const mv = ev => {
        widths[i] = Math.max(MIN, Math.round(w0 + ev.clientX - x0));
        apply();
      };
      const up = () => {
        document.removeEventListener('mousemove', mv);
        document.removeEventListener('mouseup', up);
        document.body.classList.remove('col-resizing');
        rz.classList.remove('on');
        table.dataset.justResized = '1';           // folgenden Klick (Sortieren) ignorieren
        setTimeout(() => { delete table.dataset.justResized; }, 0);
        save(widths);
      };
      document.addEventListener('mousemove', mv);
      document.addEventListener('mouseup', up);
    });
  });
}

// ---------------------------------------------------------------- Projektordner
// Ausgabeordner für Fertigungsdaten: <Revision>\production (alte Projekte ohne diesen Ordner: \fertigung)
async function prodDir(dir) {
  const p = P.join(dir, 'production'), f = P.join(dir, 'fertigung');
  const [pi, fi] = await Promise.all([invoke('path_info', { path: p }), invoke('path_info', { path: f })]);
  return !pi.exists && fi.exists ? f : p;
}

// Ausgabeordner zu einem Projektdatei-Ordner: neue Struktur <Rev>\cad-data -> <Rev>\cam-data, production, documents, .misc;
// alte Projekte: alles in production bzw. fertigung neben den KiCad-Dateien
async function outDirs(proDir) {
  if (P.name(proDir).toLowerCase() === 'cad-data') {
    const r = P.dir(proDir);
    return { cam: P.join(r, 'cam-data'), prod: P.join(r, 'production'), docs: P.join(r, 'documents'), misc: P.join(r, '.misc'), rev: r };
  }
  const f = await prodDir(proDir);
  return { cam: f, prod: f, docs: null, misc: f, rev: null };
}

// ---------------------------------------------------------------- Trennlinie zum Ziehen (Breite eines Bereichs)
// handle: das Griff-Element; host: Element, an dem die CSS-Variable gesetzt wird; side: 'left' = der Bereich
// links vom Griff wird breiter, wenn nach rechts gezogen wird; 'right' = der Bereich rechts davon
async function attachSplitter(handle, { host, cssVar, setting, side = 'left', min = 160, max = 900, def }) {
  const apply = w => host.style.setProperty(cssVar, Math.round(w) + 'px');
  const saved = parseInt(await Settings.get(setting), 10);
  apply(saved > 0 ? Math.min(max, Math.max(min, saved)) : def);
  handle.title = 'Breite ändern (ziehen, Doppelklick = Standard)';
  handle.addEventListener('dblclick', () => { apply(def); Settings.set(setting, String(def)); });
  handle.addEventListener('mousedown', e => {
    if (e.button !== 0) return;
    e.preventDefault();
    const x0 = e.clientX;
    const w0 = parseFloat(getComputedStyle(host).getPropertyValue(cssVar)) || def;
    document.body.classList.add('col-resizing');
    handle.classList.add('on');
    let w = w0;
    const mv = ev => {
      const dx = ev.clientX - x0;
      w = Math.min(max, Math.max(min, side === 'left' ? w0 + dx : w0 - dx));
      apply(w);
    };
    const up = () => {
      document.removeEventListener('mousemove', mv);
      document.removeEventListener('mouseup', up);
      document.body.classList.remove('col-resizing');
      handle.classList.remove('on');
      Settings.set(setting, String(Math.round(w)));
    };
    document.addEventListener('mousemove', mv);
    document.addEventListener('mouseup', up);
  });
}

// Höhe eines Rahmens mit einem Griff am unteren Rand ändern (Doppelklick = Standardhöhe aus dem CSS).
// done(h) bekommt die neue Höhe in Pixeln bzw. 0 für „Standard“.
// prop: Stileigenschaft (height oder maxHeight); min / max: Zahl oder Funktion, die beim Anfassen ausgewertet wird;
// scroller: Bereich, der am Rand des Fensters beim Ziehen mitrollt
function attachHeightGrip(handle, box, done, { min = 90, max = 900, prop = 'height', scroller = null } = {}) {
  if (!handle || !box) return;
  handle.title = 'Höhe ändern (ziehen, Doppelklick = Standard)';
  handle.addEventListener('dblclick', () => { box.style[prop] = ''; done(0); });
  handle.addEventListener('mousedown', e => {
    if (e.button !== 0) return;
    e.preventDefault();
    const y0 = e.clientY, h0 = box.getBoundingClientRect().height;
    document.body.classList.add('row-resizing');
    handle.classList.add('on');
    const lo = typeof min === 'function' ? min() : min, hi = typeof max === 'function' ? max() : max;
    const s0 = scroller ? scroller.scrollTop : 0;
    let hgt = h0, y = y0;
    const apply = () => {
      hgt = Math.round(Math.min(hi, Math.max(lo, h0 + y - y0 + (scroller ? scroller.scrollTop - s0 : 0))));
      box.style[prop] = hgt + 'px';
    };
    const mv = ev => { y = ev.clientY; apply(); };
    const roll = scroller && setInterval(() => {
      const r = scroller.getBoundingClientRect();
      const d = y > r.bottom - 24 ? 14 : y < r.top + 24 ? -14 : 0;
      if (d && (d > 0 ? hgt < hi : hgt > lo)) { scroller.scrollTop += d; apply(); }
    }, 16);
    const up = () => {
      clearInterval(roll);
      document.removeEventListener('mousemove', mv);
      document.removeEventListener('mouseup', up);
      document.body.classList.remove('row-resizing');
      handle.classList.remove('on');
      if (Math.abs(hgt - h0) >= 1) done(hgt);
    };
    document.addEventListener('mousemove', mv);
    document.addEventListener('mouseup', up);
  });
}

// Tabellenzeile weit oben im sichtbaren Bereich zeigen (unter dem festen Kopf, mit etwas Platz für die Zeilen davor)
function scrollRowTop(wrap, tr) {
  const head = $('thead', wrap), row = tr.getBoundingClientRect();
  wrap.scrollTop += row.top - wrap.getBoundingClientRect().top - (head ? head.offsetHeight : 0) - 2 * row.height;
}

// ---------------------------------------------------------------- Zwischenablage
async function copyText(t) {
  try { await navigator.clipboard.writeText(t); return true; }
  catch {
    const ta = document.createElement('textarea'); ta.value = t; document.body.appendChild(ta); ta.select();
    const ok = document.execCommand('copy'); ta.remove(); return ok;
  }
}

// Datei-/Ordnerauswahl von Windows: solange sie offen ist, ist das Hauptfenster gesperrt
// (Mausklicks und Tasten gehen nicht an die Oberfläche)
async function pickDialog(cmd, args) {
  const back = h(`<div class="backdrop pick-lock"><div class="pick-hint">${icon('folderOpen')}<span>Auswahlfenster ist geöffnet – bitte dort eine Datei bzw. einen Ordner wählen oder „Abbrechen“ klicken.</span></div></div>`);
  const block = e => { e.preventDefault(); e.stopPropagation(); };
  document.addEventListener('keydown', block, true);
  document.addEventListener('keyup', block, true);
  $('#modalLayer').appendChild(back);
  // Titel und Dateityp des Windows-Dialogs in der gewählten Sprache
  args = Object.assign({}, args);
  if (args.title) args.title = tr(args.title);
  if (args.filter) args.filter = tr(args.filter);
  try { return await invoke(cmd, args); }
  finally {
    document.removeEventListener('keydown', block, true);
    document.removeEventListener('keyup', block, true);
    back.remove();
  }
}

async function openPath(p) {
  try { await invoke('open_path', { path: p }); }
  catch (e) { msg.warn('Konnte nicht geöffnet werden:\n' + p + '\n\n' + e); }
}
// schon im Browser geöffneten Preisbericht nach vorne holen; ist er dort nicht mehr offen, wird er wieder geöffnet
async function showReport(p) {
  try { if (await invoke('show_report', { path: p })) return; } catch (e) { console.warn(e); }
  await openPath(p);
}
async function showInExplorer(p) {
  try { await invoke('show_in_explorer', { path: p }); }
  catch (e) { msg.warn(String(e)); }
}

// ---------------------------------------------------------------- Spalten verschieben
// Spaltenkopf mit der Maus nach links oder rechts ziehen; onMove(von, nach) bekommt die Positionen der sichtbaren Spalten.
function attachColDrag(table, onMove) {
  const ths = $$('thead th', table);
  ths.forEach((th, i) => {
    th.addEventListener('mousedown', e => {
      if (e.button !== 0 || e.target.closest('.col-rz')) return;
      const x0 = e.clientX;
      let drag = false, mark = null, slot = i;
      const wrap = table.closest('.table-wrap') || table;
      const mv = ev => {
        if (!drag) {
          if (Math.abs(ev.clientX - x0) < 6) return;
          drag = true;
          th.classList.add('col-drag');
          document.body.classList.add('col-moving');
          mark = document.createElement('div');
          mark.className = 'col-drop';
          document.body.appendChild(mark);
        }
        slot = ths.length;
        for (let j = 0; j < ths.length; j++) {
          const r = ths[j].getBoundingClientRect();
          if (ev.clientX < r.left + r.width / 2) { slot = j; break; }
        }
        const wr = wrap.getBoundingClientRect(), hr = th.getBoundingClientRect();
        const x = slot < ths.length ? ths[slot].getBoundingClientRect().left : ths[ths.length - 1].getBoundingClientRect().right;
        mark.style.left = Math.max(wr.left, Math.min(wr.right - 2, x - 1)) + 'px';
        mark.style.top = hr.top + 'px';
        mark.style.height = Math.max(hr.height, wr.bottom - hr.top) + 'px';
      };
      const up = () => {
        document.removeEventListener('mousemove', mv);
        document.removeEventListener('mouseup', up);
        if (!drag) return;
        th.classList.remove('col-drag');
        document.body.classList.remove('col-moving');
        if (mark) mark.remove();
        table.dataset.justResized = '1';           // folgenden Klick (Sortieren) ignorieren
        setTimeout(() => { delete table.dataset.justResized; }, 0);
        const to = slot > i ? slot - 1 : slot;
        if (to !== i) onMove(i, to);
      };
      document.addEventListener('mousemove', mv);
      document.addEventListener('mouseup', up);
    });
  });
}

// ---------------------------------------------------------------- Tabelle mit Spaltenverwaltung
// Gemeinsame Tabelle für den Library Desktop, aufgebaut wie die Bauteiltabelle im Engineering Desktop:
// Spaltenbreite ziehen, Spalten verschieben und ausblenden (Rechtsklick auf die Köpfe), sortieren (Klick: auf, ab, aus)
// und nach Bibliothek gruppieren (Kategorien auf-/zuklappen). Einstellungen werden je Tabelle gespeichert.
// own: Spalten, deren Sichtbarkeit trotz shared nur für diese Tabelle gilt
// shared: Objekt mit colW, hidden, order und saveCols(), dessen Spalteneinstellungen die Tabelle mitbenutzt
// Spalten: { key, head, headText() für wechselnde Überschriften, w, num, fixed (nicht ausblendbar), menu, headHtml, get(x) zum Sortieren, td(x, i) liefert die Zelle }
// Sehr lange Tabellen: gezeichnet werden zuerst nur die obersten Zeilen, der Rest beim Rollen. rows = HTML je Zeile,
// pos[i] = Stelle der Zeile mit data-r="i" in rows
const ROWS_STEP = 400;
function setRows(t, rows, pos, empty) {
  const body = $('tbody', t), wrap = t.parentElement;
  if (t._rows) t._rows.seen.disconnect();
  body.innerHTML = rows.slice(0, ROWS_STEP).join('') || empty;
  const L = t._rows = { rows, pos, n: Math.min(ROWS_STEP, rows.length), binds: [], h: 0, end: null, rest: null };
  L.seen = new IntersectionObserver(l => {
    if (!L.end || !l.some(x => x.isIntersecting)) return;
    // wer weit nach unten springt, bekommt alles bis dorthin
    const below = wrap.getBoundingClientRect().bottom - L.end.getBoundingClientRect().top;
    addRows(t, L.n + ROWS_STEP + Math.max(0, Math.ceil(below / L.h)));
  }, { root: wrap, rootMargin: '800px 0px' });
  if (L.n === rows.length) return;
  L.h = Math.max(16, body.offsetHeight / L.n);
  L.end = h('<div></div>');                         // hält den Platz der fehlenden Zeilen frei
  L.rest = document.createElement('tr');
  L.rest.innerHTML = '<td style="padding:0;border:0;max-width:none"></td>';
  L.rest.firstChild.colSpan = $$('colgroup col', t).length || 1;
  L.rest.firstChild.appendChild(L.end);
  L.end.style.height = `${(rows.length - L.n) * L.h}px`;
  body.appendChild(L.rest);
  L.seen.observe(L.end);
}
function addRows(t, upto) {
  const L = t._rows;
  upto = Math.min(upto, L.rows.length);
  if (upto <= L.n) return;
  const x = document.createElement('tbody');
  x.innerHTML = L.rows.slice(L.n, upto).join('');
  const add = [...x.children];
  L.n = upto;
  L.rest.before(...add);
  L.seen.disconnect();
  if (L.n < L.rows.length) {
    L.end.style.height = `${(L.rows.length - L.n) * L.h}px`;
    L.seen.observe(L.end);
  } else {
    L.rest.remove();
    L.end = null;
  }
  L.binds.forEach(([sel, fn]) => add.forEach(r => { if (r.matches(sel)) fn(r); $$(sel, r).forEach(fn); }));
}
// fn für alle Zeilen (oder Teile davon), auch für die später gezeichneten
function eachRow(t, sel, fn) {
  t._rows.binds.push([sel, fn]);
  $$('tbody ' + sel, t).forEach(fn);
}
// Zeile data-r="i", bei Bedarf gezeichnet
function rowAt(t, i) {
  if (i < 0 || !t || !t._rows) return null;
  addRows(t, (t._rows.pos[i] ?? -1) + 1);
  return $(`tr.item[data-r="${i}"]`, t);
}

class GridTable {
  constructor(o) {
    Object.assign(this, { group: x => x.library, unit: n => `${n} Bauteile`, empty: 'Keine Bauteile gefunden' }, o);
    // flat: Tabelle ohne Kategorien (nur Spalten-Knopf)
    this.colW = {}; this.hidden = new Set(o.hide || []); this.order = []; this.grouped = !o.flat;
    this.collapsed = new Set(); this.sortCol = null; this.sortDir = 1; this.groups = [];
    if (o.shared) {
      ['colW', 'order'].forEach(k => Object.defineProperty(this, k, { get: () => o.shared[k], set: v => { o.shared[k] = v; } }));
      const own = new Set(o.own || []), mine = this.ownHidden = new Set(), all = () => o.shared.hidden;
      const at = k => own.has(k) ? mine : all();
      this.hidden = {
        has: k => at(k).has(k), add: k => at(k).add(k), delete: k => at(k).delete(k),
        clear: () => { mine.clear(); [...all()].forEach(k => { if (!own.has(k)) all().delete(k); }); },
        get size() { return mine.size + [...all()].filter(k => !own.has(k)).length; },
      };
    }
  }
  async load() {
    try {
      const s = JSON.parse((await Settings.get(this.setting)) || '{}') || {};
      if (!this.shared) {
        if (s.w) this.colW = s.w;
        if (s.hidden) this.hidden = new Set(s.hidden);
        if (Array.isArray(s.order)) this.order = s.order;
      } else (s.own || []).forEach(k => this.ownHidden.add(k));
      if (s.grouped != null && !this.flat) this.grouped = !!s.grouped;
    } catch { /* Standard */ }
  }
  save() {
    if (this.shared) { this.shared.saveCols(); Settings.set(this.setting, JSON.stringify({ grouped: this.grouped, own: [...this.ownHidden] })); return; }
    Settings.set(this.setting, JSON.stringify({ w: this.colW, hidden: [...this.hidden], order: this.order, grouped: this.grouped }));
  }
  ordered() {
    const keys = this.order.filter(k => this.cols.some(c => c.key === k));
    this.cols.forEach((c, i) => { if (!keys.includes(c.key)) keys.splice(Math.min(i, keys.length), 0, c.key); });
    return keys.map(k => this.cols.find(c => c.key === k));
  }
  visible() { return this.ordered().filter(c => (!c.onlyFlat || !this.grouped) && (c.fixed || !this.hidden.has(c.key))); }
  // Knöpfe wie in der Bauteiltabelle: Kategorien auf-/zuklappen, Kategorien an/aus, Spalten
  barHtml() {
    const id = this.id;
    if (this.flat) return `<button class="btn icon-btn" id="${id}Cols" title="Spalten ein- und ausblenden (auch per Rechtsklick auf die Spaltenköpfe)"><span data-icon="columns"></span></button>`;
    return `<button class="btn icon-btn" id="${id}Toggle" title="Alle Kategorien auf-/zuklappen"><span data-icon="collapse"></span></button>
      <button class="btn icon-btn" id="${id}Group"><span data-icon="group"></span></button>
      <button class="btn icon-btn" id="${id}Cols" title="Spalten ein- und ausblenden (auch per Rechtsklick auf die Spaltenköpfe)"><span data-icon="columns"></span></button>`;
  }
  tableHtml(cls, bodyId) { return `<table class="grid parts-table ${cls}" id="${this.id}Table"><colgroup></colgroup><thead></thead><tbody id="${bodyId}"></tbody></table>`; }
  bind() {
    const id = this.id;
    if (!this.flat) $('#' + id + 'Toggle').onclick = () => {
      const anyOpen = this.groups.some(g => !this.collapsed.has(g));
      this.collapsed = new Set(anyOpen ? this.groups : []);
      this.onChange();
    };
    if (!this.flat) $('#' + id + 'Group').onclick = () => { this.grouped = !this.grouped; this.save(); this.onChange(); };
    $('#' + id + 'Cols').onclick = () => { const r = $('#' + id + 'Cols').getBoundingClientRect(); this.colMenu(r.left, r.bottom + 4); };
    $(`#${id}Table thead`).addEventListener('contextmenu', e => { e.preventDefault(); this.colMenu(e.clientX, e.clientY); });
  }
  colMenu(x, y) {
    const items = [{ header: 'Spalten anzeigen' }];
    this.ordered().forEach(c => {
      if (c.fixed) return;
      let label = c.menu || c.head;
      if (c.onlyFlat) label += '   (nur ohne Kategorien)';
      items.push({ label, check: !this.hidden.has(c.key), keepOpen: true, action: () => { if (this.hidden.has(c.key)) this.hidden.delete(c.key); else this.hidden.add(c.key); this.save(); this.onChange(); return !this.hidden.has(c.key); } });
    });
    items.push('-', { label: 'Alle Spalten anzeigen', icon: 'refresh', disabled: !this.hidden.size, action: () => { this.hidden.clear(); this.save(); this.onChange(); } });
    items.push({ label: 'Spaltenreihenfolge zurücksetzen', icon: 'columns', disabled: !this.order.length, action: () => { this.order = []; this.save(); this.onChange(); } });
    contextMenu(x, y, items);
  }
  sorted(list) {
    if (!this.sortCol) return list;
    const c = this.cols.find(x => x.key === this.sortCol);
    if (!c || !c.get) return list;
    const idx = new Map(list.map((x, i) => [x, i]));
    const bad = v => v == null || (typeof v === 'number' && (isNaN(v) || v < 0)) || v === '';
    return list.slice().sort((a, b) => {
      const x = c.get(a), y = c.get(b);
      let r;
      if (bad(x) && bad(y)) r = 0; else if (bad(x)) return 1; else if (bad(y)) return -1;
      else r = c.num ? x - y : collator.compare(String(x), String(y));
      return (r || idx.get(a) - idx.get(b)) * this.sortDir;
    });
  }
  // zeichnet Kopf und Zeilen; tr(x, i, tds) baut die Zeile. Liefert die angezeigten Einträge (Index = data-r).
  render(list, tr, empty) {
    const t = $('#' + this.id + 'Table');
    if (!t) return [];
    const cols = this.visible();
    const tog = $('#' + this.id + 'Group');
    if (tog) {
      tog.title = this.grouped ? 'Kategorien aus: alle Einträge als flache Liste' : 'Kategorien an: nach Bibliothek gruppieren';
      tog.classList.toggle('on', this.grouped);
      $('#' + this.id + 'Toggle').disabled = !this.grouped;
    }
    $('colgroup', t).innerHTML = cols.map(() => '<col>').join('');
    $('thead', t).innerHTML = '<tr>' + cols.map(c => {
      const s = this.sortCol === c.key ? `<span class="sort">${this.sortDir > 0 ? '▲' : '▼'}</span>` : '';
      const cls = c.get ? 'sortable' : '';
      if (c.headHtml) return `<th class="${cls} th-st" data-col="${c.key}" title="${esc(c.menu || c.head)}${c.get ? ' – sortieren' : ''}">${c.headHtml()}${s}</th>`;
      return `<th class="${cls}" data-col="${c.key}" style="${c.num ? 'text-align:right' : ''}">${esc(c.headText ? c.headText() : c.head)}${s}</th>`;
    }).join('') + '</tr>';
    const widths = cols.map(c => this.colW[c.key] || c.w);
    attachColResize(t, widths, w => { cols.forEach((c, i) => { this.colW[c.key] = w[i]; }); this.save(); });
    attachColDrag(t, (from, to) => {
      const keys = this.ordered().map(c => c.key);
      const a = keys.indexOf(cols[from].key), b = keys.indexOf(cols[to].key);
      keys.splice(b, 0, keys.splice(a, 1)[0]);
      this.order = keys; this.save(); this.onChange();
    });
    $$('th', t).forEach(th => th.onclick = () => {
      if (t.dataset.justResized) return;
      const c = this.cols.find(x => x.key === th.dataset.col);
      if (!c || !c.get) return;
      if (this.sortCol !== c.key) { this.sortCol = c.key; this.sortDir = 1; }
      else if (this.sortDir === 1) this.sortDir = -1;
      else this.sortCol = null;
      this.onChange();
    });
    const rows = [], shown = [], pos = [];
    const row = x => { const i = shown.length; shown.push(x); pos.push(rows.length); rows.push(tr(x, i, cols.map(c => c.td(x, i)).join(''))); };
    const sorted = this.sorted(list);
    if (this.grouped) {
      const by = new Map();
      sorted.forEach(x => { const g = this.group(x); if (!by.has(g)) by.set(g, []); by.get(g).push(x); });
      this.groups = [...by.keys()].sort(collator.compare);
      this.groups.forEach(g => {
        const items = by.get(g), open = !this.collapsed.has(g);
        rows.push(`<tr class="group" data-g="${esc(g)}"><td colspan="${cols.length}" style="max-width:none"><div class="g">${icon(open ? 'chevDown' : 'chevRight')}<span>${esc(g)}</span><span class="cnt">${esc(this.unit(items.length))}</span></div></td></tr>`);
        if (open) items.forEach(row);
      });
    } else { this.groups = []; sorted.forEach(row); }
    setRows(t, rows, pos, `<tr><td class="empty" colspan="${cols.length}" style="max-width:none">${esc(empty || this.empty)}</td></tr>`);
    eachRow(t, 'tr.group', r => r.onclick = () => {
      const g = r.dataset.g;
      if (this.collapsed.has(g)) this.collapsed.delete(g); else this.collapsed.add(g);
      this.onChange();
    });
    return shown;
  }
}
