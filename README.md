# KiCad Engineering Desktop

Windows application (Rust + Tauri 2, HTML/CSS/JavaScript user interface via WebView2) for a KiCad parts library
and KiCad projects: parts database with prices and stock from LCSC and Mouser, project management with revisions,
and generation of BOMs, Gerber, drill and pick & place data. The library (`Documents\KiCad\LIBRARY`) contains only
part data and is independent of the program.

Current version: shown at the bottom of the program's sidebar, or see `src-tauri\Cargo.toml`.

## Folders

| What | Where |
|---|---|
| Source code (this folder, only needed for building) | `Documents\KiCad\kicad-engineering-desktop` |
| Program | `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop` (installation "just for me") or `%ProgramFiles%\KiCadEngineeringDesktop` (all users) |
| Runtime data | `%APPDATA%\KiCadEngineeringDesktop`: `settings.txt`, `stock.json` (own stock), `log\` (price reports, `last_query.txt`, `last_run_log.txt`) |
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
├── ui/          user interface (HTML, CSS, JavaScript; i18n.js = English translation)
└── README.md
```

## Starting

Double-click the .exe or the Start menu shortcut. Only one instance runs at a time; starting it again brings the
existing window to the front. Requirements: Windows 10/11 with PowerShell 5 and WebView2 (both standard); KiCad is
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
*Light / Automatic / Dark* switch and the version number. *Automatic* follows the Windows setting
(Settings → Personalization → Colors) and changes immediately with it.

**Header:** *Search* (quick search, Ctrl+K: parts, projects,
tools, reports, pages), *Refresh* (F5) and, at the far right, the **DE / EN** language switch.

**Language:** English is the default; the choice is saved (`Language` in `settings.txt`) and applies immediately,
including open dialogs and the Windows file dialogs. The script output in the log, the HTML reports and
file names such as `pruefung.json` remain German; this README is in English only.
Technically the UI is still built with German texts; `ui\i18n.js` translates every displayed text using the
dictionary `I18N_EN` (entries with `{0}`, `{1}` … are patterns). Add new UI texts there together with their English
translation.

| Page | Contents |
|---|---|
| Overview | Key figures (parts, low stock – below the critical stock level at all distributors and in own stock –, last price report); **General**: library folder (green when KiCad's `KICAD_LIBRARY` points to it, otherwise a hint to run *Set up KiCad*), project folder, number of parts, stock, prices; buttons *Start KiCad*, *Open library folder*, *Open project folder*. **Projects**: folder tree and file list with a toolbar of equally sized square symbol buttons (the tooltip says what each one does): New project, New revision, Open project/schematic/layout (if the layout is missing it is created with layer count, thickness, surface finish, solder mask and outline), Show in Explorer, Check, Manufacturing package, Board image (3D view, always labelled *Top* / *Bottom*); toolbar for up one level, refresh, new folder, rename (F2), duplicate (Ctrl+D), delete (Recycle Bin, Del), copy path (Ctrl+Shift+C), back up as ZIP. Right-click in the tree or file list → *Collapse all folders* closes all folders down to the project level, so the tree shows the list of project folders. The program warns before renaming or deleting KiCad files, project and revision folders. Right-click on a project: Export BOM, Gerber files, pick & place, manufacturing package, check project and more. |
| Tools | tools on the left, options and the colored log on the right; running tools can be cancelled, and a dialog reports the result at the end. See [Tools](#tools) |
| Parts | toolbar with equally sized symbol buttons (datasheet, LCSC page, Mouser page, expand/collapse all, categories on/off, columns, details); hovering a button for a moment shows a tooltip next to the mouse pointer that says what it does. All parts of all libraries with status, value, manufacturer, MPN, LCSC and Mouser price and stock, own stock, package, description; search across all fields, sort by column header, show/hide and resize columns, *Categories on/off* (grouped by library or flat list); stock below the threshold is red. Parts with a 2nd or 3rd source (see [Additional sources](#additional-sources-2nd--3rd-source)) carry a small *+1* / *+2* badge and can be expanded with the arrow in front of the symbol name (or the Right/Left arrow keys); the sub-rows show manufacturer, MPN, LCSC number, LCSC and Mouser price and stock of that source in the same columns. Detail pane (Space): symbol and footprint preview (the height of each preview can be changed by dragging the grip below it, double-click = default; the height is remembered), data incl. additional sources, *Additional sources* with *Edit …*, stock history from the price reports as a chart per distributor with axes (x = date of the price report, y = stock in pieces) – hovering any point shows its date, stock and the change since the previous report, a click pins the value –, *Where used* in the projects, alternatives at LCSC/Mouser. Right-click: datasheet, details, alternatives, LCSC/Mouser page (also of the additional sources), *Add 2nd / 3rd source …*, copy numbers and more. |
| Reports | only the price reports from `%APPDATA%\KiCadEngineeringDesktop\log` (log files are not listed) and an info line with the changes since the previous price report (number of parts more expensive, cheaper, stock changed significantly) and, in small print, the dates of the two compared reports |
| Documentation | this README (`README.md` in the program folder, copied there by the setup and by `build.cmd`; if it is missing, the copy embedded in the .exe is shown) with a table of contents |
| Settings | folders (long paths wrap only between folder names), appearance, prices and stock (*Critical stock level* – parts below it are shown red; a new value only takes effect with the *Apply* button to the right of it, directly above *Mouser API key …*, which stays greyed out until a different value is entered. *Apply* refreshes all views and re-colors all saved price reports to the new value, keeping their dates –, *Query Mouser data during “Check prices & stock”*, Mouser API key), automatic price check, version (this version, latest version on GitHub, check at start; below: *Check for updates* and, if a newer version exists, *Install update …*) |

**Project structure:** new projects (*New project …*, template "Standard") and new revisions have the layout
`<Project>\<Revision>\` with `cad-data` (KiCad project), `cam-data` (Gerber and drill files), `production`
(pick & place data, BOM, manufacturing packages) and `.misc` (everything else, e.g. `pruefung.json`). Revision
folders are named `01`, `02`, …; *New revision …* copies the latest state and writes the revision into the title
block. Projects with the old structure are listed on the overview and converted with *Convert …* (optionally backed
up as ZIP first; a list of the moves is written to `.misc\umstellung.txt`).

**Own stock:** own quantities are stored in `%APPDATA%\KiCadEngineeringDesktop\stock.json`; *Export BOM* and
*Check project* can subtract them from the order quantity. Entering them in the program is currently not available;
a different way to maintain the own stock is planned.

**Automatic price check:** can be enabled on the *Settings* page, daily or weekly at a given time (Windows Task
Scheduler). If the program is open at that time, *Check prices & stock* starts by itself; if it was closed, the program
asks at the next start. If the window is closed during the check, the check is discarded.

The scripts run invisibly in the background (PowerShell). `KED_Host.ps1` forwards the colored output to the
program; questions (e.g. "KiCad is open") are asked by the program itself.

## Tools

In the same order as in the program.

### Export BOM (`Export_BOM.ps1`)

Choose a schematic (`.kicad_sch`) or project file (`.kicad_pro`) or drop it onto the window, set the number of
boards and click **Export BOM**. The subfolder `bom` then contains:

- `<Project>_BOM.csv`: lines grouped by LCSC number, with quantity (per board and total), references, value,
  footprint, manufacturer, MPN, LCSC, status, stock, unit price, line total and grand total (Excel, separator `;`).
  Prices and stock come from the library, i.e. from the last *Check prices & stock* run.
- `<Project>_LCSC.csv`: order list for the LCSC BOM tool (lcsc.com/bom); `Quantity` = quantity per board × number of boards.
- optionally `<Project>_Mouser.csv` for the Mouser BOM tool.

Options: subtract own stock, Mouser order list, open the output folder afterwards. Parts marked "Do not populate" or
"Exclude from BOM" are left out; parts without LCSC number or price and parts with insufficient stock are reported.

### Generate Gerber files (`Manufacturing.ps1 -Aktion Gerber`)

Manufacturing data of the PCB (`.kicad_pcb`). Choose the project, drop it onto the window or pass it from the
project tree via right-click.

- **Standard**: RS-274X with X2 attributes and netlist, extension `.gbr`, Gerber job file.
- **JLCPCB**: as recommended by JLCPCB – Protel extensions (`.GTL`, `.GBL` …), without X2/netlist.
- All copper (inner layers are detected), solder mask, paste, silkscreen and outline layers, drill files
  (Excellon, mm, PTH/NPTH separate) and drill map.
- Options: run DRC first (abort on errors), additionally pack as ZIP, open the output folder.
- Output: `<Project>\<Revision>\cam-data\gerber_<format>\` and `…\cam-data\<Project>_gerber_<format>.zip`
  (old projects: `production` next to the KiCad files).

### Generate pick & place (`Manufacturing.ps1 -Aktion Bestueckung`)

Pick & place data: reference, center X/Y (mm), rotation, side, plus value, footprint, manufacturer, MPN, LCSC,
Mouser, description and status.

- **General**: `<Project>_Bestueckung.csv` (comma-separated, decimal point).
- **JLCPCB**: `<Project>_CPL_JLCPCB.csv` and the matching `<Project>_BOM_JLCPCB.csv`.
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
to date – plus the cost (parts according to the library, optionally PCBs and assembly). The raw result is stored in
`<Project>\<Revision>\.misc\pruefung.json`.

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
*Do not open the report in the browser*). The stock threshold is no longer set here; it is the *Critical stock level*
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

A part can have up to two additional sources, e.g. a compatible part from another manufacturer. They are entered on
the *Parts* page via right-click → *Add 2nd / 3rd source …* (or *Additional sources → Edit …* in the detail pane):
manufacturer, manufacturer part number (MPN), LCSC number and Mouser number for each source. If only the LCSC number
is given, manufacturer and MPN are fetched from LCSC when saving. The values are stored as fields in the symbol
(`Manufacturer 2`, `MPN 2`, `LCSC 2`, `Mouser 2`, and the same with 3), so they are also visible in KiCad. Clearing all
fields of a source removes it from the symbol; if an LCSC or Mouser number changes, the old price and stock of that
source are removed until the next *Check prices & stock*.

### Set up KiCad (`Setup_KiCad.ps1`)

Once per computer, with KiCad closed: registers `KICAD_LIBRARY`, all symbol and footprint libraries (with
descriptions from the `$Descr` table in the script), templates and drawing sheets in `%APPDATA%\kicad\<version>`
(`kicad_common.json`, `sym-lib-table`, `fp-lib-table`); existing entries are kept. If KiCad is still open, the
tool aborts without changing anything and says so in its output. Run it again after adding a new library
(category), e.g. a new `.kicad_sym` file or `.pretty` folder.

### Part status (lifecycle)

Each part can have a status (symbol field `Lifecycle`, source in `Lifecycle Source`): **Mass Production** (green),
**NRND** (yellow, not recommended for new designs), **EOL** (red, discontinued) and **Gesperrt** (blocked, red lock).
On the *Parts* page it is shown as a traffic light in the first column.

- Manually: setting the status in the program is currently not available. Values entered by hand in the symbol
  (`Lifecycle Source` = `Benutzer …`) are never overwritten by an automatic run.
- Automatically: *Check prices & stock* takes the status from Mouser and LCSC; if they differ, the worse one wins.
  *Gesperrt* is never set automatically.
- BOM, Gerber files, pick & place and manufacturing package report parts with EOL, NRND or Gesperrt in red in the
  log and write `HINWEIS_Bauteilstatus.txt` into the output folder (`KED_Status.ps1`); *Check project* shows a
  separate traffic-light row.

## Building and versions

**One-time setup (only on the computer used for building):**

1. Install the *Microsoft C++ Build Tools* (Visual Studio Installer → "Desktop development with C++").
2. Install *Rust*: run `rustup-init.exe` from https://rustup.rs and accept the defaults.
3. WebView2 is already included in Windows 10/11.

**Building:** double-click `build\build.cmd` (the program must be closed). The build runs in `src-tauri\target`;
the finished .exe is copied to `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop`. The
first build downloads the Rust packages and takes a few minutes. The .exe contains the UI and the scripts and runs
on any Windows 10/11; the C runtime is linked statically.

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
as `UpdateRepo` in `settings.txt`. If a newer version exists, *Install update …*
downloads its setup and starts it; the setup closes the program, updates it in the same folder and starts the new
version when the setup is closed.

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
reports can be kept; the library and projects are never deleted.

**Releases:** every version is published on GitHub as release `v<version>` with the setup .exe as download
(https://github.com/malutter/kicad-engineering-desktop/releases).

With an installation for all users the program folder is read-only: `scripts\`, `webview\` and `temp\` are then
located in each user's data folder.
