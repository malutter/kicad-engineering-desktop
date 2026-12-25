# Kategorie: Taster

Bibliothek `Taster`, Referenz `SW`

## Zuordnung

LCSC-Kategorie „Tactile Switches“ und andere Schalter.

## Name und Wert

Name `SW_<Typ>`, z. B. `SW_TS-1187A`. Wert `SPST-TOP` oder `SPST-SIDE`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Actuation` | LCSC „Mounting Type“, „Actuator Style“ | `Top` oder `Side` |
| `Operating Force` | LCSC „Operating Force“, gf = N × 100 gerundet | `1.6N (160gf)` |
| `Contact Rating` | LCSC „Contact Current“, „Voltage Rating“ | `50mA 12V` |
| `Switching Life` | LCSC „Switching Life“ | `100k cycles` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-30…+85°C` |
| `Height` | LCSC „Height“ | `1.5mm` |
| `Description` | Regel | `Tactile switch SPST, 5.1x5.1 mm, SMD, 160 gf, XKB TS-1187A-B-A-B` |
| `ki_keywords` | Regel | `SW switch push button tactile top TS-1187A` |
| `ki_fp_filters` | Regel | `SW_Push*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Bei vier Anschlüssen sind je zwei verbunden, die verbundenen Pads tragen dieselbe Nummer. Sichtbar: Referenz, Wert, `MPN`.

## Footprint

Nach Hersteller und Typ suchen (Library, dann KiCad `Button_Switch_SMD`). Gleiche Außenmaße reichen nicht, die Pads unterscheiden sich.

## 3D-Modell

Aus dem Footprint, sonst nächstliegendes KiCad-Modell.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Taster

Quelle: `Taster:SW_TS-1187A`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(pin_names
			(hide yes)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 1.778 2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at 0 -3.048 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "MPN" "<MPN>"
			(at 0 -1.524 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -2.54 1.27) (xy 2.54 1.27)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(circle
				(center -2.032 0)
				(radius 0.508)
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
					(xy -1.016 3.048) (xy 1.016 3.048)
				)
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
					(xy 0 1.27) (xy 0 3.048)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(circle
				(center 2.032 0)
				(radius 0.508)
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
				(at -5.08 0 0)
				(length 2.54)
				(name "1"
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
				(at 5.08 0 180)
				(length 2.54)
				(name "2"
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
