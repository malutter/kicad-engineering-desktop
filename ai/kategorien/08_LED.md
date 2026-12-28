# Kategorie: LED

Bibliothek `LED`, Referenz `D`

## Zuordnung

LCSC-Kategorien mit „LED Indication“, „Light Emitting“ oder „RGB LEDs“.

## Name und Wert

`LED_<FARBE>_<Größe>`, z. B. `LED_GREEN_0603`. Gleiche Farbe und Größe vorhanden: Hersteller anhängen. RGB: `LED_RGB_CA_3528` (CA/CC = gemeinsame Anode/Kathode). Wert: `Green`, `RGB`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Mounting` | LCSC „Installation method“, sonst DB | `TOP` oder `SIDE` |
| `Configuration` (nur RGB) | DB | `common anode` |
| `Color` | LCSC „Illumination Color“ | `Blue` |
| `Wavelength` | LCSC „Peak Wavelength“ oder „Color Temperature“ | `469nm`, `6000…7000K` |
| `Luminous Intensity` | LCSC „Luminous Intensity“, Bereich und Messstrom aus DB | `70…175mcd@5mA` |
| `Forward Voltage` | LCSC „Voltage - Forward(Vf)“, Bereich aus DB | `2.6…3.1V` |
| `Forward Current (max)` | DB (LCSC nennt oft nur den Messstrom) | `25mA` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.6mm` |
| `Description` | Regel | `LED blue 0603, 469nm, 70…175mcd, Hubei KENTO Elec KT-0603B` |
| `ki_keywords` | Regel | `D LED 0603 blue KT-0603B` |

## Symbol

Das Schaltzeichen liegt fest und wird nie gezeichnet, auch nicht als Kasten mit Pins. Hat die Library kein passendes Symbol, `graphics.source` „template“ mit der Vorlage `Einfarbig` (Anschlüsse K, A) oder `RGB, gemeinsame Anode` (BK, GK, RK, A) nehmen. Die KI liefert nur die Pinbelegung in `datasheet_pins`, mit genau diesen Namen. Einfarbig ist meist Pin 1 Kathode, Pin 2 Anode, immer am Datenblatt prüfen. Sichtbar: Referenz, Wert, `Package`, `Mounting`.

## Footprint

`LED_0603_1608Metric`, `LED_0805_2012Metric`, 2835: `LED_OSRAM_DURIS-E-2835_3.5x2.8mm`. RGB-Gehäuse sind herstellerabhängig, Pads und Pinfolge vergleichen. Andere aus KiCad `LED_SMD`.

## 3D-Modell

KiCad-Modell gleicher Baugröße.

## Besonderheiten

LCSC „Forward Current“ war im geprüften Fall der Messstrom (5 mA), nicht der Höchstwert (25 mA). Nicht als `Forward Current (max)` übernehmen.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Einfarbig

Quelle: `LED:LED_BLUE_0603`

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
			(at 2.032 1.27 0)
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
			(at 0 -1.778 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at -1.27 2.286 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Mounting" "<Mounting>"
			(at -1.27 1.016 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(symbol "<Symbolname>_0_1"
			(polyline
				(pts
					(xy -0.889 -0.889) (xy -0.889 0.889)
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
					(xy 0.254 1.27) (xy -0.635 2.159) (xy -0.635 1.778) (xy -0.635 2.159) (xy -0.254 2.159)
				)
				(stroke
					(width 0.1524)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy 0.889 -0.889) (xy 0.889 0.889) (xy -0.889 0) (xy 0.889 -0.889)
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
					(xy 1.143 1.27) (xy 0.254 2.159) (xy 0.254 1.778) (xy 0.254 2.159) (xy 0.635 2.159)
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
			(pin passive line
				(at -2.54 0 0)
				(length 1.651)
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
				(at 2.54 0 180)
				(length 1.651)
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

### RGB, gemeinsame Anode

Quelle: `LED:LED_RGB_CA_3528`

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
			(at 1.778 4.572 0)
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
			(at -2.794 4.572 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
				)
			)
		)
		(property "Package" "<Package>"
			(at 0 -4.572 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 0.762 0.762)
				)
			)
		)
		(property "Mounting" "<Mounting>"
			(at 0 -6.096 0)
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
					(xy -3.81 2.54) (xy -0.889 2.54)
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
					(xy -3.81 0) (xy -0.889 0)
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
					(xy -3.81 -2.54) (xy -0.889 -2.54)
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
					(xy -0.889 1.651) (xy -0.889 3.429)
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
					(xy -0.889 -0.889) (xy -0.889 0.889)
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
					(xy -0.889 -3.429) (xy -0.889 -1.651)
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
					(xy 0.254 3.81) (xy -0.635 4.699) (xy -0.635 4.318) (xy -0.635 4.699) (xy -0.254 4.699)
				)
				(stroke
					(width 0.1524)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy 0.889 2.54) (xy 2.54 2.54)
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
					(xy 0.889 1.651) (xy 0.889 3.429) (xy -0.889 2.54) (xy 0.889 1.651)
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
					(xy 0.889 0) (xy 3.81 0)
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
					(xy 0.889 -0.889) (xy 0.889 0.889) (xy -0.889 0) (xy 0.889 -0.889)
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
					(xy 0.889 -2.54) (xy 2.54 -2.54)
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
					(xy 0.889 -3.429) (xy 0.889 -1.651) (xy -0.889 -2.54) (xy 0.889 -3.429)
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
					(xy 1.143 3.81) (xy 0.254 4.699) (xy 0.254 4.318) (xy 0.254 4.699) (xy 0.635 4.699)
				)
				(stroke
					(width 0.1524)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy 2.54 2.54) (xy 2.54 -2.54)
				)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(text "R"
				(at -1.778 3.175 0)
				(effects
					(font
						(size 0.635 0.635)
						(bold yes)
					)
				)
			)
			(text "G"
				(at -1.778 0.635 0)
				(effects
					(font
						(size 0.635 0.635)
						(bold yes)
					)
				)
			)
			(text "B"
				(at -1.778 -1.905 0)
				(effects
					(font
						(size 0.635 0.635)
						(bold yes)
					)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at -3.81 -2.54 0)
				(length 2.54)
				(name "BK"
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
			(pin passive line
				(at -3.81 0 0)
				(length 2.54)
				(name "GK"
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
				(at -3.81 2.54 0)
				(length 2.54)
				(name "RK"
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
