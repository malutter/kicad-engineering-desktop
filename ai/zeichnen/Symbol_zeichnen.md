# Symbol zeichnen

Geht nur mit, wenn weder die Library noch KiCad noch die Vorlage der Kategorie ein passendes Symbol liefert und der Nutzer das Zeichnen freigegeben hat.

## 1. Ablauf

1. Die Seite mit der Pintabelle und die Zeichnung der Pinbelegung für genau die bestellte Gehäusevariante lesen. Ansicht von oben. Ist nur die Ansicht von unten gezeigt, spiegeln.
2. Pinliste anlegen: Nummer, Name, elektrischer Typ, Seite, Gruppe.
3. Zeichnen. Bei ICs genügt die Pinliste mit Seite und Reihenfolge, das Programm setzt daraus Rechteck und Pins nach Abschnitt 2.
4. Pinliste ein zweites Mal unabhängig am Datenblatt ablesen und vergleichen.
5. Bild ansehen und korrigieren (Abschnitt 5).

## 2. Anordnung

- Ein IC ist ein Rechteck mit 0,254 mm Linie und `(fill (type background))`, der Ursprung liegt in der Mitte.
- Die Anschlusspunkte liegen auf dem 1,27-mm-Raster, der Abstand der Pins beträgt 2,54 mm. Zwischen Gruppen bleibt ein Platz frei.
- Zuerst gilt die Anordnung der mitgegebenen ICs der Library. Ohne Vorbild: Versorgung und Eingänge links, Ausgänge rechts, Masse unten. Microcontroller: VDD oben, Masse unten, Ports nach Buchstaben und Nummer gruppiert, links und rechts etwa gleich viele.
- Zusammengehörige Signale stehen zusammen, z. B. USB D+ und D-, Quarzanschlüsse, SPI, I2C.
- Die Breite richtet sich nach den längsten gegenüberliegenden Pinnamen, damit sie sich nicht berühren.
- Pinlänge 3,81 mm bei Microcontrollern, 2,54 mm bei Spannungsreglern. Bei Peripherie wie beim ähnlichsten vorhandenen Symbol.
- Drehung der Pins: links `0`, rechts `180`, unten `90`, oben `270`.
- Bei Einzelhalbleitern und passiven Teilen das übliche Schaltzeichen zeichnen, kein Rechteck. Linienstärke und Größe vom ähnlichsten Symbol der Library.

## 3. Pins

| Typ | Wofür |
| --- | --- |
| `power_in` | VDD, VCC, VIN, GND |
| `power_out` | Ausgang eines Reglers |
| `input`, `output` | feste Richtung |
| `bidirectional` | GPIO, Datenleitungen |
| `open_collector` | Open-Drain und Open-Collector, z. B. PG, INT |
| `passive` | R, L, C, Steckverbinder, Schalter, Exposed Pad |
| `no_connect` | NC laut Datenblatt |

- Pinnamen genau wie im Datenblatt. Low-aktive Signale als `~{RESET}`. Mehrere Funktionen mit `/` trennen.
- Jedes Pad bekommt einen Pin mit derselben Nummer, auch das Exposed Pad. Nur NC darf fehlen.
- Gleiche Versorgungspins mit gleichem Netz dürfen verdeckt übereinander auf dem sichtbaren Pin liegen. Der verdeckte Pin ist dann `passive` und hat `(hide yes)`. Verschiedene Netze nie übereinander legen.
- MOSFET: Mehrfache Source- und Drain-Pins verdeckt auf den sichtbaren Pin legen.
- Diode und LED: Pin 1 ist die Kathode, sofern das Datenblatt nichts anderes vorgibt.

## 4. Sichtbare Felder und Schriftgröße

Sichtbar sind nur diese Felder, alle anderen bekommen `(hide yes)`.

| Bibliothek | Sichtbar | Schriftgröße |
| --- | --- | --- |
| Widerstand | Referenz, Wert / `Technology`, `Power` (bei 0 Ω `Package`, `Rated Current`) | 1,016 / 0,762 mm |
| Shunt | Referenz, Wert / `Package`, `Power` | 1,016 / 0,762 mm |
| Kondensator, ELKO, Sicherung | Referenz, Wert / `Package`, `Max Working Voltage` | 1,016 / 0,762 mm |
| Ferrit | Referenz, Wert / `Package`, `Rated Current` | 1,016 / 0,762 mm |
| Diode | Referenz, Wert | 1,016 mm |
| LED | Referenz, Wert / `Package`, `Mounting` | 1,016 / 0,762 mm |
| Batterie, Taster | Referenz, Wert / `MPN` | 1,016 / 0,762 mm |
| Taktgeber | Referenz, Wert / `Package` | 1,016 / 0,762 mm |
| Transistor | Referenz, Wert / `Package` | 0,889 / 0,762 mm |
| Spannungsregler | Referenz, Wert, schwarz | 0,889 mm |
| Microcontroller, Peripherie | Referenz, Wert, schwarz | 1,778 mm |
| Steckverbinder | Referenz, Wert, bei Buchsen auch `Mounting` | wie ein vorhandenes Symbol |

Bei Reglern stehen Referenz und Wert über dem Rechteck. Bei großen ICs stehen sie im Rechteck, wo keine Pinnamen sind.

## 5. Prüfung am Bild

- Kein Text liegt auf einem anderen Text, einem Pin oder einer Linie.
- Pinnamen von links und rechts berühren sich nicht.
- Alle Pins berühren das Rechteck, ihr Anschlusspunkt zeigt nach außen.
- Pinzahl stimmt mit dem Gehäuse überein, keine Nummer ist doppelt.
- Jede Abweichung korrigieren und das Bild noch einmal ansehen.

## 6. Dateiformat

UTF-8 ohne BOM, Tab-Einrückung, vorhandene Zeilenenden beibehalten. Den Kopf der Datei nicht ändern. Untersymbole heißen `<Symbolname>_0_1` (Grafik) und `<Symbolname>_1_1` (Pins). `in_bom` und `on_board` stehen auf `yes`. Das Muster zeigt einen Regler mit zwei Pins, Werte in mm:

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
		(effects (font (size 0.889 0.889) (color 0 0 0 1)))
	)
	(property "MPN" "<MPN>"
		(at 0 0 0)
		(show_name no)
		(do_not_autoplace no)
		(hide yes)
		(effects (font (size 1.016 1.016)))
	)
	(symbol "<Symbolname>_0_1"
		(rectangle
			(start -7.62 7.62)
			(end 7.62 -7.62)
			(stroke (width 0.254) (type default))
			(fill (type background))
		)
	)
	(symbol "<Symbolname>_1_1"
		(pin power_in line
			(at -10.16 5.08 0)
			(length 2.54)
			(name "VIN" (effects (font (size 0.889 0.889))))
			(number "2" (effects (font (size 0.889 0.889))))
		)
		(pin power_in line
			(at 0 -10.16 90)
			(length 2.54)
			(name "GND" (effects (font (size 0.889 0.889))))
			(number "1" (effects (font (size 0.889 0.889))))
		)
	)
	(embedded_fonts no)
)
```
