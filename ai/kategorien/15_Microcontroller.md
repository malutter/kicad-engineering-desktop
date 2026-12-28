# Kategorie: Microcontroller

Bibliothek `Microcontroller`, Referenz `U`

## Zuordnung

LCSC-Kategorie „Microcontrollers“ und Funkmodule mit MCU.

## Name und Wert

Name und Wert sind Typ oder MPN, z. B. `ATmega328P-AU`.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| `Core` | LCSC „CPU Core“, „Core Size“ | `ARM Cortex-M0+ (32-bit)` |
| `Max Frequency` | LCSC „CPU Maximum Speed“ | `48MHz` |
| `Flash` | LCSC „Program Storage Size“ | `128KB` |
| `EEPROM`, `SRAM` | LCSC, sonst DB | `none`, `16KB` |
| `Supply Voltage` | LCSC „Voltage - Supply“ | `2.7…5.5V` |
| `GPIO`, `Interfaces`, `Timers` | DB, erste Seite | `38`, `USART, SPI, I2C (TWI)` |
| `ADC` | LCSC „ADC (Bit)“, Kanäle aus DB | `20 ch, 12-bit, 350 kS/s` |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+105°C` |
| `Height` | Vorlage bei gleicher Serie und Baugröße, sonst DB | `0.9mm` |
| `Description` | KI, kurz | `ARM Cortex-M0+ microcontroller 48 MHz, 256KB Flash, 32KB SRAM, USB 2.0 FS device/host, 52 GPIO, QFN-64 9x9` |

## Symbol

Reihenfolge: gleiche Typreihe in der Library, dann KiCad-Symbol, erst dann neu.

Neu heißt: Die KI liefert nur eine Pinliste mit Nummer, Name, Typ und Seite. Das Programm zeichnet daraus Rechteck und Pins, setzt Referenz und Wert in den Rahmen und hält ihn so klein wie möglich:
- Seiten und Reihenfolge nach „Pins eines neuen IC-Symbols anordnen“
- Gruppen links von oben: Versorgung mit VDDA und VREF, Reset, Quarz, danach Ports; ganz unten Boot- und Konfigurationspins mit Widerstand nach Masse
- Gruppen rechts von oben: USB und Debug-Schnittstelle, sofern sie eigene Pins haben, danach die übrigen Ports
- Ports nach Buchstabe und Nummer sortieren, je Port eine Gruppe. Einen Port nicht auf beide Seiten verteilen, wenn es sich vermeiden lässt
- Typ: `power_in`, `power_out`, `input`, `output`, `bidirectional`, `open_collector`, `passive`, `no_connect`
- mehrere Pins gleicher Funktion einzeln aufführen, Exposed Pad mit eigener Nummer

Sichtbar: Referenz, Wert.

## Footprint

Name nach Schema `<Familie>-<Pins>-1EP_<Maß>_P<Raster>_EP<Maß>`, z. B. `QFN-48-1EP_7x7mm_P0.5mm_EP5.45x5.45mm`. Aus der Library, sonst KiCad `Package_DFN_QFN`, `Package_QFP`, `RF_Module`. Weicht nur das Exposed Pad um wenige Zehntel ab, das melden und das Lötpad aus dem Datenblatt vergleichen.

## 3D-Modell

KiCad-Modell gleichen Namens (`.step`).

## Besonderheiten

Die Pinliste steht in der Tabelle „Pinout“ oder „Signal description“. Nur diese Seiten lesen, nicht die Beschreibung der Peripherie.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Eine feste Vorlage gibt es für diese Kategorie nicht. Das Programm zeichnet das Rechteck aus der Pinliste (Linie 0,254 mm, Hintergrundfüllung, Pinlänge 3,81 mm). Referenz und Wert stehen im Rahmen, Schriftgröße 1,778 mm, schwarz.
