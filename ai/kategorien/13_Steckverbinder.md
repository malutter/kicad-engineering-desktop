# Kategorie: Steckverbinder

Bibliothek `Steckverbinder`, Referenz `J`

## Zuordnung

LCSC-Oberkategorie „Connectors“, ohne Batteriehalter.

## Name und Wert

Name `<Typ>_<Hersteller>_<MPN>`, z. B. `USB_C_HRO_TYPE-C-31-M-12`. Stiftleiste `PinHeader_1x10_P2.54mm`. Wert: `USB-C 2.0`, `Pin Header 1x10 THT`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Mounting` (Buchsen) | LCSC „Mounting Type“ | `Horizontal` oder `Vertical` |
| `Contacts` (Buchsen) | LCSC oder DB | `4P (USB 2.0)` |
| `Voltage Rating`, `Current Rating` (Buchsen) | LCSC „Voltage Rating“, „Current Rating“ | `40V`, `1A` |
| `Contact Plating`, `Contact Material` (Leisten, Faston) | LCSC, sonst DB | `Gold`, `Brass` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | LCSC „Height Above Board“, sonst DB | `6.6mm` |
| `Description` | KI, kurz | `DisplayPort receptacle, full size, 20 pin, right angle, SMD, FOXCONN 3VD51203-3D6A-7H` |
| `ki_keywords` | Regel | `J DisplayPort DP receptacle right angle SMD` |

## Symbol

Gleiche Schnittstelle vorhanden: Symbol kopieren, Pinbelegung vergleichen. Sonst KiCad `Connector` oder `Connector_Generic`. Rechteck mit Hintergrundfüllung, Signale rechts, Schirm als Pin `SH` links unten. Differenzielle Paare untereinander.

## Footprint

Stiftleisten `PinHeader_1x<NN>_P2.54mm_Vertical` aus KiCad `Connector_PinHeader_2.54mm`. Buchsen nur nach Hersteller und MPN, nie nach Aussehen. Kein Treffer in Library und KiCad: bei EasyEDA/LCSC über die LCSC-Nummer suchen. Erst wenn auch dort nichts passt, nach Datenblatt erstellen, vorher nachfragen.

## 3D-Modell

Aus dem Footprint, sonst nächstliegendes KiCad-Modell.

## Besonderheiten

Teuerste Gruppe nach den großen ICs, weil Footprints von Buchsen selten in KiCad liegen. Buchsenöffnung zeigt nach +Y, Platinenkante markieren.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Stiftleiste 1x10

Quelle: `Steckverbinder:PinHeader_1x10_P2.54mm`

```
(symbol "<Symbolname>"
		(pin_names
			(hide yes)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 0 14.224 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.524 1.524)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 0 90)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.27 1.27)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(rectangle
				(start -2.54 12.7)
				(end 2.54 -12.7)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type background)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at -6.35 11.43 0)
				(length 3.81)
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
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 8.89 0)
				(length 3.81)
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
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 6.35 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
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
			(pin passive line
				(at -6.35 3.81 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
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
			(pin passive line
				(at -6.35 1.27 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "5"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 -1.27 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "6"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 -3.81 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "7"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 -6.35 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "8"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 -8.89 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "9"
					(effects
						(font
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -6.35 -11.43 0)
				(length 3.81)
				(name ""
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "10"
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

### USB-A 2.0

Quelle: `Steckverbinder:USB_A_SHOUHAN_10.0-QHHTZB6.3`

```
(symbol "<Symbolname>"
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 0 10.16 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.778 1.778)
					(color 0 0 0 1)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 7.62 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.778 1.778)
					(color 0 0 0 1)
				)
			)
		)
		(property "Mounting" "<Mounting>"
			(at 0 5.588 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.016 1.016)
					(color 0 0 0 1)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(rectangle
				(start -12.7 12.7)
				(end 12.7 -12.7)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type background)
				)
			)
		)
		(symbol "<Symbolname>_1_1"
			(pin passive line
				(at 15.24 0 180)
				(length 2.54)
				(name "VBUS"
					(effects
						(font
							(size 1.27 1.27)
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
			(pin bidirectional line
				(at 15.24 -2.54 180)
				(length 2.54)
				(name "D-"
					(effects
						(font
							(size 1.27 1.27)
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
			(pin bidirectional line
				(at 15.24 -5.08 180)
				(length 2.54)
				(name "D+"
					(effects
						(font
							(size 1.27 1.27)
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
			(pin passive line
				(at 15.24 -7.62 180)
				(length 2.54)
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
							(size 1.016 1.016)
						)
					)
				)
			)
			(pin passive line
				(at -15.24 -7.62 0)
				(length 2.54)
				(name "SHIELD"
					(effects
						(font
							(size 1.27 1.27)
						)
					)
				)
				(number "SH"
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
