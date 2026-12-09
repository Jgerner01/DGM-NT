# DGM-NT – Digitales Geländemodell (Rust)

Neubau des Programms DGM (Delphi, `dgmx.exe`) in Rust mit egui. Dieselben Dateien (GM0, GM1, GM2, GM9, GMG),
dazu stufenloser Vektor-Zoom, Autospeichern und ein Modellvergleich.

## Funktionen

- **Dateien:** liest und schreibt die Projektdateien des Originals (GM0/GM1/GM2/GM9/GMG); Autospeichern alle 60 s
  (`<Projekt>.dgmnt.json`), Rückgängig/Wiederholen; ein- und mehrteilige GeoTIFF-Höhenraster lassen sich als GM1 exportieren; XYZ-Höhendateien werden mit
  automatischer Nummerierung als GM1 geschrieben, wahlweise nur ein Ausschnitt, und gleich als Projekt oder zweites Modell eingelesen.
- **Hintergrundbilder:** bis zu 10 geokodierte TIFF-Bilder (z. B. Orthophotos DOP20 verschiedener Jahrgänge) ganz
  oder als Ausschnitt unter das Modell legen und je Bild ein- und ausschalten – beim Vergleichen und wahlweise
  überall; Transparenz von Bild und Modell per Schieberegler neben den Zoom-Werkzeugen; Ausschnitt als neues GeoTIFF speichern.
- **DXF-Zeichnungen:** bis zu 10 DXF-Dateien (z. B. ALKIS-Auszug) als eigene Ebenen über das Modell legen; ihre Layer
  sind als Unterlayer einzeln schaltbar; Ausschnitt nach dem Koordinatenfenster der Parameter (oder Projektbereich,
  eigene Koordinaten) und Speichern als DXF, wahlweise mit den Farbflächen (Schraffuren, Flächen) als farbige SOLID.
  Der DXF-Export der Bildschirmdarstellung nimmt die Zeichnungen wahlweise mit ihren Farbflächen mit.
- **Ebenendatei:** welche Bilder und DXF-Zeichnungen geladen sind (mit Ausschnitt, Schaltern, ausgeschalteten
  Unterlayern und Transparenz), steht in `DGM-NT-Ebenen.json` im Projektordner – unabhängig vom Modell; beim Öffnen
  eines Projekts in diesem Ordner wird alles wieder geladen.
- **Modell:** Vermaschung mit Bruchkanten, Umring und Inringen, glatte Modellfläche ohne Überschwingen, Höhenlinien
  mit Zähllinien und Beschriftung, Höhenfarben mit Schummerung, 3D-Ansicht, bemaßte Längs- und Querprofile (PDF auf A4/A3/Rolle, überhöhtes DXF), Volumen über Bezugshöhe.
- **Bearbeiten:** editierbare Punkttabelle (bis 10 000 Punkte), Punkt in der Karte wählen und ändern, Höhe eines
  Modells von Hand angleichen und als eigenständige Kopie aller Projektdateien speichern; Bruchkanten und Umring
  werden zusätzlich als eigene Textdateien (`<Projekt>_Bruchkanten.txt`, `<Projekt>_Umring.txt`) gespeichert und
  lassen sich einzeln wieder einlesen.
- **Versionen:** beliebig viele benannte Stände eines Modells mit Bemerkung speichern (je Version eine vollständige
  Kopie aller Projektdateien in `<Projekt>_Versionen/`), wiederherstellen, als zweites Modell vergleichen oder löschen.
- **Analyse – Modellvergleich:** zweites Modell einlesen, gemeinsamer Umring, Auftrags- und Abtragsvolumen aus
  Dreiecksprismen (mit Auflockerungsfaktoren, Standard 1,1 und 1,5), Höhenunterschied als Farbschema und Isolinien,
  Differenzmodell als GM1 speichern; das zweite Modell lässt sich mit einem Schieber in der Höhe verschieben und
  verschoben als eigenständige Kopie speichern.
- **Ausgabe:** vektorbasierte PDF-Druckausgabe auf A4 (hoch oder quer, Rahmen, Legende, Maßstab, Nordpfeil) und
  DXF-Export der Bildschirmdarstellung; Schriften, Kreise und Farben stehen in der Parameterdatei (GM0, Zeilen 38–55).

Die Regeln und Werte aus dem Original sowie die Beschreibung aller neuen Verfahren stehen in
[app/MECHANICS.md](app/MECHANICS.md).

## Bauen

```
cd app
cargo build --release
cargo test --release
```

Die Programmdatei liegt danach in `app/target/release/dgm-nt.exe`. Die Release-Datei auf GitHub ist unsigniert;
Windows-Systeme mit Smart App Control oder SmartScreen können sie blockieren oder warnen.

## Hinweis

Auf dem Branch `master` dieses Repositorys liegt ein älteres C#/WPF-Projekt (Tag `v0.01`). Dieser Branch (`rust`)
enthält die Rust-Neuentwicklung.
