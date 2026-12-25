# Kategorie: Sicherung

Bibliothek `Sicherung`, Referenz `F`

## Zuordnung

LCSC-Kategorien mit „Resettable“ (PTC), „Fuses“ und „Fuseholders“.

## Name und Wert

PTC: `PTC_<Haltestrom>_<Spannung>_<Größe>`, z. B. `PTC_0.5A_60V_1812`, Wert `0.5A`. Halter: `FuseHolder_<Typ>_<Hersteller>_<MPN>`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Hold Current`, `Trip Current` | LCSC, sonst DB (PTC) | `0.5A`, `1A` |
| `Max Working Voltage`, `Max Fault Current` | LCSC, sonst DB (PTC) | `60V`, `40A` |
| `Resistance`, `Resistance Post-Trip (max)` | LCSC, sonst DB (PTC) | `150mΩ`, `1Ω` |
| `Time to Trip (max)`, `Power Dissipation` | LCSC, sonst DB (PTC) | `150ms`, `0.8W` |
| `Technology` | Regel (PTC) | `Polymeric PTC` |
| `Fuse Type` | LCSC „Fuse Type“ und Maße (Halter) | `5x20mm cartridge` |
| `Rated Current`, `Rated Voltage` | LCSC „Current Rating“, „Voltage Rating“ (Halter) | `20A`, `250V` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `1.50mm` |
| `Description` | PTC: Regel, Halter: KI, kurz | `Fuse holder for 5x20 mm cartridge fuses, open, horizontal, THT, pitch 22.5 mm, 250V 20A, XFCN PTF-77` |
| `ki_fp_filters` | Regel | `Polyfuse_*`, `Fuseholder*5x20*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. PTC sichtbar: Referenz, Wert, `Package`, `Max Working Voltage`. Halter: Referenz und Wert.

## Footprint

PTC vorhanden: `Polyfuse_1206_3216Metric`, `Polyfuse_1812_4532Metric`, `Polyfuse_2920_7451Metric`. Schmelzsicherungen aus KiCad `Fuse`. Halter nach Hersteller-MPN suchen.

## 3D-Modell

PTC und Sicherung: KiCad-Modell gleicher Baugröße. Halter: KiCad, sonst nächstliegendes Modell.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### PTC

Quelle: `Sicherung:PTC_0.5A_60V_1812`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(pin_names
			(offset 0)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at -2.54 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 2.286 -0.508 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Max Working Voltage" "<Max Working Voltage>"
			(at 2.286 0.508 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify left)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -1.524 -2.54) (xy -1.524 -1.524) (xy -1.016 -1.016)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(rectangle
				(start -1.016 -2.54)
				(end 1.016 2.54)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy 1.016 1.016) (xy 1.524 1.524) (xy 1.524 2.54)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at 0 3.81 270)
				(length 1.27)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "1"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
			)
			(pin passive line
				(at 0 -3.81 90)
				(length 1.27)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "2"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
			)
		)
		(embedded_fonts no)
	)
```

### Sicherungshalter

Quelle: `Sicherung:FuseHolder_5x20mm_XFCN_PTF-77`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(pin_names
			(offset 0)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at -2.032 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 2.032 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(rectangle
				(start -1.016 2.54)
				(end 1.016 -2.54)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy 0 -2.54) (xy 0 2.54)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at 0 3.81 270)
				(length 1.27)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "1"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
			)
			(pin passive line
				(at 0 -3.81 90)
				(length 1.27)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "2"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
			)
		)
		(embedded_fonts no)
	)
```
