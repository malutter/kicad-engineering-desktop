# Kategorie: ELKO

Bibliothek `ELKO`, Referenz `C`

## Zuordnung

LCSC-Kategorien mit „Tantalum“, „Polymer“, „Electrolytic“ oder „Supercapacitor“.

## Name und Wert

Name `CP_<Wert>_<Spannung>_<Bauform>_<PolyTa|PolyAl|HybridAl|Al>`, z. B. `CP_100u_16V_D6.3x6_PolyAl`. Wert: `100u`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Tolerance` | LCSC „Tolerance“ | `20%` |
| `Max Working Voltage` | LCSC „Voltage Rating“ | `16V` |
| `Technology` | Regel aus der LCSC-Kategorie | `Tantalum Polymer`, `Aluminum Polymer`, `Hybrid Polymer Aluminum`, `Aluminum Electrolytic` |
| `DC Bias @3.3V` | Regel | `100%` |
| `ESR` | LCSC „Equivalent Series Resistance(ESR)“, sonst DB | `90mΩ` |
| `Ripple Current` | LCSC, falls vorhanden, sonst DB | `1000mA@100kHz` |
| `Lifetime` | LCSC, falls vorhanden, sonst DB | `2000h@105°C` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+105°C` |
| `Height` | aus der Bauform (`D6.3x7.7`), sonst DB | `1.90mm` |
| `Description` | Regel | `Capacitor polarized tantalum polymer 33 µF ±20% 16V 3528-B, Panasonic 16TQC33MYFB` |
| `ki_keywords` | Regel | `CP C cap capacitor polarized electrolytic tantalum polymer 3528-B 33u 16TQC33MYFB` |
| `ki_fp_filters` | Regel | `CP_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Pin 1 ist Plus. Sichtbar: Referenz, Wert, `Package`, `Max Working Voltage`.

## Footprint

| Package | Footprint |
| --- | --- |
| 2012-P | `CP_EIA-2012-12_Kemet-R` |
| 3216-A | `CP_EIA-3216-18_Kemet-A` |
| 3528-B | `CP_EIA-3528-21_Kemet-B` |
| D6.3x6 | `CP_Elec_6.3x5.9` |
| D6.3x7.7 | `CP_Elec_6.3x7.7` |
| D6.3x9 | `CP_Elec_6.3x9.9` |
| D10x10.2 | `CP_Elec_10x10` |
| D10x12.5 | `CP_Elec_10x12.5` |
| D12.5 THT | `CP_Radial_D12.5mm_P5.00mm` |

Andere aus KiCad `Capacitor_Tantalum_SMD`, `Capacitor_SMD` oder `Capacitor_THT`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

Polung am Datenblatt prüfen: Bei Tantal markiert der Strich Plus, bei Aluminium-Elkos Minus.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Gepolter Kondensator

Quelle: `ELKO:CP_33u_16V_3528_PolyTa`

```
(symbol "<Symbolname>"
		(pin_numbers
			(hide yes)
		)
		(pin_names
			(offset 0.254)
		)
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(property "Reference" "<Reference>"
			(at -1.524 2.04 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "Value" "<Value>"
			(at -1.524 -1.524 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify right)
			)
		)
		(property "Package" "<Package>"
			(at 1.524 -1.524 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Max Working Voltage" "<Max Working Voltage>"
			(at 1.524 1.524 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify left)
			)
		)
		(symbol "<Symbolname>_0_1"
			(rectangle
				(start -1.524 0.762)
				(end 1.524 0.381)
				(stroke
					(width 0.254)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(rectangle
				(start -1.524 -0.381)
				(end 1.524 -0.762)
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
					(xy -1.27 1.524) (xy -0.508 1.524)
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
					(xy -0.889 1.905) (xy -0.889 1.143)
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
				(at 0 3.81 270)
				(length 3.048)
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
				(length 3.048)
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
