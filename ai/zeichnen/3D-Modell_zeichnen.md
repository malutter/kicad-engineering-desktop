# 3D-Modell zeichnen

Geht nur mit, wenn weder der gewählte Footprint noch KiCad noch EasyEDA/LCSC ein brauchbares Modell liefert. Vorher das nächstliegende KiCad-Gehäuse prüfen: Passen Körper und Höhe, dieses nehmen und die Abweichung melden.

## Regeln

- Vereinfachtes Modell als `.wrl` (VRML V2.0), gleicher Name wie der Footprint.
- Eine Einheit entspricht 2,54 mm, also jedes Maß in mm durch 2,54 teilen.
- Die Y-Achse ist gegenüber dem Footprint gespiegelt: `y_wrl = -y_footprint / 2.54`. Z zeigt nach oben, die Platine liegt bei `z = 0`.
- Körper und Anschlüsse als Quader in den Maßen des Datenblatts, die Höhe ist das Maximalmaß.
- THT-Stifte gehen unter `z = 0`, etwa 3 mm oder wie im Datenblatt.
- Farben: dunkler Kunststoff `0.15 0.15 0.15`, heller Kunststoff `0.9 0.9 0.88`, Metall `0.8 0.8 0.78`.
- Pin 1 auf dem Körper markieren, wenn das Bauteil dort eine Markierung hat.
- Im Footprint `offset 0`, `scale 1`, `rotate 0`.

## Muster für einen Quader

Reihenfolge der acht Punkte: zuerst unten, dann oben, jeweils `(x1 y1) (x2 y1) (x1 y2) (x2 y2)`. Die Flächenliste ist immer gleich. Beispiel: Körper 2 × 3 × 0,8 mm.

```
#VRML V2.0 utf8
Shape {
 appearance Appearance { material Material { diffuseColor 0.15 0.15 0.15 specularColor 0.3 0.3 0.3 shininess 0.4 } }
 geometry IndexedFaceSet { creaseAngle 0.6 coord Coordinate { point [ -0.3937 -0.5906 0.0000, 0.3937 -0.5906 0.0000, -0.3937 0.5906 0.0000, 0.3937 0.5906 0.0000, -0.3937 -0.5906 0.3150, 0.3937 -0.5906 0.3150, -0.3937 0.5906 0.3150, 0.3937 0.5906 0.3150 ] } coordIndex [ 0,2,3,1,-1, 4,5,7,6,-1, 0,1,5,4,-1, 2,6,7,3,-1, 0,4,6,2,-1, 1,3,7,5,-1 ] }
}
```

## Prüfung

Körpermaß und Höhe zurückrechnen, Anschlüsse liegen auf den Pads, Pin 1 liegt an derselben Ecke wie im Footprint.
