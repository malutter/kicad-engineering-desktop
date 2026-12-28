# Kategorie: Peripherie

Bibliothek `Peripherie`, Referenz `U`

## Zuordnung

Alle übrigen ICs: Schnittstellen, Treiber, Sensoren, Verstärker, Speicher, Logik, RTC.

## Name und Wert

Name und Wert sind Typ oder MPN, z. B. `FT232RQ`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Supply Voltage` | LCSC „Voltage - Supply“ | `3.3…5.25V` |
| `Data Rate` | LCSC „Data Rate“, falls zutreffend | `3Mbaud` |
| zwei bis vier weitere Kennwerte | LCSC, je nach Art des ICs | `VCCIO` = `1.8…5.25V` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.9mm` |
| `Description` | KI, kurz | `USB to UART bridge, USB 2.0 full speed, 3 Mbaud, internal oscillator and EEPROM, QFN-32, FTDI FT232RQ` |

## Symbol

Reihenfolge: gleiche Typreihe in der Library, dann KiCad-Symbol, erst dann neu.

Neu heißt: Die KI liefert nur eine Pinliste mit Nummer, Name, Typ und Seite. Das Programm zeichnet daraus Rechteck und Pins, setzt Referenz und Wert in den Rahmen und hält ihn so klein wie möglich:
- Seiten und Reihenfolge nach „Pins eines neuen IC-Symbols anordnen“
- Gruppen links von oben: Versorgung mit Enable, Reset, Schnittstelle zum Microcontroller (SPI, I2C, UART), Steuereingänge; ganz unten Adress- und Einstellpins mit Widerstand nach Masse
- Gruppen rechts von oben: Pins für Abblockkondensatoren und Quarz, dann die Seite zur Last oder zum Stecker, z. B. Kanäle, Bus, Motor, zuletzt Meldungen (INT, FAULT)
- Mehrere gleiche Kanäle in gleicher Reihenfolge untereinander
- Typ: `power_in`, `power_out`, `input`, `output`, `bidirectional`, `open_collector`, `passive`, `no_connect`
- mehrere Pins gleicher Funktion einzeln aufführen, Exposed Pad mit eigener Nummer

Sichtbar: Referenz, Wert.

## Footprint

Name nach Schema `<Familie>-<Pins>-1EP_<Maß>_P<Raster>_EP<Maß>`, z. B. `QFN-32-1EP_5x5mm_P0.5mm_EP3.45x3.45mm`. Aus der Library, sonst KiCad `Package_SO`, `Package_DFN_QFN`, `Package_TO_SOT_SMD`, `Package_LGA`. Weicht nur das Exposed Pad um wenige Zehntel ab, das melden und das Lötpad aus dem Datenblatt vergleichen.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

Die Library enthält hier bisher nur ein Bauteil. Die Felder je IC-Art (Sensor, Treiber, Speicher) sollten wir ergänzen, sobald mehr Beispiele da sind.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Eine feste Vorlage gibt es für diese Kategorie nicht. Das Programm zeichnet das Rechteck aus der Pinliste (Linie 0,254 mm, Hintergrundfüllung, Pinlänge 2,54 mm). Referenz und Wert stehen im Rahmen, Schriftgröße 1,778 mm, schwarz.
