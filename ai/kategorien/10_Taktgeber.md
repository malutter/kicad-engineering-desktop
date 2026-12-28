# Kategorie: Taktgeber

Bibliothek `Taktgeber`, Referenz `Y`, Oszillatoren `X`

## Zuordnung

LCSC-Kategorien „Crystals“, „Ceramic Resonators“ (Y) und „Oscillators“ (X).

## Referenz

| Präfix | Stichwort in der LCSC-Kategorie |
| --- | --- |
| `X` | oscillator |
| `Y` | crystal, resonator |

## Name und Wert

Quarz `XTAL_16MHz_3225_12pF`, Resonator `RES_8MHz_3213`, Oszillator `OSC_50MHz_3225`. Wert: `16MHz`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Frequency` | LCSC „Frequency“ | `16MHz` |
| `Load Capacitance` | LCSC „Load Capacitance“ (Quarz, Resonator) | `9pF`, `15pF (built-in)` |
| `Frequency Tolerance` | LCSC „Normal temperature Frequency Tolerance“ | `±10ppm` |
| `Frequency Stability` | LCSC „Frequency Stability“ | `±20ppm` |
| `ESR` (Quarz) | LCSC „Equivalent Series Resistance(ESR)“ | `50Ω` |
| `Aging`, `Resonant Impedance`, `Series` (Resonator) | DB | `±0.1%`, `40Ω max` |
| `Output`, `Supply Voltage`, `Supply Current` (Oszillator) | LCSC „Output Type“, „Voltage - Supply“, „Current - Supply“; Spannungsbereich aus DB | `CMOS, 15pF`, `1.62…3.63V`, `10mA max` |
| `Enable`, `Start-up Time` (Oszillator) | DB | `Tri-state (OE high or open = output on)`, `5ms max` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.7mm` |
| `Description` | Regel | `Crystal 16 MHz ±10ppm, CL 9pF, SMD 3225-4P, YXC X322516MLB4SI` |
| `ki_keywords` | Regel | `Y crystal quartz 16MHz 3225 9pF` |

## Symbol

Vorlage gleicher Bauart und Pinzahl kopieren. Quarz 4-polig: 1 und 3 Quarz, 2 und 4 GND. Oszillator: 1 OE, 2 GND, 3 OUT, 4 VDD. Sichtbar: Referenz, Wert, `Package`.

## Footprint

`Crystal_SMD_3225-4Pin_3.2x2.5mm`, `Crystal_SMD_2016-4Pin_2.0x1.6mm`, `Crystal_SMD_3215-2Pin_3.2x1.5mm`, `Oscillator_SMD_3225-4Pin_3.2x2.5mm`, `Oscillator_SMD_2016-4Pin_2.0x1.6mm`, `Resonator_SMD_Murata_CSTNE-3Pin_3.2x1.3mm`, `Resonator_SMD_Murata_CSTCR_4.5x2x1.15mm`. Andere aus KiCad `Crystal` oder `Oscillator`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Quarz, 4-polig

Quelle: `Taktgeber:XTAL_16MHz_3225_9pF`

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
			(at 0 5.842 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 4.318 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 0 2.794 0)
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
					(xy -1.905 1.27) (xy -1.905 -1.27)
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
				(start -1.143 1.778)
				(end 1.143 -1.778)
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
					(xy 1.905 1.27) (xy 1.905 -1.27)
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
				(length 1.905)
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
				(at 0 -3.81 90)
				(length 1.778)
				(name "GND"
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
				(at 3.81 0 180)
				(length 1.905)
				(name "3"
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
				(length 1.778)
				(hide yes)
				(name "GND"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "4"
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

### Quarz, 2-polig

Quelle: `Taktgeber:XTAL_32.768kHz_3215_12.5pF`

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
			(at 0 5.842 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 4.318 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 0 2.794 0)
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
					(xy -1.905 1.27) (xy -1.905 -1.27)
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
				(start -1.143 1.778)
				(end 1.143 -1.778)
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
					(xy 1.905 1.27) (xy 1.905 -1.27)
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
				(length 1.905)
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
				(at 3.81 0 180)
				(length 1.905)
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

### Resonator

Quelle: `Taktgeber:RES_8MHz_3213`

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
			(at 0 5.842 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 4.318 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 0 2.794 0)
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
					(xy -1.905 1.27) (xy -1.905 -1.27)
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
				(start -1.143 1.778)
				(end 1.143 -1.778)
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
					(xy 1.905 1.27) (xy 1.905 -1.27)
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
					(xy -5.08 0) (xy -1.905 0)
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
					(xy 1.905 0) (xy 5.08 0)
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
					(xy -3.81 0) (xy -3.81 -1.524)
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
					(xy -4.826 -1.524) (xy -2.794 -1.524)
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
					(xy -4.826 -2.286) (xy -2.794 -2.286)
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
					(xy -3.81 -2.286) (xy -3.81 -3.81)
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
				(center -3.81 0)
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
				(pts
					(xy 3.81 0) (xy 3.81 -1.524)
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
					(xy 2.794 -1.524) (xy 4.826 -1.524)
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
					(xy 2.794 -2.286) (xy 4.826 -2.286)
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
					(xy 3.81 -2.286) (xy 3.81 -3.81)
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
				(center 3.81 0)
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
				(pts
					(xy -3.81 -3.81) (xy 3.81 -3.81)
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
				(center 0 -3.81)
				(radius 0.254)
				(stroke
					(width 0)
					(type default)
				)
				(fill
					(type outline)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at -7.62 0 0)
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
				(at 0 -6.35 90)
				(length 2.54)
				(name "GND"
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
				(at 7.62 0 180)
				(length 2.54)
				(name "3"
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

### Oszillator

Quelle: `Taktgeber:OSC_8MHz_2016`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 1.016 8.128 0)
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
			(at 1.016 6.35 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "Package" "<Package>"
			(at 1.016 -6.35 0)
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
			(rectangle
				(start -7.62 5.08)
				(end 7.62 -5.08)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type background)
				)
			)
			(polyline
				(pts
					(xy -6.35 2.032) (xy -5.715 2.032) (xy -5.715 3.302) (xy -4.445 3.302) (xy -4.445 2.032) (xy -3.175 2.032)
					(xy -3.175 3.302) (xy -2.54 3.302)
				)
				(stroke
					(width 0.1524)
					(type default)
				)
				(fill
					(type none)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin input line
				(at -10.16 0 0)
				(length 2.54)
				(name "OE"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
				(number "1"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin power_in line
				(at 0 -7.62 90)
				(length 2.54)
				(name "GND"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
				(number "2"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin output line
				(at 10.16 0 180)
				(length 2.54)
				(name "OUT"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
				(number "3"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin power_in line
				(at 0 7.62 270)
				(length 2.54)
				(name "VDD"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
				(number "4"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
		)
		(embedded_fonts no)
	)
```
