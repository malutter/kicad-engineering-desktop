# Kategorie: Shunt

Bibliothek `Shunt`, Referenz `R`

## Zuordnung

LCSC-Kategorie „Current Sense Resistors“. Vierpolige (Kelvin) entscheidet die KI.

## Name und Wert

Name `R_<Wert>_<Größe>_<Tol>_<Leistung>_SHUNT`, z. B. `R_5m_1206_1%_1W_SHUNT`. Wert: `5m`, `2m5`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Tolerance` | LCSC „Tolerance“ | `1%` |
| `Rated Current` | Regel: Wurzel aus Leistung durch Widerstand | `14.1A` (1 W, 5 mΩ) |
| `Technology` | DB, üblich | `Metal Alloy` |
| `Power` | LCSC „Power(Watts)“ | `1W` |
| `TCR` | LCSC „Temperature Coefficient“ | `±50ppm/°C` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-55…+170°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.70mm` |
| `Description` | Regel | `Resistor Shunt Metal Alloy 1 mΩ ±1% 2W 44.7A ±50ppm/°C 2512, JIERR JER2512F2R001L` |
| `ki_keywords` | Regel | `R res resistor shunt current sense 2512 1m JER2512F2R001L` |
| `ki_fp_filters` | Regel | `R_Shunt_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Sichtbar: Referenz, Wert, `Package`, `Power`.

## Footprint

Vorhanden: `R_Shunt_1206_3216Metric`, `R_Shunt_2512_6432Metric_LargeElectrode`. Das empfohlene Lötpad weicht bei Shunts oft vom Standard ab, deshalb mit dem Datenblatt vergleichen.

## 3D-Modell

KiCad `R_1206_3216Metric.step` oder `R_2512_6332Metric.step`.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Shunt

Quelle: `Shunt:R_5m_1206_1%_1W_SHUNT`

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
		(property "Power" "<Power>"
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
