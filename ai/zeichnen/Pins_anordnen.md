# Pins eines neuen IC-Symbols anordnen

Geht bei Spannungsreglern, Microcontrollern und Peripherie mit. Die Reihenfolge gilt bei Widerspruch: erst Abschnitt 1, dann die mitgegebenen ICs der Library, dann die Gruppen der Kategorie.

## 1. Feste Regeln

1. Links und rechts oben stehen die Pins der allgemeinen Beschaltung: Versorgung, Enable, Pins für Abblockkondensatoren interner Spannungen, Bootstrap, Quarz.
2. Reset-Eingänge stehen links.
3. Links unten stehen Pins, die sehr wahrscheinlich einen Widerstand nach Masse bekommen, z. B. RT, ILIM, ISET, PROG und Pins zum Einstellen von Adresse oder Betriebsart. Nennt das Datenblatt dort keinen Widerstand, gehört der Pin zu seiner Funktion.
4. Masse und Exposed Pad stehen unten.
5. Oben am Rahmen stehen keine Pins, auch nicht die Versorgung.

## 2. Gruppen

- Eingänge und Steuerpins links, Ausgänge und Lastseite rechts.
- Pins mit gemeinsamer Funktion stehen direkt untereinander, z. B. USB D+ und D-, SPI, I2C, UART.
- Vor jeder neuen Gruppe `gap` auf true setzen. Einzelne Pins ohne Partner in einer Gruppe sammeln, damit der Rahmen klein bleibt.
- Links und rechts etwa gleich viele Pins, sofern die festen Regeln das zulassen.
- Vorbilder aus der Library: gleiche Funktion, gleiche Seite, gleiche Reihenfolge, gleiche Gruppen.
