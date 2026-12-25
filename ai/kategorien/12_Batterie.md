# Kategorie: Batterie

Bibliothek `Batterie`, Referenz `BT`

## Zuordnung

LCSC-Kategorie „Battery Holders, Clips, Contacts“.

## Name und Wert

Name `BAT_<Zelle>_SMD_<Hersteller>_<MPN>`, z. B. `BAT_CR2032_SMD_TE_BAT-HLD-001`. Wert ist die Zelle: `CR2032`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Battery Type` | LCSC „Battery Type“ | `CR2032 (Ø20 mm coin cell)` |
| `Contact Material` | LCSC „Contact Material“, „Contact Plating“, Gehäuse aus DB | `Phosphor Bronze, Gold flash; LCP housing` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+85°C` |
| `Height` | DB | `5.3mm` |
| `Description` | KI, kurz, mit Lage der Kontakte | `Battery holder CR2032, SMD, Holder, + contact on front tab, - contact under cell, Harwin S8421-45R` |
| `ki_keywords` | Regel | `BT battery holder coin cell CR2032 S8421-45R` |
| `ki_fp_filters` | Regel | `BatteryHolder_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Pin 1 Plus, Pin 2 Minus. Sichtbar: Referenz, Wert, `MPN`.

## Footprint

Nach Hersteller und MPN suchen (Library, dann KiCad `Battery`).

## 3D-Modell

Aus dem Footprint.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Batteriehalter

Quelle: `Batterie:BAT_CR2032_SMD_Harwin_S8421-45R`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(pin_names
			(offset 0)
			(hide yes)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 2.794 1.778 0)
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
			(at 2.794 -0.508 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "MPN" "<MPN>"
			(at 2.794 -1.778 0)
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
					(xy -2.032 0.762) (xy 2.032 0.762)
				)
				(stroke
					(width 0.508)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(rectangle
				(start -1.27 -0.254)
				(end 1.27 -0.762)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(polyline
				(pts
					(xy 1.016 2.032) (xy 2.032 2.032)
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
					(xy 1.524 1.524) (xy 1.524 2.54)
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
				(length 3.048)
				(name "+"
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
				(length 3.048)
				(name "-"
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
