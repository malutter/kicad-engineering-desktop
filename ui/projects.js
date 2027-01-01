// Projekte: Ordnerbaum, Dateiliste, KiCad öffnen, Dateien verwalten
const GERBER_EXT = new Set(['.gbr', '.gbrjob', '.gtl', '.gbl', '.gto', '.gbo', '.gts', '.gbs', '.gtp', '.gbp', '.gko', '.gm1', '.gml',
  '.g1', '.g2', '.g3', '.g4', '.gp1', '.gp2', '.drl', '.xln', '.exc', '.ncd']);
const KICAD_FILES = new Set(['.kicad_pro', '.kicad_sch', '.kicad_pcb']);
const isRevName = n => /^\d{1,3}$/.test(n || '');
// Anzeige eines Projekt-Ordners: „Name“ bzw. „Name\01“ für einen Revisionsordner
const projLabel = d => isRevName(P.name(d)) ? P.name(P.dir(d)) + '\\' + P.name(d) : P.name(d);

function typeName(e) {
  if (e.dir) {
    const sub = { 'cad-data': 'KiCad-Projektdateien', 'cam-data': 'Gerber- und Bohrdaten', production: 'Fertigung (Bestückung, BOM)', documents: 'Dokumente (Datenblätter, Guidelines)', '.misc': 'Sonstiges' }[e.name.toLowerCase()];
    if (sub) return sub;
    return e.project ? (isRevName(e.name) ? 'Revision' : 'Projektordner') : 'Ordner';
  }
  const x = P.ext(e.name);
  const t = {
    '.kicad_pro': 'KiCad-Projekt', '.kicad_sch': 'Schaltplan', '.kicad_pcb': 'Leiterplatte (Layout)', '.kicad_prl': 'Projekt-Einstellungen',
    '.kicad_sym': 'Symbolbibliothek', '.kicad_mod': 'Footprint', '.kicad_wks': 'Zeichnungsrahmen', '.kicad_dru': 'Designregeln',
    '.net': 'Netzliste', '.csv': 'CSV-Tabelle', '.pdf': 'PDF', '.step': '3D-Modell (STEP)', '.stp': '3D-Modell (STEP)', '.wrl': '3D-Modell (VRML)',
    '.zip': 'ZIP-Archiv', '.lck': 'Sperrdatei', '.bak': 'Sicherung', '.svg': 'SVG-Grafik', '.png': 'Bild', '.jpg': 'Bild', '.jpeg': 'Bild',
    '.txt': 'Text', '.md': 'Text', '.html': 'HTML-Seite',
  }[x];
  if (t) return t;
  if (GERBER_EXT.has(x)) return ['.drl', '.xln', '.exc', '.ncd'].includes(x) ? 'Bohrdaten' : 'Gerber';
  return x.length > 1 ? x.slice(1).toUpperCase() + '-Datei' : 'Datei';
}
function fileIcon(e) {
  if (e.dir) return e.project ? (isRevName(e.name) ? 'tag' : 'project') : 'folder';
  const x = P.ext(e.name);
  if (x === '.kicad_pro') return 'kicad';
  if (x === '.kicad_sch') return 'schematic';
  if (x === '.kicad_pcb') return 'board';
  if (x === '.zip') return 'archive';
  if (x === '.pdf') return 'datasheet';
  if (GERBER_EXT.has(x)) return 'layers';
  return 'file';
}

const Projects = {
  root: null,
  curDir: null,
  tree: null,              // {path, name, project, hasChildren, children, expanded}
  treeSel: null,           // Pfad des markierten Ordners links (null = Dateien rechts markiert)
  entries: [],
  sel: new Set(),
  anchor: -1,
  sig: null,
  editing: false,
  btnGen: 0,
  sortKey: 'name',         // name | type | date | size
  sortDir: 1,

  build() {
    const card = h(`
      <div class="card projects">
        <div class="card-head"><h2>Projekte</h2><span class="sub" id="prRootLabel"></span></div>
        <div class="proj-toolbar">
          <button class="btn icon-btn" id="prNew" title="Neues Projekt anlegen"><span data-icon="plus"></span></button>
          <button class="btn icon-btn" id="prRev" title="Neue Revision: nächsten Revisionsordner (02, 03, …) anlegen und alle Dateien hineinkopieren (Projektordner oder neuesten Revisionsordner wählen)"><span data-icon="tag"></span></button>
          <div class="sep"></div>
          <button class="btn icon-btn" id="prOpen" title="Projekt in KiCad öffnen"><span data-icon="kicad"></span></button>
          <button class="btn icon-btn" id="prDesign" title="Schaltplan und Layout mit KI zeichnen (PCB-Design)"><span data-icon="ai"></span></button>
          <button class="btn icon-btn" id="prSch" title="Schaltplan öffnen"><span data-icon="schematic"></span></button>
          <button class="btn icon-btn" id="prPcb" title="Layout öffnen (fehlt es, wird es angelegt)"><span data-icon="board"></span></button>
          <button class="btn icon-btn" id="prExplorer" title="Im Explorer zeigen"><span data-icon="folderOpen"></span></button>
          <div class="sep"></div>
          <button class="btn icon-btn" id="prCheck" title="Projekt prüfen: Ampel vor dem Bestellen (ERC, DRC, LCSC, Preise, Lager, Gerber, Kosten)"><span data-icon="check"></span></button>
          <button class="btn icon-btn" id="prPkg" title="Fertigungspaket: Gerber, Bestückung, BOM, PDF und STEP in einem Ordner mit Revision und als ZIP"><span data-icon="archive"></span></button>
          <button class="btn icon-btn" id="prBoard" title="Platinenbild: 3D-Bild der Leiterplatte (oben/unten)"><span data-icon="photo"></span></button>
          <div class="sep"></div>
          <button class="btn icon-btn" id="prClean" title="Projekt bereinigen: Fertigungsdaten, Stücklisten, Metadaten und temporäre Dateien auswählen und in den Papierkorb legen"><span data-icon="eraser"></span></button>
        </div>
        <div class="proj-migrate" id="prMigrate" hidden></div>
        <div class="proj-path" id="prPath"></div>
        <div class="proj-split">
          <div class="tree" id="prTree" tabindex="0"></div>
          <div class="split-h" id="prSplit"></div>
          <div class="files">
            <div class="actionbar" id="prActions">
              <button class="icon-btn" id="abUp" title="Eine Ebene nach oben (Rücktaste)"><span data-icon="up"></span></button>
              <button class="icon-btn" id="abRefresh" title="Aktualisieren (F5)"><span data-icon="refresh"></span></button>
              <span class="grp-sep"></span>
              <button class="icon-btn" id="abNewFolder" title="Neuer Ordner"><span data-icon="folderPlus"></span></button>
              <span class="grp-sep"></span>
              <button class="icon-btn" id="abRename" title="Umbenennen (F2)"><span data-icon="pencil"></span></button>
              <button class="icon-btn" id="abDup" title="Duplizieren – Kopie im selben Ordner anlegen (Strg+D)"><span data-icon="duplicate"></span></button>
              <button class="icon-btn danger" id="abDelete" title="Löschen – in den Papierkorb (Entf)"><span data-icon="trash"></span></button>
              <span class="grp-sep"></span>
              <button class="icon-btn" id="abCopyPath" title="Pfad in die Zwischenablage kopieren (Strg+Umschalt+C)"><span data-icon="clipboard"></span></button>
              <button class="icon-btn" id="abZip" title="Als ZIP sichern – mit Datum, im selben Ordner"><span data-icon="archive"></span></button>
              <span class="hint" id="prHint"></span>
            </div>
            <div class="table-wrap" id="prListWrap" tabindex="0">
              <table class="grid" id="prList">
                <colgroup><col><col><col><col></colgroup>
                <thead><tr><th class="sortable" data-sort="name">Name</th><th class="sortable" data-sort="type">Typ</th><th class="sortable" data-sort="date">Geändert</th><th class="sortable" data-sort="size" style="text-align:right">Größe</th></tr></thead>
                <tbody></tbody>
              </table>
            </div>
          </div>
        </div>
      </div>`);
    const on = (id, fn) => { $('#' + id, card).onclick = fn; };
    on('prNew', () => this.newProject());
    on('prOpen', () => this.openProject());
    on('prDesign', () => this.design());
    on('prSch', () => this.openSchematic());
    on('prPcb', () => this.openLayout());
    on('prExplorer', () => this.showExplorer());
    on('prCheck', () => this.toTool('Pruefen'));
    on('prPkg', () => this.toTool('Paket'));
    on('prBoard', () => this.board());
    on('prClean', () => this.cleanProject());
    on('prRev', () => this.revision());
    on('abUp', () => this.goUp());
    on('abRefresh', () => this.reload());
    on('abNewFolder', () => this.newFolder());
    on('abRename', () => this.folderMode() ? this.beginTreeEdit(this.treeSel || this.curDir) : this.rename());
    on('abDup', () => this.duplicate());
    on('abDelete', () => this.folderMode() ? this.deleteTreeFolder() : this.deleteSelected());
    on('abCopyPath', () => this.copyPath());
    on('abZip', () => this.zip());

    const tree = $('#prTree', card);
    tree.addEventListener('keydown', e => this.onTreeKey(e));
    const wrap = $('#prListWrap', card);
    wrap.addEventListener('keydown', e => this.onListKey(e));
    wrap.addEventListener('contextmenu', e => {
      if (e.target.closest('tr.item')) return;
      e.preventDefault();
      this.clearSel();
      this.listMenu(e.clientX, e.clientY);
    });
    wrap.addEventListener('mousedown', e => { if (!e.target.closest('tr.item') && e.button === 0 && !e.target.closest('input')) { this.clearSel(); } });
    // Sortieren per Klick auf die Spaltenüberschrift (Ordner bleiben oben, wie im Explorer)
    $$('#prList th.sortable', card).forEach(th => th.onclick = () => {
      if ($('#prList', card).dataset.justResized) return;
      const k = th.dataset.sort;
      if (this.sortKey === k) this.sortDir = -this.sortDir; else { this.sortKey = k; this.sortDir = k === 'date' ? -1 : 1; }
      Settings.set('TauriProjectSort', this.sortKey + ',' + this.sortDir);
      this.sortEntries();
      this.renderList();
    });
    Settings.get('TauriProjectSort').then(v => {
      const [k, d] = String(v || '').split(',');
      if (['name', 'type', 'date', 'size'].includes(k)) { this.sortKey = k; this.sortDir = d === '-1' ? -1 : 1; }
      this.renderSortMark();
    });
    // Spaltenbreiten wie im Explorer
    Settings.get('TauriProjectCols3').then(v => {
      let w = [340, 150, 150, 90];
      try { const s = JSON.parse(v || 'null'); if (Array.isArray(s) && s.length === 4) w = s.map(x => Math.max(40, +x || 100)); } catch { /* Standard */ }
      attachColResize($('#prList', card), w, ww => Settings.set('TauriProjectCols3', JSON.stringify(ww)));
    });
    attachSplitter($('#prSplit', card), { host: $('.proj-split', card), cssVar: '--tree-w', setting: 'TauriTreeWidth', side: 'left', min: 160, max: 700, def: 290 });
    setInterval(() => this.poll(), 1500);
    this.card = card;
    return card;
  },

  // ============================================================== Stammordner, Baum
  async setRoot(dir) {
    this.root = dir;
    const info = await invoke('path_info', { path: dir });
    $('#prRootLabel').textContent = dir;
    if (!info.exists) {
      this.tree = null;
      this.curDir = null;
      this.entries = [];
      this.renderTree();
      this.renderList();
      $('#prPath').innerHTML = `<span class="warn-text">Projektordner nicht gefunden: ${esc(dir)} – bitte unter Einstellungen → Ordner wechseln</span>`;
      this.updateButtons();
      return;
    }
    this.tree = { path: dir, name: P.name(dir), project: info.project, hasChildren: true, children: null, expanded: true };
    await this.loadChildren(this.tree);
    this.renderTree();
    await this.selectFolder(dir, true);
    this.checkMigration();
    this.ensureDocs();
  },

  // fehlende Ordner „documents“ in den Revisionsordnern bestehender Projekte anlegen
  async ensureDocs() {
    if (!this.root) return;
    const made = await invoke('ensure_docs_dirs', { root: this.root }).catch(() => []);
    if (!made.length) return;
    for (const d of new Set(made.map(m => P.dir(m)))) await this.refreshNode(d).catch(() => {});
    if (this.curDir && made.some(m => P.same(P.dir(m), this.curDir))) await this.loadList();
  },

  async reload() {
    const keep = this.curDir;
    const keepSel = new Set(this.sel);
    const expanded = new Set();
    const walk = n => { if (n.expanded) expanded.add(n.path.toLowerCase()); (n.children || []).forEach(walk); };
    if (this.tree) walk(this.tree);
    if (!this.root) return;
    const info = await invoke('path_info', { path: this.root });
    if (!info.exists) { await this.setRoot(this.root); return; }
    this.tree = { path: this.root, name: P.name(this.root), project: info.project, hasChildren: true, children: null, expanded: true };
    const load = async n => {
      await this.loadChildren(n);
      for (const c of n.children) if (expanded.has(c.path.toLowerCase())) { c.expanded = true; await load(c); }
    };
    await load(this.tree);
    const target = keep && (await invoke('path_info', { path: keep })).exists ? keep : this.root;
    await this.navigateTo(target, true);
    this.sel = new Set([...keepSel].filter(p => this.entries.some(e => P.same(e.path, p))));
    if (this.sel.size) this.treeSel = null;
    this.renderTree();
    this.renderList();
    this.updateButtons();
    this.checkMigration();
  },

  async loadChildren(n) {
    const subs = await invoke('list_subdirs', { path: n.path });
    const old = new Map((n.children || []).map(c => [c.path.toLowerCase(), c]));
    n.children = subs.map(s => {
      const o = old.get(s.path.toLowerCase());
      return { path: s.path, name: s.name, project: s.project, hasChildren: s.children, children: o ? o.children : null, expanded: o ? o.expanded : false };
    });
    n.hasChildren = n.children.length > 0;
  },

  findNode(path, n) {
    n = n || this.tree;
    if (!n) return null;
    if (P.same(n.path, path)) return n;
    for (const c of n.children || []) { const r = this.findNode(path, c); if (r) return r; }
    return null;
  },
  parentNode(path, n) {
    n = n || this.tree;
    for (const c of (n && n.children) || []) {
      if (P.same(c.path, path)) return n;
      const r = this.parentNode(path, c);
      if (r) return r;
    }
    return null;
  },

  async refreshNode(path) {
    const n = this.findNode(path);
    if (n) { await this.loadChildren(n); this.renderTree(); }
  },

  // Baum bis zum Ordner aufklappen und auswählen
  async navigateTo(dir, quiet) {
    if (!this.tree) return;
    let n = this.tree;
    const target = P.win(dir).replace(/\\+$/, '');
    const prev = this.curDir;
    while (n && !P.same(n.path, target)) {
      if (!n.children) await this.loadChildren(n);
      n.expanded = true;
      n = n.children.find(c => target.toLowerCase().startsWith(c.path.toLowerCase() + '\\') || P.same(c.path, target)) || null;
    }
    await this.showFolder(n ? n.path : dir, quiet);
    // Ordnerwechsel für Zurück / Vor merken (nicht beim stillen Neuaufbau)
    if (!quiet && typeof ActionHistory !== 'undefined') ActionHistory.folder(prev, this.curDir);
    this.treeSel = n ? n.path : null;
    this.sel.clear();
    this.renderTree();
    this.renderList();
    this.updateButtons();
    const el = $('.tree-node.sel', this.card);
    if (el) el.scrollIntoView({ block: 'nearest' });
  },

  async selectFolder(dir, quiet) {
    const info = await invoke('path_info', { path: dir || '' });
    if (!dir || !info.exists) dir = this.root;
    if (!dir) return;
    await this.navigateTo(dir, quiet);
    if (!quiet) $('#prTree', this.card).focus({ preventScroll: true });
  },

  renderTree() {
    const box = $('#prTree', this.card);
    if (!this.tree) { box.innerHTML = '<div class="empty">kein Projektordner</div>'; return; }
    const rows = [];
    const walk = (n, depth) => {
      const sel = this.treeSel && P.same(this.treeSel, n.path);
      rows.push(`<div class="tree-node${sel ? ' sel' : ''}${n.project ? ' project' : ''}" data-path="${esc(n.path)}" style="padding-left:${4 + depth * 16}px">
        <span class="tw">${n.hasChildren ? icon(n.expanded ? 'chevDown' : 'chevRight') : ''}</span>
        ${icon(n.project ? (isRevName(n.name) ? 'tag' : 'project') : (n.expanded && n.hasChildren ? 'folderOpen' : 'folder'), 'fi')}<span class="nm">${esc(n.name)}</span></div>`);
      if (n.expanded) (n.children || []).forEach(c => walk(c, depth + 1));
    };
    walk(this.tree, 0);
    box.innerHTML = rows.join('');
    $$('.tree-node', box).forEach(el => {
      const path = el.dataset.path;
      el.querySelector('.tw').addEventListener('mousedown', e => { e.stopPropagation(); this.toggleNode(path); });
      el.addEventListener('mousedown', e => {
        if (e.button !== 0 && e.button !== 2) return;
        if (e.button === 0 && e.detail === 2) { this.toggleNode(path); return; }   // Doppelklick: auf-/zuklappen
        this.sel.clear();
        if (!P.same(this.treeSel, path) || !P.same(this.curDir, path)) this.navigateTo(path);
        else { this.renderList(); this.updateButtons(); }
      });
      el.addEventListener('contextmenu', async e => {
        e.preventDefault();
        if (!P.same(this.treeSel, path)) await this.navigateTo(path);
        this.treeMenu(e.clientX, e.clientY);
      });
    });
  },

  // alle Ordner zuklappen bis auf die Ebene der Projekte: offen bleiben nur Ordner (ohne Projekt), unter denen
  // Projekte liegen – im Baum steht dann die Liste der Projektordner. Ist die Auswahl dadurch verdeckt,
  // wird der sichtbare übergeordnete Ordner (meist das Projekt) ausgewählt.
  async collapseAll() {
    if (!this.tree) return;
    const keep = n => {
      if (n.project || !n.children) return false;
      let any = false;
      for (const c of n.children) if (c.project || keep(c)) any = true;
      return any;
    };
    const walk = n => { (n.children || []).forEach(walk); n.expanded = n === this.tree || keep(n); };
    walk(this.tree);
    const norm = s => String(s || '').replace(/\//g, '\\').replace(/\\+$/, '').toLowerCase();
    const sel = norm(this.treeSel);
    let vis = this.tree;
    for (let n = this.tree; n && n.expanded;) {
      const next = (n.children || []).find(c => sel && (sel === norm(c.path) || sel.startsWith(norm(c.path) + '\\')));
      if (!next) break;
      vis = next; n = next;
    }
    this.renderTree();
    if (this.treeSel && !P.same(vis.path, this.treeSel)) await this.navigateTo(vis.path);
  },

  async toggleNode(path) {
    const n = this.findNode(path);
    if (!n || !n.hasChildren) return;
    n.expanded = !n.expanded;
    if (n.expanded && !n.children) await this.loadChildren(n);
    this.renderTree();
  },

  // ============================================================== Dateiliste
  async showFolder(dir, quiet) {
    this.curDir = dir;
    this.sig = null;
    this.renderPath();
    await this.loadList(quiet);
  },

  renderPath() {
    const box = $('#prPath', this.card);
    if (!this.curDir) { box.innerHTML = ''; return; }
    const parts = [];
    if (this.root && (P.same(this.curDir, this.root) || this.curDir.toLowerCase().startsWith(this.root.toLowerCase() + '\\'))) {
      let acc = this.root;
      parts.push({ name: P.name(this.root), path: acc });
      this.curDir.slice(this.root.length).split('\\').filter(Boolean).forEach(s => { acc = acc + '\\' + s; parts.push({ name: s, path: acc }); });
    } else parts.push({ name: this.curDir, path: this.curDir });
    box.innerHTML = icon('folder') + parts.map(p => `<span class="crumb" data-path="${esc(p.path)}">${esc(p.name)}</span>`).join('<span class="crumb-sep">›</span>')
      + `<span class="muted" style="margin-left:10px">${esc(this.curDir)}</span>`;
    $$('.crumb', box).forEach(c => c.onclick = () => this.navigateTo(c.dataset.path));
  },

  async loadList() {
    if (!this.curDir) return;
    try {
      this.entries = await invoke('list_dir', { path: this.curDir });
      this.sortEntries();
      this.sig = await invoke('dir_signature', { path: this.curDir });
    } catch (e) {
      this.entries = [];
      this.listError = String(e);
    }
    const keep = this.sel;
    this.sel = new Set([...keep].filter(p => this.entries.some(e => P.same(e.path, p))));
    this.renderList();
    this.updateButtons();
  },

  // Reihenfolge: Ordner immer zuerst; bei „Name“ aufsteigend wie bisher (Projekt, Schaltplan, Layout vorne)
  sortEntries() {
    const rank = e => { const x = P.ext(e.name); return x === '.kicad_pro' ? 0 : x === '.kicad_sch' ? 1 : x === '.kicad_pcb' ? 2 : 3; };
    const k = this.sortKey, d = this.sortDir;
    this.entries.forEach((e, i) => { e._o = i; });
    this.entries.sort((a, b) => {
      if (a.dir !== b.dir) return a.dir ? -1 : 1;
      let r = 0;
      if (k === 'name') r = (d > 0 ? rank(a) - rank(b) : 0) || collator.compare(a.name, b.name);
      else if (k === 'type') r = collator.compare(typeName(a), typeName(b)) || collator.compare(a.name, b.name);
      else if (k === 'date') r = a.mtime - b.mtime;
      else if (k === 'size') r = a.size - b.size;
      return (r * d) || (a._o - b._o);
    });
    this.anchor = -1;
    this.renderSortMark();
  },

  renderSortMark() {
    if (!this.card) return;
    $$('#prList th.sortable', this.card).forEach(th => {
      const old = th.querySelector('.sort');
      if (old) old.remove();
      if (th.dataset.sort === this.sortKey) th.insertAdjacentHTML('beforeend', `<span class="sort">${this.sortDir > 0 ? '▲' : '▼'}</span>`);
    });
  },

  // nur die Markierung umschalten (die Zeilen bleiben, damit ein Doppelklick ankommt)
  renderSelection() {
    $$('#prList tr.item', this.card).forEach(tr => tr.classList.toggle('sel', this.isSel(+tr.dataset.i)));
  },

  renderList() {
    const tb = $('#prList tbody', this.card);
    if (!this.curDir) { tb.innerHTML = ''; return; }
    if (!this.entries.length) {
      tb.innerHTML = `<tr><td colspan="4" class="empty" style="max-width:none">${esc(this.listError || 'Dieser Ordner ist leer')}</td></tr>`;
      this.listError = null;
      return;
    }
    tb.innerHTML = this.entries.map((e, i) => {
      const x = P.ext(e.name);
      const k = e.dir ? (e.project ? 'k-dir k-proj' : 'k-dir') : x === '.kicad_pro' ? 'k-pro' : x === '.kicad_sch' ? 'k-sch' : x === '.kicad_pcb' ? 'k-pcb' : '';
      const sel = [...this.sel].some(p => P.same(p, e.path));
      return `<tr class="item ${k}${sel ? ' sel' : ''}" data-i="${i}">
        <td><div class="fname">${icon(fileIcon(e))}<span>${esc(e.name)}</span></div></td>
        <td>${esc(typeName(e))}</td><td>${esc(fmtDate(e.mtime))}</td><td class="num">${e.dir ? '' : esc(sizeText(e.size))}</td></tr>`;
    }).join('');
    $$('tr.item', tb).forEach(tr => {
      const i = +tr.dataset.i;
      tr.addEventListener('mousedown', ev => this.onRowDown(ev, i));
      tr.addEventListener('dblclick', ev => { if (!this.editing && ev.button === 0) this.activate(); });
      tr.addEventListener('contextmenu', ev => {
        ev.preventDefault();
        if (!this.isSel(i)) this.selectOnly(i);
        this.listMenu(ev.clientX, ev.clientY);
      });
    });
  },

  isSel(i) { const e = this.entries[i]; return e && [...this.sel].some(p => P.same(p, e.path)); },
  selected() { return this.entries.filter(e => [...this.sel].some(p => P.same(p, e.path))); },
  folderMode() { return this.sel.size === 0; },

  onRowDown(ev, i) {
    if (this.editing) return;
    $('#prListWrap', this.card).focus({ preventScroll: true });
    if (ev.button === 2) return;
    const e = this.entries[i];
    if (ev.shiftKey && this.anchor >= 0) {
      const [a, b] = [Math.min(this.anchor, i), Math.max(this.anchor, i)];
      if (!ev.ctrlKey) this.sel.clear();
      for (let k = a; k <= b; k++) this.sel.add(this.entries[k].path);
    } else if (ev.ctrlKey) {
      if (this.isSel(i)) this.sel = new Set([...this.sel].filter(p => !P.same(p, e.path))); else this.sel.add(e.path);
      this.anchor = i;
    } else {
      this.sel = new Set([e.path]);
      this.anchor = i;
    }
    this.afterListSel();
  },

  selectOnly(i) {
    const e = this.entries[i];
    if (!e) return;
    this.sel = new Set([e.path]);
    this.anchor = i;
    this.afterListSel();
    const tr = $(`#prList tr[data-i="${i}"]`, this.card);
    if (tr) tr.scrollIntoView({ block: 'nearest' });
  },

  // Datei rechts markiert -> Ordner links nur noch angezeigt, nicht markiert (Knöpfe wirken auf die Dateien)
  afterListSel() {
    const before = this.treeSel;
    this.treeSel = this.sel.size ? null : this.curDir;
    if (!P.same(before, this.treeSel) || (before == null) !== (this.treeSel == null)) this.renderTree();
    this.renderSelection();
    this.updateButtons();
  },

  clearSel() {
    if (!this.sel.size) return;
    this.sel.clear();
    this.afterListSel();
  },

  // ============================================================== Projektbezug für die KiCad-Knöpfe
  // Projekt (Pfad ohne Endung) zu einem Ordner: .kicad_pro im Ordner, im neuesten Revisionsordner
  // (Projektordner gewählt) oder in einem übergeordneten Ordner (z. B. 01\production gewählt)
  // mode: 'latest' = bei mehreren Revisionen die neueste (nur für die Knopf-Freigabe),
  //       'ask'    = bei mehreren Revisionen nachfragen (Aktionen),
  //       'strict' = bei mehreren Revisionen kein Ergebnis
  async singleProject(dir, mode = 'latest') {
    if (!dir) return null;
    const one = async d => {
      const pros = await invoke('find_files', { dir: d, ext: '.kicad_pro' });
      return pros.length === 1 ? pros[0].slice(0, -'.kicad_pro'.length) : null;
    };
    const here = async d => (await one(d)) || (await one(P.join(d, 'cad-data')));
    const b = await here(dir);
    if (b) return b;
    // Projektordner mit Revisionsordnern: neueste Revision
    const ri = await invoke('revision_info', { path: dir });
    if (ri && P.same(ri.project_dir, dir)) {
      if (ri.revs.length < 2 || mode === 'latest') return one(ri.latest_pro_dir);
      if (mode === 'strict') return null;
      const rev = await this.askRevision(ri);
      if (!rev) return null;
      const rd = P.join(ri.project_dir, rev);
      return (await one(P.join(rd, 'cad-data'))) || (await one(rd));
    }
    // Unterordner einer Revision (cam-data, production …): Projekt der Revision
    let d = dir;
    for (let k = 0; k < 3; k++) {
      const up = P.dir(d);
      if (!up || P.same(up, d) || (this.root && !P.inside(up, this.root))) break;
      d = up;
      const r = await here(d);
      if (r) return r;
    }
    return null;
  },
  async exists(p) { return (await invoke('path_info', { path: p })).exists; },

  // mehrere Revisionen: welche ist gemeint?
  async askRevision(ri) {
    const v = await formDialog({
      title: 'Welche Revision?', ic: 'tag',
      text: `„${ri.name}“ hat mehrere Revisionen (${ri.revs.join(', ')}). Für welche Platine soll das gelten?`,
      ok: 'Übernehmen',
      fields: [{ id: 'rev', type: 'select', label: 'Revision', value: ri.latest, options: ri.revs.slice().reverse().map(r => [r, 'Revision ' + r + (r === ri.latest ? '  (neueste)' : '')]) }],
    });
    return v ? v.rev : null;
  },

  async projectBase(mode = 'latest') {
    const sel = this.selected();
    if (sel.length === 1) {
      const e = sel[0], x = P.ext(e.name);
      if (['.kicad_pro', '.kicad_sch', '.kicad_pcb', '.kicad_prl'].includes(x)) {
        const b = P.join(P.dir(e.path), P.stem(e.name));
        if (x !== '.kicad_sch' || await this.exists(b + '.kicad_pro')) return b;
        return (await this.singleProject(P.dir(e.path), mode)) || b;   // Unterblatt -> Projekt im Ordner
      }
      if (e.dir) return this.singleProject(e.path, mode);
    }
    return this.singleProject(this.curDir, mode);
  },
  selectedOfType(x) { const s = this.selected(); return s.length === 1 && P.ext(s[0].name) === x ? s[0].path : null; },
  selectedGerbers() { return this.selected().filter(e => !e.dir && GERBER_EXT.has(P.ext(e.name))).map(e => e.path); },

  async state() {
    const b = await this.projectBase();
    const has = async x => !!b && await this.exists(b + x);
    const n = this.sel.size;
    const node = this.treeSel || this.curDir;
    const folderOk = !!node && !!this.root && !P.same(node, this.root);
    return {
      b,
      rev: await this.revTarget(),
      pro: await has('.kicad_pro'),
      sch: !!this.selectedOfType('.kicad_sch') || await has('.kicad_sch'),
      pcb: !!this.selectedOfType('.kicad_pcb') || await has('.kicad_pcb'),
      gbr: this.selectedGerbers().length > 0,
      n, any: n > 0, folderOk,
    };
  },

  async updateButtons() {
    const gen = ++this.btnGen;
    const s = await this.state();
    if (gen !== this.btnGen) return;
    const fm = this.folderMode();
    const set = (id, on) => { const b = $('#' + id, this.card); if (b) b.disabled = !on; };
    const ki = KiCad.ok();     // ohne KiCad: alles ausgegraut, was KiCad braucht
    ['prOpen', 'prDesign', 'prSch', 'prPcb', 'prCheck', 'prPkg', 'prBoard'].forEach(id => KiCad.hint($('#' + id, this.card)));
    set('prNew', !!this.curDir);
    set('prOpen', ki && s.pro);
    set('prDesign', ki && s.pro);
    set('prSch', ki && s.sch);
    set('prPcb', ki && (s.pcb || s.sch));
    set('prExplorer', !!this.curDir);
    set('prCheck', ki && s.sch);
    set('prPkg', ki && s.pcb);
    set('prBoard', ki && s.pcb);
    set('prClean', s.pro || s.sch || s.pcb);
    set('prRev', !!s.rev);
    set('abUp', !!this.curDir && !!this.root && !P.same(this.curDir, this.root));
    set('abRefresh', !!this.root);
    set('abNewFolder', !!this.curDir);
    set('abRename', fm ? s.folderOk : s.n === 1);
    set('abDup', fm ? s.folderOk : s.any);
    set('abDelete', fm ? s.folderOk : s.any);
    set('abCopyPath', fm ? !!this.curDir : s.any);
    set('abZip', fm ? s.folderOk : s.any);
    const hint = $('#prHint', this.card);
    hint.textContent = fm ? (this.curDir ? 'Ordner: ' + P.name(this.curDir) : '') : (s.n === 1 ? '1 Element markiert' : s.n + ' Elemente markiert');
    hint.title = fm && this.curDir ? this.curDir : '';
    this.lastState = s;
  },

  // ============================================================== Öffnen
  async runKiCad(tool, files) {
    // einzelne Datei ohne erkanntes KiCad: öffnet Windows mit dem dafür eingetragenen Programm
    if (!KiCad.ok() && files.length !== 1) { KiCad.offer(); return; }
    try { await invoke('run_kicad', { tool, files }); status('KiCad wird gestartet …'); }
    catch (e) { msg.warn(String(e)); }
  },
  openFile(p) {
    const x = P.ext(p);
    if (x === '.kicad_pro') return this.runKiCad('kicad', [p]);
    if (x === '.kicad_sch') return this.runKiCad('eeschema', [p]);
    if (x === '.kicad_pcb') return this.runKiCad('pcbnew', [p]);
    if (x === '.kicad_wks') return this.runKiCad('pl_editor', [p]);
    if (x === '.kicad_prl') return this.runKiCad('kicad', [p.slice(0, -x.length) + '.kicad_pro']);
    if (GERBER_EXT.has(x)) return this.runKiCad('gerbview', [p]);
    return openPath(p);
  },
  activate() {
    const sel = this.selected();
    if (!sel.length) return;
    if (sel.length === 1 && sel[0].dir) { this.navigateTo(sel[0].path); return; }
    const g = this.selectedGerbers();
    if (g.length > 1 && g.length === sel.length) { this.runKiCad('gerbview', g); return; }
    sel.forEach(e => this.openFile(e.path));
  },
  async openProject() { const b = await this.projectBase('ask'); if (b && await this.exists(b + '.kicad_pro')) this.runKiCad('kicad', [b + '.kicad_pro']); },
  async design() { const b = await this.projectBase('ask'); if (b && await this.exists(b + '.kicad_pro')) Design.openProject(b + '.kicad_pro'); },
  async openSchematic() {
    let f = this.selectedOfType('.kicad_sch');
    if (!f) { const b = await this.projectBase('ask'); if (b) f = b + '.kicad_sch'; }
    if (f && await this.exists(f)) this.runKiCad('eeschema', [f]);
  },
  async openLayout() {
    let f = this.selectedOfType('.kicad_pcb');
    if (!f) { const b = await this.projectBase('ask'); if (b) f = b + '.kicad_pcb'; }
    if (!f) return;
    if (await this.exists(f)) { this.runKiCad('pcbnew', [f]); return; }
    // noch kein Layout: leeres Layout zum Schaltplan anlegen (gleicher Name, Schriftfeld vom Schaltplan)
    const sch = f.slice(0, -'.kicad_pcb'.length) + '.kicad_sch';
    if (!await this.exists(sch)) return;
    let last = {};
    try { last = JSON.parse((await Settings.get('TauriLayoutOpts')) || '{}') || {}; } catch { last = {}; }
    const v = await formDialog({
      title: 'Neues Layout anlegen',
      text: `Zu „${P.name(sch)}“ gibt es noch kein Layout. Angelegt wird „${P.name(f)}“ mit diesem Aufbau:`,
      ok: 'Anlegen und öffnen', cols: 2,
      fields: [
        { id: 'layers', type: 'select', label: 'Kupferlagen', value: last.layers || '2', options: [['2', '2 Lagen'], ['4', '4 Lagen'], ['6', '6 Lagen'], ['8', '8 Lagen']] },
        { id: 'thickness', type: 'select', label: 'Leiterplattendicke', value: last.thickness || '1.6', options: [['0.6', '0,6 mm'], ['0.8', '0,8 mm'], ['1.0', '1,0 mm'], ['1.2', '1,2 mm'], ['1.6', '1,6 mm'], ['2.0', '2,0 mm']] },
        { id: 'copper', type: 'select', label: 'Kupfer außen', value: last.copper || '0.035', options: [['0.035', '35 µm (1 oz)'], ['0.07', '70 µm (2 oz)']] },
        { id: 'finish', type: 'select', label: 'Oberfläche', value: last.finish || 'HAL lead-free', options: [['HAL lead-free', 'HASL bleifrei'], ['HAL SnPb', 'HASL mit Blei'], ['ENIG', 'ENIG (chemisch Gold)'], ['OSP', 'OSP']] },
        { id: 'mask', type: 'select', label: 'Lötstopplack', value: last.mask || 'Green', options: [['Green', 'Grün'], ['Red', 'Rot'], ['Yellow', 'Gelb'], ['Blue', 'Blau'], ['Purple', 'Violett'], ['Black', 'Schwarz'], ['White', 'Weiß']] },
        { id: 'size', type: 'text', label: 'Platinengröße B × H in mm (leer = kein Umriss)', value: last.size || '', placeholder: 'z. B. 50 x 30' },
        { id: 'note', type: 'note', label: 'Der Umriss (Edge.Cuts) wird als Rechteck ab der Position (100 mm, 80 mm) gezeichnet. Die Bauteile holt man danach in Pcbnew über „Werkzeuge → Leiterplatte aus Schaltplan aktualisieren“ (F8); Lagenaufbau und Farben lassen sich unter „Datei → Platinen-Einstellungen“ ändern.' },
      ],
      validate: x => {
        if (!x.size.trim()) return null;
        return /^\s*\d+([.,]\d+)?\s*[x×*]\s*\d+([.,]\d+)?\s*$/i.test(x.size) ? null : 'Größe bitte als „Breite x Höhe“ in mm, z. B. 50 x 30.';
      },
    });
    if (!v) return;
    Settings.set('TauriLayoutOpts', JSON.stringify({ layers: v.layers, thickness: v.thickness, copper: v.copper, finish: v.finish, mask: v.mask, size: v.size }));
    const [w, hh] = v.size.trim() ? v.size.split(/[x×*]/i).map(t => parseFloat(t.trim().replace(',', '.'))) : [null, null];
    const opts = { layers: +v.layers, thickness: +v.thickness, copper: +v.copper, finish: v.finish, mask: v.mask, silk: v.mask === 'White' ? 'Black' : 'White', width: w, height: hh };
    try {
      const pcb = await invoke('create_layout', { sch, opts });
      await this.reload();
      toast('Layout „' + P.name(pcb) + '“ angelegt');
      this.runKiCad('pcbnew', [pcb]);
    } catch (e) { msg.warn('Das Layout konnte nicht angelegt werden:\n' + e); }
  },
  openGerber() { const g = this.selectedGerbers(); if (g.length) this.runKiCad('gerbview', g); },
  async toBom() {
    let f = this.selectedOfType('.kicad_sch');
    if (!f) { const b = await this.projectBase('ask'); if (b) f = b + '.kicad_sch'; }
    if (f && await this.exists(f)) Tools.takeBom(f);
  },
  async toTool(tool) {
    const b = await this.projectBase('ask');
    if (!b) return;
    const p = (await this.exists(b + '.kicad_pro')) ? b + '.kicad_pro' : b + '.kicad_pcb';
    Tools.takeProject(tool, p);
  },
  async board() {
    let f = this.selectedOfType('.kicad_pcb');
    if (!f) { const b = await this.projectBase('ask'); if (b) f = b + '.kicad_pcb'; }
    if (f && await this.exists(f)) showBoard(f);
  },
  // Projekt- oder neuester Revisionsordner gewählt (links im Baum oder rechts in der Liste)?
  async revTarget() {
    const s = this.selected();
    let cand;
    if (s.length === 1) { if (!s[0].dir) return null; cand = s[0].path; }
    else if (s.length === 0) cand = this.treeSel || this.curDir;
    else return null;
    if (!cand) return null;
    const ri = await invoke('revision_info', { path: cand }).catch(() => null);
    if (!ri) return null;
    return P.same(cand, ri.project_dir) || P.same(cand, ri.latest_dir) ? ri : null;
  },
  // ============================================================== Projekt bereinigen
  // Räumt eine Revision auf: im Auswahlfenster wird gewählt, was weg soll (Fertigungsdaten, Stücklisten,
  // Prüfberichte/Metadaten, temporäre KiCad-Dateien, KiCad-Sicherungen, lokale Ansichtseinstellungen).
  // Schaltplan, Layout, Projektdatei, Bibliothekstabellen und eigene Bibliotheken bleiben immer erhalten.
  // Alles Gelöschte wandert in den Papierkorb.
  async cleanProject() {
    const b = await this.projectBase('ask');
    if (!b) return;
    const proDir = P.dir(b), name = P.name(b);
    const od = await outDirs(proDir);
    const ls = async d => (await this.exists(d)) ? await invoke('list_dir', { path: d }).catch(() => []) : [];
    const cats = {
      fert: { label: 'Fertigungsdaten', desc: 'Gerber, ODB++, IPC-2581, Bestückungsdaten, Fertigungspakete und ihre ZIP-Dateien', items: [] },
      bom: { label: 'Stücklisten', desc: 'BOM, LCSC-, Mouser- und JLCPCB-Listen (Ordner „bom“)', items: [] },
      misc: { label: 'Prüfberichte und Metadaten', desc: 'Prüfbericht, alte ERC-/DRC-Ergebnisse, Hinweise zum Bauteilstatus (Ordner „.misc“)', items: [] },
      cache: { label: 'Temporäre KiCad-Dateien', desc: 'fp-info-cache, Sperrdateien (.lck), automatische Sicherungen (_autosave), .bak-Dateien', items: [] },
      backup: { label: 'KiCad-Sicherungen', desc: `Ordner „${name}-backups“ mit den ZIP-Sicherungen, die KiCad beim Speichern anlegt`, items: [] },
      prl: { label: 'Lokale Ansichtseinstellungen', desc: '.kicad_prl: sichtbare Lagen, Zoom, zuletzt gewählte Elemente – KiCad legt die Datei neu an', items: [] },
    };
    const metaRx = /(_erc|_drc)\.json$|^pruefung\.json$|_pruefbericht\.html$/i;
    const sortProd = list => list.forEach(e => {
      if (e.dir && e.name.toLowerCase() === 'bom') cats.bom.items.push(e);
      else if (metaRx.test(e.name)) cats.misc.items.push(e);
      else cats.fert.items.push(e);
    });
    if (od.rev) {
      (await ls(od.cam)).forEach(e => cats.fert.items.push(e));
      sortProd(await ls(od.prod));
      (await ls(od.misc)).forEach(e => cats.misc.items.push(e));
    } else {
      sortProd(await ls(od.prod));
      const oldBom = P.join(proDir, 'bom');
      if (!P.same(oldBom, P.join(od.prod, 'bom')) && await this.exists(oldBom)) cats.bom.items.push({ name: 'bom', path: oldBom, dir: true, size: 0 });
    }
    (await ls(proDir)).forEach(e => {
      const n = e.name.toLowerCase();
      if (e.dir) { if (n === (name + '-backups').toLowerCase()) cats.backup.items.push(e); return; }
      if (n === 'fp-info-cache' || n.endsWith('.lck') || n.startsWith('_autosave-') || n.endsWith('.bak') || /-bak$/.test(n) || n.startsWith('_saved_')) cats.cache.items.push(e);
      else if (n.endsWith('.kicad_prl')) cats.prl.items.push(e);
    });
    // Größe und Anzahl Dateien (Ordner rekursiv, begrenzt)
    const measure = async (e, depth = 0) => {
      if (!e.dir) return { n: 1, size: e.size || 0 };
      if (depth > 4) return { n: 0, size: 0 };
      let n = 0, size = 0;
      for (const c of await ls(e.path)) { const m = await measure(c, depth + 1); n += m.n; size += m.size; }
      return { n, size };
    };
    for (const c of Object.values(cats)) {
      c.n = 0; c.size = 0;
      for (const e of c.items) { const m = await measure(e); c.n += m.n; c.size += m.size; }
    }
    const keys = Object.keys(cats).filter(k => cats[k].items.length);
    const rev = (await Tools.revisionOf({ base: b, dir: proDir })) || '';
    if (!keys.length) { msg.info(`„${name}“${rev ? ' (Revision ' + rev + ')' : ''} ist bereits aufgeräumt: Es gibt nichts zu bereinigen.`); return; }
    const def = new Set(['misc', 'cache']);
    const box = h(`<div class="clean-box">
      ${keys.map(k => { const c = cats[k]; return `<label class="check cl-item"><input type="checkbox" data-k="${k}"${def.has(k) ? ' checked' : ''}><span><b>${esc(c.label)}</b><span class="muted small">${esc(c.desc)}</span>
        <span class="cl-files small"><span>${c.n === 1 ? '1 Datei' : nf0.format(c.n) + ' Dateien'}</span> · ${esc(sizeText(c.size))} · <span data-no-i18n>${esc(c.items.slice(0, 4).map(e => e.name).join(', ') + (c.items.length > 4 ? ' …' : ''))}</span></span></span></label>`; }).join('')}
      <div class="cl-bar"><button class="btn small" data-a="all">${icon('check')}Alles außer den Projektdaten</button><button class="btn small ghost" data-a="none">Nichts</button><span class="muted small cl-sum"></span></div>
      <div class="info-box">Schaltplan, Layout, Projektdatei, Bibliothekstabellen und projekteigene Bibliotheken bleiben immer erhalten. Alles Gelöschte landet im Papierkorb.</div></div>`);
    const upd = () => {
      const sel = $$('input[data-k]', box).filter(i => i.checked).map(i => cats[i.dataset.k]);
      const n = sel.reduce((s, c) => s + c.n, 0), size = sel.reduce((s, c) => s + c.size, 0);
      $('.cl-sum', box).textContent = sel.length ? `Ausgewählt: ${n === 1 ? '1 Datei' : nf0.format(n) + ' Dateien'} · ${sizeText(size)}` : 'Nichts ausgewählt';
    };
    $$('input[data-k]', box).forEach(i => { i.onchange = upd; });
    $$('[data-a]', box).forEach(btn => btn.onclick = () => { $$('input[data-k]', box).forEach(i => { i.checked = btn.dataset.a === 'all'; }); upd(); });
    upd();
    const ok = await dialog({
      kind: 'question', title: 'Projekt bereinigen', wide: true, extra: box,
      text: `${name}${rev ? '  ·  Revision ' + rev : ''}\n${od.rev || proDir}\n\nWas soll aufgeräumt werden?`,
      buttons: [{ label: 'Bereinigen', value: true, primary: true }, { label: 'Abbrechen', value: false }],
    });
    if (!ok) return;
    const chosen = $$('input[data-k]', box).filter(i => i.checked).map(i => i.dataset.k);
    if (!chosen.length) { msg.info('Es wurde nichts ausgewählt.'); return; }
    let paths = chosen.flatMap(k => cats[k].items.map(e => e.path));
    const running = await invoke('running_kicad').catch(() => []);
    if (running.length && chosen.includes('cache')) {
      paths = paths.filter(p => !/\.lck$/i.test(p));
      toast('KiCad ist geöffnet – Sperrdateien bleiben erhalten', true);
    }
    status('Projekt wird bereinigt …');
    const errors = await invoke('delete_paths', { paths });
    await this.reload();
    const done = paths.length - errors.length;
    if (errors.length) msg.warn(`${done} von ${paths.length} Einträgen entfernt. Nicht möglich (z. B. gerade geöffnet):\n\n` + errors.slice(0, 8).join('\n'));
    else toast(`${name}: ${chosen.map(k => cats[k].label).join(', ')} bereinigt (im Papierkorb)`);
    status(`Projekt ${name} bereinigt: ${done} Einträge in den Papierkorb`);
  },

  async revision() {
    const ri = await this.revTarget();
    if (!ri) return;
    if ((await invoke('running_kicad')).length && !await msg.ask('KiCad ist geöffnet. Nicht gespeicherte Änderungen landen nicht in der neuen Revision.\n\nTrotzdem fortfahren?', { kind: 'warning' })) return;
    if (!await msg.ask(`Neue Revision für „${ri.name}“ anlegen?\n\n• Neuer Ordner: ${P.name(ri.project_dir)}\\${ri.next}  (neben ${ri.latest})\n• Alle Dateien aus ${ri.latest} werden hineinkopiert\n• Im Schriftfeld von Schaltplan und Layout steht danach Revision ${ri.next}\n\n${ri.latest} bleibt unverändert.`, { yes: 'Anlegen' })) return;
    try {
      const r = await invoke('new_revision_folder', { path: ri.project_dir, date: today() });
      await this.reload();
      await this.navigateTo(r.dir);
      toast(`Revision ${r.to} angelegt (${r.files} Dateien kopiert)`);
      status(`Neue Revision ${r.to}: ${r.dir}`);
    } catch (e) { msg.warn('Die Revision konnte nicht angelegt werden:\n' + e); }
  },

  // ============================================================== alte Projekte umstellen
  async checkMigration() {
    const el = $('#prMigrate', this.card);
    if (!el || !this.root) return;
    const old = await invoke('old_style_projects', { root: this.root }).catch(() => []);
    this.oldProjects = old;
    el.hidden = !old.length;
    if (!old.length) return;
    el.innerHTML = `${icon('alert')}<div><b>${old.length === 1 ? '1 Projekt hat' : old.length + ' Projekte haben'} noch die alte Ordnerstruktur</b>
      <div class="muted small">Neu: Projekt\\01\\ mit cad-data, cam-data, production, documents und .misc. ${esc(old.map(projLabel).join(', '))}</div></div>
      <button class="btn primary" id="prMigBtn">Umstellen …</button>`;
    $('#prMigBtn', el).onclick = () => this.migrate();
  },
  async migrate(list) {
    list = list || this.oldProjects || [];
    if (!list.length) return;
    if ((await invoke('running_kicad')).length) { await msg.warn('Bitte zuerst KiCad schließen – geöffnete Projekte können nicht verschoben werden.'); return; }
    const plans = [];
    for (const d of list) {
      try { plans.push(await invoke('restructure_project', { dir: d, apply: false, date: today() })); }
      catch (e) { plans.push({ dir: d, error: String(e) }); }
    }
    const bs = x => x.replace(/\//g, '\\');
    const row = p => p.error
      ? `<div class="mig-p"><b>${esc(projLabel(p.dir))}</b> <span class="warn-text small">${esc(p.error)}</span></div>`
      : `<div class="mig-p"><b>${esc(projLabel(p.dir))}</b> <span class="muted small">→ ${esc(P.name(isRevName(P.name(p.dir)) ? P.dir(p.dir) : p.dir))}\\${esc(p.rev)}\\</span>
<div class="mig-m">${p.moves.map(([a, b]) => `<span>${esc(bs(a))}</span><span class="muted">→</span><span>${esc(p.rev + '\\' + bs(b))}</span>`).join('')}</div></div>`;
    const ok = plans.filter(p => !p.error);
    const r = await dialog({
      kind: 'info', title: 'Projekte auf die neue Ordnerstruktur umstellen', wide: true,
      html: `Im Revisionsordner (01, 02 …) entstehen fünf Ordner: <b>cad-data</b> (KiCad-Projekt mit Schaltplan, Layout, Bibliothekstabellen und lokaler Historie),
        <b>cam-data</b> (Gerber- und Bohrdaten), <b>production</b> (Bestückungsdaten, BOM, Fertigungspakete), <b>documents</b> (Hilfsdateien für das Design wie spezielle Datenblätter und Guidelines) und <b>.misc</b> (alles andere).
        Ordner, auf die das Projekt über \${KIPRJMOD} verweist, kommen mit nach cad-data.
        <div class="mig-list">${plans.map(row).join('')}</div>
        <label class="check" style="margin-top:10px"><input type="checkbox" id="migZip" checked><span>Vorher jedes Projekt als ZIP sichern (unter „_Sicherung_Umstellung“ im Projektordner)</span></label>`.replace(/\n\s*/g, ' '),
      buttons: [{ label: ok.length === 1 ? '1 Projekt umstellen' : ok.length + ' Projekte umstellen', value: 'go', primary: true, disabled: !ok.length }, { label: 'Abbrechen', value: null }],
      defaultValue: null,
      onShow: d => { this._migZip = $('#migZip', d); },
    });
    const zipFirst = this._migZip ? this._migZip.checked : true;
    if (r !== 'go') return;
    const done = [], failed = [];
    for (const p of ok) {
      status('Stelle um: ' + P.name(p.dir) + ' …');
      try {
        if (zipFirst) {
          const stamp = today().split('.').reverse().join('-');
          await invoke('zip_paths', { paths: [p.dir], outDir: P.join(this.root, '_Sicherung_Umstellung'), baseName: `${projLabel(p.dir).replace(/\\/g, '_')}_${stamp}` });
        }
        await invoke('restructure_project', { dir: p.dir, apply: true, date: today() });
        done.push(projLabel(p.dir).split('\\')[0] + '\\' + p.rev);
      } catch (e) { failed.push(P.name(p.dir) + ': ' + e); }
    }
    await this.reload();
    await this.checkMigration();
    status(`${done.length} Projekt(e) umgestellt`);
    dialog({
      kind: failed.length ? 'warning' : 'success', title: failed.length ? 'Umstellung mit Fehlern' : 'Umstellung fertig',
      html: (done.length ? `Umgestellt: <b>${esc(done.join(', '))}</b>. Eine Liste der Verschiebungen steht jeweils in „.misc\\umstellung.txt“.` : '')
        + (failed.length ? `<div class="warn-text" style="margin-top:8px;white-space:pre-wrap">${esc(failed.join('\n'))}</div>` : '')
        + (zipFirst && done.length ? `<div class="muted small" style="margin-top:8px">Sicherungen: ${esc(P.join(this.root, '_Sicherung_Umstellung'))}</div>` : ''),
    });
  },
  showExplorer() {
    const s = this.selected();
    showInExplorer(s.length ? s[0].path : this.curDir);
  },
  goUp() {
    if (!this.curDir || !this.root || P.same(this.curDir, this.root)) return;
    this.navigateTo(P.dir(this.curDir));
  },

  // ============================================================== Anlegen, Umbenennen
  async newFolder() {
    if (!this.curDir) return;
    try {
      const p = await invoke('create_dir', { parent: this.curDir });
      await this.refreshNode(this.curDir);
      await this.loadList();
      const i = this.entries.findIndex(e => P.same(e.path, p));
      if (i >= 0) { this.selectOnly(i); this.beginListEdit(i, true); }
    } catch (e) { msg.warn(String(e)); }
  },

  async newProject() {
    if (!this.curDir) return;
    const parent = this.curDir;
    const v = await formDialog({
      title: 'Neues KiCad-Projekt',
      text: 'Wird angelegt in: ' + parent,
      ok: 'Anlegen',
      fields: [
        { id: 'name', label: 'Projektname', value: '', placeholder: 'z. B. Netzteil_24V' },
        { id: 'note', type: 'note', label: 'Angelegt wird <Name>\\01\\ mit den Ordnern cad-data (Projektdatei und leerer Schaltplan aus der Vorlage „Standard“: Zeichnungsrahmen, Textgrößen, Schriftfeld mit Titel, Datum und Revision 01), cam-data (Gerber), production (Bestückung, BOM), documents (Hilfsdateien wie spezielle Datenblätter und Guidelines) und .misc.' },
        ...(KiCad.ok() ? [{ id: 'open', type: 'check', label: 'Danach in KiCad öffnen', value: true }] : []),
      ],
      validate: async v => {
        const n = v.name.trim();
        if (!n) return 'Bitte einen Namen eingeben.';
        if (/[\\/:*?"<>|]/.test(n)) return 'Der Name enthält unzulässige Zeichen ( \\ / : * ? " < > | ).';
        if (await this.exists(P.join(parent, n))) return 'Einen Ordner mit diesem Namen gibt es hier schon.';
        return null;
      },
    });
    if (!v) return;
    try {
      // Zeichnungsrahmen fehlt in der Bibliothek: ergänzen, sonst zeigt KiCad seinen eigenen
      let frameError = '';
      if (App.lib) await invoke('ensure_frame', { lib: App.lib }).catch(e => { frameError = String(e); });
      const pro = await invoke('new_project', { parent, name: v.name.trim(), lib: App.lib, today: today() });
      await this.refreshNode(parent);
      await this.navigateTo(P.dir(pro));
      const i = this.entries.findIndex(e => P.same(e.path, pro));
      if (i >= 0) this.selectOnly(i);
      toast('Projekt „' + v.name.trim() + '“ angelegt');
      if (frameError) await msg.warn('Der Zeichnungsrahmen fehlt in der Bibliothek und konnte nicht ergänzt werden:\n' + frameError);
      if (v.open) this.runKiCad('kicad', [pro]);
    } catch (e) { msg.warn('Das Projekt konnte nicht angelegt werden:\n' + e); }
  },

  // Umbenennen von Revisions- und Strukturordnern: auf die Folgen hinweisen (true = trotzdem umbenennen)
  async confirmStructureRename(path, oldName, newName) {
    const parent = P.dir(path);
    const low = oldName.toLowerCase();
    if (isRevName(oldName) && await invoke('revision_info', { path }).catch(() => null)) {
      const text = isRevName(newName)
        ? `„${oldName}“ ist ein Revisionsordner. Nach dem Umbenennen in „${newName}“:\n\n• steht im Schriftfeld von Schaltplan und Layout weiterhin Revision ${oldName}\n• ändert sich die Reihenfolge der Revisionen („Neue Revision“ legt den Ordner nach der höchsten Nummer an)\n• passen ältere Fertigungspakete (paket_…_Rev${oldName}_…) nicht mehr zum Ordnernamen\n\nTrotzdem umbenennen?`
        : `„${oldName}“ ist ein Revisionsordner. Revisionen erkennt das Programm nur an Ordnernamen aus Ziffern (01, 02 …).\n\nHeißt der Ordner „${newName}“, ist er für das Programm keine Revision mehr:\n• „Neue Revision“, die Revisionsauswahl und die Werkzeuge finden das Projekt darin nicht mehr\n• der Ordner erscheint unter „Umstellen …“ als Projekt mit alter Struktur\n• die Unterordner cad-data, cam-data und production werden nicht mehr zugeordnet\n\nDer Ordner ist damit für das Programm praktisch unbrauchbar. Trotzdem umbenennen?`;
      return msg.ask(text, { kind: 'warning', defaultNo: true });
    }
    if (isRevName(P.name(parent)) && ['cad-data', 'cam-data', 'production', 'documents', '.misc'].includes(low)) {
      const what = {
        'cad-data': '• das KiCad-Projekt dieser Revision wird nicht mehr gefunden: Projekt/Schaltplan/Layout öffnen, „Neue Revision“, „Prüfen“, „Fertigungspaket“ und alle Werkzeuge funktionieren für diese Revision nicht mehr\n• die Revision wird unter „Umstellen …“ als alte Struktur angezeigt',
        'cam-data': '• Gerber- und Bohrdaten werden nicht mehr gefunden („Projekt prüfen“ meldet fehlende Gerber-Daten, das Fertigungspaket erzeugt sie neu)\n• beim nächsten Erzeugen legt das Programm wieder einen Ordner „cam-data“ an',
        production: '• Bestückungsdaten, Stücklisten und Fertigungspakete werden nicht mehr gefunden\n• beim nächsten Erzeugen legt das Programm wieder einen Ordner „production“ an',
        documents: '• die Hilfsdateien (Datenblätter, Guidelines) liegen nicht mehr im Ordner „documents“ der Revision\n• beim nächsten Start legt das Programm wieder einen leeren Ordner „documents“ an',
        '.misc': '• Prüfberichte (HTML) werden nicht mehr gefunden\n• beim nächsten „Projekt prüfen“ legt das Programm wieder einen Ordner „.misc“ an',
      }[low];
      return msg.ask(`„${oldName}“ gehört zur festen Ordnerstruktur der Revision ${P.name(parent)}. Nach dem Umbenennen in „${newName}“:\n\n${what}\n\nTrotzdem umbenennen?`, { kind: 'warning', defaultNo: true });
    }
    return true;
  },

  async rename() {
    const s = this.selected();
    if (s.length !== 1) return;
    const e = s[0];
    // Rückfrage VOR dem Bearbeiten (gilt für F2, Menü und Symbol gleichermaßen)
    if (!e.dir && KICAD_FILES.has(P.ext(e.name))) {
      if (!await msg.ask('KiCad-Dateien gehören zusammen (Projekt, Schaltplan, Layout und Unterblätter verweisen aufeinander).\n' +
        'Zum Umbenennen eines Projekts besser in KiCad „Datei → Projekt speichern unter …“ benutzen.\n\nTrotzdem nur diese Datei umbenennen?',
        { kind: 'warning', defaultNo: true })) return;
    }
    if (e.dir && e.project) {
      if (!await msg.ask('Damit wird der Projektordner umbenannt; die Dateien darin behalten ihren Namen. Das ist für KiCad unproblematisch.\n\nFortfahren?')) return;
    }
    this.beginListEdit(this.entries.indexOf(e));
  },

  beginListEdit(i, isNew) {
    const e = this.entries[i];
    const tr = $(`#prList tr[data-i="${i}"]`, this.card);
    if (!e || !tr) return;
    const span = tr.querySelector('.fname span');
    const input = h(`<input class="inline-edit" value="${esc(e.name)}" spellcheck="false">`);
    span.replaceWith(input);
    this.editing = true;
    input.focus();
    const dot = e.dir ? -1 : e.name.lastIndexOf('.');
    input.setSelectionRange(0, dot > 0 ? dot : e.name.length);
    let done = false;
    const finish = async ok => {
      if (done) return;
      done = true;
      this.editing = false;
      const name = input.value.trim();
      if (ok && name && name !== e.name && (!e.dir || await this.confirmStructureRename(e.path, e.name, name))) {
        try {
          const np = await invoke('rename_path', { path: e.path, name });
          this.sel = new Set([np]);
          if (e.dir) await this.refreshNode(this.curDir);
        } catch (err) { await msg.warn(String(err)); }
      }
      await this.loadList();
      $('#prListWrap', this.card).focus({ preventScroll: true });
    };
    input.addEventListener('keydown', ev => {
      ev.stopPropagation();
      if (ev.key === 'Enter') finish(true);
      else if (ev.key === 'Escape') finish(false);
    });
    input.addEventListener('blur', () => finish(true));
    input.addEventListener('mousedown', ev => ev.stopPropagation());
  },

  async beginTreeEdit(path) {
    if (!path || !this.root || P.same(path, this.root)) return;
    const n = this.findNode(path);
    if (!n) return;
    if (n.project && !await msg.ask('Damit wird der Projektordner umbenannt; die Dateien darin (z. B. „' + n.name + '.kicad_pro“) behalten ihren Namen. Das ist für KiCad unproblematisch.\n\nFortfahren?')) return;
    if (!P.same(this.treeSel, path)) await this.navigateTo(path);
    const el = $(`.tree-node[data-path="${CSS.escape(n.path)}"] .nm`, this.card);
    if (!el) return;
    const input = h(`<input class="inline-edit" value="${esc(n.name)}" spellcheck="false" style="height:23px">`);
    el.replaceWith(input);
    this.editing = true;
    input.focus();
    input.select();
    let done = false;
    const finish = async ok => {
      if (done) return;
      done = true;
      this.editing = false;
      const name = input.value.trim();
      let target = n.path;
      if (ok && name && name !== n.name && await this.confirmStructureRename(n.path, n.name, name)) {
        try { target = await invoke('rename_path', { path: n.path, name }); }
        catch (err) { await msg.warn('Umbenennen nicht möglich:\n' + err); }
      }
      await this.refreshNode(P.dir(n.path));
      await this.navigateTo(target);
      $('#prTree', this.card).focus({ preventScroll: true });
    };
    input.addEventListener('keydown', ev => { ev.stopPropagation(); if (ev.key === 'Enter') finish(true); else if (ev.key === 'Escape') finish(false); });
    input.addEventListener('blur', () => finish(true));
    input.addEventListener('mousedown', ev => ev.stopPropagation());
  },

  // ============================================================== Löschen
  async deleteSelected() {
    const sel = this.selected();
    if (!sel.length) return;
    const what = sel.length === 1 ? '„' + sel[0].name + '“' : sel.length + ' Elemente';
    // KiCad-Dateien und Projektordner: deutliche Warnung (wie beim Projekt im Ordnerbaum)
    const crit = sel.filter(e => (e.dir && e.project) || (!e.dir && KICAD_FILES.has(P.ext(e.name)))).map(e => '   • ' + e.name);
    if (crit.length) {
      const list = crit.length > 8 ? crit.slice(0, 8).concat(['   … und ' + (crit.length - 8) + ' weitere']) : crit;
      if (!await msg.ask('Achtung: Die Auswahl enthält KiCad-Projektdateien bzw. Projektordner:\n\n' + list.join('\n') +
        '\n\nOhne diese Dateien lässt sich das Projekt nicht mehr vollständig öffnen.\n' + what + ' trotzdem in den Papierkorb verschieben?',
        { kind: 'warning', defaultNo: true, danger: true, yes: 'In den Papierkorb' })) return;
    } else if (!await msg.ask(what + ' in den Papierkorb verschieben?', { yes: 'In den Papierkorb' })) return;
    const first = Math.min(...sel.map(e => this.entries.indexOf(e)));
    const errors = await invoke('delete_paths', { paths: sel.map(e => e.path) });
    if (errors.length) await msg.warn('Löschen nicht möglich:\n' + errors.join('\n'));
    if (sel.some(e => e.dir)) await this.refreshNode(this.curDir);
    this.sel.clear();
    await this.loadList();
    // Auswahl auf den Nachbarn setzen; ist die Liste leer, den Ordner links wählen
    if (this.entries.length) this.selectOnly(Math.min(first, this.entries.length - 1));
    else await this.selectFolder(this.curDir);
  },

  async deleteTreeFolder() {
    const path = this.treeSel || this.curDir;
    if (!path || !this.root || P.same(path, this.root)) return;
    const n = this.findNode(path);
    const pro = n ? n.project : false;
    const what = (pro ? 'das Projekt „' : 'den Ordner „') + P.name(path) + '“';
    if (!await msg.ask('Soll ' + what + ' mit allem Inhalt in den Papierkorb verschoben werden?\n\n' + path,
      { kind: 'warning', defaultNo: true, danger: true, yes: 'In den Papierkorb' })) return;
    const parentPath = P.dir(path);
    // Nachbar merken (nächster, sonst vorheriger Eintrag)
    const parent = this.parentNode(path);
    let neighbour = null;
    if (parent) {
      const i = parent.children.findIndex(c => P.same(c.path, path));
      const nb = parent.children[i + 1] || parent.children[i - 1];
      if (nb) neighbour = nb.path;
    }
    const errors = await invoke('delete_paths', { paths: [path] });
    if (errors.length) await msg.warn('Löschen nicht möglich:\n' + errors.join('\n'));
    await this.refreshNode(parentPath);
    let target;
    if (await this.exists(path)) target = path;
    else if (neighbour && await this.exists(neighbour)) target = neighbour;
    else target = parentPath;                     // keiner mehr da: übergeordneter Ordner (oben: „Projekte“)
    await this.selectFolder(target);
  },

  // ============================================================== Duplizieren, Pfad, ZIP
  actionTargets(allowRoot) {
    if (!this.folderMode()) return this.selected().map(e => e.path);
    const node = this.treeSel || this.curDir;
    if (!node || (!allowRoot && P.same(node, this.root))) return [];
    return [node];
  },

  async duplicate() {
    const fm = this.folderMode();
    const src = this.actionTargets(false);
    if (!src.length) return;
    status('Dupliziere …', true);
    const r = await invoke('duplicate_paths', { paths: src });
    status(r.made.length ? 'Fertig' : 'Nichts dupliziert');
    if (r.errors.length) await msg.warn('Duplizieren nicht möglich:\n' + r.errors.join('\n'));
    if (!r.made.length) return;
    if (fm) {
      await this.refreshNode(P.dir(r.made[0]));
      await this.navigateTo(r.made[0]);
    } else {
      await this.refreshNode(this.curDir);
      this.sel = new Set(r.made);
      await this.loadList();
      this.afterListSel();
    }
    toast(r.made.length === 1 ? 'Kopie angelegt: ' + P.name(r.made[0]) : r.made.length + ' Kopien angelegt');
  },

  async copyPath() {
    let src = this.actionTargets(true);
    if (!src.length && this.curDir) src = [this.curDir];
    if (!src.length) return;
    if (await copyText(src.join('\r\n'))) toast(src.length === 1 ? 'Pfad kopiert' : src.length + ' Pfade kopiert');
  },

  async zip() {
    const fm = this.folderMode();
    const src = this.actionTargets(false);
    if (!src.length) return;
    let outDir, base;
    if (src.length === 1) {
      const isDir = fm || this.selected()[0].dir;
      outDir = P.dir(src[0]);
      base = (isDir ? P.name(src[0]) : P.stem(src[0])) + '_' + stamp();
    } else {
      outDir = this.curDir;
      base = P.name(this.curDir) + '_Auswahl_' + stamp();
    }
    status('ZIP-Datei wird erstellt …', true);
    try {
      const r = await invoke('zip_paths', { paths: src, outDir, baseName: base });
      status('ZIP erstellt');
      if (fm && !P.same(outDir, this.curDir)) await this.navigateTo(outDir);
      this.sel = new Set([r.path]);
      await this.loadList();
      this.afterListSel();
      toast(`ZIP erstellt: ${P.name(r.path)} (${r.count} Dateien)`);
      if (r.skipped.length) msg.warn(r.skipped.length + ' Datei(en) konnten nicht gelesen werden (z. B. gerade in KiCad geöffnet) und fehlen im ZIP:\n\n' + r.skipped.slice(0, 8).join('\n'));
    } catch (e) {
      status('ZIP fehlgeschlagen');
      msg.warn('ZIP-Datei konnte nicht erstellt werden:\n' + e);
    }
  },

  // ============================================================== Menüs
  async listMenu(x, y) {
    const s = await this.state();
    const n = s.n;
    const ki = KiCad.ok();
    contextMenu(x, y, [
      { label: 'Öffnen', icon: 'external', bold: true, disabled: !s.any, action: () => this.activate(), key: 'Eingabe' },
      '-',
      { label: 'Projekt in KiCad öffnen', icon: 'kicad', disabled: !ki || !s.pro, action: () => this.openProject() },
      { label: 'Mit KI zeichnen (PCB-Design)', icon: 'ai', disabled: !ki || !s.pro, action: () => this.design() },
      { label: 'Schaltplan öffnen', icon: 'schematic', disabled: !ki || !s.sch, action: () => this.openSchematic() },
      { label: s.pcb ? 'Layout öffnen' : 'Layout anlegen und öffnen …', icon: 'board', disabled: !ki || (!s.pcb && !s.sch), action: () => this.openLayout() },
      { label: 'Im Gerber-Viewer öffnen', icon: 'layers', disabled: !ki || !s.gbr, action: () => this.openGerber() },
      '-',
      { label: 'BOM erzeugen …', icon: 'cart', disabled: !ki || !s.sch, action: () => this.toBom() },
      { label: 'Gerber-Daten erzeugen …', icon: 'layers', disabled: !ki || !s.pcb, action: () => this.toTool('Gerber') },
      { label: 'Bestückungsdaten erzeugen …', icon: 'chip', disabled: !ki || !s.pcb, action: () => this.toTool('Bestueckung') },
      { label: 'Fertigungspaket …', icon: 'archive', disabled: !ki || !s.pcb, action: () => this.toTool('Paket') },
      { label: 'Projekt prüfen …', icon: 'check', disabled: !ki || !s.sch, action: () => this.toTool('Pruefen') },
      { label: 'Projekt bereinigen …', icon: 'eraser', disabled: !s.pro && !s.sch && !s.pcb, action: () => this.cleanProject() },
      { label: 'Platinenbild', icon: 'photo', disabled: !ki || !s.pcb, action: () => this.board() },
      { label: 'Neue Revision …', icon: 'tag', disabled: !s.rev, action: () => this.revision() },
      '-',
      { label: 'Im Explorer zeigen', icon: 'external', disabled: !this.curDir, action: () => this.showExplorer() },
      { label: 'Neues KiCad-Projekt …', icon: 'plus', disabled: !this.curDir, action: () => this.newProject() },
      { label: 'Neuer Ordner', icon: 'folderPlus', disabled: !this.curDir, action: () => this.newFolder() },
      { label: 'Umbenennen', icon: 'pencil', key: 'F2', disabled: n !== 1, action: () => this.rename() },
      { label: 'Duplizieren', icon: 'duplicate', key: 'Strg+D', disabled: !s.any, action: () => this.duplicate() },
      { label: 'Löschen (Papierkorb)', icon: 'trash', key: 'Entf', danger: true, disabled: !s.any, action: () => this.deleteSelected() },
      '-',
      { label: 'Pfad kopieren', icon: 'clipboard', key: 'Strg+Umschalt+C', disabled: !s.any, action: () => this.copyPath() },
      { label: 'Als ZIP sichern', icon: 'archive', disabled: !s.any, action: () => this.zip() },
      '-',
      { label: 'Alle Ordner zuklappen', icon: 'collapse', action: () => this.collapseAll() },
      { label: 'Aktualisieren', icon: 'refresh', key: 'F5', action: () => this.reload() },
    ]);
  },

  async treeMenu(x, y) {
    const s = await this.state();
    const ki = KiCad.ok();
    const root = P.same(this.treeSel, this.root);
    contextMenu(x, y, [
      { label: 'Projekt in KiCad öffnen', icon: 'kicad', bold: true, disabled: !ki || !s.pro, action: () => this.openProject() },
      { label: 'Mit KI zeichnen (PCB-Design)', icon: 'ai', disabled: !ki || !s.pro, action: () => this.design() },
      { label: 'Schaltplan öffnen', icon: 'schematic', disabled: !ki || !s.sch, action: () => this.openSchematic() },
      { label: s.pcb ? 'Layout öffnen' : 'Layout anlegen und öffnen …', icon: 'board', disabled: !ki || (!s.pcb && !s.sch), action: () => this.openLayout() },
      '-',
      { label: 'BOM erzeugen …', icon: 'cart', disabled: !ki || !s.sch, action: () => this.toBom() },
      { label: 'Gerber-Daten erzeugen …', icon: 'layers', disabled: !ki || !s.pcb, action: () => this.toTool('Gerber') },
      { label: 'Bestückungsdaten erzeugen …', icon: 'chip', disabled: !ki || !s.pcb, action: () => this.toTool('Bestueckung') },
      { label: 'Fertigungspaket …', icon: 'archive', disabled: !ki || !s.pcb, action: () => this.toTool('Paket') },
      { label: 'Projekt prüfen …', icon: 'check', disabled: !ki || !s.sch, action: () => this.toTool('Pruefen') },
      { label: 'Projekt bereinigen …', icon: 'eraser', disabled: !s.pro && !s.sch && !s.pcb, action: () => this.cleanProject() },
      { label: 'Platinenbild', icon: 'photo', disabled: !ki || !s.pcb, action: () => this.board() },
      { label: 'Neue Revision …', icon: 'tag', disabled: !s.rev, action: () => this.revision() },
      '-',
      { label: 'Neues Projekt hier …', icon: 'plus', action: () => this.newProject() },
      { label: 'Neuer Ordner', icon: 'folderPlus', action: () => this.newFolder() },
      '-',
      { label: 'Im Explorer zeigen', icon: 'external', action: () => showInExplorer(this.curDir) },
      { label: 'Umbenennen', icon: 'pencil', key: 'F2', disabled: root, action: () => this.beginTreeEdit(this.treeSel) },
      { label: 'Duplizieren', icon: 'duplicate', disabled: root, action: () => this.duplicate() },
      { label: s.pro ? 'Projekt löschen (Papierkorb)' : 'Ordner löschen (Papierkorb)', icon: 'trash', key: 'Entf', danger: true, disabled: root, action: () => this.deleteTreeFolder() },
      '-',
      { label: 'Pfad kopieren', icon: 'clipboard', action: () => this.copyPath() },
      { label: 'Als ZIP sichern', icon: 'archive', disabled: root, action: () => this.zip() },
      '-',
      { label: 'Alle Ordner zuklappen', icon: 'collapse', action: () => this.collapseAll() },
      { label: 'Aktualisieren', icon: 'refresh', key: 'F5', action: () => this.reload() },
    ]);
  },

  // ============================================================== Tastatur
  onListKey(e) {
    if (this.editing) return;
    const n = this.entries.length;
    if (e.key === 'F2') { e.preventDefault(); this.rename(); }
    else if (e.key === 'Delete') { e.preventDefault(); this.folderMode() ? null : this.deleteSelected(); }
    else if (e.key === 'Backspace') { e.preventDefault(); this.goUp(); }
    else if (e.key === 'Enter') { e.preventDefault(); this.activate(); }
    else if (e.ctrlKey && e.key.toLowerCase() === 'a') { e.preventDefault(); this.sel = new Set(this.entries.map(x => x.path)); this.afterListSel(); }
    else if (e.ctrlKey && e.key.toLowerCase() === 'd') { e.preventDefault(); this.duplicate(); }
    else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'c') { e.preventDefault(); this.copyPath(); }
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && n) {
      e.preventDefault();
      const cur = this.anchor >= 0 ? this.anchor : -1;
      const next = Math.max(0, Math.min(n - 1, cur + (e.key === 'ArrowDown' ? 1 : -1)));
      this.selectOnly(next);
    }
  },

  onTreeKey(e) {
    if (this.editing || !this.tree) return;
    const path = this.treeSel || this.curDir;
    if (e.key === 'F2') { e.preventDefault(); this.beginTreeEdit(path); }
    else if (e.key === 'Delete') { e.preventDefault(); this.deleteTreeFolder(); }
    else if (e.key === 'Enter') { e.preventDefault(); this.openProject(); }
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      const vis = [];
      const walk = n => { vis.push(n); if (n.expanded) (n.children || []).forEach(walk); };
      walk(this.tree);
      const i = vis.findIndex(n => P.same(n.path, path));
      const t = vis[Math.max(0, Math.min(vis.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))];
      if (t) this.navigateTo(t.path);
    } else if (e.key === 'ArrowRight') {
      e.preventDefault();
      const n = this.findNode(path);
      if (n && n.hasChildren && !n.expanded) this.toggleNode(path);
      else if (n && n.children && n.children[0]) this.navigateTo(n.children[0].path);
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      const n = this.findNode(path);
      if (n && n.expanded && n !== this.tree) this.toggleNode(path);
      else if (n !== this.tree) this.navigateTo(P.dir(path));
    }
  },

  // ============================================================== automatische Aktualisierung
  async poll() {
    if (!this.curDir || this.editing || document.hidden || App.page !== 'overview') return;
    try {
      const s = await invoke('dir_signature', { path: this.curDir });
      if (this.sig && s !== this.sig) {
        await this.refreshNode(this.curDir);
        await this.loadList();
      }
    } catch { /* Ordner gerade nicht lesbar */ }
  },
};
