# Kategorie: Diode

Bibliothek `Diode`, Referenz `D`

## Zuordnung

LCSC-Kategorien „Single Diodes“, „Schottky“, „TVS Diodes“, „ESD“, Gleichrichter. LEDs gehören in `LED`.

## Name und Wert

`D_Schottky_<Typ>`, `D_TVS_<Typ>`, doppelt `D_Schottky_x2_CommonAnode_BAS40-06`. Wert ist der Typ, z. B. `B5819W`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Reverse Voltage` | LCSC „Voltage - DC Reverse (Vr) (Max)“ | `40V` |
| `Forward Current` | LCSC „Current - Rectified“ | `1A` |
| `Forward Voltage` | LCSC „Voltage - Forward(Vf@If)“ | `600mV@1A` |
| `Surge Current` | LCSC „Non-Repetitive Peak Forward Surge Current“ | `9A` |
| TVS: `Standoff Voltage` | LCSC „Reverse Stand-Off Voltage (Vrwm)“ | `5V` |
| TVS: `Breakdown Voltage`, `Clamping Voltage` | LCSC „Voltage - Breakdown“, „Clamping Voltage“ | `6V`, `14V` |
| TVS: `Peak Pulse Current`, `Peak Pulse Power` | LCSC „Peak Pulse Current (Ipp)“, „Peak Pulse Power Dissipation (Ppp)“ | `22A (8/20us)`, `300W (8/20us)` |
| TVS: `Polarity` | LCSC „Polarity“ | `Unidirectional` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+125°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `1.1mm` |
| `Description` | Regel, Pinbelegung ab 3 Pins | `Schottky diode 40V 200mA SOT-23 (pin 1 A, pin 3 K, pin 2 NC), R+O BAS40` |
| `ki_keywords` | Regel | `D diode schottky SOD-123 B5819W` |

## Symbol

Das Schaltzeichen liegt fest und wird nie gezeichnet, auch nicht als Kasten mit Pins. Hat die Library kein Symbol gleicher Art **und** gleicher Pinbelegung, `graphics.source` „template“ mit einer dieser Vorlagen nehmen:

| Vorlage (`graphics.symbol`) | Anschlüsse |
| --- | --- |
| `Schottky, zweipolig`, `Gleichrichter, zweipolig`, `Zener, zweipolig`, `TVS, unidirektional` | K, A |
| `TVS, bidirektional` | ohne Polung |
| `Doppelt, gemeinsame Anode` | K1, K2, A |
| `Doppelt, gemeinsame Kathode` | A1, A2, K |

Kleinsignal- und Schaltdioden nehmen `Gleichrichter, zweipolig`. Die KI liefert nur die Pinbelegung in `datasheet_pins`, mit genau diesen Namen. Das Programm setzt die Nummern in die Vorlage ein. Zweipolig: Pin 1 Kathode, Pin 2 Anode. SOT-23 und andere mehrpolige Gehäuse: Pinbelegung immer am Datenblatt ablesen. Sichtbar: Referenz, Wert.

## Footprint

| Package | Footprint |
| --- | --- |
| SOD-123 | `D_SOD-123` |
| SOD-523 | `D_SOD-523` |
| SMA (DO-214AC) | `D_SMA` |
| SMB-FL | `D_SMB-FL` |
| SOT-23 | `SOT-23` |

Andere aus KiCad `Diode_SMD` oder `Package_TO_SOT_SMD`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

Bidirektionale TVS haben keine Kathode. ESD-Arrays, Brückengleichrichter und Dioden in Reihe haben keine Vorlage, Symbol aus KiCad `Diode`, `Power_Protection` oder `Diode_Bridge` nehmen.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` und die Pinnummern aus dem Datenblatt ein und ergänzt die unsichtbaren Felder. Die KI bekommt nur die Namen der Vorlagen, nicht diesen Teil.

### Schottky, zweipolig

Quelle: `Diode:D_Schottky_B5819W`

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
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 -2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -1.778 0.762) (xy -1.778 1.27) (xy -1.27 1.27) (xy -1.27 -1.27) (xy -0.762 -1.27) (xy -0.762 -0.762)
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
					(xy 1.27 -1.27) (xy 1.27 1.27) (xy -1.27 0) (xy 1.27 -1.27)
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
				(at -3.81 0 0)
				(length 2.54)
				(name "K"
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
				(at 3.81 0 180)
				(length 2.54)
				(name "A"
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

### Gleichrichter, zweipolig

Rahmen und Schrift wie „Schottky, zweipolig“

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
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 -2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts (xy -1.27 1.27) (xy -1.27 -1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 1.27 -1.27) (xy 1.27 1.27) (xy -1.27 0) (xy 1.27 -1.27))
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
				(at -3.81 0 0)
				(length 2.54)
				(name "K"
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
				(at 3.81 0 180)
				(length 2.54)
				(name "A"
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

### Zener, zweipolig

Rahmen und Schrift wie „Schottky, zweipolig“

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
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 -2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts (xy -0.762 1.27) (xy -1.27 1.27) (xy -1.27 -1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 1.27 -1.27) (xy 1.27 1.27) (xy -1.27 0) (xy 1.27 -1.27))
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
				(at -3.81 0 0)
				(length 2.54)
				(name "K"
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
				(at 3.81 0 180)
				(length 2.54)
				(name "A"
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

### TVS, unidirektional

Quelle: `Diode:D_TVS_ESD5Z5V0`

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
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 -2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -0.762 1.27) (xy -1.27 0.762) (xy -1.27 -0.762) (xy -1.778 -1.27)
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
					(xy 1.27 -1.27) (xy 1.27 1.27) (xy -1.27 0) (xy 1.27 -1.27)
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
				(at -3.81 0 0)
				(length 2.54)
				(name "K"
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
				(at 3.81 0 180)
				(length 2.54)
				(name "A"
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

### TVS, bidirektional

Rahmen und Schrift wie „Schottky, zweipolig“, ohne Polung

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
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 -2.54 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts (xy 0.508 1.27) (xy 0 0.762) (xy 0 -0.762) (xy -0.508 -1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy -2.54 1.27) (xy -2.54 -1.27) (xy 0 0) (xy -2.54 1.27))
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts (xy 2.54 1.27) (xy 2.54 -1.27) (xy 0 0) (xy 2.54 1.27))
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
				(at -3.81 0 0)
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
				(at 3.81 0 180)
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

### Doppelt, gemeinsame Anode

Quelle: `Diode:D_Schottky_x2_CommonAnode_BAS40-06`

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
			(at 0 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -5.08 0) (xy 5.08 0)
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
					(xy -4.318 0.762) (xy -4.318 1.27) (xy -3.81 1.27) (xy -3.81 -1.27) (xy -3.302 -1.27) (xy -3.302 -0.762)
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
					(xy -1.27 -1.27) (xy -1.27 1.27) (xy -3.81 0) (xy -1.27 -1.27)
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
					(xy 0 0) (xy 0 -2.54)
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
				(center 0 0)
				(radius 0.381)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(polyline
				(pts
					(xy 1.27 1.27) (xy 1.27 -1.27) (xy 3.81 0) (xy 1.27 1.27)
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
					(xy 4.318 -0.762) (xy 4.318 -1.27) (xy 3.81 -1.27) (xy 3.81 1.27) (xy 3.302 1.27) (xy 3.302 0.762)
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
				(at -5.08 0 0)
				(length 1.27)
				(name "K1"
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
				(length 1.27)
				(name "K2"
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
				(at 0 -2.54 90)
				(length 1.27)
				(name "A"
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

### Doppelt, gemeinsame Kathode

Quelle: `Diode:D_Schottky_x2_CommonCathode_BAS40-05`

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
			(at 0 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -5.08 0) (xy 5.08 0)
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
					(xy -3.81 1.27) (xy -3.81 -1.27) (xy -1.27 0) (xy -3.81 1.27)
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
					(xy -0.762 -0.762) (xy -0.762 -1.27) (xy -1.27 -1.27) (xy -1.27 1.27) (xy -1.778 1.27) (xy -1.778 0.762)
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
					(xy 0 0) (xy 0 -2.54)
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
				(center 0 0)
				(radius 0.381)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
			(polyline
				(pts
					(xy 0.762 0.762) (xy 0.762 1.27) (xy 1.27 1.27) (xy 1.27 -1.27) (xy 1.778 -1.27) (xy 1.778 -0.762)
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
					(xy 3.81 -1.27) (xy 3.81 1.27) (xy 1.27 0) (xy 3.81 -1.27)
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
				(at -5.08 0 0)
				(length 1.27)
				(name "A1"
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
				(length 1.27)
				(name "A2"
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
				(at 0 -2.54 90)
				(length 1.27)
				(name "K"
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
