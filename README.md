# KiCad Engineering Desktop

Windows application (Rust + Tauri 2, HTML/CSS/JavaScript user interface via WebView2) for a KiCad parts library
and KiCad projects: parts database with prices and stock from LCSC and Mouser, project management with revisions,
and generation of BOMs, Gerber, drill and pick & place data. The library (`Documents\KiCad\LIBRARY`) contains only
part data and is independent of the program.

The program has two areas: the **Engineering Desktop** (blue) for working on projects, and the **Library Desktop**
(red) for maintaining the parts library: adding, editing, moving and deleting parts, 2nd / 3rd sources, own stock and
part status. See [Library Desktop](#library-desktop).

Current version: shown at the bottom of the program's sidebar, or see `src-tauri\Cargo.toml`.

## Folders

| What | Where |
|---|---|
| Source code (this folder, only needed for building) | `Documents\KiCad\kicad-engineering-desktop` |
| Program | `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop` (installation "just for me") or `%ProgramFiles%\KiCadEngineeringDesktop` (all users) |
| Runtime data | `%APPDATA%\KiCadEngineeringDesktop`: `settings.txt`, `stock.json` (own stock), `stock_meta.json` (storage location, reorder level, note per part), `stock_log.json` (stock bookings), `deleted_parts.json` (recycle bin of the Library Desktop), `log\` (price reports, `last_query.txt`, `last_run_log.txt`) |
| Library | freely selectable, default `Documents\KiCad\LIBRARY` (folder containing `symbols` and `footprints`) |
| Projects | freely selectable, default `Documents\KiCad\Projekte` |

The program folder contains `KiCadEngineeringDesktop.exe`, `README.md` (this file, shown on the Documentation
page), `scripts\` (written from the .exe at every start; the
program only uses these scripts), `webview\` (UI cache), `temp\` (temporary files; leftovers older than one day
are deleted at startup), `versions\` (previous .exe files, see [Version number](#version-number)), `source.txt`
(path of this source folder, written by `build.cmd`) and, after an installation via the setup, `uninstall.exe`.
If the program folder is read-only (installation for all users), `scripts\`, `webview\` and `temp\` are placed
in the user's data folder `%APPDATA%\KiCadEngineeringDesktop` instead.

```
kicad-engineering-desktop/
├── build/       build.cmd (builds and installs the .exe), version.ps1 (version number)
├── scripts/     PowerShell tools (embedded into the .exe; rebuild after changes)
├── setup/       installer (separate Tauri app), build_setup.cmd
├── src-tauri/   Rust part (src/, Cargo.toml, tauri.conf.json, icons/, capabilities/); target/ = build output
├── ui/          user interface (HTML, CSS, JavaScript; i18n.js and i18n_lib.js = English translation)
└── README.md
```

## Starting

Double-click the .exe or the Start menu shortcut. Only one instance runs at a time; starting it again brings the
existing window to the front. If an earlier instance got stuck while closing (still listed in the Task Manager but
without a window), a new start ends it after a few seconds and opens the program normally. When the window is closed,
the process ends within a few seconds at the latest, even if something hangs while shutting down. The program always
starts in the **Engineering Desktop**.

**Program logo:** a minimal "K" drawn as two circuit traces with round pads on a rounded square whose color fades
diagonally from the blue of the Engineering Desktop (top left) to the red of the Library Desktop (bottom right), so
both areas are visible in one logo. It is used for the program file, its shortcuts and the setup. Inside the program,
the top of the sidebar shows the logo of the current area, the same symbols as in the switch button at the bottom:
a blue chip in the Engineering Desktop and a red library in the Library Desktop (the colors fade into each other
when switching). The overlay when changing areas uses the same symbols. The minimum window width is 1000
pixels, so the project explorer on the *Overview* page always has room for the folder name. Requirements: Windows 10/11 with PowerShell 5 and WebView2 (both standard); KiCad is
needed for BOM, Gerber and setup (`kicad-cli` is found automatically).

**First start:** a mandatory dialog asks for the library folder and the project folder (missing folders are
created; a new library folder must be empty). The choice is stored in `settings.txt` and can be changed later on the
*Settings* page (*Folders*); the new path is shown immediately. If a chosen library folder has no `symbols` and
`footprints` subfolders, the program offers to create them (the folder is then used as a new, empty library). Afterwards the program looks for
the library in this order: upwards from the program folder, the saved setting, `Documents\KiCad\LIBRARY`.

A schematic or project file can be dropped directly onto the window or onto the .exe – it is then used for
**Export BOM**.

## User interface

**Sidebar:** Overview, Tools, Parts, Reports, Documentation, Settings (also Ctrl+1 … Ctrl+6); at the bottom the
button *Switch to Library Desktop* (Ctrl+Shift+L; in the Library Desktop *Switch to Engineering Desktop*), the
*Light / Automatic / Dark* switch and the version number. *Automatic* follows the Windows setting
(Settings → Personalization → Colors) and changes immediately with it. Switching between Engineering Desktop and
Library Desktop fades smoothly through a short overlay with the logo of the target area.

Switching areas always shows the overlay: it first fades in completely, the target area is built underneath it, and only
then does it fade out again, so the animation is visible even when loading takes a moment (also when switching via the
quick search, *Back* / *Forward* or a link into the other area, and when the switch is pressed again during a fade).

**Calm motion:** two soft color glows drift slowly behind the sidebar, the logo "breathes" gently and pages fade in
when opened. The motion is deliberately slow and subtle; with Windows' *Show animations* turned off
(reduced motion) everything stays still. To avoid visible color steps (banding) in these very soft gradients – also on
10-bit monitors, since the window itself is drawn with 8 bits per color – the glows and the overlay use many color
stops interpolated in the OKLab color space instead of a blur filter, and a very fine, invisible grain (dithering,
about one brightness step) lies over the sidebar, the logo and the overlay.

**Header:** **Back / Forward** arrows (see [Back and forward](#back-and-forward)), *Search* (quick search, Ctrl+F
everywhere in the program: parts, projects, tools, reports, pages), *Refresh* (F5) and, at the far right, the
**DE / EN** language switch.

### Back and forward

The two arrows left of *Search* undo the last action or redo an undone one – like *Back* and *Forward* in a browser.
The side buttons of the mouse (*Back* / *Forward*, usually the 4th and 5th button, called XButton1 / XButton2 in
Windows), Alt+Left / Alt+Right and, outside input fields, Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) do the same. Depending on the
WebView2 version, the mouse side buttons arrive either as mouse events or as a browser navigation of the window; the
program catches both, so they work like in a browser. The tooltip of
each arrow says which action it would undo or redo. Recorded are:

- changing the page (e.g. from *Library* to *Settings*) and switching between Engineering and Library Desktop
- changing the folder in the project explorer on the *Overview* page (tree, file list, breadcrumb, *Up one level*,
  quick search): *Back* opens the previous folder again, *Forward* the next one (also from another page)
- changes to parts in the Library Desktop: saving in the part editor, setting or applying a part status (single or
  several parts at once), setting a field for several parts, renaming, deleting (undo restores the parts and takes them
  out of the recycle bin) and restoring from the recycle bin
- own stock: receipts, withdrawals, stocktaking, *Not tracked anymore* (undo books the previous quantity back with the
  note "zurückgenommen") and storage location / reorder level

A new action after *Back* discards the *Forward* steps, as in a browser. The history lasts until the program is
closed. Files deleted to the Windows Recycle Bin (reports, project files) and runs of the tools are not undone.

**Language:** English is the default; the choice is saved (`Language` in `settings.txt`) and applies immediately,
including open dialogs and the Windows file dialogs. The script output in the log, the HTML reports and
file names such as `_Pruefbericht.html` remain German; this README is in English only.
Technically the UI is still built with German texts; `ui\i18n.js` translates every displayed text using the
dictionary `I18N_EN` (entries with `{0}`, `{1}` … are patterns). Add new UI texts there together with their English
translation.

| Page | Contents |
|---|---|
| Overview | Key figures (parts, low stock – below the critical stock level at all distributors and in own stock –, last price report); **General**: library folder (green when KiCad's `KICAD_LIBRARY` points to it, otherwise a hint to run *Set up KiCad*), project folder, number of parts, stock, prices; buttons *Start KiCad*, *Open library folder*, *Open project folder*. **Projects**: folder tree and file list with a toolbar of equally sized square symbol buttons (the tooltip says what each one does): New project, New revision, Open project/schematic/layout (if the layout is missing it is created with layer count, thickness, surface finish, solder mask and outline), Show in Explorer, Check, Manufacturing package, Board image (3D view, always labelled *Top* / *Bottom*), *Clean up project* (same as in the right-click menu); toolbar for up one level, refresh, new folder, rename (F2), duplicate (Ctrl+D), delete (Recycle Bin, Del), copy path (Ctrl+Shift+C), back up as ZIP. Right-click in the tree or file list → *Collapse all folders* closes all folders down to the project level, so the tree shows the list of project folders. The program warns before renaming or deleting KiCad files, project and revision folders. Right-click on a project: Export BOM, Gerber files, pick & place, manufacturing package, check project, *Clean up project …* (see [Clean up project](#clean-up-project)) and more. The file list always keeps at least 500 pixels, so the folder name at the right of its toolbar stays readable; only very long names are shortened with "…" (full path as tooltip). |
| Tools | tools on the left, options and the colored log on the right; running tools can be cancelled, and a dialog reports the result at the end. See [Tools](#tools) |
| Parts | toolbar with equally sized symbol buttons (datasheet, LCSC page, Mouser page, expand/collapse all, categories on/off, columns, details); hovering a button for a moment shows a tooltip next to the mouse pointer that says what it does. All parts of all libraries with status, value, manufacturer, MPN, LCSC and Mouser price and stock, own stock, package, description; search across all fields, sort by column header, show/hide, resize and reorder columns (drag a column header to the left or right; *Reset column order* in the column menu), *Categories on/off* (grouped by library or flat list); stock below the threshold is red. Parts with a 2nd or 3rd source (see [Additional sources](#additional-sources-2nd--3rd-source)) carry a small *+1* / *+2* badge and can be expanded with the arrow in front of the symbol name (or the Right/Left arrow keys); the sub-rows show manufacturer, MPN, LCSC number, LCSC and Mouser price and stock of that source in the same columns. Detail pane (Space): symbol and footprint preview (the height of each preview can be changed by dragging the grip below it, double-click = default; the height is remembered); *Data* (status, value, package, footprint, description); **Stock** – one card per approved part (main source *H*, 2nd and 3rd source; read-only here, parts are changed only in the Library Desktop) with manufacturer and MPN, the status of that source and, for LCSC and Mouser, order number, price and stock (the cheapest price is green, stock below the critical level red), and below the cards the **own stock**; **Stock history** of the total stock at the distributors (LCSC + Mouser of the main source and all additional sources added up) from the price reports as a chart with axes (x = date of the price report, y = stock in pieces) – hovering any point shows a single tooltip with its date, total, the change since the previous report and the breakdown by part and distributor, a click pins the value (reports created before version 0.2.3 do not contain the stock of the additional sources, so for those only the main source is counted) –; *Where used* in the projects, alternatives at LCSC/Mouser. **Datasheet** (button, Enter or right-click): for a part with a 2nd or 3rd source a folder opens that contains the datasheets of all approved parts of this article (see [Additional sources](#additional-sources-2nd--3rd-source)). Right-click: datasheet, details, alternatives, LCSC/Mouser page (also of the additional sources), copy numbers and more. If the status comes from a 2nd or 3rd source, the detail pane shows *Status applies to* with that source's part. Fiducials, test points and programming ports are not listed (see [Fiducials, test points and programming ports](#fiducials-test-points-and-programming-ports)). |
| Reports | only the price reports from `%APPDATA%\KiCadEngineeringDesktop\log` (log files are not listed) and an info line with the changes since the previous price report (number of parts more expensive, cheaper, stock changed significantly) and, in small print, the dates of the two compared reports. Several reports can be selected with Ctrl-click, Shift-click or Ctrl+A (as on *Manage parts* in the Library Desktop); right-click → *Delete … reports (Recycle Bin)* or Del deletes all selected reports after one question |
| Documentation | this README (`README.md` in the program folder, copied there by the setup and by `build.cmd`; if it is missing, the copy embedded in the .exe is shown) with a table of contents |
| Settings | folders (long paths wrap only between folder names), appearance, prices and stock (*Critical stock level* – parts below it are shown red; a new value only takes effect with the *Apply* button to the right of it, directly above *Mouser API key …*, which stays greyed out until a different value is entered. *Apply* refreshes all views and re-colors all saved price reports to the new value, keeping their dates –, *Query Mouser data during “Check prices & stock”*, Mouser API key), automatic price check (only the button that currently does something is blue: *Switch on* while the check is off, *Apply time* only when a different time, frequency or weekday than the saved one is selected, *Switch off* while the check is on; buttons without effect are greyed out), version (this version, latest version on GitHub, check at start; below: *Check for updates* and, if a newer version exists, *Install update …*) |

**Project structure:** new projects (*New project …*, template "Standard") and new revisions have the layout
`<Project>\<Revision>\` with `cad-data` (KiCad project), `cam-data` (Gerber and drill files), `production`
(pick & place data, BOM, manufacturing packages), `documents` (helper files for the design, e.g. special datasheets,
application notes or guidelines) and `.misc` (everything else, e.g. the check report `<Project>_Pruefbericht.html`).
Existing revisions get an empty `documents` folder automatically when the project folder is read; *Convert …*
keeps a `documents` folder of an old project as `documents`. The program never writes into `documents`; *Clean up
project* does not touch it. Revision
folders are named `01`, `02`, …; *New revision …* copies the latest state and writes the revision into the title
block. Projects with the old structure are listed on the overview and converted with *Convert …* (optionally backed
up as ZIP first; a list of the moves is written to `.misc\umstellung.txt`).

**Own stock:** own quantities are stored in `%APPDATA%\KiCadEngineeringDesktop\stock.json`; *Export BOM* and
*Check project* can subtract them from the order quantity. They are maintained in the Library Desktop on the *Stock*
page (receipts, withdrawals, stocktaking, CSV import and export).

**Automatic price check:** can be enabled on the *Settings* page, daily or weekly at a given time (Windows Task
Scheduler). If the program is open at that time, *Check prices & stock* starts by itself; if it was closed, the program
asks at the next start. If the window is closed during the check, the check is discarded.

The scripts run invisibly in the background (PowerShell). `KED_Host.ps1` forwards the colored output to the
program; questions (e.g. "KiCad is open") are asked by the program itself.

## Library Desktop

The Library Desktop is the second area of the program, for the people who maintain the library. It is shown in red;
the button above the *Light / Automatic / Dark* switch (or Ctrl+Shift+L) switches between Engineering Desktop and
Library Desktop. The program always starts in the Engineering Desktop. *Documentation* and *Settings* are the same in both areas.

**Tables:** the tables on the pages *Library* (list of libraries, columns only, no categories), *Manage parts*, *Stock*,
*Part status* and *Check library* work like the parts table of the Engineering Desktop: the same symbol buttons (expand/collapse all categories, categories on/off – grouped
by library or flat list –, columns), sort by column header, resize columns by dragging the right edge of the header
(double-click = fit to content), reorder columns by dragging the header, show or hide columns via the columns button
or a right-click on the header. Widths, order, hidden columns and the category setting are remembered per table.

Pages (Ctrl+1 … Ctrl+7):

| Page | Contents |
|---|---|
| Library | key figures (parts, status, own stock, parts with additional sources; a click opens the matching page), table of all symbol libraries with parts, footprints, 3D models, datasheets and EOL / blocked parts, buttons *New part*, *New library*, *Query part status*, *Own stock*, *Check library*, *Open library folder*; *Recent bookings* of the own stock (double-click a booking to jump to the *Stock* page with that part selected – only if the part still exists and is still tracked, i.e. not marked *not tracked anymore*); **Recycle bin** with the deleted parts (*Restore*, *Remove permanently*, *Empty recycle bin*) |
| Manage parts | list of all parts (search, library and status filter; Ctrl/Shift-click or Ctrl+A select several); parts with a 2nd or 3rd source can be expanded with the arrow in front of the symbol name (or Right/Left arrow keys) like on the *Parts* page, the sub-rows show manufacturer, MPN, LCSC and Mouser number and the status of that source and the **part editor** on the right (width adjustable). Toolbar: *New part*, *Duplicate* (Ctrl+D), *Rename* (F2), *Move to another library*, *Delete* (Del), *Query part status*, *Open datasheet*, *KiCad* (starts KiCad for editing graphics and pins in the Symbol Editor; the symbol name is copied to the clipboard). With several parts selected: query or set status, set a field for all, move, delete |
| Stock | own stock of all parts (without fiducials, test points and programming ports) with storage location, reorder level and stock; *Receipt*, *Withdrawal*, *Stocktaking* (also per row and via right-click), *Location and reorder level …*; filter *recorded only* / *below reorder level only*; bookings on the right (all or of the selected part); footer with number of parts, pieces and value at the LCSC price; *Import …* / *Export …* as CSV |
| Part status | all parts with status and source; filter chips (Mass Production, NRND, EOL, Gesperrt, unknown, set manually, query differs); *Query selected* / *Query all shown* asks LCSC (by LCSC number) and Mouser (by MPN, with the API key) for each part and its 2nd / 3rd source and shows the answers and the resulting status; *Apply results* writes the queried status (asks whether manually set values are overwritten); right-click → *Apply results* applies the query results of **all selected parts** (Ctrl/Shift-click), not only the clicked one; *Set manually* sets a status for the selected parts |
| Check library | checks every part: footprint missing or without library prefix, 3D model missing, datasheet missing, no source, missing manufacturer / MPN, invalid or duplicate LCSC numbers, duplicate MPNs, missing description, unknown status, EOL / blocked / NRND parts (marked as error when used in a project), not available anywhere without a 2nd source, own stock below the reorder level, optionally parts not used in any project. Filter by severity or category; double-click opens the part in the editor |

**Part editor** (page *Manage parts*): symbol and footprint preview side by side (mouse wheel = zoom, drag = pan,
double-click = fit; the height can be changed with the grip below, double-click = default; the footprint preview
follows the *Footprint* field), projects that use the part, and the fields in
sections: *General* (value, reference prefix, description, keywords, package, footprint with a list of the library's
footprints and a preview, datasheet with a file picker for the `datasheets` folder – stored as
`${KICAD_LIBRARY}/…`), *Main source* (manufacturer, MPN, LCSC number with a button that takes manufacturer, MPN,
description, package and datasheet from LCSC, Mouser number with a button that takes manufacturer, MPN, description,
datasheet and status from Mouser), *2nd source* and *3rd source* (each with the LCSC button and a Mouser button that
fills in manufacturer, MPN and the status of that source from the Mouser number; needs the Mouser API key), *Part status*
(automatic or set by hand, the status of every source with the one in effect marked, plus *Query LCSC / Mouser now*
with *Apply*), *Own stock* (stock with receipt / withdrawal buttons, reorder
level, storage location, note), *Other fields* (all other symbol fields; add, change, remove) and, collapsed, the
prices and stock written by *Check prices & stock*. *Save* (Ctrl+S) writes all changes into the symbol at once; when a
source number changes, the old prices and stock of that source are removed. Unsaved changes are asked about before
leaving the part.

**New part:** library, template (any symbol; its graphics, pins and footprint are copied), optional LCSC number
(manufacturer, MPN, description, package and datasheet are fetched from LCSC), symbol name (empty = MPN), value and MPN.
Prices, stock, status and sources of the template are not copied. **New library** creates
`symbols\<Name>.kicad_sym` and `footprints\<Name>.pretty`; run *Set up KiCad* afterwards so KiCad knows it.
**Rename** and **Move** warn if the part is used in projects (schematics keep their copy of the symbol, but
*Update symbol from library* no longer finds the old name). Derived symbols (`extends`) can only be renamed or
duplicated within their library, and a base symbol can only be deleted together with the symbols derived from it.

**Delete** removes the symbols from the `.kicad_sym` file and keeps them in the recycle bin
(`deleted_parts.json`, up to 500 entries); *Restore* puts them back into their library. Footprints, 3D models and
datasheets are not deleted. Parts can only be changed in the Library Desktop; the Engineering Desktop shows them
read-only (a password protection for the Library Desktop may follow later).

**Stock CSV:** the export has the columns library, symbol, LCSC, MPN, manufacturer, location, reorder level, stock and
note (`;`-separated). The import accepts a file with a header row (columns named LCSC, MPN or Symbol, a quantity column
named Stock / Menge / Qty and optionally Location / Lagerort) or without a header (part; quantity; location, where the
part is an LCSC number, MPN or symbol name). Imported values replace the current stock (booked as stocktaking).

## Tools

In the same order as in the program.

### Export BOM (`Export_BOM.ps1`)

Choose a schematic (`.kicad_sch`) or project file (`.kicad_pro`) or drop it onto the window, set the number of
boards, tick the files to create and click **Export BOM**. The subfolder `bom` then contains the selected files:

- `<Project>_BOM.csv`: lines grouped by LCSC number, with quantity (per board and total), references, value,
  footprint, manufacturer, MPN, LCSC, status, stock, unit price, line total and grand total (Excel, separator `;`).
  Prices and stock come from the library, i.e. from the last *Check prices & stock* run.
- `<Project>_LCSC.csv`: order list for the LCSC BOM tool (lcsc.com/bom); `Quantity` = quantity per board × number of boards.
- `<Project>_Mouser.csv` for the Mouser BOM tool.
- `<Project>_JLCPCB.csv`: the standard JLCPCB assembly BOM (PCBA) with the columns `Comment`, `Designator`,
  `Footprint`, `LCSC Part #`, grouped by LCSC number, value and footprint.

The selection is remembered (at least one file must be ticked). Options: subtract own stock, open the output folder
afterwards. Fiducials, test points and programming ports never appear in a BOM. Parts marked "Do not populate" or
"Exclude from BOM" are left out; parts without LCSC number or price and parts with insufficient stock are reported.

### Generate Gerber files (`Manufacturing.ps1 -Aktion Gerber`)

Manufacturing data of the PCB (`.kicad_pcb`). Choose the project, drop it onto the window or pass it from the
project tree via right-click, and tick one or more formats. Each format gets its own folder under `cam-data`:

- **Gerber Standard** (`gerber_standard`): RS-274X with X2 attributes and netlist, extension `.gbr`, Gerber job file.
- **Gerber JLCPCB** (`gerber_jlcpcb`): as recommended by JLCPCB – Protel extensions (`.GTL`, `.GBL` …), without X2/netlist.
- **ODB++** (`odb`): all manufacturing data in one ODB++ archive (`<Project>_odb.zip`, mm).
- **IPC-2581** (`ipc2581`): open XML standard (revision C, mm) with layers, drills, components and BOM
  (MPN, manufacturer and LCSC number as BOM columns).
- The Gerber formats contain all copper (inner layers are detected), solder mask, paste, silkscreen and outline layers,
  drill files (Excellon, mm, PTH/NPTH separate) and drill map.
- Options: run DRC first (once for all formats, abort on errors), additionally pack each format as ZIP, open the output folder.
- Output: `<Project>\<Revision>\cam-data\<format folder>\` and `…\cam-data\<Project>_<format folder>.zip`
  (old projects: `production` next to the KiCad files).

### Generate pick & place (`Manufacturing.ps1 -Aktion Bestueckung`)

Pick & place data: reference, center X/Y (mm), rotation, side, plus value, footprint, manufacturer, MPN, LCSC,
Mouser, description and status.

- **General**: `<Project>_Bestueckung.csv` (comma-separated, decimal point).
- **JLCPCB**: `<Project>_CPL_JLCPCB.csv` and the matching `<Project>_BOM_JLCPCB.csv`. Fiducials, test points and programming ports are
  in the CPL (position and rotation) but not in the BOM.
- Options: SMD only, leave out DNP, open the output folder.
- Output: `<Project>\<Revision>\production\bestueckung\`.

All coordinates refer to the absolute origin of the PCB, so Gerber, drill and pick & place data match.

### Manufacturing package (`Package.ps1`)

Everything for manufacturing in one click: Gerber and drill files, pick & place data, BOM (LCSC + cost), schematic
as PDF and optionally the 3D model (STEP), in JLCPCB or Standard format. Output:
`<Project>\<Revision>\production\paket_<Project>_Rev<Revision>_<Date>\` and a ZIP next to it. The revision is
taken from the title block of the schematic.

### Check project (`Check_Project.ps1`)

Traffic light before ordering: schematic (ERC), PCB (DRC and sync with the schematic), LCSC numbers, prices, stock
for the desired number of boards (optionally including own stock), part status and whether the Gerber files are up
to date – plus the cost (parts according to the library, optionally PCBs and assembly). The only file created in the
project is a clear HTML check report, `<Project>\<Revision>\.misc\<Project>_Pruefbericht.html`: traffic light
summary, a section *What still needs to be done* with every ERC/DRC finding (description, affected items with
position, sheet), lines without LCSC number or price, stock shortages, part status and Gerber state, and the costs with
the full BOM. The result dialog has *Open check report*. ERC/DRC raw data is written to the temp folder and deleted;
older `pruefung.json`, `_ERC.json` and `_DRC.json` files in `.misc` are removed.

### Check prices & stock (`Check_Prices.ps1`)

Compares all parts that have an LCSC number with the current state at LCSC (and optionally Mouser):

- re-reads all symbol libraries in `symbols\` (new and deleted parts are taken into account); symbols without an
  LCSC number are listed in yellow
- fetches the LCSC price directly in euros (price break for the selected quantity) and the stock; takes about
  2–4 minutes. If a distributor returns dollars, the script converts them using the ECB reference rate
- shows differences (yellow = more expensive, cyan = cheaper); a part is marked red only if no distributor
  (LCSC or, if queried, Mouser) and not the own stock (`stock.json`) has at least the *Critical stock level* from the
  *Settings* page – a single low distributor stock figure is shown in red text only. The same rule applies to
  *Low stock* on the *Overview*: a part that no distributor has but that is in own stock in sufficient quantity is not
  counted; if neither the distributors nor the own stock have enough, it is. The report has an additional column
  *Eigenes Lager* (own stock)
- saves an HTML report in `%APPDATA%\KiCadEngineeringDesktop\log\` and opens it; the complete output is in
  `last_run_log.txt`. All prices in the report are in EUR. The report can be filtered and sorted; as on the
  *Parts* page, columns can be resized by dragging the right edge of the header (double-click = fit to content)
  and shown or hidden via *Spalten* or a right-click on the header (Symbol always stays visible). Widths and
  hidden columns are remembered by the browser for all reports
- writes price, stock and status into every symbol (`Price (EUR, <quantity> pcs)`, `Stock (LCSC)` = "pieces (date)");
  if KiCad is running, the program asks first. If the price break differs from the previous one, all prices are
  re-entered and the fields renamed

Options: 1 price break, 2 suppliers (Mouser on/off), 3 output (*Report only* – library stays unchanged –,
*Open the report in the browser afterwards*, ticked by default; the automatic price check never opens it). Each row of
the report also stores the LCSC and Mouser stock of the part's 2nd and 3rd source (as hidden data, not as a column) for
the stock history on the *Parts* page. The stock threshold is no longer set here; it is the *Critical stock level*
on the *Settings* page.

**Additional sources:** 2nd and 3rd sources of a part are queried as well (LCSC via `LCSC 2`, Mouser via `MPN 2`,
and likewise for 3). Their prices and stock are written to `Price 2 (EUR, <quantity> pcs)`, `Stock 2 (LCSC)`, `Mouser 2`,
`Price Mouser 2 (EUR, <quantity> pcs)` and `Stock 2 (Mouser)`. A part is not counted as low in stock if one of its
additional sources has enough; the report then has a column *Weitere Quellen Lager* (best stock of the additional
sources), and the console lists every additional source with price and stock.

**Mouser (optional):** with a free Mouser API key (Search API), price and stock are also queried at Mouser,
searched by manufacturer part number (`MPN`). The fields `Mouser` (order number), `Price Mouser (EUR, <quantity> pcs)`
and `Stock (Mouser)` are filled in. Enter the key under *Tools → Check prices & stock → API key …* or on the *Settings*
page; it is stored only locally, encrypted with Windows DPAPI, in `settings.txt`. The API allows 30 requests per
minute and 1,000 per day; the script queries up to 10 part numbers per request.

### Additional sources (2nd / 3rd source)

A part can have up to two additional sources, e.g. a compatible part from another manufacturer. They are shown
read-only on the *Parts* page of the Engineering Desktop and are entered only in the part editor of the Library
Desktop (*Manage parts*):
manufacturer, manufacturer part number (MPN), LCSC number, Mouser number and optionally a datasheet (file or web
address; the LCSC and Mouser buttons fill it in) for each source. If only the LCSC number
is given, manufacturer and MPN are fetched from LCSC when saving. The values are stored as fields in the symbol
(`Manufacturer 2`, `MPN 2`, `LCSC 2`, `Mouser 2`, `Datasheet 2`, and the same with 3), so they are also visible in KiCad
(symbol properties) and anyone can see which parts are approved as additional sources.

**Datasheets:** opening the datasheet of a part with a 2nd or 3rd source opens a folder
(`temp\datasheets\<symbol>` in the program folder, recreated each time) with the datasheets of all approved parts of
this article, named `1 Hauptquelle - <manufacturer MPN>.pdf`, `2. Quelle - … .pdf` and so on. Local files are copied,
web addresses downloaded; a source without a datasheet field gets the datasheet LCSC lists for its LCSC number. If a
download is not a PDF (e.g. a web page) or fails, an internet shortcut to the address is placed in the folder instead. Clearing all
fields of a source removes it from the symbol; if an LCSC or Mouser number changes, the old price and stock of that
source are removed until the next *Check prices & stock*.

### Set up KiCad (`Setup_KiCad.ps1`)

Once per computer, with KiCad closed: registers `KICAD_LIBRARY`, all symbol and footprint libraries (with
descriptions from the `$Descr` table in the script), templates and drawing sheets in `%APPDATA%\kicad\<version>`.
The *KiCad version* is the name of this settings folder (e.g. `10.0`); it is detected automatically from the installed
KiCad programs, so nothing has to be entered (if several versions are installed, the newest is preselected and the
others can be chosen)
(`kicad_common.json`, `sym-lib-table`, `fp-lib-table`); existing entries are kept. If KiCad is still open, the
tool aborts without changing anything and says so in its output. Run it again after adding a new library
(category), e.g. a new `.kicad_sym` file or `.pretty` folder.

### Part status (lifecycle)

Each part has a status: **Mass Production** (green), **NRND** (yellow, not recommended for new designs), **EOL** (red,
discontinued) and **Gesperrt** / *Blocked* (blocked, red lock). On the *Parts* page it is shown as a traffic light in the
first column. The data is kept in symbol fields:

| Field | Contents |
|---|---|
| `Lifecycle`, `Lifecycle Source` | status of the main source and where it came from (`Mouser`/`LCSC (<date>)` or `Benutzer (<date>)` when set by hand) |
| `Lifecycle Auto`, `Lifecycle Auto Source` | the last status determined automatically from the internet for the main source, also while a status set by hand is in effect |
| `Lifecycle 2`, `Lifecycle 3` (+ `Source`) | status of the 2nd / 3rd source |

The visible, colored field `Part Status` of version 0.2.2 is no longer used, because `Lifecycle` already holds the
status: the program removes it from every symbol of the library when it reads the library. Schematics keep their copy
of the symbol until *Tools → Update Symbols from Library* is run in KiCad.

- **Best source wins:** if the 2nd or 3rd source has a better status than the main source, that status applies to the
  part (e.g. main source NRND, 2nd source Mass Production → Mass Production). The detail pane (*Status applies to*),
  the part editor (status per source, the one in effect marked) and the *Source* column of *Part status* say for which
  part the status applies. A status set by hand always applies.
- Manually: in the Library Desktop (part editor, page *Part status* or right-click → *Set: …*); the source is then
  `Benutzer (<date>)`. Such values are never overwritten by an automatic run. *Back to automatic* restores the last
  status determined from the internet (`Lifecycle Auto`); if none is known yet, it is queried from LCSC / Mouser right away.
- On demand: Library Desktop → *Part status* → *Query selected* asks LCSC and Mouser for single parts and their
  additional sources without running the full price check.
- Automatically: *Check prices & stock* takes the status from Mouser and LCSC for the main source and the 2nd / 3rd
  source; if they differ, the worse one wins for that source. *Gesperrt* is never set automatically.
- BOM, Gerber files, pick & place and manufacturing package report parts with EOL, NRND or Gesperrt (status in effect)
  in red in the log and write `HINWEIS_Bauteilstatus.txt` into the output folder (`KED_Status.ps1`); *Check project*
  shows a separate traffic-light row.

### Fiducials, test points and programming ports

Fiducials, test points and programming ports (contact pads for a pogo-pin adapter, e.g. `PROG_AVR_ISP_1x06` and
`PROG_ARM_SWD_2x05`) are not real parts to be assembled. A part counts as one if its reference prefix is `FID` or
`TP`, or if its symbol name, value or footprint contains *fiducial*, *test point* / *testpoint*, *Testpunkt*,
*Passermarke*, *PROG_*, *AVR ISP*, *ARM SWD*, *SWD*, *ISP* or *programming port*.

- They never appear in a BOM (BOM export, LCSC/Mouser/JLCPCB lists, cost overview, BOM of the manufacturing package
  and of *Check project*), but they stay in the pick & place data, where their position and rotation matter.
- They are not listed on the *Parts* page, in the overview figures, in the quick search, in the own stock (*Stock*
  page, stock export) and are not queried by *Check prices & stock*; *Check library* only checks their footprint and
  3D model.
- They are visible on *Manage parts* and *Part status* in the Library Desktop. Their status is always
  **Mass Production** and cannot be changed (status field greyed out, *Set status* and queries skip them).

### Clean up project

Right-click on a project (or revision) → *Clean up project …* opens a selection of what to remove, each with the
number of files, size and examples:

- **Manufacturing data**: Gerber, ODB++, IPC-2581, pick & place data, manufacturing packages and their ZIP files
- **BOMs**: BOM, LCSC, Mouser and JLCPCB lists (folder `bom`)
- **Check reports and metadata**: check report, old ERC/DRC results, part status notes (folder `.misc`)
- **Temporary KiCad files**: `fp-info-cache`, lock files (`.lck`, kept while KiCad is running), `_autosave` files, `.bak` files
- **KiCad backups**: the folder `<Project>-backups` with the ZIP backups KiCad creates when saving
- **Local view settings**: `.kicad_prl` (visible layers, zoom; KiCad recreates it)

*Everything except the project data* ticks all categories, *Nothing* clears the selection. Schematic, layout, project
file, library tables and project libraries are never touched; everything removed goes to the Windows Recycle Bin.

## Building and versions

**One-time setup (only on the computer used for building):**

1. Install the *Microsoft C++ Build Tools* (Visual Studio Installer → "Desktop development with C++").
2. Install *Rust*: run `rustup-init.exe` from https://rustup.rs and accept the defaults.
3. WebView2 is already included in Windows 10/11.

**Building:** double-click `build\build.cmd` (the program must be closed). The build runs in `src-tauri\target`;
the finished .exe is copied to `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop`. The
first build downloads the Rust packages and takes a few minutes. The .exe contains the UI and the scripts and runs
on any Windows 10/11; the C runtime is linked statically.

**Building on Linux (cross-build):** `build/build_gnu.sh` builds the program and the setup for 64-bit Windows with the
Rust target `x86_64-pc-windows-gnu` and MinGW-w64 (no Windows and no C++ Build Tools needed). The WebView2 loader is
linked statically as with MSVC (`build/wv2shim/` supplies the few runtime functions it needs), so the .exe needs no
extra DLL. Older setup files in `setup/` are deleted.

Options of `build.cmd`: `/warten` (wait up to 60 s for the program to exit), `/neustart` (start the new version
afterwards), `/imlaufenden` (rename and replace the running .exe), `/ohnepause` (no pause at the end).

### Version number

`build\version.ps1` automatically increments the last digit (0.1.1 → 0.1.2 → …) as soon as anything in `ui\`,
`src-tauri\src\`, `capabilities`, `icons`, `build.rs`, the dependencies in `Cargo.toml`, `scripts\*.ps1` or `README.md` has
changed since the last successful build. Without changes it stays the same; after a failed build it is not counted
twice. The number is stored in `src-tauri\Cargo.toml` and `src-tauri\tauri.conf.json` (edit it there manually,
e.g. for 0.2.0), the state of the last build in `src-tauri\build-hash.txt`.

**Previous versions:** before every build with a new number, the previous .exe is kept as
`<program folder>\versions\KiCadEngineeringDesktop_<version>.exe`. It can be started directly and uses the same
settings.

**Updates:** the program checks the latest release on GitHub (https://github.com/malutter/kicad-engineering-desktop/releases),
optionally at every start, or via the *Check for updates* button (*Settings → Version*, below the rows *This version*, *On GitHub* and *Updates*);
the row *On GitHub* shows the latest version, and *Install update …* appears next to the button when a newer
version exists. Another (public) repository can be entered
as `UpdateRepo` in `settings.txt`. If a newer version exists, *Install update …* (or the question after the
automatic check) shows a single window to confirm or cancel. After confirming, the program downloads the setup,
closes itself, and the setup updates it silently in the same folder (no setup windows; only an installation for all
users asks for administrator rights) and starts the new version. Library, settings, stock and reports are kept. The
icons of the program, its shortcuts (desktop, Start menu, pinned to the taskbar) and the Windows icon cache are
refreshed. If the update fails, a message says why and the previous version starts again.

## Setup (installer)

`setup\build_setup.cmd` builds the program and from it `setup\KiCadEngineeringDesktop_Setup_<version>_windows-x64.exe`
(older setup files in `setup\` are deleted, so only the newest one remains)
(64-bit Windows, Rust target `x86_64-pc-windows-msvc`)
(setup source code: `setup\src`, `setup\ui`). Like the program, the setup is available in English and German
(DE/EN switch, English by default). It contains the program and this README and asks:

| Choice | Default folder | Rights |
|---|---|---|
| Just for me | `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop` | no administrator rights |
| All users | `%ProgramFiles%\KiCadEngineeringDesktop` | administrator rights (User Account Control) |

With *All users* the folder can be changed; *Just for me* always uses the default folder. The setup creates Start menu and desktop shortcuts, registers the program under "Apps"
(HKCU or HKLM) and copies itself as `uninstall.exe` into the program folder. An existing installation is detected:
the setup shows its folder and installed version and offers to remove it or to update it to the new version in the same folder (green button *Update to …*); a second installation in
another folder is not possible. If the program is running, it is closed first. The option *Start the program after installation* starts it only
when the setup is closed (*Close* button or window close). When removing, settings, stock and
reports can be kept; the library and projects are never deleted. Called with `--update --dir <folder>` (as the
program does for *Install update …*), the setup runs without a window: it waits until the program has closed,
replaces the program files, keeps existing shortcuts (only their icon is refreshed) and starts the program again.

**Releases:** every version is published on GitHub as release `v<version>` with the setup .exe as download
(https://github.com/malutter/kicad-engineering-desktop/releases).

With an installation for all users the program folder is read-only: `scripts\`, `webview\` and `temp\` are then
located in each user's data folder.
