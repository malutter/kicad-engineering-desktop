# KiCad Engineering Desktop

Windows app for KiCad: a parts library with prices and stock from LCSC and Mouser, project management with
revisions, and one-click BOM, Gerber, pick & place and manufacturing packages.

The program has two areas:

- **Engineering Desktop** (blue): work on projects.
- **Library Desktop** (red): maintain the parts library and the own stock.

Switch with the button at the bottom left or **Ctrl+Shift+L**. The current version is shown below it.

![Typical workflow](ui/docs/workflow.svg)

## What's new in 0.2.8

- Switching the sidebar animation now **fades** smoothly from the old to the new one.
- The animation is **blurred behind the page tabs** in the sidebar, so their text stays easy to read.
- All sidebar animations run **a little slower**.
- **Ctrl + mouse wheel** and Ctrl + / Ctrl − now change the scaling in **5 % steps**, like the slider.
- The **Update ready** button only appears after the update question has been closed with *Cancel*.
  If the update is installed right away, it does not appear at all.

## Getting started

1. Run `KiCadEngineeringDesktop_Setup_<version>_windows-x64.exe` from the
   [releases](https://github.com/malutter/kicad-engineering-desktop/releases).
   *Only for me* needs no admin rights; *For all users* does.
2. On the first start, choose the **library folder** (contains `symbols` and `footprints`) and the
   **project folder**. Both can be changed later under *Settings → Folders*.
3. Run **Tools → Set up KiCad** once (KiCad closed). It registers the library in KiCad.
4. Run **Tools → Check prices & stock** to fill in prices and stock.

Requirements: Windows 10/11, KiCad installed.

## The window

![Program window](ui/docs/layout.svg)

| # | Element | What it does |
|---|---|---|
| 1 | Pages | Ctrl+1 … Ctrl+7 |
| 2 | Update ready | Appears when a newer version is on GitHub and the update question was cancelled. Click to update. |
| 3 | Area switch | Engineering ↔ Library Desktop (Ctrl+Shift+L) |
| 4 | Light / Auto / Dark | *Auto* follows Windows |
| 5 | Back / Forward | Undo or redo the last step (also mouse side buttons, Alt+←/→, Ctrl+Z/Y) |
| 6 | Search | Parts, projects, tools, reports (Ctrl+F) |
| 7 | Language | DE / EN |
| 8 | Content | The selected page |

**Back / Forward** covers page changes, folder changes in the project explorer, part changes and stock bookings.

**Scaling:** Ctrl + / Ctrl − / Ctrl 0 or Ctrl + mouse wheel, or the slider under *Settings → Appearance*
(75 – 150 % in 5 % steps, 100 % is marked).

**Animation:** the sidebar background can show a circuit board, an oscilloscope, a network or data rain, or
nothing. Choose under *Settings → Appearance → Animation*. The color follows the current area.

## Engineering Desktop

| Page | Use it to |
|---|---|
| Overview | See key figures, start KiCad, and browse projects (tree and file list). Right-click a project for all tools. |
| Tools | Run a tool (list below). The log is on the right. |
| Parts | Search all parts with price, stock and status. Space opens the details. |
| Reports | Open or delete price reports. |

### Projects

New projects and revisions get this layout:

```
<Project>\<Revision>\
├── cad-data     KiCad project
├── cam-data     Gerber and drill files
├── production   pick & place, BOM, manufacturing packages
├── documents    your helper files (datasheets, guidelines)
└── .misc        check report and everything else
```

Revisions are numbered `01`, `02`, …. *New revision* copies the latest state. Old projects can be moved to this
layout with *Convert …*. *Clean up project* (right-click) removes generated files to the Recycle Bin.

### Tools

| Tool | Result |
|---|---|
| Manufacturing package | Gerber, drill, pick & place, BOM, schematic PDF and STEP in one folder plus ZIP |
| Generate BOM | `bom\` with LCSC, cost, Mouser and JLCPCB lists (CSV) |
| Generate Gerber files | `cam-data\` in Gerber Standard, Gerber JLCPCB, ODB++ or IPC-2581 |
| Generate pick & place | `production\bestueckung\`, general or JLCPCB format |
| Check project | Traffic light for ERC, DRC, LCSC numbers, prices, stock and cost (HTML report in `.misc`) |
| Check prices & stock | Updates price, stock and status of all parts from LCSC (and Mouser) |
| Set up KiCad | Registers the library, templates and `KICAD_LIBRARY` in KiCad |

Tips:

- Drop a schematic onto the window to use it for *Generate BOM*.
- Fiducials, test points and programming ports never appear in a BOM.
- Parts with status EOL, NRND or *Gesperrt* are reported in red.
- Mouser needs a free API key (*Settings → Prices and stock*).

## Library Desktop

| Page | Use it to |
|---|---|
| Library | See all libraries, the recycle bin and recent stock bookings. |
| Manage parts | Add, edit, duplicate, rename, move and delete parts. Ctrl+S saves. |
| Stock | Book receipts, withdrawals and stocktaking. CSV import and export. |
| Part status | Query and set the status (Mass Production, NRND, EOL, Gesperrt). |
| Check library | Find missing footprints, 3D models, datasheets and duplicates. |

- **New part:** pick a library and a template; an LCSC number fills in manufacturer, MPN and datasheet.
- **2nd / 3rd source:** up to two alternative parts per symbol. The best status of all sources applies.
- **Delete** moves parts to the recycle bin; *Restore* puts them back.

## Settings

| Section | Contents |
|---|---|
| Folders | Library and project folder |
| Appearance | Light / Auto / Dark, scaling, sidebar animation |
| Prices and stock | Critical stock level (red below it), Mouser on/off, Mouser API key |
| Automatic price check | Daily or weekly at a set time |
| Version | Installed and latest version, check at start, *Check for updates* |

**Updates:** when a newer release exists, the program asks once and then shows *Update ready* at the bottom left.
The update keeps library, settings, stock and reports.

## Files and folders

| What | Where |
|---|---|
| Program | `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop` (only for me) or `%ProgramFiles%\KiCadEngineeringDesktop` (all users) |
| Settings, own stock, reports | `%APPDATA%\KiCadEngineeringDesktop` |
| Library | default `Documents\KiCad\LIBRARY` |
| Projects | default `Documents\KiCad\Projekte` |

## For developers

```
kicad-engineering-desktop/
├── build/       build.cmd, build_gnu.sh (Linux cross-build), version.ps1
├── scripts/     PowerShell tools (embedded into the .exe)
├── setup/       installer and build_setup.cmd
├── src-tauri/   Rust part (Tauri 2)
└── ui/          HTML, CSS, JavaScript; i18n.js = English texts; docs/ = images of this README
```

- **Build:** install the Microsoft C++ Build Tools and Rust, then run `build\build.cmd`.
- **Setup:** `setup\build_setup.cmd` creates `setup\KiCadEngineeringDesktop_Setup_<version>_windows-x64.exe`.
  Older setup files are deleted. On Linux use `build/build_gnu.sh`.
- **Version:** stored in `src-tauri\Cargo.toml` and `src-tauri\tauri.conf.json`.
- **Texts:** the UI is written in German; `ui\i18n.js` holds the English translation.
- **Releases:** every version is published as `v<version>` with the setup as download.
