# Kategorie: Spannungsregler

Bibliothek `Spannungsregler`, Referenz `U`

## Zuordnung

LCSC-Oberkategorie „Power Management (PMIC)“: LDO, Schaltregler, Laderegler.

## Name und Wert

Name und Wert sind Typ oder MPN, z. B. `AP62600SJ-7`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| LDO: `Output Voltage` | LCSC „Output Voltage“ | `5.0V` |
| LDO: `Output Current` | LCSC „Output Current“ | `1A` |
| LDO: `Input Voltage (max)` | LCSC „Operating Voltage“ | `15V` |
| LDO: `Dropout` | DB | `1.3V@1A` |
| LDO: `Quiescent Current` | LCSC „Supply Current (Iq)“ | `5mA` |
| Schaltregler: `Input Voltage`, `Output Voltage`, `Output Current` | LCSC, sonst DB | `4.5…18V`, `0.6…7V (adjustable, Vref 0.6V ±1%)`, `6A` |
| Schaltregler: `Switching Frequency`, `Operating Mode`, `RDS(on)`, `Quiescent Current` | LCSC, sonst DB | `400kHz / 800kHz / 1.2MHz (FSEL)`, `PFM / USM / PWM (MODE)` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+125°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `1.8mm` |
| `Description` | KI, kurz, Pinbelegung bei bis zu 12 Pins | `LDO voltage regulator 5.0V 1A, SOT-223, AMS AMS1117-5.0` |

## Symbol

Reihenfolge: gleiche Typreihe in der Library, dann KiCad-Symbol, erst dann neu.

Neu heißt: Die KI liefert nur eine Pinliste mit Nummer, Name, Typ und Seite. Das Programm zeichnet daraus Rechteck und Pins, setzt Referenz und Wert in den Rahmen und hält ihn so klein wie möglich:
- Seiten und Reihenfolge nach „Pins eines neuen IC-Symbols anordnen“
- Gruppen links von oben: Eingang mit Enable, interne Versorgung (VCC, INTVCC), Takt und Synchronisation, Softstart und Kompensation, unten die Einstellpins mit Widerstand nach Masse
- Gruppen rechts von oben: Bootstrap mit Schaltknoten und Gate-Treibern, Ausgang, Strommessung (SENSE+, SENSE-), Rückkopplung (FB), Meldungen (PG)
- Bei mehreren Kanälen je Kanal eine eigene Folge dieser Gruppen
- Typ: `power_in`, `power_out`, `input`, `output`, `bidirectional`, `open_collector`, `passive`, `no_connect`
- mehrere Pins gleicher Funktion einzeln aufführen, Exposed Pad mit eigener Nummer

LDO mit VIN, GND, VOUT: Vorlage kopieren, Pinnummern anpassen. Sichtbar: Referenz, Wert.

## Footprint

Name nach Schema `<Familie>-<Pins>-1EP_<Maß>_P<Raster>_EP<Maß>`, z. B. `SOT-223-3_TabPin2`. Aus der Library, sonst KiCad `Package_TO_SOT_SMD`, `Package_DFN_QFN`, `Package_SO`. Weicht nur das Exposed Pad um wenige Zehntel ab, das melden und das Lötpad aus dem Datenblatt vergleichen.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Wird nur gebraucht, wenn die Library kein passendes Symbol hat. Das Programm setzt die Werte in `<…>` ein und ergänzt die unsichtbaren Felder. Dieser Teil geht nicht an die KI.

### LDO, 3-polig

Quelle: `Spannungsregler:AMS1117-5.0`, Rahmen und Schrift für Referenz und Wert vergrößert

```
(symbol "<Symbolname>"
		(exclude_from_sim no)
		(in_bom yes)
		(on_board yes)
		(in_pos_files yes)
		(duplicate_pin_numbers_are_jumpers no)
		(property "Reference" "<Reference>"
			(at 0 6.096 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.27 1.27)
					(color 0 0 0 1)
				)
			)
		)
		(property "Value" "<Value>"
			(at 0 3.81 0)
			(show_name no)
			(do_not_autoplace no)
			(effects
				(font
					(size 1.27 1.27)
					(color 0 0 0 1)
				)
			)
		)
		(symbol "<Symbolname>_0_1"
			(rectangle
				(start -8.89 7.62)
				(end 8.89 -2.54)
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
			(pin power_in line
				(at 0 -5.08 90)
				(length 2.54)
				(name "GND"
					(effects
						(font
							(size 0.889 0.889)
						)
					)
				)
				(number "1"
					(effects
						(font
							(size 0.889 0.889)
						)
					)
				)
			)
			(pin power_out line
				(at 11.43 0 180)
				(length 2.54)
				(name "VOUT"
					(effects
						(font
							(size 0.889 0.889)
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
			(pin power_in line
				(at -11.43 0 0)
				(length 2.54)
				(name "VIN"
					(effects
						(font
							(size 0.889 0.889)
						)
					)
				)
				(number "3"
					(effects
						(font
							(size 0.889 0.889)
						)
					)
				)
			)
		)
		(embedded_fonts no)
	)
```
