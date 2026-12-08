# KiCad Engineering Desktop

Windows desktop app for KiCad: part library with LCSC/Mouser prices and lifecycle status, project revisions, and one-click BOM, Gerber and production data.

Windows-Desktop-Programm für KiCad 10 (Rust + Tauri 2, Oberfläche in reinem HTML/CSS/JavaScript, Werkzeuge als PowerShell-Skripte über `kicad-cli`). Bis Version 2.1.7 lag es in `LIBRARY\.misc\app-tauri` des Bibliotheks-Repositorys `malutter/kicad10-library`.

## Aufbau

```
KiCad Engineering Desktop.exe   (Ergebnis des Baus, nicht im Repository)
build/       build.cmd (baut mit cargo), version.ps1 (zählt die Version hoch), versionen/ (frühere .exe)
scripts/     PowerShell-Werkzeuge (zusätzlich in die .exe eingebettet)
src-tauri/   Cargo.toml, tauri.conf.json, build-hash.txt, icons/, src/*.rs
ui/          index.html, *.js, style.css
```

## Bauen

1. Einmalig: Microsoft C++ Build Tools („Desktopentwicklung mit C++“) und Rust (https://rustup.rs) installieren.
2. `build\build.cmd` ausführen oder im Programm *Einstellungen → Version → Neu bauen*.
3. Die .exe entsteht im Repository-Ordner; liegt `scripts\` daneben, nutzt das Programm diese Skripte direkt.

## Daten im Programmordner (`%APPDATA%\KiCadEngineeringDesktop`)

| Datei | Inhalt |
|---|---|
| `settings.txt` | Einstellungen (Schlüssel=Wert), Mouser-Key DPAPI-verschlüsselt |
| `lager.json` | **Eigenes Lager**: LCSC-Nummer → Stück |

Das eigene Lager liegt seit dieser Version im Programmordner und nicht mehr in der Bibliothek:

- Das Programm ermittelt den Pfad (`lager_path`) und legt `lager.json` an, falls sie fehlt.
- Gibt es noch die frühere Datei `<Bibliothek>\.misc\lager.json`, wird ihr Inhalt beim Anlegen einmalig übernommen. Die alte Datei bleibt unverändert liegen und wird danach nicht mehr gelesen.
- Gepflegt wird der Bestand wie bisher über Rechtsklick → *Eigenen Bestand eintragen …* oder in den Bauteildetails.
- *BOM exportieren* ruft `BOM_exportieren.ps1 -MitEigenemLager` auf; das Skript liest denselben Pfad über `$env:APPDATA` (und legt die Datei bei Bedarf leer an). Mit `-EigenesLager <Datei>` lässt sich eine andere Datei angeben.
- *Projekt prüfen* zieht den Bestand in der Oberfläche aus derselben Datei ab.

## Lizenz

MIT, siehe `LICENSE`.
