# Kategorie: Widerstand

Bibliothek `Widerstand`, Referenz `R`

## Zuordnung

LCSC-Kategorie „Chip Resistor - Surface Mount“. Netzwerke, Potis, NTC, Varistoren und bedrahtete Widerstände laufen nicht automatisch, dort entscheidet die KI.

## Name und Wert

Name `R_<Wert>_<Größe>_<Tol>_<Leistung>_<THICK|THIN>`, z. B. `R_10K_0402_1%_0.063W_THICK`. 0 Ω: `R_0R_0402_THICK`. Wert: `10K`, `4R7`, `2K2`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Tolerance` | LCSC „Tolerance“ | `1%` |
| `Max Working Voltage` | LCSC „Voltage Rating“ | `50V` |
| `Technology` | LCSC „Type“ | `Thick` oder `Thin` |
| `Power` | LCSC „Power(Watts)“ | `63mW` |
| `TCR` | LCSC „Temperature Coefficient“ | `±100ppm/°C` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+155°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.35mm` (0402), `0.45mm` (0603) |
| `Description` | Regel | `Resistor Thick Film 1.0 Ω ±1% 50V 63mW ±200ppm/°C 0402, Yageo RC0402FR-071RL` |
| `ki_keywords` | Regel | `R res resistor 0402 1R0 RC0402FR-071RL` |
| `ki_fp_filters` | Regel | `R_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Sichtbar: Referenz, Wert, `Technology`, `Power`. Bei 0 Ω stattdessen `Package` und `Rated Current`.

## Footprint

`R_<Zoll>_<Metrisch>Metric`, z. B. `R_0402_1005Metric`, `R_0603_1608Metric`, `R_0805_2012Metric`. Vorhanden: 0402 und 0603, alles andere aus KiCad `Resistor_SMD`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

0 Ω hat andere Felder: `Rated Current` statt `Max Working Voltage`, `Tolerance`, `Power` und `TCR` sind `-`.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Widerstand

Quelle: `Widerstand:R_1R0_0402_1%_0.063W_THICK`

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
			(at -2.032 0 90)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 0 90)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Technology" "<Technology>"
			(at 1.778 0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify left)
			)
		)
		(property "Power" "<Power>"
			(at 1.778 -0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(symbol "<Symbolname>_0_1"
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
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at 0 3.81 270)
				(length 1.27)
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
				(length 1.27)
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

### 0-Ω-Brücke

Quelle: `Widerstand:R_0R_0402_THICK`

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
			(at -2.032 0 90)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 0 90)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 1.778 -0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Rated Current" "<Rated Current>"
			(at 1.778 0.508 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify left)
			)
		)
		(symbol "<Symbolname>_0_1"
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
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at 0 3.81 270)
				(length 1.27)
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
				(length 1.27)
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
