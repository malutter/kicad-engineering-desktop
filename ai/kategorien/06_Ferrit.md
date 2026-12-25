# Kategorie: Ferrit

Bibliothek `Ferrit`, Referenz `FB`

## Zuordnung

LCSC-Kategorie „Ferrite Beads and Chips“.

## Name und Wert

Name `FB_<Impedanz>_<Größe>_<Strom>`, z. B. `FB_600R_0603_500mA`. Wert: `600R`, `1K`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Impedance` | LCSC „Impedance @ Frequency“ | `1kΩ@100MHz` |
| `Tolerance` | LCSC „Tolerance“ | `25%` |
| `Rated Current` | LCSC „Current Rating“ | `200mA` |
| `DC Resistance (max)` | LCSC „DC Resistance(DCR)“ | `700mΩ` |
| `Technology` | Regel | `Multilayer Ferrite` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+125°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.50mm` (0402), `0.80mm` (0603) |
| `Description` | Regel | `Ferrite Bead 1kΩ@100MHz ±25% 200mA 700mΩ DCR 0402, TDK MMZ1005Y102CT000` |
| `ki_keywords` | Regel | `FB ferrite bead EMI filter 0402 1K MMZ1005Y102CT000` |
| `ki_fp_filters` | Regel | `L_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Sichtbar: Referenz, Wert, `Package`, `Rated Current`.

## Footprint

`L_<Zoll>_<Metrisch>Metric`. Vorhanden: 0402, 0603, 0805, 1812 (`L_1812_4532Metric_HighCurrent`). Andere aus KiCad `Inductor_SMD`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Ferrit

Quelle: `Ferrit:FB_1K_0402_200mA`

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
		(property "Reference" "<Reference>"
			(at -2.286 -0.508 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify right)
			)
		)
		(property "Value" "<Value>"
			(at -2.286 0.508 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "Package" "<Package>"
			(at 2.286 -0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Rated Current" "<Rated Current>"
			(at 2.286 0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify left)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts (xy -0.339 1.857) (xy -1.439 1.222) (xy 0.339 -1.857) (xy 1.439 -1.222) (xy -0.339 1.857))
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
				(length 2.032)
				(name "~"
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
				(length 2.032)
				(name "~"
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
