# KiCad Engineering Desktop

Windows app for KiCad: a parts library with prices and stock from LCSC and Mouser, project management with
revisions, and one-click BOM, Gerber, pick & place and manufacturing packages.

![Engineering Desktop with the overview page](ui/docs/window.jpg)

The program has two areas, each with its own color:

- **Engineering Desktop** (blue): work on projects, run tools, look up parts.
- **Library Desktop** (red): maintain the parts library and the own stock.

Switch with the button at the bottom left or **Ctrl+Shift+L**. The installed version is shown below it.

## What's new in 0.4.0

- **PCB Design:** the new page below *Overview* draws schematics and board layouts from a description.
  Nothing in the project changes until you click *Apply to project* (see [PCB Design](#pcb-design)).
- **Model and limit for each task:** *Settings → AI access* has a table with the model and the amount at which the
  program pauses, for parts, schematics, layouts and changes. Claude Haiku 5.5 is the default for all four. The former
  cost limit per part is gone; the program asks whether to continue instead of stopping the job.

## Getting started

1. Download `KiCadEngineeringDesktop_Setup_<version>_windows-x64.exe` from the
   [releases](https://github.com/malutter/kicad-engineering-desktop/releases) and run it.
   *Only for me* needs no admin rights; *For all users* does. The setup starts in German or English, depending on
   the display language of Windows; DE / EN at the top right switches it.
2. On the first start, choose the **library folder** (contains `symbols` and `footprints`) and the
   **project folder**. Both can be changed later under *Settings → Folders*.
3. The program then sets up KiCad by itself: a window registers the library, the templates and `KICAD_LIBRARY` in
   KiCad, shows the progress and closes. If KiCad is open, it waits until KiCad has been closed. *Tools → Set up KiCad*
   does the same at any time. For a new library created in the program, this happens in the background.
4. Run **Tools → Check prices & stock** to fill in prices and stock of all parts.

Requirements: Windows 10/11 and [KiCad](https://www.kicad.org/download/windows/) **9.0 or newer**, in any folder. The
setup checks this before installing and the program checks it at every start. If KiCad is missing or too old, neither
the installation nor the program starts; a window explains why and offers to open the download page. The setup continues
by itself once KiCad is installed. An update is not installed either; the previous version stays.

## Typical workflow

![Typical workflow](ui/docs/workflow.svg)

1. **Library:** add parts in the Library Desktop (with AI or by hand) and book your own stock.
2. **Prices:** *Check prices & stock* updates price, stock and status from LCSC and Mouser.
3. **Design:** create a project or a new revision on the overview, then draw in KiCad or let the AI start with *PCB Design*.
4. **Check:** *Check project* shows a traffic light for ERC, DRC, part numbers, stock and cost.
5. **Manufacture:** *Manufacturing package* writes everything the manufacturer needs into one folder and a ZIP.

## The window

A click on the logo and program name at the top left shows the **About** window: version, copyright,
license (MIT) and links to the source code and the release notes. Logo and name form one big button that
highlights as soon as the mouse is anywhere over it.

| # | Element | What it does |
|---|---|---|
| 1 | Pages | The pages of the current area (Ctrl+1 … Ctrl+7) |
| 2 | Update ready | Shown when a newer version is available and the update question was cancelled or the version was found under *Settings → Version* and the settings were left without installing. Stays until the update is installed. Click to update. |
| 3 | Area switch | Engineering Desktop ↔ Library Desktop (Ctrl+Shift+L) |
| 4 | Light / Auto / Dark | *Auto* follows the Windows setting |
| 5 | Back / Forward | Undo or redo the last step (also mouse side buttons, Alt+←/→, Ctrl+Z/Y) |
| 6 | Search | Parts, projects, tools and reports (Ctrl+F) |
| 7 | Refresh | Reload the current page (F5) |
| 8 | Language | DE / EN; follows Windows on the first start |
| 9 | Content | The selected page |

**Back / Forward** covers page changes, folder changes in the project explorer, part changes and stock bookings.

The status bar at the bottom shows the last message, for example how many parts were loaded.

## Appearance

All of this is under *Settings → Appearance*:

- **Colors:** Light, Automatic (follows Windows) or Dark. The same three buttons sit at the bottom left.
- **Scaling:** 75 – 150 % in 5 % steps, 100 % is marked on the slider. Also works like in a browser:
  Ctrl + / Ctrl − / Ctrl 0 or Ctrl + mouse wheel.
- **Animation:** the sidebar background can show a slowly moving picture. It is **off** after the installation.
- **Blur:** how strongly the animation behind the sidebar is blurred, 0 % (sharp) to 100 % (strong).
  The default (80 %) is marked on the slider; *Reset* goes back to it. The sidebar changes while dragging.

![The four sidebar animations](ui/docs/animations.jpg)

| Animation | Shows |
|---|---|
| Circuit board | Parts and traces of a circuit board, a current pulse runs along the connections |
| Oscilloscope | A measuring grid with several slowly running channels |
| Network | Drifting nodes; nearby nodes are connected and signals run along the edges |
| Data rain | Slowly falling columns of hex characters |
| Off | No animation (default) |

The animation is blurred evenly across the whole sidebar (strength set with *Blur*) and takes the color of the current area (blue or
red). When the area or the animation is changed, it fades over smoothly. If Windows has turned
animation effects off (*Settings → Accessibility → Visual effects*), only a still picture is shown and the settings of the
program show a note. A Remote Desktop connection can also turn the effects off. If the animation stops, for example after the
screen was locked, the program starts it again within a few seconds.

## Engineering Desktop

| Page | Use it to |
|---|---|
| Overview | See key figures, start KiCad and browse projects (tree and file list). Right-click a project for all tools. |
| PCB Design | Draw schematic and layout with AI (see [PCB Design](#pcb-design)). |
| Tools | Run a tool (list below). The log is shown on the right and opens at the last line. |
| Parts | Search all parts with price, stock and status. Space opens the details, right-click → *Query prices and stock* updates the selected part, *Collapse all parts* closes all opened 2nd / 3rd sources. |
| Reports | Open or delete price reports. The column *Price break* shows the quantity a report was created with. *Open* works once a report is selected; *Show in Explorer* opens the reports folder or highlights the selected report. |

### Part details and stock history

*Data* shows status, value, package, footprint, description and dates. Below the line are the fields listed under
*Other fields* in *Manage parts*. Empty fields are left out.

The *Stock* section lists the main source, the 2nd / 3rd source and the own stock. It controls the graph below:

| Action | Graph shows |
|---|---|
| Nothing selected (default) | Total stock of all sources, LCSC + Mouser |
| Click a source or *Own stock* | Only this history; click again for the total stock |
| Ctrl+click | Several histories together, each in its own color |
| Shift+click | All sources from the last clicked one up to this one |
| Check mark in front of LCSC / Mouser | Whether this supplier is counted for its source |
| Check mark in front of *Own stock* | Own stock in addition to the current graph |

The graph shows one value per day, always the latest one of that day. Values from a single day only appear as a point in
the middle. If there is no price report from today, the last point shows the current values of the part under today's date.
The history comes from the price reports; for the own stock also from the bookings in the Library Desktop.
Own stock that was never entered counts as 0. Today's point shows the current own stock.

Reports are matched by LCSC number, so they also count if the part had another name or was in another library at that
time. Without an LCSC number, only the Mouser values are used, matched by Mouser number or MPN. Such parts carry the label
*not at LCSC* in the details. If a part has no price and
stock in the library yet, the tables and details show the latest values from the reports in italics, with the date of the
report. Prices are only taken from reports with the same price break. These values are not written to the library; *Check
prices & stock* does that. The program reads the latest 60 full and 100 partial reports.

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

- New projects use the template `templates\Standard` of the library and the drawing sheet
  `drawing_sheets\Standard_Frame.kicad_wks` for schematic and board. If the sheet is missing in the library, the program
  adds it; an existing one is not changed. If the template names a different sheet, that one is used.
- Revisions are numbered `01`, `02`, …. *New revision* copies the latest state.
- Older projects can be moved to this layout with *Convert …*.
- *Clean up project* (right-click) moves generated files to the Recycle Bin.

### PCB Design

Describe a circuit and the program draws it as a KiCad project: first the schematic, then the board. The AI chooses
parts, connections and the position of important parts. The program draws the files itself and checks them with KiCad.
Open the page in the sidebar, or select a project on the overview and click the AI icon to the right of *Open project in KiCad*.

**Schematic**

1. Describe what you need, for example "power supply from 12 V to 3.3 V at 2 A, green LED at the output". *Parts* sets
   where the AI looks: library first, library only or KiCad only. You can add your own files. The AI asks if something
   important is missing.
2. Check the proposal: every part with value, footprint and purpose. Change it by text. If a part is missing, *Create
   with AI …* adds it to the library; the program then uses it.
3. *Draw schematic* shows the preview with the result of the electrical rules check (ERC).
4. *Apply to project* writes the files. The previous state is backed up first. KiCad has to be closed.

| Topic | Details |
|---|---|
| Pages | Choose, add, rename and delete pages above the preview. New pages are subsheets; the first page cannot be deleted. |
| Changes by text | Apply to the page shown. Other pages change only if your text names them or something on them. Click parts in the drawing to restrict the change to them. |
| History | The last 40 steps are kept, as are *Before the AI* and the state in the project. *Back to this* returns to any of them. Changed parts are marked in the preview. |
| Checks | Decoupling capacitors and the calculations of the AI, such as output voltage or LED current. The program recalculates them; the assumptions come from the AI. |
| Pages drawn by hand | The AI changes only values and footprints there. New parts go on a separate page. |
| Changes made in KiCad | Read in when the project is opened again and kept as a step in the history |

**Layout**

1. Set size, layers (2, 4, 6, 8 or 10) and design rules: JLCPCB, PCBWay, AISLER, from the project or your own values.
   The manufacturer values include some margin over the minimum values and link to their source.
2. *Propose placement* arranges the parts. Drag a part to fix it, rotate it, or rearrange the others around it.
3. *Route tracks* starts the built-in autorouter. Track widths follow the currents. *Route supply only* and *Place only*
   leave the rest to you. Ground and supply areas are filled. The program shows open connections and the result of the
   design rules check (DRC).
4. *Apply to project* writes the board.

Check every result before you order boards: values against the datasheets, and placement and routing in KiCad. The
autorouter suits simple to medium boards. It does not handle differential pairs, controlled impedance or length matching.
There is no simulation.

### Tools

| Tool | Result |
|---|---|
| Manufacturing package | Gerber, drill, pick & place, BOM, schematic PDF and STEP in one folder plus ZIP |
| Generate BOM | `bom\` with LCSC, cost, Mouser and JLCPCB lists (CSV). The cost list names the supplier, its stock and your own stock for each line; parts without a price are listed below the total. |
| Generate Gerber files | `cam-data\` in Gerber Standard, Gerber JLCPCB, ODB++ or IPC-2581 |
| Generate pick & place | `production\bestueckung\`, general or JLCPCB format |
| Check project | Traffic light for ERC, DRC, LCSC numbers, prices, stock and cost (HTML report in `.misc`). Parts without an LCSC number, price or supplier stock show yellow. |
| Check prices & stock | Updates price, stock and status from LCSC (and Mouser) for all parts, part groups or single parts. With Mouser switched on, this includes parts without an LCSC number that have an MPN. |
| Set up KiCad | Registers the library, templates and `KICAD_LIBRARY` in KiCad. In the page settings of the schematic editor, it ticks the box that copies *Company* to other sheets; KiCad copies the entry to the existing sheets when you click OK there. Other KiCad settings stay as they are. Runs by itself at the start if the library is not registered yet, and after a new library was created in the program. If KiCad is open, it waits until KiCad has been closed. |

Tips:

- Drop a schematic onto the window to use it for *Generate BOM*.
- Fiducials, test points and programming ports never appear in a BOM.
- Parts with status EOL, NRND or *Gesperrt* (locked) are reported in red.
- If the library is empty, queries and checks of parts show a notice instead, and no price report is created.
- Mouser needs a free API key (*Settings → Prices and stock*). Mouser allows
  [30 calls per minute and 1,000 per day](https://www.mouser.com/en/api-search/). One call covers up to 10 parts; the
  program pauses for 60 seconds when the limit per minute is about to be reached. Parts are searched by MPN, then by the Mouser
  number entered in the symbol.
- Status: the most critical value from LCSC and Mouser applies. If one of them sends no status, its last known value stays.
- *Write changes to the library* is on by default. Without it, only the report is created.
- With *Open the report in the browser*, the report opens by itself. *Open report* in the result window then brings this
  tab to the front. If the tab has been closed, the report opens again.
- A query of part groups or single parts creates a *partial report*. It adds to the stock history but does not
  count as a check of the whole library.
- A new price break (*Settings → Prices and stock*) applies to the whole library: after a confirmation all parts are
  updated right away. *Cancel* on the *Tools* page is greyed out during this update. If the confirmation is cancelled or
  the update fails, the previous price break stays.

## Library Desktop

![Library Desktop in the dark theme](ui/docs/library.jpg)

| Page | Use it to |
|---|---|
| Library | See all libraries with their parts, footprints, 3D models, datasheets and the number of NRND, EOL and locked parts, the recycle bin and recent stock bookings. Drag the lower edge of the list to see more libraries. Right-click a library for all functions. |
| Manage parts | Add, edit, duplicate, rename, move and delete parts. Ctrl+S saves. The table has the same columns as *Parts* in the Engineering Desktop; width, order and hidden columns apply to both. Only *Created* and *Last changed* are shown or hidden separately. Right-click → *Collapse all parts* closes all opened 2nd / 3rd sources. |
| Stock | Book receipts, withdrawals and stocktaking. CSV import and export. |
| Part status | Query and set the status (Mass Production, NRND, EOL, Gesperrt). *Cancel query* stops a running query; results already received are kept. |
| Check library | Find missing footprints, 3D models, datasheets and reference prefixes, and duplicates. |

- **New part:** pick a library and a template; an LCSC number fills in manufacturer, MPN and datasheet.
- **Create part with AI:** creates a part from an LCSC number, MPN or description (see [below](#create-part-with-ai)).
- **Check part:** compares a part with online data (see [below](#check-a-part-with-ai)).
- **Change with AI:** changes the symbol and footprint of an existing part (see [below](#change-an-existing-part-with-ai)).
- **Right-click → Add alternative with AI:** searches for an equivalent part right away and lists the results. The selected
  one is entered as 2nd source, or as 3rd source if there already is a 2nd. The entry is greyed out if both are in use.
- **Right-click → Edit symbol in KiCad / Edit footprint in KiCad** starts KiCad if necessary and opens the part in the
  matching editor. This can take up to half a minute while KiCad loads its libraries. KiCad finds a part created while it
  was open only after a restart. Press F5 in the program after saving in KiCad.
- **Query LCSC / Mouser:** the query buttons are greyed out while *Check prices & stock* is running in the
  Engineering Desktop.
- **2nd / 3rd source:** up to two alternative parts per symbol. Each source gets the most critical status from LCSC and Mouser; the part
  takes the status of its best source.
- **Double-click** a part under *Part status* or *Check library* to open it in *Manage parts*.
- **Right-click → Show in Engineering Desktop** opens the part in the parts table of the Engineering Desktop.
- **Delete** moves parts to the recycle bin; *Restore* puts them back.
- **Right-click a library → Delete library** moves the symbol library and, if selected, its footprints, 3D models and
  datasheets to the Windows Recycle Bin. Run *Tools → Set up KiCad* afterwards so that KiCad no longer looks for it.
- **Libraries missing in KiCad:** a notice on every page lists libraries that are not registered in KiCad. Their parts are
  not available there until you click *Register now* and restart KiCad.
- **Price fields:** *Price LCSC (EUR, 100 pcs)* and *Price Mouser (EUR, 100 pcs)*, with the number of the source for
  further sources, for example *Price LCSC 2 (EUR, 100 pcs)*. The quantity is the price break from the settings.
- **Position of the texts:** visible fields are excluded from KiCad's automatic field placement, so a symbol looks the same
  in KiCad and in the preview. Parts that are already placed keep their look.
- **Source of the status:** the symbol only stores the status itself. Whether it was queried or set by hand is kept in the
  program data on this PC. On the first start, the program moves these values out of existing symbols and backs up the
  symbol files first.

#### Datasheets of several sources

| Item | Rule |
|---|---|
| Folder | `datasheets\<library>\<symbol>` in the library, with one file per source: `1_…`, `2_…`, `3_…`. The files are copies; the originals stay in `datasheets\<library>`. A `%` in the symbol name becomes `pct`. |
| Fields | *Datasheet* contains the folder and is the only field with a path. The program keeps the original file of each source in `datasheets\sources.json`. |
| Missing datasheets | Loaded from LCSC in the background. If there is no PDF, the folder contains a link to the web page. |
| Changes | The folder follows when a source is added, changed or removed or the part is renamed. Without a 2nd and 3rd source, *Datasheet* contains the file again. |
| Schematics | Parts that are already placed keep their fields. *Tools → Update Symbols from Library* in KiCad updates the datasheet. *Datasheet 1* to *Datasheet 3* only disappear if the option to remove fields that are not in the library symbol is on. The new field order appears only on newly placed parts. |
| Links | *Datasheet URL*, *Datasheet URL 2* and *Datasheet URL 3* contain the web links to the datasheets of the sources |

### Created and Last changed

Every symbol has the fields *Created* and *Modified* with date and time. They are hidden on the schematic sheet and appear in
the symbol properties, in the Symbol Editor and in the Schematic Editor.

| Topic | Details |
|---|---|
| Columns | *Created* and *Last changed*: visible under *Manage parts*, hidden at first under *Parts* in the Engineering Desktop. Right-click a column header to show them. The details list both under *Data*. |
| What counts | Changes to fields, status, drawing and pins, in the program or in KiCad. New prices and stock do not count. |
| Existing parts | On the first start, the times come from the Git history if the library folder is a Git clone, otherwise from the date of the symbol file. |
| Copies | A duplicated part starts with the current time. A renamed or moved part keeps *Created*. |
| Schematics | Parts that are already placed get the fields with *Tools → Update Symbols from Library* in KiCad. |

### Create part with AI

This needs an API key for the selected model, except for models that run on your own PC. Select the model for each task under *Settings → AI access* and enter the key there with *API key …*:

| Model | API key | Cost |
|---|---|---|
| Claude Haiku, Sonnet, Opus | [Claude Console](https://platform.claude.com/settings/keys) | Needs usage credit |
| Nemotron 3.5 Super VL | [NVIDIA](https://build.nvidia.com/nvidia/nemotron-3.5-super-vl-120b-a12b), developer account with a verified phone number | Free, often busy, not always accurate with datasheets |
| Qwen4 35B | [NVIDIA](https://build.nvidia.com/qwen/qwen4-35b-a3b), same key as for Nemotron | Not free at NVIDIA; the account needs access to this model. The program does not count the cost. |
| Muse Glimmer 1.5 | [OpenRouter](https://openrouter.ai/settings/keys) | Needs [credits](https://openrouter.ai/settings/credits). OpenRouter forwards requests to one of several providers; the program uses the highest of their prices for its estimate, $0.30 / $1.20 per million input / output tokens (December 2026). |
| Gemma 4 12B or 31B, Ministral 3 14B, Qwen3-VL 8B, Qwen4 35B, Muse Glimmer 1.5 (Ollama, local) | None, runs on your own PC | Free, no limits |
| Mistral 5 Flash | [Mistral Console](https://console.mistral.ai/api-keys) | Needs [credits](https://admin.mistral.ai/organization/billing) |
| Gemini Helium, Gemini 4 Hydrogen | [Google AI Studio](https://aistudio.google.com/apikey) | Free with a few requests per minute and day, or paid with billing active in the Google project |

For free use of Gemini, tick *free access* in the settings. Google may then use the data sent to improve its products.

Claude and Gemini can search the web. With Gemini, this needs active billing in the Google project: 5,000 searches per
month are free, after that 1,000 searches cost $14. The program does not count this cost. If Google rejects the web
search, the program continues without it.

#### Free use

*Settings → AI access → Compare free models …* shows this overview and selects a model. Every user enters their own key.

| Option | Limits | Notes |
|---|---|---|
| Gemma 4 on your own PC with [Ollama](https://ollama.com/download) | None | No account and no key. Install Ollama and run `ollama pull gemma4:12b` (about 8 GB, graphics card with 12 GB of memory recommended) or `ollama pull gemma4:31b` (about 20 GB, 24 GB recommended). Datasheets and input stay on the PC. |
| [Ministral 3 14B](https://ollama.com/library/ministral-3:14b) or [Qwen3-VL 8B](https://ollama.com/library/qwen3-vl:8b) on your own PC with Ollama | None | As above, with `ollama pull ministral-3:14b` (about 9 GB, graphics card with 16 GB of memory recommended) or `ollama pull qwen3-vl:8b` (about 6 GB, 12 GB recommended). |
| [Qwen4 35B](https://ollama.com/library/qwen4:35b-a3b) on your own PC with Ollama | None | As above, with `ollama pull qwen4:35b-a3b` (about 37 GB, graphics card with 24 GB of memory recommended). Needs Ollama 0.40.21 or newer. About 21 GB are in memory while the model runs. |
| [Muse Glimmer 1.5](https://ollama.com/library/muse-glimmer-1.5:30b) on your own PC with Ollama | None | As above, with `ollama pull muse-glimmer-1.5:30b` (about 19 GB, graphics card with 24 GB of memory recommended). Needs Ollama 0.40.25 or newer. With this version, some users report errors with images and crashes on cards with 16 GB. |
| Gemini through [Google AI Studio](https://aistudio.google.com/apikey) | A few requests per minute and day | According to the [terms of Google](https://ai.google.dev/gemini-api/terms), programs for users in the EEA, Switzerland and the UK may only use paid access. Whether this also applies with your own key is unclear. |
| Nemotron at [NVIDIA](https://build.nvidia.com/) | For testing only, often busy | Since December 2026, NVIDIA has rejected many requests with images. The AI then only gets the text of the datasheet, without drawings. |

If Ollama does not respond, the program starts its server in the background, without a window and without a tray
icon. The program does not close Ollama, so other programs can keep using it. The model only uses graphics memory and
RAM while a job or a connection check is running. The program unloads it afterwards, and also while it waits for your
answer to a question. Loading the model again takes a moment.

If this PC has too little memory or no suitable graphics card for the selected Ollama model, a warning appears in the
settings, in the comparison of the free models and in the windows for creating parts. It names the detected hardware and
the recommended graphics memory. Virtual displays, such as the one of a Remote Desktop session, are not counted. Red means that the model will probably not run, yellow that it will be slow. The model
can still be used.

Free models read datasheets less reliably than the large paid ones. Always compare pinout and footprint with the datasheet
before saving.

#### Create a part

1. Click *Create part with AI …* on the *Library* page or *Create with AI* under *Manage parts*.
2. Enter an LCSC number, MPN, link or description and choose *New part*, *2nd source* or *3rd source*. For a new
   part you can also choose the library. For a further source, leave the first field empty, click the existing part and
   then *Find alternatives*, or double-click the part: the AI looks for alternatives with matching values, package and
   pinout. A 3rd source needs a 2nd source first.
   Under *Your own files* you can add documents for the AI, also by drag and drop.
3. Confirm the part that was found. If the input is not unique, the window lists the parts that match with
   manufacturer, package, stock and price. Parts already in the library are marked and cannot be selected. A part with
   the same MPN from another manufacturer can be selected; the window shows the existing one.
4. The window shows each step, the time and the cost so far. If no library fits, the program asks which one to use or
   what to call a new one. It also asks before the AI draws anything and when the job reaches the amount set under *Pause at*. In that window you
   can choose the model for this part.
5. Check the preview, above all the uncertain values. The product pages and the datasheet open from the top right.
6. To change the symbol or footprint, describe the change in the text field and click *Confirm change*. All versions stay
   in a list below the field. Click one to see it in the preview; the next change starts from it. Each change costs a
   request to the AI.
7. Click *Save* to store the selected version, *Save as draft* to finish the part later, or *Discard*.

| Item | Rule |
|---|---|
| Finding the part | An LCSC number or a complete MPN is looked up directly at LCSC without AI. For everything else, the AI searches the parts catalog of JLCPCB. Every suggestion is checked at LCSC before it is shown. |
| Parts not at LCSC | The AI searches the web for manufacturer, MPN, package, description and datasheet and shows the source of each detail. You can correct them and enter a C number for the assembly service. Models without web search (all except Claude and Gemini with active billing) ask you for MPN, manufacturer and datasheet instead. *Find alternatives* only suggests parts from LCSC. |
| Symbol | Copied from a part of the same kind in the library, also from another package size. With three or more pins, the pinout is checked against the datasheet. If there is no such part, the full process with the AI runs. |
| Pin arrangement | Supply, enable, decoupling, bootstrap and crystal pins go to the top left and right, reset inputs to the left, pins that very likely get a resistor to ground to the bottom left, ground and exposed pad to the bottom. The program enforces the sides of reset inputs and the exposed pad. For everything else, the AI gets the pin order and groups of up to three ICs from the library, those in the selected library first, and then the groups of the part category. |
| Transistors, diodes, LEDs | If the library has no matching symbol, the program uses a built-in template and enters the pin numbers from the datasheet. Several pins of one connection, such as the source pins of a DFN-8, lie on top of each other. Parts without a template, such as IGBTs or dual MOSFETs, use a KiCad symbol. |
| Reference prefix | Set by the program from the part category: `R` resistors and shunts, `C` capacitors, `F` fuses, `FB` ferrite beads, `D` diodes and LEDs, `Q` transistors, `Y` crystals and resonators, `X` oscillators, `SW` switches, `BT` batteries, `J` connectors, `U` ICs. Inductors, relays, transformers and similar parts also have a fixed prefix. In your own IC libraries, the prefix already used there applies. The AI only chooses it for unknown kinds of parts. |
| Frame of a new IC symbol | Reference and value are inside the frame in black, 1.778 mm high (pin names 1.27 mm), with a distance to the pin names. The program chooses the smallest frame in which no texts touch. Symbols copied from the library or KiCad keep their look. |
| Pads of a drawn footprint | The AI gets the position of pad 1, the counting direction and the origin of up to three footprints from the library. Dimensions and pad numbers always come from the datasheet. |
| Your own files | Up to 8 files: PDF (up to 50 MB), PNG or JPG (up to 3.7 MB), TXT, MD or CSV (up to 1 MB). Short files go to the AI completely. From longer ones it gets the first and the most relevant pages and reads others when needed. If a file contradicts the datasheet, the datasheet applies and the preview mentions it. The files are not added to the library; a draft keeps copies until it is saved or deleted. |
| Fields and names | The program fills in what LCSC and Mouser provide. The AI adds missing values from the datasheet. |
| Footprint | Searched in this order: own library, installed KiCad, KiCad libraries online, EasyEDA/LCSC, drawn by the AI from the datasheet. For packages with an exposed pad, footprints with the pad size from the datasheet come first. If the AI rejects a part because of its footprint although the program found candidates, it has to check them once more. |
| EasyEDA/LCSC | The program asks for every part. The footprint is converted, compared with the datasheet by the AI and marked in the preview. Source and links ([lceda.cn](https://lceda.cn/), [easyeda.com](https://easyeda.com)) are stored in the footprint. The license note of EasyEDA expressly permits use only within EasyEDA and does not mention KiCad. There is no 3D model from this source. |
| Rules for the AI | MD files in [ai/](https://github.com/malutter/kicad-engineering-desktop/tree/main/ai). The AI only gets the files it needs. |
| Price and stock | Entered from LCSC and Mouser when the part is created, for the price break from *Settings → Prices and stock*. LCSC prices are in euros. If neither supplier carries the part, both stay empty. |
| Checks | Pins against pads, pinout against the datasheet, and whether KiCad can read symbol and footprint. If a check fails, the log shows the reason and the AI corrects its data. The job stops after 3 failed checks with a model on your own PC and after 8 with the others. |
| Saving | Changes the local library. It is only uploaded to GitHub when you click *Upload …* (see [Library on GitHub](#library-on-github)). The symbol file is backed up first; the last 20 backups are kept. |
| Undo | *Back* removes the symbol or the added fields again. New footprint, 3D model and datasheet files stay. |
| Drafts | Kept in the program data with all versions, outside the library. *Drafts* on the *Library* page and under *Manage parts* opens or deletes them; opening costs nothing. *Save* puts the part into the library and removes the draft. |
| New library | Registered in KiCad automatically, as soon as KiCad is closed |
| Model | Claude Haiku 5.5 is the default. *Settings → AI access* has one model for creating parts and one for changes by text. With Haiku and the models from other providers, check the pinout and footprint of ICs carefully in the preview. A model chosen before drawing applies to that part only. |
| Changing the draft | The program checks the changed symbol and footprint, the AI also looks at the image. If the change is not possible, the previous draft stays. Files in the library are not overwritten; a changed copy of an existing footprint gets a new name. |
| Cost | Paid to the provider of the selected model. Free access counts as $0. When a job reaches the amount under *Pause at* in *Settings → AI access* ($0.50 by default), the program stops and asks whether to continue. It also asks before the start if the estimate is above this amount. |
| Data sent to the provider of the model | Your input, the relevant MD files, pages of the datasheet, your own files, data from LCSC and Mouser, and similar parts of the library |

After an error or *Cancel* nothing is saved. The provider still charges for the tokens used up to that point.

#### Change an existing part with AI

Click *Change with AI* under *Manage parts*, or right-click a part and choose *Change symbol and footprint with AI …*. The
window is the same preview as for a new part. Opening it costs nothing; each change is a request to the AI.

| Item | Rule |
|---|---|
| Name | The symbol keeps its name because projects refer to it. |
| Footprint | Changed in place if only this part uses it. If other parts use it or it belongs to another library, the change is saved as a copy under a new name. |
| Saving | The symbol file and a footprint changed in place are backed up first. If the part was changed elsewhere in the meantime, nothing is written. |
| Undo | *Back* and *Forward* switch between the old and the new state. A footprint copy stays. |
| Projects | Projects that already use the part keep their version until you update symbols and footprints from the library in KiCad. |
| Derived symbols | Symbols derived from another symbol cannot be changed here. |

#### Check a part with AI

Select a part under *Manage parts* and click *Check part*, or right-click it and choose *Check part with AI …*. The part
needs an MPN, LCSC number or Mouser number.

| Item | Rule |
|---|---|
| Sources | Datasheet, LCSC, Mouser and a web search by the AI (Claude, or Gemini with active billing) |
| Result | Differences first, with the stored value, the value found and its source. Below them are the fields that could not be verified and the ones that match. |
| Applying values | Nothing changes by itself. Select differences and click *Take over selected values*. Pinout, footprint, datasheet, order numbers and status are only reported. |
| Not checked | Price and stock; use *Check prices & stock* for these |
| Cost | Each check is a request to the AI and counts toward the amount under *Pause at* in *Settings → AI access*. |

### Library on GitHub

Under *Settings → Library on GitHub* you can load a library from a GitHub repository and upload your own. The GitHub
account is at the top, *Load from GitHub* and *Upload to GitHub* are below it.

#### Load a library

Paste the link to the repository under *Load from GitHub* and click *Load library …*. A public repository needs no sign-in. Then choose:

| Option | Result |
|---|---|
| Merge | The library from GitHub is loaded, and parts and files that exist only on this PC are added to it. If a part or file exists on both sides, the version from GitHub is used. |
| Replace | The local library is deleted and the library from GitHub takes its place. Prices and stock of parts that are also in the new library are kept. A second window asks for confirmation first. |

In both cases the previous library goes to the Windows Recycle Bin. Own stock and projects do not change. The download is
checked first; if something is wrong with it, the local library stays as it is.

Prices and stock are not stored on GitHub. Parts that already exist on this PC keep their values, also if they were renamed or
moved. The program recognizes them by LCSC or Mouser number, otherwise by MPN and manufacturer. For new parts, run
*Check prices & stock* afterwards.

#### Repositories with a different structure

A repository with symbol libraries directly in `symbols`, as in
[kicad-component-library](https://github.com/malutter/kicad-component-library), is loaded as it is. In every other
repository the program searches all folders and sorts what it finds into the structure of the local library:

| Content | How it is recognized |
|---|---|
| Symbols and footprints | `.kicad_sym` and `.kicad_mod` files in any folder, also the folder format of KiCad 10 (`.kicad_symdir`). Library names come from `sym-lib-table` and `fp-lib-table`, otherwise from the file or folder. |
| Other formats | Old KiCad libraries (`.lib`, `.mod`), Eagle (`.lbr`) and Altium (`.SchLib`, `.PcbLib`) are converted with the installed KiCad. |
| Database libraries | `.kicad_dbl` with an SQLite file in the repository: every entry becomes a part with its symbol, footprint and fields. |
| 3D models and datasheets | From matching folders, or if a footprint or symbol refers to them. |
| Links | Footprint, datasheet and 3D model of each part are pointed to the new location. A symbol without a footprint gets the one with the same name, if there is exactly one. |
| Fields | MPN, manufacturer, LCSC and Mouser number are also recognized under other names, such as *Manufacturer Part Number*. |

If a library exists in several versions, the newest format is used. Cache and rescue files of projects are skipped. After
loading, a window shows what was assigned and what could not be loaded. A repository without symbols can only be merged.
3D models and datasheets that the repository does not contain are still missing afterwards; *Check library* lists them.

#### Compare with GitHub

After signing in and choosing the repository under *Upload to GitHub*, click *Show differences …*. The window lists:

| Entry | Meaning |
|---|---|
| New | The part exists only on this PC. |
| Missing | The part exists only on GitHub. |
| Modified | Every changed field with its value on GitHub and on this PC, a changed drawing or pins, changed footprints, 3D models and datasheets of the part, and the old name if the part was renamed or moved. |
| Status changed | Parts with a different status. |
| Other files | Files that belong to no part or to more than three parts. |

Prices and stock are not compared. *Upload …* in the window continues with the upload.

#### Upload the library

1. Click *Sign in to GitHub …*. The browser sign-in needs [Git for Windows](https://git-scm.com/download/win) and uses its
   account if it is already signed in. You can also use an access token; it is stored encrypted on this PC.
2. Choose the repository under *Upload to GitHub* and click *Upload …*. *New repository …* creates one in your account: enter a
   name and choose private or public. The program suggests a description with the number and kinds of parts, which you can
   change. An access token needs *Administration: Read and write* for this.
3. The program lists new, changed and deleted files and warns if GitHub has a version that this PC has not loaded yet.
   Confirm the list to upload the changes as one commit.

The upload works like `git push`, without needing Git. GitHub accepts files of up to 100 MB; the program lists larger files,
leaves them out and uploads the rest.

Symbols, footprints, 3D models, datasheets, templates and drawing sheets are uploaded, as well as `README.md` and
`LICENSE`. Prices and stock stay on this PC. If the library folder is itself a Git clone, the program does not touch its
`.git` folder. The clone does not get the uploaded commits by itself.

## Settings

| Section | Contents |
|---|---|
| Folders | Library and project folder |
| Appearance | Colors, scaling, sidebar animation (see [Appearance](#appearance)) |
| Prices and stock | Price break (quantity the prices apply to; a change updates all parts), critical stock level (red below it), both 100 after a new installation; Mouser on/off, Mouser API key |
| Check prices automatically | Daily or weekly at a set time. If the program was closed at that time, it asks at the next start. With *Start automatically in the background*, it starts without asking, stays on the current page and shows only short messages. If KiCad is open, the prices are entered anyway; reload the libraries in KiCad afterwards. Parts cannot be saved while a check is running. |
| AI access | Table with model, usual cost and *Pause at* for parts, schematics, layouts and changes by text; overview of the API keys of all providers including Mouser (stored encrypted on this PC, only the last four characters are shown), setup guide for the models from other providers, comparison of the free models, connection check with waiting time (up to 2 minutes, with Ollama up to 5 minutes, can be cancelled), usage and estimated cost of this program, cost history of up to 500 requests, last error, link to billing. An API key cannot query the remaining credit; the billing page shows it. |
| Library on GitHub | Load a library from a link, sign in to GitHub, compare with GitHub, upload the local library, create a repository for it (see [Library on GitHub](#library-on-github)) |
| Version | Installed and latest version, check at start, *Check for updates* |

## Updates

1. When a newer release exists on GitHub, the program asks **once per version** whether to install it.
2. *Cancel* keeps the current version; the **Update ready** button then appears at the bottom left on every
   start until the new version is installed. A newer version found with *Settings → Version → Check for updates*
   can be installed there with *Install update …*; if not, the button appears as soon as the settings are left,
   without asking again at the next start. Once shown, it also stays visible in the settings.
3. After confirming, one window in front of all others shows the whole update. It looks like the setup, with DE / EN at
   the top right: first the download with its progress, then the installation. The program closes when this window
   appears and starts again by itself. If the download fails, the previous version starts again.

The update keeps library, settings, own stock, reports, and the position and size of the window.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| Ctrl+1 … Ctrl+7 | Open page 1 … 7 of the current area |
| Ctrl+Shift+L | Switch between Engineering and Library Desktop |
| Ctrl+F | Search |
| F5 | Refresh the current page |
| Alt+← / Alt+→, Ctrl+Z / Ctrl+Y, mouse side buttons | Back / Forward |
| Ctrl + / Ctrl − / Ctrl 0, Ctrl + mouse wheel | Scale the window / reset to 100 % |
| Space | Part details (page *Parts*) |
| Ctrl+S | Save the part (page *Manage parts*) |

## Files and folders

| What | Where |
|---|---|
| Program | `%LOCALAPPDATA%\Programs\KiCadEngineeringDesktop` (only for me) or `%ProgramFiles%\KiCadEngineeringDesktop` (all users) |
| Settings, own stock, reports, backups, AI drafts, history of PCB Design, source of the part status | `%APPDATA%\KiCadEngineeringDesktop` |
| Library | default `Documents\KiCad\LIBRARY` |
| Projects | default `Documents\KiCad\Projekte` |

## For developers

```
kicad-engineering-desktop/
├── ai/          MD files for creating parts with AI (embedded into the .exe)
├── build/       build.cmd, build_gnu.sh (Linux cross-build), version.ps1
├── scripts/     PowerShell tools (embedded into the .exe)
├── setup/       installer and build_setup.cmd
├── src-tauri/   Rust part (Tauri 2)
└── ui/          HTML, CSS, JavaScript; i18n.js = English texts; docs/ = pictures of this README
```

- **Build:** install the Microsoft C++ Build Tools and Rust, then run `build\build.cmd`.
- **Setup:** `setup\build_setup.cmd` creates `setup\KiCadEngineeringDesktop_Setup_<version>_windows-x64.exe`.
  Older setup files are deleted. On Linux use `build/build_gnu.sh`.
- **Version:** stored in `src-tauri\Cargo.toml` and `src-tauri\tauri.conf.json`.
- **Texts:** the UI is written in German; `ui\i18n.js` and `ui\i18n_lib.js` hold the English translation.
- **Releases:** every version is published as `v<version>` with the setup as download.
