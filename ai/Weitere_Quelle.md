# Weitere Bezugsquelle

Geht statt der Kategoriedatei mit, wenn eine 2. oder 3. Quelle eingetragen wird.

Ein gleichwertiges Teil eines anderen Herstellers bekommt **kein eigenes Symbol**, sondern zusätzliche Felder am vorhandenen Symbol. Es gibt höchstens drei Quellen. `n` ist 2 oder 3:

`Manufacturer n`, `MPN n`, `LCSC n`, `Mouser n`, `Datasheet n` (optional), `Datasheet URL n`, `Price LCSC n (EUR, <N> pcs)`, `Stock n (LCSC)`, `Price Mouser n (EUR, <N> pcs)`, `Stock n (Mouser)`, `Lifecycle n`

- Vorher am Datenblatt vergleichen: Gehäuse, Pinbelegung, elektrische Werte. Abweichungen nennen. Passt Gehäuse oder Pinbelegung nicht, nicht eintragen.
- Hauptquelle und andere Quellen bleiben unverändert.
- Felder ohne bestätigten Wert weglassen. Das Datenblatt wie gewohnt in `datasheets/<Bibliothek>/` ablegen.
- Bei mehreren Quellen zeigt `Datasheet` auf den Ordner `datasheets/<Bibliothek>/<Symbol>/` mit Kopien aller Datenblätter. Das trägt das Programm ein. Es übernimmt dabei `Datasheet n` und entfernt das Feld aus dem Symbol, dort bleiben nur der Ordner und die Links `Datasheet URL`, `Datasheet URL 2` und `Datasheet URL 3`.
