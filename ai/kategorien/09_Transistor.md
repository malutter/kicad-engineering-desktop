# Kategorie: Transistor

Bibliothek `Transistor`, Referenz `Q`

## Zuordnung

LCSC-Kategorien „Single FETs, MOSFETs“ und andere Transistoren.

## Name und Wert

`Q_NMOS_<Typ>`, `Q_PMOS_<Typ>`, z. B. `Q_NMOS_2N7002K`. Wert ist der Typ.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Polarity` | LCSC „Type“ | `N-Channel` |
| `Drain-Source Voltage` | LCSC „Drain to Source Voltage“, P-Kanal negativ | `60V`, `-30V` |
| `Continuous Drain Current` | LCSC „Current - Continuous Drain(Id)“ | `20A` |
| `RDS(on)` | LCSC „RDS(on)“, Messbedingung aus DB | `2.4mΩ@10V` |
| `Gate Threshold Voltage` | LCSC „Gate Threshold Voltage (Vgs(th))“ | `2.5V` |
| `Gate Charge` | LCSC „Gate Charge(Qg)“ | `20.3nC@10V` |
| `Power Dissipation` | LCSC „Pd - Power Dissipation“ | `34.7W` |
| `Input Capacitance` | LCSC „Ciss-Input Capacitance“, in pF | `1148pF` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+150°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `1.1mm` |
| `Description` | Regel, Pinbelegung aus DB | `N-Channel MOSFET 60V 300mA, RDS(on) 1.9Ω@10V, SOT-23, MDD 2N7002K; pin 1 G, 2 S, 3 D` |
| `ki_keywords` | Regel | `Q transistor MOSFET N-Channel SOT-23 2N7002K` |

## Symbol

Das Schaltzeichen liegt fest und wird nie gezeichnet, auch nicht als Kasten mit Pins. Hat die Library kein Symbol gleicher Polarität **und** gleicher Pinbelegung, `graphics.source` „template“ mit einer dieser Vorlagen nehmen:

| Vorlage (`graphics.symbol`) | Bauteil | Anschlüsse |
| --- | --- | --- |
| `N-Kanal` | einzelner N-Kanal-MOSFET, jedes Gehäuse | G links, D oben, S unten |
| `P-Kanal` | einzelner P-Kanal-MOSFET, jedes Gehäuse | G links, S oben, D unten |
| `NPN` | einzelner Bipolartransistor NPN | B links, C oben, E unten |
| `PNP` | einzelner Bipolartransistor PNP | B links, E oben, C unten |

Die KI liefert nur die Pinbelegung in `datasheet_pins`: jede Nummer mit `G`, `D`, `S` oder `B`, `C`, `E`, auch Kühlfläche und mehrfache Pins. Das Programm setzt die Nummern in die Vorlage ein und legt mehrfache Pins übereinander. Üblich: SOT-23 1 G, 2 S, 3 D; TO-252 1 G, 2 D, 3 S; DFN-8 1 bis 3 S, 4 G, 5 D. Pinbelegung immer am Datenblatt bestätigen. Sichtbar: Referenz, Wert, `Package`.

## Footprint

| Package | Footprint |
| --- | --- |
| SOT-23 | `SOT-23` |
| SC-70 (SOT-323) | `SOT-323_SC-70` |
| TO-252 (DPAK) | `TO-252-2` |
| DFN-8/PDFN-8 3x3 | `Diodes_PowerDI3333-8` |
| DFN-8/PDFN-8 5x6 | `TDSON-8-1` |

Andere aus KiCad `Package_TO_SOT_SMD` oder `Package_SON`. Bei DFN die Padmaße vergleichen, die Bauformen der Hersteller unterscheiden sich.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

IGBT, JFET, Darlington, Doppel-MOSFETs und Transistoren mit eingebauten Widerständen haben keine Vorlage. Symbol aus KiCad `Transistor_IGBT`, `Transistor_FET` oder `Transistor_BJT` nehmen.

Bipolar: Name `Q_NPN_<Typ>` oder `Q_PNP_<Typ>`. Statt der MOSFET-Merkmale `Collector-Emitter Voltage`, `Collector Current`, `DC Current Gain` und `Collector-Emitter Saturation Voltage` angeben.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` und die Pinnummern aus dem Datenblatt ein und ergänzt die unsichtbaren Felder. Die KI bekommt nur die Namen der Vorlagen, nicht diesen Teil.

### N-Kanal

Quelle: `Transistor:Q_NMOS_2N7002K`, gleiches Schaltzeichen wie `Q_NMOS_AON7544`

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
			(at -3.302 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at 3.048 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
			)
		)
		(property "Package" "<Package>"
			(at 4.318 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(circle
				(center -0.889 0)
				(radius 2.794)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -2.286 0) (xy -3.556 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -2.286 1.905) (xy -2.286 -1.905))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 2.286) (xy -1.778 1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 0.508) (xy -1.778 -0.508))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 -1.27) (xy -1.778 -2.286))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 1.778) (xy 0.762 1.778) (xy 0.762 -1.778) (xy -1.778 -1.778))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0 2.54) (xy 0 1.778))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0 -2.54) (xy 0 0) (xy -1.778 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.524 0) (xy -0.508 0.381) (xy -0.508 -0.381) (xy -1.524 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(circle
				(center 0 -1.778)
				(radius 0.254)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(circle
				(center 0 1.778)
				(radius 0.254)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(polyline
				(pts (xy 0.381 0.381) (xy 1.143 0.381))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0.762 0.381) (xy 0.381 -0.254) (xy 1.143 -0.254) (xy 0.762 0.381))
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
			(pin input line
				(at -5.08 0 0)
				(length 1.27)
				(name "G"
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
				(at 0 3.81 270)
				(length 1.27)
				(name "D"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "3"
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
				(name "S"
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

### P-Kanal

Quelle: `Transistor:Q_PMOS_AO3401A`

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
			(at -3.302 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at 3.048 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
			)
		)
		(property "Package" "<Package>"
			(at 4.318 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(circle
				(center -0.889 0)
				(radius 2.794)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -2.286 0) (xy -3.556 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -2.286 1.905) (xy -2.286 -1.905))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 2.286) (xy -1.778 1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 0.508) (xy -1.778 -0.508))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 -1.27) (xy -1.778 -2.286))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 1.778) (xy 0.762 1.778) (xy 0.762 -1.778) (xy -1.778 -1.778))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0 -2.54) (xy 0 -1.778))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0 2.54) (xy 0 0) (xy -1.778 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -0.254 0) (xy -1.27 0.381) (xy -1.27 -0.381) (xy -0.254 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(circle
				(center 0 -1.778)
				(radius 0.254)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(circle
				(center 0 1.778)
				(radius 0.254)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(polyline
				(pts (xy 0.381 0.381) (xy 1.143 0.381))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 0.762 0.381) (xy 0.381 -0.254) (xy 1.143 -0.254) (xy 0.762 0.381))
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
			(pin input line
				(at -5.08 0 0)
				(length 1.27)
				(name "G"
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
				(at 0 3.81 270)
				(length 1.27)
				(name "S"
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
			(pin passive line
				(at 0 -3.81 90)
				(length 1.27)
				(name "D"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "3"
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

### NPN

Rahmen und Schrift wie „N-Kanal“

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
			(at -3.302 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at 3.048 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
			)
		)
		(property "Package" "<Package>"
			(at 4.318 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(circle
				(center -0.889 0)
				(radius 2.794)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -3.81 0) (xy -1.778 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 1.905) (xy -1.778 -1.905))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 0.635) (xy 0 1.778) (xy 0 2.54))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 -0.635) (xy 0 -1.778) (xy 0 -2.54))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -0.254 -1.615) (xy -0.795 -0.792) (xy -1.227 -1.464) (xy -0.254 -1.615))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type outline)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin input line
				(at -5.08 0 0)
				(length 1.27)
				(name "B"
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
				(at 0 3.81 270)
				(length 1.27)
				(name "C"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "3"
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
				(name "E"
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

### PNP

Rahmen und Schrift wie „P-Kanal“, Emitter oben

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
			(at -3.302 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at 3.048 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.889 0.889)
				)
			)
		)
		(property "Package" "<Package>"
			(at 4.318 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(circle
				(center -0.889 0)
				(radius 2.794)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -3.81 0) (xy -1.778 0))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 1.905) (xy -1.778 -1.905))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 0.635) (xy 0 1.778) (xy 0 2.54))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.778 -0.635) (xy 0 -1.778) (xy 0 -2.54))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -1.27 0.962) (xy -0.729 1.785) (xy -0.297 1.113) (xy -1.27 0.962))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type outline)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin input line
				(at -5.08 0 0)
				(length 1.27)
				(name "B"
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
				(at 0 3.81 270)
				(length 1.27)
				(name "E"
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
			(pin passive line
				(at 0 -3.81 90)
				(length 1.27)
				(name "C"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "3"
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
