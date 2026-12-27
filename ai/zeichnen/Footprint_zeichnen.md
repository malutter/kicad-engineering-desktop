# Footprint zeichnen

Geht nur mit, wenn Library, KiCad auf dem PC, KiCad online und EasyEDA/LCSC nichts Passendes haben und der Nutzer das Zeichnen freigegeben hat.

## 1. Maße

1. Das empfohlene Lötpad („Land Pattern“, „Recommended Footprint“, „Suggested Pad Layout“) der bestellten Gehäusevariante verwenden. Es kann auch in einem eigenen Gehäusedokument des Herstellers stehen.
2. Vor dem Zeichnen notieren: Pinzahl, Raster, Padbreite und Padlänge, Abstand der Padreihen, Körper mit Toleranz, Exposed Pad, Bohrungen, Einheit (mm oder inch).
3. Klären, ob ein Maß von Padmitte zu Padmitte, innen oder außen gemessen ist. Bei Außenmaß `A` und Padlänge `L` liegt die Padmitte bei `(A - L) / 2`.
4. Fehlt ein empfohlenes Lötpad, die Pads aus den Anschlussmaßen herleiten: an den Fußspitzen etwa 0,3 mm Überstand, seitlich etwa 0,05 mm. Bei QFN und DFN mit dem ähnlichsten KiCad-Footprint vergleichen. Immer als „unsicher“ melden.

## 2. Lage

- Ansicht von oben auf die Platine. In KiCad zeigt +X nach rechts und **+Y nach unten**.
- SMD: Ursprung in der Körpermitte. THT: wie beim ähnlichsten vorhandenen Footprint.
- Pin 1 bei ICs oben links, Zählung gegen den Uhrzeigersinn. Zeigen die mitgegebenen Footprints der Library eine andere Drehung, gilt diese. Raster, Maße und Padnummern kommen immer aus dem Datenblatt, nie aus dem Vorbild.
- Buchsen: Die Öffnung zeigt nach +Y, die Platinenkante ist mit „PCB edge“ markiert.

## 3. Pads

- SMD: `roundrect` mit `roundrect_rratio 0.25` auf `F.Cu`, `F.Mask`, `F.Paste`.
- THT: `*.Cu` und `*.Mask`, Pad 1 `rect`, übrige `circle` oder `oval`. Bohrung nach Datenblatt, sonst Stiftdurchmesser plus 0,2 bis 0,3 mm. Restring mindestens 0,25 mm.
- Langlöcher: `(drill oval <x> <y>)`.
- Schirm und Haltelaschen heißen `SH`. Reine Führungslöcher sind `np_thru_hole` mit leerer Nummer.
- Exposed Pad: höchste Nummer, `(property pad_prop_heatsink)`, nur `F.Cu` und `F.Mask`. Die Paste kommt als mehrere kleine Pads mit leerer Nummer nur auf `F.Paste`, zusammen 50 bis 80 % der Fläche.
- Mehrere Pads mit gleicher Nummer sind erlaubt, wenn sie im Bauteil verbunden sind, z. B. beim Taster.

## 4. Linien und Texte

| Lage | Linie | Inhalt |
| --- | --- | --- |
| `F.Fab` | 0,1 mm | Körper im Nennmaß, Ecke an Pin 1 abgeschrägt oder anders markiert, `${REFERENCE}` in der Mitte |
| `F.SilkS` | 0,12 mm | Körper mit 0,11 mm Abstand, an den Pads unterbrochen, Pin 1 markiert |
| `F.CrtYd` | 0,05 mm | geschlossen um Pads und Körper, 0,25 bis 0,3 mm Abstand |

- Bestückungsdruck hält mindestens 0,2 mm Abstand zur Padkante.
- `Reference` über dem Bauteil auf `F.SilkS`, `Value` darunter auf `F.Fab`, je 1 mm hoch und 0,15 mm dick. `${REFERENCE}` bei kleinen Teilen kleiner.

## 5. Name und Beschreibung

- Name `<Hersteller oder Typ>_<Gehäuse>_<Maße>_P<Raster>`, z. B. `Diodes_V-QFN2030-12_TypeA_2x3mm_P0.5mm`
- `descr` nennt Hersteller, Gehäuse, Pinzahl, Maße und die Quelle des Lötpads mit Revision oder Link.
- `attr smd` oder `attr through_hole`

## 6. Muster

```
(footprint "<Name>"
	(version 20241229)
	(generator "pcbnew")
	(generator_version "9.0")
	(layer "F.Cu")
	(descr "<Gehäuse, Maße, Quelle des Lötpads>")
	(tags "<Stichwörter>")
	(property "Reference" "REF**"
		(at 0 -2.6 0)
		(layer "F.SilkS")
		(effects (font (size 1 1) (thickness 0.15)))
	)
	(property "Value" "<Name>"
		(at 0 2.6 0)
		(layer "F.Fab")
		(effects (font (size 1 1) (thickness 0.15)))
	)
	(attr smd)
	(duplicate_pad_numbers_are_jumpers no)
	(fp_line (start -0.6 -1.5) (end 1 -1.5) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
	(fp_line (start -1.11 1.76) (end -1.11 1) (stroke (width 0.12) (type solid)) (layer "F.SilkS"))
	(fp_rect (start -1.45 -1.95) (end 1.45 1.95) (stroke (width 0.05) (type solid)) (fill no) (layer "F.CrtYd"))
	(fp_text user "${REFERENCE}" (at 0 0 0) (layer "F.Fab") (effects (font (size 0.5 0.5) (thickness 0.08))))
	(pad "1" smd roundrect (at -0.45 -0.5) (size 1.4 0.35) (layers "F.Cu" "F.Mask" "F.Paste") (roundrect_rratio 0.25))
	(pad "2" thru_hole circle (at 2 0) (size 1.5 1.5) (drill 0.95) (layers "*.Cu" "*.Mask") (remove_unused_layers no))
	(embedded_fonts no)
	(model "${KICAD_LIBRARY}/3dmodels/<Bibliothek>.3dshapes/<Modell>.step"
		(offset (xyz 0 0 0))
		(scale (xyz 1 1 1))
		(rotate (xyz 0 0 0))
	)
)
```

Das Muster zeigt nur je ein Beispiel für Linie, SMD-Pad und THT-Pad.

## 7. Prüfung

- Nachrechnen: Raster, Abstand der Padreihen und Gesamtmaß aus den fertigen Koordinaten zurückrechnen und mit der Zeichnung vergleichen.
- Pads überlappen sich nicht, Padnummern stimmen mit den Pins überein.
- Bild ansehen: Pin 1 an der richtigen Ecke, Zählrichtung richtig, nicht gespiegelt, Druck nicht auf Pads.
- Jede Abweichung korrigieren und das Bild noch einmal ansehen.
