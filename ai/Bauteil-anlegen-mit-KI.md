# Bauteil anlegen mit KI

Arbeitsanweisung für eine KI (z. B. Claude), die in dieser KiCad-Bibliothek ein neues Bauteil anlegt.
Ziel: Das neue Bauteil sieht genauso aus und enthält dieselben Angaben wie die vorhandenen.

- Bibliothek lokal: der Ordner, auf den die KiCad-Pfadvariable `${KICAD_LIBRARY}` zeigt, üblicherweise `Documents\KiCad\LIBRARY`
- Repository: `kicad-component-library`, Branch `main` (Adresse: `git remote -v`)
- Programm dazu: KiCad Engineering Desktop (Repository `kicad-engineering-desktop`)
- Stand dieser Anleitung: 23.12.2026, Bibliothek 0.1.3, KiCad 10

Bei Widersprüchen gilt: Auftrag des Nutzers, dann der aktuelle Stand der Bibliothek und ihr `README.md`, dann diese Anleitung.

---

## 1. Auftrag

Der Nutzer gibt normalerweise nur die LCSC-Nummer an. Alles Weitere ermittelt die KI selbst.

**Vorlage, nur lokal:**

```
Lege ein neues Bauteil in der Library an: C________
Halte dich an Bauteil-anlegen-mit-KI.md. Hole alle Informationen von LCSC und Mouser.
Arbeite nur lokal, nichts auf GitHub ändern.
```

**Vorlage, mit Veröffentlichung:**

```
Lege ein neues Bauteil in der Library an: C________
Halte dich an Bauteil-anlegen-mit-KI.md. Hole alle Informationen von LCSC und Mouser.
Inkrementiere die Version, passe das README an, pushe auf Git und erzeuge den Release
mit den Änderungen in der Beschreibung.
```

**Vorlage, weitere Bezugsquelle:**

```
Trage C________ als 2. (oder 3.) Quelle beim Symbol ________ ein.
Halte dich an Bauteil-anlegen-mit-KI.md, Abschnitt 9.
```

Optionale Zusätze: Zielbibliothek, gewünschter Symbolname, Vorlagensymbol, bestimmter Footprint.

## 2. Grundregeln

1. **Nichts raten.** Jeder Wert stammt aus dem Datenblatt, von LCSC oder von Mouser. Was dort nicht steht, wird `see datasheet` oder `n/a` und im Bericht genannt.
2. **Vorhandenes kopieren statt neu erfinden.** Vorlage ist immer das ähnlichste Symbol derselben Bibliothek: Grafik, Feldreihenfolge, Textpositionen, Schriftgrößen.
3. **Nur lokal arbeiten**, solange der Auftrag Git nicht ausdrücklich nennt.
4. **Nur das neue Bauteil anfassen.** Andere Symbole, lokale Preise und Lagerbestände bleiben unverändert.
5. Dateien immer frisch einlesen. Die betroffene Bibliothek muss im Symbol-Editor von KiCad geschlossen sein, sonst überschreibt KiCad die Änderung.
6. Mit dem Nutzer auf Deutsch schreiben. Felder, README, Commit und Release sind auf Englisch.
7. Nur nachfragen, wenn die Antwort das Ergebnis ändert und nicht aus Datenblatt oder Bibliothek hervorgeht. Beispiel: Es passt keine vorhandene Bibliothek.

## 3. Was zu einem Bauteil gehört

| Teil | Ablage |
|---|---|
| Symbol mit allen Feldern | `symbols/<Bibliothek>.kicad_sym` |
| Footprint | `footprints/<Bibliothek>.pretty/<Footprint>.kicad_mod` |
| 3D-Modell | `3dmodels/<Bibliothek>.3dshapes/<Modell>.step` oder `.wrl` |
| Datenblatt | `datasheets/<Bibliothek>/<Hersteller>_<Teil>_<LCSC>.pdf` |
| Eintrag im README | nur bei Veröffentlichung, siehe Abschnitt 10 |

`<Bibliothek>` ist überall derselbe Name. Footprint, 3D-Modell und Datenblatt liegen immer im Ordner der eigenen Bibliothek, auch wenn eine andere Bibliothek dieselbe Datei schon hat. Beispiel: `SOT-23` gibt es in `Diode.pretty` und in `Transistor.pretty`.

## 4. Ablauf

- [ ] 1. `README.md` und die passende Symbolbibliothek lesen, Vorlagensymbol bestimmen
- [ ] 2. Prüfen, ob LCSC-Nummer oder MPN schon vorhanden sind (auch in `LCSC 2`, `LCSC 3`, `MPN 2`, `MPN 3`). Falls ja: melden, nicht doppelt anlegen
- [ ] 3. Daten von LCSC und Mouser holen, Datenblatt herunterladen und lesen (Abschnitt 5)
- [ ] 4. Bibliothek, Symbolname und Wert festlegen (Abschnitt 6)
- [ ] 5. Footprint und 3D-Modell übernehmen oder erstellen (Abschnitt 8)
- [ ] 6. Symbol mit allen Feldern anlegen (Abschnitt 7)
- [ ] 7. Prüfen (Abschnitt 11)
- [ ] 8. Nur wenn beauftragt: README, Version, Commit, Push, Release (Abschnitt 10)
- [ ] 9. Bericht an den Nutzer (Abschnitt 12)

## 5. Daten beschaffen

**LCSC**
- Produktseite: `https://www.lcsc.com/product-detail/C….html`
- Daten als JSON: `https://wmsc.lcsc.com/ftps/wm/product/detail?productCode=C…`, mit dem Cookie `currencyCode=EUR` kommen die Preise direkt in Euro
- Datenblatt: `https://www.lcsc.com/datasheet/C….pdf`
- Benötigt: Hersteller, MPN, Gehäuse, Kenndaten, Status, Preisstaffel, Lager

**Mouser**
- Über die MPN suchen. Benötigt: Mouser-Bestellnummer und Status.
- Die Nummer nur eintragen, wenn Hersteller **und** vollständige MPN übereinstimmen. Sonst das Feld `Mouser` weglassen und im Bericht erwähnen.

**Datenblatt**
- Die Datei muss mit `%PDF` beginnen und darf keine Fehlerseite sein. Liefert LCSC kein PDF, das Datenblatt des Herstellers nehmen.
- Daraus lesen: Pinbelegung, Kenndaten, Gehäusemaße, empfohlenes Lötpad, Bauhöhe, Temperaturbereich.
- Weichen LCSC und Datenblatt voneinander ab, gilt das Datenblatt. Die Abweichung im Bericht nennen.
- Hersteller-Kürzel im Dateinamen wie bei vorhandenen Dateien schreiben, z. B. `DIODES_AP62600_C4748917.pdf`. Gibt es schon ein passendes Serien-Datenblatt (z. B. `Yageo_RC_Series.pdf`), dieses verwenden.

## 6. Bibliothek, Name und Wert

| Bibliothek | Ref. | Namensschema und Beispiel | Wert (`Value`) |
|---|---|---|---|
| Widerstand | R | `R_<Wert>_<Größe>_<Tol>_<Leistung>_<THICK\|THIN>`: `R_10K_0402_1%_0.063W_THICK` | `10K`, `4R7`, `2K2` |
| Kondensator | C | `C_<Wert>_<Spannung>_<Größe>_<Dielektrikum>`: `C_100n_16V_0402_X7R` | `100n`, `4u7` |
| ELKO | C | `CP_<Wert>_<Spannung>_<Bauform>_<PolyTa\|PolyAl\|HybridAl\|Al>`: `CP_100u_16V_D6.3x6_PolyAl` | `100u` |
| Shunt | R | `R_<Wert>_<Größe>_<Tol>_<Leistung>_SHUNT`: `R_5m_1206_1%_1W_SHUNT` | `5m`, `2m5` |
| Sicherung | F | `PTC_<Haltestrom>_<Spannung>_<Größe>`: `PTC_0.5A_60V_1812`; Halter: `FuseHolder_<Typ>_<Hersteller>_<MPN>` | `0.5A` |
| Ferrit | FB | `FB_<Impedanz>_<Größe>_<Strom>`: `FB_600R_0603_500mA` | `600R`, `1K` |
| Batterie | BT | `BAT_<Zelle>_SMD_<Hersteller>_<MPN>`: `BAT_CR2032_SMD_TE_BAT-HLD-001` | `CR2032` |
| Diode | D | `D_Schottky_<Typ>`, `D_TVS_<Typ>`, doppelt: `D_Schottky_x2_CommonAnode_BAS40-06` | Typ, `B5819W` |
| Transistor | Q | `Q_NMOS_<Typ>`, `Q_PMOS_<Typ>`: `Q_NMOS_2N7002K` | Typ, `2N7002K` |
| LED | D | `LED_<FARBE>_<Größe>`: `LED_GREEN_0603`; gleiche Farbe und Größe vorhanden: Hersteller anhängen, `LED_WHITE_0805_HONGLI`; RGB: `LED_RGB_CA_3528` | `Green`, `RGB` |
| Spannungsregler | U | Typ bzw. MPN: `AP62600SJ-7` | wie Symbolname |
| Microcontroller | U | Typ bzw. MPN: `ATmega328P-AU` | wie Symbolname |
| Peripherie | U | Typ bzw. MPN: `FT232RQ` | wie Symbolname |
| Taktgeber | Y / X | Quarz (Y) `XTAL_16MHz_3225_12pF`, Resonator (Y) `RES_8MHz_3213`, Oszillator (X) `OSC_50MHz_3225` | `16MHz` |
| Taster | SW | `SW_<Typ>`: `SW_TS-1187A` | `SPST-TOP` oder `SPST-SIDE` |
| Steckverbinder | J | `<Typ>_<Hersteller>_<MPN>`: `USB_C_HRO_TYPE-C-31-M-12`; Stiftleiste: `PinHeader_1x10_P2.54mm` | `USB-C 2.0`, `Pin Header 1x10 THT` |

`Mechanik`, `Power`, `Ground` und `Power-Flag` enthalten nur Platinenelemente und Schaltplansymbole ohne LCSC-Nummer.

- Dezimalstellen bei R und C: Der Einheitenbuchstabe ersetzt das Komma (`4R7`, `2K2`, `4u7`, `6V3`).
- Der Symbolname darf kein `"`, `:`, `/` oder `\` enthalten.
- Passt keine Bibliothek, erst den Nutzer fragen. Bei einer neuen Bibliothek heißen Symboldatei, `.pretty`, `.3dshapes` und Datenblattordner gleich, und sie muss in KiCad global eingetragen werden.

## 7. Symbol

### 7.1 Felder

Die Feldnamen sind immer englisch und exakt wie hier geschrieben. Die Reihenfolge richtet sich nach dem Vorlagensymbol, üblich ist diese:

| Feld | Inhalt | Beispiel (AP62600SJ-7) |
|---|---|---|
| `Reference` | Buchstabe aus Abschnitt 6 | `U` |
| `Value` | siehe Abschnitt 6 | `AP62600SJ-7` |
| `Footprint` | `<Bibliothek>:<Footprint>` | `Spannungsregler:Diodes_V-QFN2030-12_TypeA_2x3mm_P0.5mm` |
| `Datasheet` | lokaler Pfad | `${KICAD_LIBRARY}/datasheets/Spannungsregler/DIODES_AP62600_C4748917.pdf` |
| `Description` | kurze englische Beschreibung mit Kenndaten, Gehäuse, Hersteller und MPN; bei mehrpoligen Teilen zusätzlich die Pinbelegung, sofern sie überschaubar ist | `Synchronous buck converter 4.5-18V input, … Pins: 1 PGND, 2 VIN, …` |
| `Datasheet URL` | Online-Quelle | `https://www.lcsc.com/datasheet/C4748917.pdf` |
| `MPN` | vollständige Herstellernummer | `AP62600SJ-7` |
| `Manufacturer` | Hersteller, Schreibweise wie bei vorhandenen Bauteilen | `Diodes Incorporated` |
| `LCSC` | LCSC-Nummer | `C4748917` |
| `Price (EUR, <N> pcs)` | Stückpreis, siehe 7.2 | `0.0801 €` |
| `Stock (LCSC)` | Bestand mit Datum | `7570 (22.12.2026)` |
| `Mouser` | Mouser-Nummer, nur wenn bestätigt | `621-AP62600SJ-7` |
| `Price Mouser (EUR, <N> pcs)` | nur mit `Mouser` | `0.0430 €` |
| `Stock (Mouser)` | nur mit `Mouser` | `6653 (21.12.2026)` |
| `Lifecycle` | `Mass Production`, `NRND` oder `EOL` | `Mass Production` |
| `Lifecycle Source` | Quelle und Datum | `LCSC (10.12.2026)` |
| `Package` | Gehäuse | `V-QFN2030-12 (Type A, 2x3 mm, P=0.5 mm)` |
| Kenndaten | je nach Bibliothek, siehe 7.3 | `Output Current` = `6A` |
| `Operating Temperature` | Temperaturbereich | `-40…+125°C` |
| `Height` | Bauhöhe | `0.8mm` |
| `ki_keywords` | Referenz, Bauteilart, Kenndaten, MPN | `U buck converter step-down DC-DC … AP62600` |
| `ki_fp_filters` | Footprint-Filter | `Diodes*V?QFN2030*12*` |

Schreibweisen: Zahl und Einheit ohne Leerzeichen (`60V`, `300mA`, `28mΩ`), Bereiche mit `…` (`2.6…3.1V`), Messbedingung mit `@` (`1.9Ω@10V`), Punkt als Dezimaltrennzeichen, Datum als `TT.MM.JJJJ`.

Nicht mehr verwenden: `Part Status`. Das Programm entfernt dieses alte Feld.

### 7.2 Preis, Lager und Status

- **Menge im Feldnamen:** `<N>` so übernehmen, wie es die anderen Symbole der lokalen Datei haben. Lokal sind es zurzeit 500 Stück, auf GitHub steht noch `100 pcs`. Vorhandene Felder nicht umbenennen.
- **Preis:** die höchste Staffel nehmen, die `<N>` nicht überschreitet, vier Nachkommastellen, z. B. `0.0801 €`.
- Ist kein Preis zu finden, das Feld mit leerem Wert anlegen. *Preise & Lager prüfen* im Engineering Desktop füllt es später.
- **Status:** „Not recommended for new designs“ wird `NRND`. „Obsolete“, „End of life“, „Last time buy“ und „Discontinued“ werden `EOL`. Ist das Teil gelistet und keine Abkündigung bekannt, gilt `Mass Production`. Melden LCSC und Mouser Verschiedenes, gilt der schlechtere Status.
- `Gesperrt` und die Quelle `Benutzer` setzt nur der Nutzer. Solche Einträge nie überschreiben.
- Ist das Teil NRND oder EOL, trotzdem anlegen und im Bericht deutlich darauf hinweisen.

### 7.3 Kenndaten je Bibliothek

| Bibliothek | Felder zwischen `Package` und `Operating Temperature` |
|---|---|
| Widerstand | `Tolerance`, `Max Working Voltage`, `Technology` (Thick/Thin), `Power`, `TCR`; bei 0 Ω `Rated Current` statt `Max Working Voltage` |
| Kondensator | `Tolerance`, `Max Working Voltage`, `Technology` (C0G/X5R/X7R), `DC Bias @3.3V` |
| ELKO | wie Kondensator, dazu `ESR`, `Ripple Current`, `Lifetime` |
| Shunt | `Tolerance`, `Rated Current`, `Technology`, `Power`, `TCR` |
| Sicherung (PTC) | `Hold Current`, `Trip Current`, `Max Working Voltage`, `Max Fault Current`, `Resistance`, `Resistance Post-Trip (max)`, `Time to Trip (max)`, `Power Dissipation`, `Technology` |
| Sicherung (Halter) | `Fuse Type`, `Rated Current`, `Rated Voltage` |
| Ferrit | `Impedance`, `Tolerance`, `Rated Current`, `DC Resistance (max)`, `Technology` |
| Batterie | `Battery Type`, `Contact Material` |
| Diode (Schottky) | `Reverse Voltage`, `Forward Current`, `Forward Voltage`, `Surge Current` |
| Diode (TVS) | `Standoff Voltage`, `Breakdown Voltage`, `Clamping Voltage`, `Peak Pulse Current`, `Peak Pulse Power`, `Polarity` |
| Transistor (MOSFET) | `Polarity`, `Drain-Source Voltage`, `Continuous Drain Current`, `RDS(on)`, `Gate Threshold Voltage`, `Gate Charge`, `Power Dissipation`, `Input Capacitance` |
| LED | `Mounting`, `Color`, `Wavelength`, `Luminous Intensity`, `Forward Voltage`, `Forward Current (max)`; RGB zusätzlich `Configuration` |
| Spannungsregler | LDO: `Output Voltage`, `Output Current`, `Input Voltage (max)`, `Dropout`, `Quiescent Current`; Schaltregler: `Input Voltage`, `Output Voltage`, `Output Current`, `Switching Frequency`, `Operating Mode`, `RDS(on)`, `Quiescent Current` |
| Microcontroller | `Core`, `Max Frequency`, `Flash`, `EEPROM`, `SRAM`, `Supply Voltage`, `GPIO`, `ADC`, `Interfaces`, `Timers` |
| Peripherie | je nach IC, z. B. `Supply Voltage`, `VCCIO`, `Data Rate` |
| Taktgeber | `Frequency`, `Load Capacitance` (Quarz, Resonator), `Frequency Tolerance`, `Frequency Stability`; Quarz: `ESR`; Resonator: `Aging`, `Resonant Impedance`, `Series`; Oszillator: `Output`, `Supply Voltage`, `Supply Current`, `Enable`, `Start-up Time` |
| Taster | `Actuation` (Top/Side), `Operating Force`, `Contact Rating`, `Switching Life` |
| Steckverbinder | Buchsen: `Mounting`, `Contacts`, `Voltage Rating`, `Current Rating`; Stiftleisten und Faston: `Contact Plating`, `Contact Material` und die passenden Nennwerte |

Nicht jedes vorhandene Bauteil hat alle Felder. Maßgeblich ist das ähnlichste Symbol.

### 7.4 Darstellung

Sichtbar sind nur die Felder der folgenden Tabelle, alle anderen bekommen `(hide yes)`. Positionen und Ausrichtung vom Vorlagensymbol übernehmen.

| Bibliothek | Sichtbar | Schriftgröße |
|---|---|---|
| Widerstand | Referenz, Wert / `Technology`, `Power` (bei 0 Ω: `Package`, `Rated Current`) | 1,016 / 0,762 mm |
| Shunt | Referenz, Wert / `Package`, `Power` | 1,016 / 0,762 mm |
| Kondensator, ELKO, Sicherung (PTC) | Referenz, Wert / `Package`, `Max Working Voltage` | 1,016 / 0,762 mm |
| Ferrit | Referenz, Wert / `Package`, `Rated Current` | 1,016 / 0,762 mm |
| Diode | Referenz, Wert | 1,016 mm |
| LED | Referenz, Wert / `Package`, `Mounting` | 1,016 / 0,762 mm |
| Batterie, Taster | Referenz, Wert / `MPN` | 1,016 / 0,762 mm |
| Taktgeber | Referenz, Wert / `Package` | 1,016 / 0,762 mm |
| Transistor | Referenz, Wert / `Package` | 0,889 / 0,762 mm |
| Spannungsregler | Referenz, Wert, schwarz | 0,889 mm |
| Microcontroller, Peripherie | Referenz, Wert, schwarz | 1,778 mm |
| Steckverbinder | Referenz, Wert, bei Buchsen auch `Mounting` | wie Vorlage |

Grafik und Pins:
- Pins liegen auf dem 1,27-mm-Raster, bei ICs im Abstand 2,54 mm.
- ICs sind ein Rechteck mit Hintergrundfüllung und 0,254 mm Linie. Versorgung und Eingänge links, Ausgänge rechts, Masse unten.
- Pinname, Pinnummer und elektrischer Typ (`power_in`, `input`, `output`, `open_collector`, `passive` …) kommen aus dem Datenblatt. Jedes Pad des Footprints hat einen Pin mit derselben Nummer, auch das Exposed Pad. Nur unbelegte Pads (NC) dürfen fehlen.
- MOSFET: Mehrfach vorhandene Source- und Drain-Pins liegen verdeckt auf dem sichtbaren Pin.
- Diode und LED: Pin 1 ist die Kathode, sofern das Datenblatt nichts anderes vorgibt.
- `in_bom` und `on_board` stehen auf `yes`.

### 7.5 Dateiformat

- UTF-8 ohne BOM, Tab-Einrückung, vorhandene Zeilenenden beibehalten (unter Windows CRLF).
- Kopf der Datei (`version`, `generator`) nicht ändern. Das neue Symbol steht vor der letzten schließenden Klammer.
- Untersymbole heißen `<Symbolname>_0_1` (Grafik) und `<Symbolname>_1_1` (Pins). Beim Kopieren mit umbenennen.

Gerüst (KiCad-10-Bibliotheken, z. B. `Spannungsregler`; ältere Dateien haben etwas andere Zeilen, dort die Vorlage kopieren):

```
	(symbol "<Symbolname>"
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "U"
			(at 0 11.43 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
					(color 0 0 0 1)
				)
			)
		)
		(property "MPN" "<MPN>"
			(at 0 0 0)
			(show_name no)
			(do_not_autoplace no)
			(hide yes)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		… weitere Felder …
		(symbol "<Symbolname>_0_1"
			… Grafik …
		)
		(symbol "<Symbolname>_1_1"
			… Pins …
		)
		(embedded_fonts no)
	)
```

## 8. Footprint und 3D-Modell

Reihenfolge der Wahl:

1. **Schon in der eigenen Bibliothek vorhanden:** verwenden, nachdem Maße und Pinbelegung mit dem Datenblatt verglichen sind.
2. **KiCad-Original** aus den KiCad-Bibliotheken 10.0.8 (`https://gitlab.com/kicad/libraries`): unverändert übernehmen. Einzige Änderung ist der 3D-Pfad.
3. **Eigener Footprint** nach dem empfohlenen Lötpad des Herstellers, wenn KiCad nichts Passendes hat.

3D-Pfad im Footprint:

```
(model "${KICAD_LIBRARY}/3dmodels/<Bibliothek>.3dshapes/<Modell>.step"
```

**Eigener Footprint**
- Name: `<Hersteller oder Typ>_<Gehäuse>_<Maße>_P<Raster>`, z. B. `Diodes_V-QFN2030-12_TypeA_2x3mm_P0.5mm`
- `descr` nennt Gehäuse, Maße und die Quelle des Lötpads (Datenblatt mit Revision oder Link)
- `attr smd` bzw. `through_hole`
- Linien: `F.Fab` 0,1 mm mit Markierung an Pin 1, `F.SilkS` 0,12 mm ohne Überlappung mit Pads, `F.CrtYd` 0,05 mm mit rund 0,25 bis 0,3 mm Abstand
- SMD-Pads auf `F.Cu`, `F.Mask`, `F.Paste`, abgerundet mit `roundrect_rratio 0.25`
- Buchsen: Die Öffnung zeigt nach +Y, die Platinenkante ist als „PCB edge“ markiert

**3D-Modell**
- Zuerst das `.step` aus KiCad. Gibt es kein exakt passendes, geht auch das nächstgelegene KiCad-Gehäuse. Das im Bericht nennen.
- Sonst ein vereinfachtes eigenes `.wrl` (VRML V2.0): dunkler Körper und metallfarbene Anschlüsse in den Maßen des Datenblatts. Eine Einheit im `.wrl` entspricht 2,54 mm, und die Y-Achse ist gegenüber dem Footprint gespiegelt.

**Ladeliste des Programms:** Aus KiCad geladene Footprints und Modelle sowie Datenblätter stehen in `scripts/Load_Library.ps1` des Engineering-Desktop-Repositorys (`$List`, `$Models`, `$Sheets`). Das ist ein anderes Repository: nicht selbst ändern, sondern die fehlende Zeile im Bericht nennen.

## 9. Weitere Bezugsquelle (2. oder 3. Quelle)

Ein gleichwertiges Teil eines anderen Herstellers bekommt **kein eigenes Symbol**, sondern zusätzliche Felder am vorhandenen Symbol. Es gibt höchstens drei Quellen. `n` ist 2 oder 3:

`Manufacturer n`, `MPN n`, `LCSC n`, `Mouser n`, `Datasheet n` (optional), `Price n (EUR, <N> pcs)`, `Stock n (LCSC)`, `Price Mouser n (EUR, <N> pcs)`, `Stock n (Mouser)`, `Lifecycle n`, `Lifecycle n Source`

- Vorher am Datenblatt vergleichen: Gehäuse, Pinbelegung, elektrische Werte. Abweichungen nennen. Passt Gehäuse oder Pinbelegung nicht, nicht eintragen.
- Hauptquelle und andere Quellen bleiben unverändert.
- Felder ohne bestätigten Wert weglassen. Das Datenblatt wie gewohnt in `datasheets/<Bibliothek>/` ablegen.

## 10. Veröffentlichen (nur wenn beauftragt)

**README.md** (englisch) anpassen:
- Version und Datum oben. Beim Inkrementieren zählt nur die letzte Ziffer hoch: 0.1.3 → 0.1.4.
- Anzahl der Symbole und Bauteile, Tabelle *Libraries*
- bei eigenem Footprint die Liste unter *Footprints and 3D models*
- neue Zeile oben in der Tabelle *Versions*

**Git**
1. Preisfilter prüfen: `git config --get filter.kicad-supplier-data.clean` muss `LC_ALL=C sed -E -f .gitfilters/strip-supplier-data.sed` ausgeben. Fehlt er, abbrechen und melden, sonst landen Preise auf GitHub.
2. `git pull --ff-only`. Schlägt das fehl, melden und nichts erzwingen.
3. `git status` und `git diff` ansehen. In der Symboldatei können ältere lokale Änderungen stecken, etwa andere Bezugsquellen oder umbenannte Preisfelder. Nur die Änderungen des neuen Bauteils stagen. Lässt sich das nicht sauber trennen, vorher den Nutzer fragen.
4. Nur die Dateien des Bauteils und `README.md` stagen, keine `.bak`.
5. In `git diff --cached` prüfen, dass alle Felder `Price …` und `Stock …` leer sind.
6. Commit: `Library 0.1.4: new part <Hersteller> <MPN> (<LCSC>)`. Autor ist der Nutzer laut Git-Konfiguration, **ohne** `Co-Authored-By` und ohne Hinweis auf eine KI.
7. `git push origin main`, kein Force-Push.

Nie `git checkout`, `git restore`, `git stash` oder `git reset --hard` auf Symboldateien anwenden. Auf GitHub sind Preise und Lager leer, die lokalen Werte wären danach weg.

**Release**
- Tag `v0.1.4` auf den neuen Commit, Titel `Library 0.1.4`, Beschreibung auf Englisch.
- Mit `gh release create`, falls `gh` installiert und angemeldet ist. Sonst über die GitHub-API mit dem in Git gespeicherten Token. Dafür braucht es die ausdrückliche Erlaubnis des Nutzers, und das Token wird weder angezeigt noch gespeichert.

```
## Library 0.1.4

### New part
- **<Hersteller> <MPN>** (LCSC C…, Mouser …): <Kurzbeschreibung>. Added to the library **<Bibliothek>**.
  - Symbol `<Symbolname>` with all fields
  - Footprint `<Footprint>` (KiCad original / custom, according to …)
  - 3D model (.step / custom .wrl)
  - Local datasheet `datasheets/<Bibliothek>/<Datei>.pdf`

### Other changes
- README: version, libraries table, version history.
```

## 11. Prüfung vor dem Abschluss

- [ ] Symboldatei lässt sich fehlerfrei einlesen (Klammern vollständig), z. B. mit `kicad-cli sym export svg`. Das Bild ansehen: keine überlappenden Texte
- [ ] Footprint lässt sich mit `kicad-cli fp export svg` ausgeben, Pads und Pin 1 stimmen mit der Zeichnung überein
- [ ] Jede Pinnummer im Symbol hat das passende Pad im Footprint und umgekehrt (außer NC)
- [ ] Pinbelegung ein zweites Mal gegen das Datenblatt geprüft (richtige Gehäusevariante, Ansicht von oben)
- [ ] Alle Dateien aus `Footprint`, `Datasheet` und dem 3D-Pfad existieren
- [ ] Alle Pflichtfelder sind vorhanden, und keine Werte des Vorlagensymbols sind übrig geblieben (MPN, LCSC, Mouser, Preis, Keywords, Beschreibung)
- [ ] LCSC-Nummer und Symbolname kommen nur einmal vor
- [ ] Alle anderen Symbole der Datei sind unverändert, Preise und Lager sind noch da

Zusätzlich kann der Nutzer im Engineering Desktop *Bibliothek prüfen* ausführen. Kann die KI einen Punkt nicht prüfen, etwa weil `kicad-cli` fehlt, nennt sie das im Bericht.

## 12. Bericht an den Nutzer

Kurz und auf Deutsch, Ergebnis zuerst:
- Bauteil, Symbolname, Bibliothek, und ob nur lokal gearbeitet oder veröffentlicht wurde (mit Link)
- Footprint und 3D-Modell: KiCad-Original, Ersatzmodell oder selbst erstellt. Bei eigenem Footprint um einen Blick in den Footprint-Editor bitten
- Preis, Lager und Status
- Was fehlt oder unsicher ist: nicht gefundene Werte, Abweichungen zwischen LCSC und Datenblatt, fehlende Mouser-Nummer, nicht ausgeführte Prüfungen
- Was der Nutzer noch tun muss, z. B. die Bibliothek im Programm neu laden
