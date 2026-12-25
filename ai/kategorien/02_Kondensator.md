# Kategorie: Kondensator

Bibliothek `Kondensator`, Referenz `C`

## Zuordnung

LCSC-Kategorie „Ceramic Capacitors“ (MLCC, SMD). Folie, Arrays, Trimmer und bedrahtete Typen entscheidet die KI.

## Name und Wert

Name `C_<Wert>_<Spannung>_<Größe>_<Dielektrikum>`, z. B. `C_100n_16V_0402_X7R`. Wert: `100n`, `4u7`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Tolerance` | LCSC „Tolerance“ | `10%` |
| `Max Working Voltage` | LCSC „Voltage Rating“ | `16V` |
| `Technology` | LCSC „Temperature Coefficient“ | `X7R`, `X5R`, `C0G` (LCSC: NP0) |
| `DC Bias @3.3V` | Regel: C0G `100%`, sonst `n/a`, falls keine Kurve vorliegt | `66%` |
| `Operating Temperature` | Regel aus dem Dielektrikum, falls LCSC nichts nennt | X7R, C0G `-55…+125°C`, X5R `-55…+85°C` |
| `Height` | Vorlage nur bei gleicher Serie, Baugröße **und** Kapazität, sonst DB | `0.50mm` |
| `Description` | Regel | `Capacitor MLCC 100 pF ±5% 50V C0G 0201, YAGEO CC0201JRNPO9BN101` |
| `ki_keywords` | Regel | `C cap capacitor MLCC ceramic 0201 100p C0G CC0201JRNPO9BN101` |
| `ki_fp_filters` | Regel | `C_*` |

## Symbol

Vorhandenes Symbol der Bibliothek kopieren, nur Name und Feldwerte ändern. Sichtbar: Referenz, Wert, `Package`, `Max Working Voltage`.

## Footprint

`C_<Zoll>_<Metrisch>Metric`. Vorhanden: 0201, 0402, 0603, 0805, 1206, 1210. Andere aus KiCad `Capacitor_SMD`.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

Die Bauhöhe hängt bei gleicher Baugröße von der Kapazität ab, deshalb nicht blind aus einem anderen Wert übernehmen.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### Kondensator

Quelle: `Kondensator:C_100p_50V_0201_C0G`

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
			(at -1.524 -1.016 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify right)
			)
		)
		(property "Value" "<Value>"
			(at -1.524 1.016 90)
			(effects
				(font
					(size 1.016 1.016)
				)
				(justify left)
			)
		)
		(property "Package" "<Package>"
			(at 1.524 -1.016 90)
			(effects
				(font
					(size 0.762 0.762)
				)
				(justify right)
			)
		)
		(property "Max Working Voltage" "<Max Working Voltage>"
			(at 1.524 1.016 90)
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
					(xy -1.524 0.508) (xy 1.524 0.508)
				)
				(stroke
					(width 0.381)
					(type default)
				)
				(fill
					(type none)
				)
			)
			(polyline
				(pts
					(xy -1.524 -0.508) (xy 1.524 -0.508)
				)
				(stroke
					(width 0.381)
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
				(length 3.302)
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
				(length 3.302)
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
