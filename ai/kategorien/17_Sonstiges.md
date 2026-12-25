# Kategorie: Sonstiges

Bibliothek `(Rückfrage)`, Referenz `je nach Bauteil`

## Zuordnung

Alles, was in keine andere Datei passt: Spulen, Übertrager, Relais, Filter, Summer.

## Name und Wert

Kein festes Schema. Das Programm fragt vor dem Aufruf der KI nach der Bibliothek.

## Merkmale

Quelle: **LCSC** = Kennwert der LCSC-Abfrage, **Regel** = berechnet oder fest, **Vorlage** = vom Vorlagensymbol, **DB** = Datenblatt (nur hier braucht es die KI).

| Feld | Quelle | Beispiel |
| --- | --- | --- |
| Merkmale | alle LCSC-Kennwerte mit englischem Namen übernehmen |  |
| `Operating Temperature` | LCSC „Operating Temperature“, sonst DB | `-40…+85°C` |
| `Height` | LCSC, sonst DB | `4mm` |
| `Description` | KI, kurz |  |

## Symbol

KiCad-Symbol aus `Device`, `Relay`, `Transformer` oder `Filter`.

## Footprint

KiCad-Bibliothek nach Hersteller und MPN durchsuchen, z. B. `Inductor_SMD`.

## 3D-Modell

Aus dem Footprint.

## Besonderheiten

Kommen mehrere Bauteile derselben Art zusammen, lohnt sich eine eigene Kategoriedatei, z. B. für Leistungsspulen.

<!-- ENDE DES TEILS FÜR DIE KI -->

## Nur für das Programm: Symbolvorlage

Keine Vorlage.
