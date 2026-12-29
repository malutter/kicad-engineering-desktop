// Zurück / Vor: Verlauf der Aktionen (Seitenwechsel, Ordnerwechsel im Projektbereich, Wechsel Engineering / Library Desktop, Änderungen an Bauteilen,
// Lagerbuchungen, Lagerort/Meldebestand). Pfeile oben links neben dem Suchfeld, die Maustasten „Zurück“ / „Vor“
// (Seitentasten der Maus, wie im Browser), Alt+Links / Alt+Rechts sowie Strg+Z / Strg+Y außerhalb von Eingabefeldern.
const ActionHistory = {
  back: [],
  fwd: [],
  max: 200,
  busy: false,        // während Zurück/Vor ausgeführt wird, entstehen keine neuen Einträge
  group: null,        // Sammelt Einträge einer zusammengehörigen Aktion (batch)
  quiet: 0,           // > 0: Aufrufe werden nicht aufgezeichnet (z. B. automatische Wartung)

  init() {
    $('#btnBack').onclick = () => this.undo();
    $('#btnFwd').onclick = () => this.redo();
    // Maustasten „Zurück“ (Taste 4, XButton1) und „Vor“ (Taste 5, XButton2). Je nach WebView2-Version kommen sie
    // als Mausereignis in der Seite an oder werden von der WebView selbst als Navigation im Seitenverlauf
    // ausgeführt. Beides wird abgefangen: die Mausereignisse direkt, die Navigation über drei feste
    // Verlaufseinträge (Zurück | Mitte | Vor), auf deren mittlerem das Programm immer steht.
    const side = e => e.button === 3 || e.button === 4;
    ['mousedown', 'auxclick', 'pointerdown', 'pointerup'].forEach(t => document.addEventListener(t, e => { if (side(e)) { e.preventDefault(); e.stopPropagation(); } }, true));
    document.addEventListener('mouseup', e => {
      if (!side(e)) return;
      e.preventDefault(); e.stopPropagation();
      this.sideButton(e.button === 3 ? 'back' : 'forward');
    }, true);
    // Hauptweg ab 0.2.5: das Programm fängt die Maustasten (und die Tasten „Browser zurück / vor“, die manche
    // Maustreiber stattdessen senden) auf Windows-Ebene ab und meldet sie als Ereignis „mouse-nav“
    listen('mouse-nav', e => this.sideButton(e.payload)).catch(() => {});
    this.armBrowserHistory();
    document.addEventListener('keydown', e => {
      if (e.key === 'BrowserBack' || e.key === 'BrowserForward') {
        e.preventDefault();
        this.sideButton(e.key === 'BrowserBack' ? 'back' : 'forward');
        return;
      }
      if (e.altKey && !e.ctrlKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
        e.preventDefault();
        if (e.key === 'ArrowLeft') this.undo(); else this.redo();
        return;
      }
      const inField = e.target.closest && e.target.closest('input, textarea, select, [contenteditable="true"]');
      if (inField || !e.ctrlKey || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === 'z' && !e.shiftKey) { e.preventDefault(); this.undo(); }
      else if (k === 'y' || (k === 'z' && e.shiftKey)) { e.preventDefault(); this.redo(); }
    });
    this.hookStock();
    this.update();
  },

  // Verlauf der WebView: [ked-back] [ked-mid] [ked-fwd]; das Programm steht auf „ked-mid“. Führt die WebView die
  // Maustaste „Zurück“ / „Vor“ selbst als Navigation aus, landet sie auf dem Nachbareintrag (popstate) – das wird
  // als Zurück bzw. Vor ausgeführt und danach wieder auf den mittleren Eintrag gesprungen.
  // Seitentaste der Maus; kommt dieselbe Taste auf mehreren Wegen an, zählt sie nur einmal
  sideButton(dir) {
    const now = Date.now();
    if (now - (this.mouseAt || 0) < 200 && this.mouseDir === dir) return;
    this.mouseAt = now; this.mouseDir = dir;
    if (dir === 'back') this.undo(); else this.redo();
  },

  armBrowserHistory() {
    try {
      history.replaceState({ ked: 'back' }, '');
      history.pushState({ ked: 'mid' }, '');
      history.pushState({ ked: 'fwd' }, '');
      this.skipPop = 1;
      history.back();
    } catch (e) { return; }
    window.addEventListener('popstate', ev => {
      const k = ev.state && ev.state.ked;
      if (this.skipPop > 0) { this.skipPop--; if (k === 'mid') return; }
      if (k !== 'back' && k !== 'fwd') return;
      // zurück auf den mittleren Eintrag
      this.skipPop++;
      if (k === 'back') history.forward(); else history.back();
      // dieselbe Maustaste wurde evtl. schon auf einem anderen Weg ausgeführt
      this.sideButton(k === 'back' ? 'back' : 'forward');
    });
  },

  // Eintrag: { label, undo: async fn, redo: async fn, data: true, page }
  // data = verändert Bibliotheks- oder Lagerdaten (danach werden die Ansichten neu eingelesen)
  push(e) {
    if (this.busy || this.quiet) return;
    if (this.group) { this.group.push(e); return; }
    this.back.push(e);
    if (this.back.length > this.max) this.back.shift();
    this.fwd = [];
    this.update();
  },

  // mehrere Änderungen als eine Aktion: Zurück nimmt sie gemeinsam zurück
  async batch(label, fn) {
    if (this.group || this.busy) return fn();
    const items = this.group = [];
    try { return await fn(); }
    finally {
      this.group = null;
      if (items.length === 1) this.push(Object.assign(items[0], { label: label || items[0].label }));
      else if (items.length > 1) this.push({
        label, data: items.some(x => x.data),
        undo: async () => { for (const x of [...items].reverse()) await x.undo(); },
        redo: async () => { for (const x of items) await x.redo(); },
      });
    }
  },

  // ohne Aufzeichnung ausführen
  async silent(fn) { this.quiet++; try { return await fn(); } finally { this.quiet--; } },

  async undo() { await this.step(this.back, this.fwd, 'undo'); },
  async redo() { await this.step(this.fwd, this.back, 'redo'); },

  async step(from, to, dir) {
    if (this.busy || !from.length || $('#modalLayer').children.length) return;
    // ungespeicherte Änderungen im Bauteil-Editor zuerst klären
    if (typeof LibDesk !== 'undefined' && LibDesk.dirty && !await LibDesk.confirmLeave()) return;
    if (typeof LibDesk !== 'undefined') LibDesk.dirty = false;
    const e = from.pop();
    this.busy = true;
    this.update();
    try {
      await e[dir]();
      to.push(e);
      if (e.data) await this.reload();
      if (!e.nav) {
        const t = (dir === 'undo' ? 'Zurückgenommen: ' : 'Wiederholt: ') + tr(e.label);
        status(t); toast(t);
      }
    } catch (err) {
      msg.warn((dir === 'undo' ? 'Konnte nicht zurückgenommen werden' : 'Konnte nicht wiederholt werden') + ':\n' + tr(e.label) + '\n\n' + err);
    } finally {
      this.busy = false;
      this.update();
    }
  },

  // Bibliothek und Lager neu einlesen und die sichtbare Seite neu aufbauen
  async reload() {
    if (typeof StockMeta !== 'undefined') await StockMeta.load().catch(() => {});
    if (typeof LibTrash !== 'undefined') await LibTrash.load().catch(() => {});
    if (typeof LibDesk !== 'undefined' && LibDesk.built) { await LibDesk.afterChange(''); }
    else { await Lager.load(); App.scan = await invoke('scan_library', { lib: App.lib, now: dateNow() }); Parts.load(App.scan); Overview.render(); }
    Parts.svgCache = {};
    if (App.page === 'parts' && Parts.detail) Parts.renderDetail(Parts.cur);
  },

  update() {
    const b = $('#btnBack'), f = $('#btnFwd');
    if (!b || !f) return;
    const lb = this.back[this.back.length - 1], lf = this.fwd[this.fwd.length - 1];
    b.disabled = !lb || this.busy;
    f.disabled = !lf || this.busy;
    b.title = lb ? `Zurück: ${tr(lb.label)} (Alt+Links, Maustaste „Zurück“)` : 'Zurück (Alt+Links, Maustaste „Zurück“)';
    f.title = lf ? `Vor: ${tr(lf.label)} (Alt+Rechts, Maustaste „Vor“)` : 'Vor (Alt+Rechts, Maustaste „Vor“)';
  },

  // ------------------------------------------------------------ Aufzeichnung der Backend-Aufrufe
  // wird von invoke() in util.js aufgerufen, bevor der Befehl ausgeführt wird
  async around(cmd, args, run) {
    if (this.busy || this.quiet || !App.lib) return run();
    if (cmd === 'set_symbol_props') return this.recProps(args, run);
    if (cmd === 'delete_symbols') return this.recDelete(args, run);
    if (cmd === 'restore_symbol') return this.recRestore(args, run);
    if (cmd === 'rename_symbol') return this.recRename(args, run);
    return run();
  },

  find(library, symbol) { return Parts.all.find(p => p.library === library && p.symbol === symbol) || null; },

  // Felder: vorherige Werte merken, Zurück schreibt sie zurück (bzw. entfernt neu angelegte Felder)
  async recProps(args, run) {
    const keys = [...(args.props || []).map(x => x[0]), ...(args.remove || [])];
    const snap = [];
    for (const [library, symbol] of args.items || []) {
      const p = this.find(library, symbol);
      if (!p) continue;
      const set = [], rem = [];
      for (const k of keys) {
        // Präfix (z. B. „Price LCSC 2 (EUR, “): alle passenden Felder
        const names = k.endsWith(', ') ? Object.keys(p.props).filter(x => x.startsWith(k)) : [k];
        if (k.endsWith(', ') && !names.length) continue;
        for (const n of names) {
          if (p.props[n] != null) set.push([n, String(p.props[n])]);
          else if (/^Datasheet [23]$/.test(n)) set.push([n, '']); // steht nicht im Symbol, siehe arrange.rs
          else rem.push(n);
        }
      }
      snap.push({ library, symbol, set, rem });
    }
    const res = await run();
    const call = Object.assign({}, args);
    const label = this.propsLabel(args);
    if (snap.length) this.push({
      label, data: true,
      undo: async () => {
        for (const s of snap) await invoke('set_symbol_props', { lib: App.lib, items: [[s.library, s.symbol]], props: s.set, remove: s.rem });
      },
      redo: async () => { await invoke('set_symbol_props', call); },
    });
    return res;
  },
  propsLabel(args) {
    const items = args.items || [];
    const who = items.length === 1 ? items[0][1] : `${items.length} Bauteile`;
    const keys = [...(args.props || []).map(x => x[0]), ...(args.remove || [])];
    if (keys.length && keys.every(k => /^Lifecycle/.test(k))) return `Bauteilstatus von ${who}`;
    if (keys.length === 1) return `Feld „${keys[0]}“ von ${who}`;
    return `Änderung an ${who}`;
  },

  // Löschen: Zurück stellt die Symbole wieder her (und nimmt sie aus dem Papierkorb), Vor löscht sie erneut
  async recDelete(args, run) {
    const removed = await run();
    const list = (removed || []).map(x => ({ library: x.library, symbol: x.symbol, block: x.block }));
    if (list.length) this.push({
      label: list.length === 1 ? `${list[0].symbol} gelöscht` : `${list.length} Bauteile gelöscht`, data: true,
      undo: async () => {
        for (const x of list) await invoke('restore_symbol', { lib: App.lib, library: x.library, block: x.block });
        await LibTrash.load();
        LibTrash.items = LibTrash.items.filter(t => !list.some(x => x.library === t.library && x.symbol === t.symbol && x.block === t.block));
        await LibTrash.save();
      },
      redo: async () => {
        await invoke('delete_symbols', { lib: App.lib, items: list.map(x => [x.library, x.symbol]) });
        await LibTrash.load();
        const t = nowIso();
        list.forEach(x => LibTrash.items.unshift({ t, library: x.library, symbol: x.symbol, block: x.block }));
        await LibTrash.save();
      },
    });
    return removed;
  },

  // Wiederherstellen aus dem Papierkorb: Zurück löscht das Symbol wieder (zurück in den Papierkorb)
  async recRestore(args, run) {
    const res = await run();
    const m = String(args.block || '').match(/^\s*\(symbol\s+"([^"]+)"/);
    if (m) {
      const x = { library: args.library, symbol: m[1], block: args.block };
      this.push({
        label: `${x.symbol} wiederhergestellt`, data: true,
        undo: async () => {
          await invoke('delete_symbols', { lib: App.lib, items: [[x.library, x.symbol]] });
          await LibTrash.load();
          LibTrash.items.unshift({ t: nowIso(), library: x.library, symbol: x.symbol, block: x.block });
          await LibTrash.save();
        },
        redo: async () => {
          await invoke('restore_symbol', { lib: App.lib, library: x.library, block: x.block });
          await LibTrash.load();
          LibTrash.items = LibTrash.items.filter(t => !(t.library === x.library && t.symbol === x.symbol && t.block === x.block));
          await LibTrash.save();
        },
      });
    }
    return res;
  },

  async recRename(args, run) {
    const res = await run();
    const a = Object.assign({}, args);
    this.push({
      label: `${a.old} umbenannt in ${a.new}`, data: true,
      undo: async () => { await invoke('rename_symbol', { lib: App.lib, library: a.library, old: a.new, new: a.old }); },
      redo: async () => { await invoke('rename_symbol', a); },
    });
    return res;
  },

  // ------------------------------------------------------------ Lager (Buchungen, Lagerort / Meldebestand)
  hookStock() {
    if (typeof StockMeta === 'undefined' || StockMeta._hist) return;
    StockMeta._hist = true;
    const book = StockMeta.book.bind(StockMeta), set = StockMeta.set.bind(StockMeta);
    StockMeta.book = async (p, o) => {
      if (this.busy || this.quiet) return book(p, o);
      const q = { library: p.library, symbol: p.symbol, props: Object.assign({}, p.props) };
      const old = Lager.get(q);
      const n = await book(p, o);
      if (n !== old) this.push({
        label: `Lagerbuchung ${p.symbol} (${old < 0 ? 'nicht erfasst' : nf0.format(old)} → ${n < 0 ? 'nicht erfasst' : nf0.format(n)})`, data: true,
        undo: async () => { await book(q, { abs: old, note: 'zurückgenommen' }); },
        redo: async () => { await book(q, { abs: n, note: o && o.note ? o.note : 'wiederholt' }); },
      });
      return n;
    };
    StockMeta.set = async (p, m) => {
      if (this.busy || this.quiet) return set(p, m);
      const q = { library: p.library, symbol: p.symbol, props: Object.assign({}, p.props) };
      const before = Object.assign({}, StockMeta.get(q));
      await set(p, m);
      const after = Object.assign({}, StockMeta.get(q));
      if (JSON.stringify(before) === JSON.stringify(after)) return;
      const full = v => Object.assign({ min: null, loc: '', note: '' }, v);
      this.push({
        label: `Lagerort / Meldebestand von ${p.symbol}`, data: true,
        undo: async () => { await set(q, full(before)); },
        redo: async () => { await set(q, full(after)); },
      });
    };
  },

  // ------------------------------------------------------------ Ordnerwechsel im Projektbereich (Übersicht)
  // Zurück öffnet wieder den vorherigen Ordner (und dafür die Übersicht), Vor den Ordner danach
  folder(from, to) {
    if (this.busy || this.quiet || !from || !to || P.same(from, to)) return;
    const open = async dir => {
      if (App.page !== 'overview') await App.go('overview');
      await Projects.selectFolder(dir);
    };
    this.push({
      label: `Ordner „${P.name(to) || to}“`, nav: true,
      undo: () => open(from),
      redo: () => open(to),
    });
  },

  // ------------------------------------------------------------ Seitenwechsel
  nav(from, to) {
    if (this.busy || this.quiet || !from || from === to) return;
    this.push({
      label: `Seite „${PAGE_TITLES[to]}“`, nav: true,
      undo: () => App.go(from),
      redo: () => App.go(to),
    });
  },
};
