# DGM-NT – Werte und Regeln aus dem Original (dgmx.exe)

Quellen: Ghidra-Dekompilierung von `C:\dgm\dgmx.exe` (Delphi, 32 bit), das Handbuch
`Handbuch DGM.pdf`, die Steuerdatei `dgm.sys` und die Projektdateien in `C:\dgm\daten`.
Werte mit „estimated" wurden im Code gesucht, aber nicht eindeutig gefunden.

## Parameterdatei GM0 (gelesen in 0x51322c)

Zeile für Zeile; Vorgaben, falls die Datei fehlt (aus demselben Code):

| Zeile | Bedeutung | Vorgabe |
|---|---|---|
| 1 | Abstand Höhenlinien (m) | 10.0 |
| 2 | max. Dreieckseite (m) – im Code quadriert verwendet | 100.0 |
| 3 | min. Dreieckswinkel (gon) | 5.0 |
| 4 | Dreiecksunterteilung (0..15, Ganzzahl) | 10 |
| 5 | Skalierung X,Y | 1.0 |
| 6 | Skalierung H | 1.0 |
| 7–10 | Fenster: Rechts-/Hochwert links unten, rechts oben | 0, 0, 10, 10 |
| 11–12 | Höhe unten / oben | 0, 0 |
| 13 | Nachkomma Höhen | 2 |
| 14 | Nachkomma Zähllinien | 0 |
| 15 | Maßstabszahl Plott | 1000 |
| 16, 17 | (Plotwerte, Bedeutung offen) | 2.0, 3.0 |
| 18 | Rand Zeichnung (mm) | 20.0 |
| 19 | Abstand Gitterkreuze (mm) | 100.0 |
| 20 | Ausdünnung (mm) | 0.05 |
| 21 | Mindestabstand Höhenlinienpunkte (mm) | 2.0 |
| 22 | Trennzeichen Punktnummer (Text) | leer |
| 23 | Glättung (ein Zeichen, '0'..'9', 10 = Akima) | '0' |
| 24 | Pfad | – |
| 25–37 | CAD-Ebenen (Layer) 11..23 | 11..23 |

## Weitere Dateien

- **GM1**: `Punktbezeichnung Rechtswert Hochwert Höhe [Code]`, durch Leerzeichen/Tabs getrennt (Handbuch).
- **GeoTIFF → GM1 (neu):** Das Menü „Datei → GEO-TIFF in GM1 umwandeln…“ liest einbandige
  GeoTIFF-Höhenraster mit Pixelmaßstab/Tiepoint oder Transformationsmatrix. Es wird jeweils das erste Rasterband
  verwendet, NoData und nicht endliche Höhenwerte werden ausgelassen. Die Rechts-/Hochwerte beziehen sich auf die
  Pixelmitten (außer bei `PixelIsPoint`); projizierte Fuß-Einheiten werden in Meter umgerechnet, geografische
  Gradwerte werden abgewiesen. Mehrere Dateien werden in der Auswahlreihenfolge in eine gemeinsame GM1 geschrieben,
  mit je eigener Punktzählung und Namen `Kachel_Punkt` (z. B. `2_15`). Für mehrere Dateien müssen die projizierten
  EPSG-Kennungen übereinstimmen bzw. auf allen Dateien fehlen.
- **XYZ → GM1 (neu in 0.7.4, Module `xyz.rs`, `app/xyz_ui.rs`):** Daten → Einlesen „XYZ → GM1“ (auch unter
  Vergleichen → Modell). Liest eine oder mehrere XYZ-Dateien (`Rechtswert Hochwert Höhe` je Zeile, z. B. DGM1).
  Trennzeichen Leerzeichen/Tab, Komma oder Semikolon, Dezimalkomma bei Leerzeichen-/Semikolontrennung; Kommentare
  (`#`, `;`, `//`), Leer- und Kopfzeilen werden übergangen und gezählt.
  - Spalten `X Y Z` oder `Nr X Y Z`, aus den ersten Datenzeilen erkannt (erste Spalte keine Zahl, oder der
    betragsgrößte der ersten vier Werte – der Hochwert – steht an dritter Stelle → `Nr X Y Z`), umschaltbar.
  - **Automatische Nummerierung** (`X Y Z`): fortlaufend ab einer Startnummer (Vorgabe 1) über alle gewählten Dateien,
    gezählt werden nur die geschriebenen Punkte im Ausschnitt; die Nummern bleiben eindeutig und rein numerisch.
    Nummern aus der Datei (`Nr X Y Z`) bekommen bei mehreren Dateien das Präfix `Datei_` (wie GEO-TIFF-Kacheln).
  - **Ausschnitt** (Rechteck, Ränder eingeschlossen): ganze Datei, Bereich des geladenen Projekts mit Rand
    (Vorgabe 10 m), Koordinatenfenster der Parameter oder eigene Koordinaten. Nur Punkte im Ausschnitt werden
    geschrieben (z. B. 1 000 000 Punkte einer 1-km-Kachel → rund 4 100 Punkte um ein 63 × 66-m-Projekt, 0,7 s).
  - Ausgabe wie GEO-TIFF → GM1 (`Nr R H Z`, drei Nachkommastellen, CR/LF), atomar geschrieben; die GM1 des
    geladenen Projekts und die XYZ-Dateien selbst werden nicht überschrieben. Ohne Punkt im Ausschnitt: Fehler.
  - **Danach gleich einlesen:** als Projekt öffnen, als zweites Modell laden (Vergleichen; nur bis 50 000 Punkte)
    oder nur speichern.
- **GM2** Bruchkanten: ein Punktname pro Zeile, jedes Polygon endet mit `#`, weiche mit `##` (Handbuch).
- **GM9** Umring/Inringe (Leseroutine 0x50793c): Punktnamen je Zeile, eine Gruppe endet mit `#`
  (Konstante 0x507e60) oder Dateiende. Erste Gruppe = Umring (max. 8000 Punkte), jede weitere = Inring
  (max. 100 Punkte, höchstens 16). Ein wiederholter Schlusspunkt wird verworfen.
  Laut Anwender: Umring im Uhrzeigersinn, Inring gegen den Uhrzeigersinn – der Neubau ordnet neu
  gezeichnete Ringe nach dieser Drehrichtung zu und schreibt sie so.
- **GMG** Grundriss: wie GM2.
- **PRJ**: Delphi-ShortStrings (Name, Nummer, Beschreibung, Ort, Straße, Bearbeiter, Pfade, Datum).

## dgm.sys (Voreinstellungen)

- identische Punkte: Abstand < **0.05 m** (Zeile 14) → nicht verwendet.
- Abstand zu Bruchkante 0.10 m (Zeile 15).
- Farben (CADdy-Nummern): Punktsymbole 1 rot, Punktnummern 1 rot, Höhe 6 cyan, Umring 5 magenta,
  Höhenlinien 2 grün, Zähllinien 3 gelb, Bruchkanten 11 braun, Gitter 4 blau, Dreiecke 6 cyan.
  Der Neubau nimmt für Höhenlinien Brauntöne (besser lesbar auf der Höhenfarbe).

## Zoom im Original (0x51ef48 „größer")

- Vergrößert nur das Bildschirm-Bitmap: Faktor +1.0 je Klick (Konstante 0x51f134 = 1.0),
  bis der Faktor 2.9 erreicht (Konstante 0x51f128) → höchstens 3-fach, unscharf (Bitmap).
- „Ausschnitt": Fenster neu zeichnen; Cursortasten schieben um die halbe Ausdehnung, Strg+Klick zentriert.

**Neu:** Vektorzeichnung bei jedem Bild; stufenloser Zoom am Mauszeiger (Mausrad, Faktor 1.25 je Raste,
weich animiert), 0.0001 … 20000 Bildpunkte je Meter; Ziehen verschiebt; Doppelklick ×2; Rechteck-Ausschnitt;
Cursortasten und Strg+Klick wie im Original; feste, scharfe Linienbreiten; Punkt- und Textdichte passt sich
dem Zoom an; Übersichtskarte, Maßstabsleiste, Nordpfeil; Höhenfarben mit Schummerung.

## Autospeichern (neu, im Original nicht vorhanden – Handbuch „Ende": Ungespeichertes geht verloren)

- Alle **60 s** (einstellbar 0–3600 s) nach einer Änderung und beim Beenden.
- Datei `<Projekt>.dgmnt.json` im Datenordner, atomar geschrieben, vorheriger Stand als `.bak`.
- Beim Öffnen wird dieser Stand geladen, wenn er neuer als die GM1 ist. Die GM-Dateien werden nur auf
  ausdrücklichen Befehl geschrieben. Rückgängig/Wiederholen bis 40 Schritte.

## Modellfläche (Neubau, nach Vorgabe des Anwenders)

### Was das Original rechnet (gelesen in 0x50b8c8, Aufruf aus 0x4d4358)

- Punkt-Höhe `0x50b8c8(Unterteilung, &Dreieck, &z, x, y)`: Dreieck suchen (0x50b4d4, zuletzt
  gefundenes Dreieck zuerst, sonst alle der Reihe nach, max. 50000), dann
  - Unterteilung = 0: eben, `z = z1 + (z2−z1)·u + (z3−z1)·v` (lokale Dreieckskoordinaten u, v).
  - Unterteilung ≠ 0: Polynom 5. Grades je Dreieck, `z = Σ p[i][j]·u^i·v^j` mit i+j ≤ 5,
    aus Höhe, 1. und 2. Ableitungen (zx, zy, zxx, zxy, zyy) an den drei Ecken; Koeffizienten
    mit den Konstanten 2, 1, 0.5, 20, 8, 12, 3, −30, 14, 30, 16, 6, 2.5, −2, 4, 5 (Gleitkommatabelle
    0x50cba8–0x50cbe4). Das ist die bivariate Quintik-Interpolation nach Akima (1978).
  - Ecken an einer Bruchkante (Kennung je Ecke): die 2. Ableitungen werden 0 gesetzt und die
    1. Ableitungen ersetzt (aus der Neigung des ebenen Dreiecks, abgeleitet, nicht Stelle für Stelle
    geprüft).
  - Die Koeffizienten werden je Dreieck zwischengespeichert (Tabelle hinter 0x53132c).
- Akimas Quintik ist C1-stetig über die Kanten, kann im Inneren aber überschwingen.

### Neubau (Vorgabe des Anwenders, geht vor)

Der Anwender wünscht eine hyperbolische Unterteilung: glatte Kanten, im Inneren kein Übersteuern,
besondere Behandlung von Bruchkanten und Rand. Umsetzung:

- Neigung je Punkt: gewichtete Ausgleichsebene durch die Nachbarn (Gewicht 1/d²).
- An harten Bruchkanten: Neigung je Seite nur aus den Dreiecken derselben Seite.
- Am Rand: Neigung × 0.5; Randkanten: Wölbungsgrenze × 0.5.
- Kante i–j: kubische Hermite-Wölbung gegenüber der Geraden, begrenzt durch
  `bound · tanh(Wölbung / bound)` mit `bound = 0.5·|Δz| + 0.05·Länge·min(|g_i|,|g_j|)`.
- Dreiecksinneres: rationale Mischung der drei Kantenwölbungen, Gewicht `(b_i·b_j)² / Σ` → im Inneren
  nur konvexe Mischung, kein Übersteuern. Harte Bruchkanten bleiben gerade (Knick im Modell).
- Unterteilung 0 = eben (lineare Interpolation), 1..15 = gewölbte Fläche mit Teilung der Seiten (Handbuch).
- Einheitliche Teilung (`Params::sub_steps`, ab 0.7.1): 0 → 1 (eben), sonst der eingestellte Wert, **mindestens 2**
  (bei 1 würden nur die Ecken abgetastet: gewölbte Punkthöhen und Profile, aber eckige Höhenlinien). Dieselbe Teilung
  gilt für Höhenlinien, Höhenfarben/Schummerung (nur bei sehr vielen Dreiecken automatisch verringert, höchstens
  3 Mio. Eckpunkte), Volumen über Bezugshöhe und – wahlweise – den Modellvergleich.
- Das zweite Gelände im Profil folgt dem Hauptmodell (gewölbt, wenn dort die Unterteilung ≠ 0 ist).

## Höhenlinien

- Lineare Interpolation in den Subdreiecken (Handbuch), Verkettung der Teilstücke.
- Ausdünnung: mittlerer Punkt fällt, wenn Dreieckshöhe < Ausdünnung (mm × Maßstab/1000);
  nicht, wenn die Sehne > 10 × Mindestabstand (estimated für „wesentlich überschritten").
- Glättung 0 keine, 1 kubischer Spline, 2..7 Spline mit abnehmender Ausrundung (Spannung (g−1)·0.14),
  8/9 ausgleichender Spline (2 bzw. 4 Eckenschnitte, 9 weiter von den Punkten), 10 Akima (Handbuch).
- Zähllinien: jede **5.** Linie – belegt durch die vom Original geschriebenen Beschriftungsdateien
  (da-dgm1.gms: 372.5, 377.5 … bei 0.5 m; Diplomarbeit.gms: 650/700 bei 10 m; METZKA.gms: 0.1-Schritte bei 0.02 m).
- Beschriftung der Zähllinien (Vorgabe des Anwenders): etwa alle **20 %** der größten Ausdehnung, jeweils an
  die am schwächsten gekrümmte Stelle in der Nähe verschoben (Suche ±40 % des Abstands), Linie unter der
  Zahl unterbrochen, Schrift immer lesbar aufgerichtet.

## Vermaschung

- Delaunay-Dreiecke mit Bruchkanten, Umring und Inringen als Zwangskanten (Original: „kleinste
  Dreieckseitensumme" – anderes Verfahren, ähnliches Ergebnis; estimated).
- Dreiecke mit Seite > max. Dreieckseite fallen weg (außer Zwangskanten); außerhalb Umring / innerhalb
  Inring fallen weg; schmale Randdreiecke mit Winkel < min. Dreieckswinkel (gon) werden wiederholt entfernt.

## Volumen

Prismenmethode gegen eine waagrechte Bezugshöhe (Handbuch), getrennt nach über / unter der Bezugshöhe,
mit Schnitt der Dreiecke an der Bezugsebene; Dreiecke werden dafür wie die Höhenlinien unterteilt (gleiche Teilung).

## Analyse – Modellvergleich (neu, nicht im Original; Menü „Analyse“, Modul `compare.rs`)

Vorgabe des Anwenders: zweites Geländemodell einlesen, Überschneidung in x/y prüfen, gemeinsamer Umring,
Höhen jeweils aus dem eigenen Modell interpoliert, Schnittkante, Volumen aus Dreiecksprismen, Auflockerung,
Höhenunterschied als Farbschema und Isolinienbild.

- **Einlesen:** GM1 des zweiten Modells (GM0/GM2/GM9 daneben werden mitgelesen; fehlt die GM0, gelten die
  Parameter des aktuellen Modells). Das zweite Modell wird mit den üblichen Regeln vermascht.
- **Rollen:** *Bestand* = aktuelles Modell, *Neu* = zweites Modell (nur Rollen; „tauschen“ kehrt das Vorzeichen um).
  `dz = Neu − Bestand`. **Auftrag** = dz > 0 (Neu über Bestand), **Abtrag** = dz < 0.
- **Interpolation:** linear in den Dreiecken (wie Unterteilung 0), unabhängig von der Dreiecksunterteilung.
- **Überlagerung:** jedes Dreieck des einen Modells wird mit jedem Dreieck des anderen geschnitten (konvexe
  Polygone). Jede Teilfläche liegt damit in genau einem Dreieck jedes Modells; die Punkte und Kanten des einen
  Modells sind im anderen eingerechnet, die Höhen kommen aus dem jeweiligen Modell. Bruchkanten sind Dreieckskanten
  und bleiben erhalten. Das entspricht einer gemeinsamen Vermaschung mit allen Kanten beider Modelle als Zwangskanten.
- **Gemeinsamer Umring:** Teile der Ränder beider Netze, die den gemeinsamen Bereich begrenzen.
- **Extrapolation** nur, wo die Ränder weniger als **0.10 m** auseinander liegen: das Randdreieck wird höchstens
  10 cm über den Rand fortgesetzt (Ebene des Randdreiecks), und nur dort, wo das andere Modell innerhalb dieser
  10 cm nach außen endet. Bei größerem Abstand wird der Umring auf das kleinere Modell zurückgenommen.
- **Schnittkante:** wo dz = 0 durch eine Teilfläche läuft, wird sie dort geteilt (Punkte auf der Schnittkante);
  jede Teilfläche ist danach ganz Auftrag oder ganz Abtrag.
- **Volumen:** Prisma je Teilfläche = Fläche × dz im Schwerpunkt (exakt, da dz linear). Summe der Prismen Neu
  minus Summe der Prismen Bestand über dem Umring = Auftrag − Abtrag (im Test geprüft).
  Prüfungen: versetzte Ebenen, sich kreuzende Ebenen (je 12 500 m³, Schnittkante 100 m) und Ränder 5 cm / 50 cm
  auseinander (mit / ohne Extrapolation) ergeben die exakten Werte.
- **Auflockerung:** DGM-Parameter `loosen_cut` (Abtrag, Vorgabe **1.1**) und `loosen_fill` (Auftrag, Vorgabe **1.5**);
  jede Volumenangabe zeigt das Originalvolumen (fest) und das aufgelockerte Volumen. Die Faktoren stehen im
  Parameterdialog und im Autospeicherstand; die GM0 des Originals bleibt unverändert (das alte Programm kennt sie nicht).
- **Darstellung** auf dem gemeinsamen Netz (Vektor, scharf bei jedem Zoom): Höhenunterschied als Farbschema
  (rot = Abtrag, blau = Auftrag, stufenlos oder gestuft) und/oder Isolinien (Abstand und Farbbereich automatisch
  oder einstellbar, Schnittkante schwarz, jede 5. Linie beschriftet); Auftrag/Abtrag als Klassenkarte mit Legende,
  Balkendiagramm und Tabelle (Fläche und Volumen je Dicke-Klasse).

## Ausgabe: Differenzmodell (GM1), Druckausgabe (PDF), DXF (neu; Menü „Analyse“, Module `export.rs`, `scene.rs`, `pdf.rs`)

### Differenzmodell als GM1
- Punkte = alle Eckpunkte der Teilflächen des gemeinsamen Netzes (Punkte beider Modelle im gemeinsamen Umring,
  Umringpunkte, Punkte auf der Schnittkante), auf 1 mm zusammengefasst; Höhe = `dz = Neu − Bestand` (3 Nachkommastellen).
  Punkte auf der Schnittkante (dz = 0) tragen den Code `SK`. Namen `D1`, `D2` …; Zeile wie die GM1 des Originals
  (`Name Rechtswert Hochwert Höhe [Code]`, cp1252).

### Gemeinsame Szene
PDF und DXF entstehen aus derselben Szene (`scene::Scene`), die aus der Bildschirmdarstellung aufgebaut wird:
sichtbarer Ausschnitt, eingeschaltete Ebenen (Farbflächen, Gitter, Dreiecke, Höhenlinien mit Beschriftung, Umring,
Grundriss, Bruchkanten, Punkte mit Nummer und Höhe) und – wenn gezeigt – die Analyse (Differenzfarben, Isolinien,
Schnittkante, gemeinsamer Umring). Größen (Linienbreite, Schrifthöhe, Kreisradius) sind mm auf dem Papier.
Höhenlinienbeschriftungen unterbrechen die Linie. Punktbeschriftungen erscheinen nur, wo sie auf dem Papier Platz
haben (mittlerer Punktabstand > 9 mm).

### Parameter für den Export (Parameterdatei GM0, Zeilen 38–56; neu)
Das alte Programm liest nur 37 Zeilen, die zusätzlichen Zeilen ändern an dessen Verhalten nichts.

| Zeile | Bedeutung | Vorgabe |
|---|---|---|
| 38 | Radius der Punktkreise (mm Papier) | 0.6 |
| 39 | Schrifthöhe Punktnummer (mm) | 1.5 |
| 40 | Schrifthöhe Punkthöhe (mm) | 1.5 |
| 41 | Schrifthöhe Zähllinien (mm) | 2.0 |
| 42 | Schrifthöhe Gitter/Koordinaten (mm) | 2.0 |
| 43–55 | CAD-Farbnummern (CADdy 1..12): Punktsymbole, Punktnummern, Punkthöhen, Umring, Höhenlinien, Zähllinien, Bruchkanten, Gitter, Dreiecke, Grundriss, Abtrag, Auftrag, Schnittkante | 1, 1, 6, 5, 2, 3, 11, 4, 6, 7, 9, 12, 7 |
| 56 | Rechengrenze (Punkte): darüber sind Vermaschung, Höhenlinien und Analysen abgeschaltet; Vorgabe 100000 | 100000 |

Die Vorgaben der Farben entsprechen `dgm.sys` (siehe oben). Zusätzlich gelten aus der Parameterdatei die CAD-Ebenen
(Zeilen 25–37) und der Abstand der Gitterkreuze (Zeile 19, mm Papier). Die Bedeutung der Zeilen 16/17
(„Plotwerte“ 2.0 und 3.0) ist unbekannt und wird nicht verwendet.
Ebenenzuordnung (Index in Zeile 25–37): 1 Punktsymbole, 2 Gitter, 3 Punktnummern, 4 Punkthöhen, 5 Umring,
6 Höhenlinien, 7 Zähllinien, 8 Grundriss, 9 Höhenlinienbeschriftung, 10 Bruchkanten, 11 Differenz (Analyse),
12 Dreiecke, 13 Farbflächen.

### DXF-Export der Bildschirmdarstellung
- Ausschnitt = sichtbarer Kartenausschnitt; Maße in mm Papier × (N/1000) = Meter mit N = Maßstabszahl Plott der
  Parameterdatei (Zeile 15) oder dem im Dialog eingegebenen Wert.
- Farben aus den CAD-Farbnummern der Parameterdatei: ACI-Nummer (Gruppe 62, näherungsweise) und die Echtfarbe der
  CADdy-Farbe (Gruppe 420). Höhenlinien und Differenzlinien als 3D-Polylinien (Höhe bzw. dz als Z).
- Punkte als Kreise (Radius aus der Parameterdatei), Texte mit Schrifthöhen aus der Parameterdatei, Gitterkreuze
  mit Koordinatenbeschriftung. Farbflächen optional als SOLID-Dreiecke in Echtfarbe.

### Druckausgabe (PDF, A4)
- Vektorbasiert (Pfade, Text in Helvetica, Farbflächen als PDF-Gouraud-Netze), keine Rasterbilder.
- Ein Rahmen simuliert das Blatt auf dem Bildschirm; mit Zoom und Verschieben wird der Ausschnitt gewählt, gedruckt
  wird der Bereich im schwarzen Rahmen (WYSIWYG). Maßstab 1:N = 1000 · (Bildschirmpunkte je mm Blatt) / (Bildschirmpunkte je m);
  der Dialog zeigt ihn, kann ihn setzen („Normmaßstab“ rundet auf 1:500, 1:1000 …) und das Modell einpassen.
- Hoch- oder Querformat. Rand mindestens 10 mm rundum; zusätzlich ein Legendenstreifen (Vorgabe 45 mm unten bei
  Hochformat, 60 mm rechts bei Querformat, einstellbar).
- Im Streifen: Titel, Legende (Höhen- bzw. Neigungsfarben, Höhenlinienabstand; bei einer Analyse Differenzfarbleiste,
  Klassen und Volumen mit Original- und aufgelockertem Wert), Maßstab 1:N, Maßstabsleiste, Nordpfeil, Datum.
- Geprüft: Aufbau und Inhalt mit einem unabhängigen PDF-Parser (lopdf) und Tests (Seitengröße, Ränder, Beschnitt der
  Zeichenfläche, Legende, Maßstab, Nordpfeil). Die Darstellung selbst wurde in dieser Umgebung nicht von einem
  PDF-Betrachter gerendert.

### Nachtrag: Punktbeschriftung, Gitter, Menü „Datei“
- **Punktbeschriftung im DXF:** jeder Punkt bekommt Nummer und Höhe, je auf einer eigenen Ebene (Parameterdatei Zeile 27
  Punktnummern, Zeile 28 Punkthöhen; Kreise Zeile 25). Die Nummer steht rechts oberhalb des Punkts (0,9 mm rechts,
  Unterkante knapp über der Höhe), die Höhe rechts vom Punkt (0,9 mm, mittig in der Höhe des Punkts). Die vom Anwender
  gewählten Lagen (Punktnummer-Position) spiegeln das nach rechts unten, links unten und links oben. Die Dichteregel
  („nur wo Platz ist“) gilt nur für das PDF, nicht für das DXF.
- **Ebenentabelle:** das DXF enthält eine LAYER-Tabelle mit allen 13 CAD-Ebenen der Parameterdatei (Farbe nach Zweck),
  sie erscheinen im CAD-Programm auch, wenn sie leer sind.
- **Gitterabstand:** Abstand der Parameterdatei (Zeile 19, mm Papier) × Maßstab, höchstens ein Viertel des kürzeren
  Ausschnitts, auf 1-2-5 × 10^n gerundet. So enthält jede Richtung mindestens vier Teilungen und das Gitter füllt die
  ganze Zeichenfläche (bei A4 und 100 mm Abstand gab es sonst nur zwei Zeilen, die in einer Hälfte lagen).
- **PDF Hochformat:** der Legendenstreifen liegt zwischen dem Mindestrand unten (10 mm) und der Zeichenfläche (`Sheet::strip_rect`); die Legendenblöcke werden auf die zwei Textspalten nach Platzbedarf verteilt, Farbfelder nur bei Platz in zwei Spalten.
- **Menü Datei:** „DXF-Export der Bildschirmdarstellung…“ und „Druckausgabe (PDF, A4)…“ stehen bei den Exportfunktionen.

## Bearbeiten und Linien-Textdateien (neu in 0.7, Module `app/edit.rs`, `linefiles.rs`)

### Bruchkanten und Umring als eigene Textdateien
- Bei jedem Speichern (Autospeichern, Strg+S) werden neben `<Projekt>.dgmnt.json` zwei Dateien geschrieben:
  `<Projekt>_Bruchkanten.txt` und `<Projekt>_Umring.txt` (Windows-1252, CR/LF). Leere Listen ergeben eine Datei
  nur mit Kopfzeilen, damit die Datei immer den aktuellen Stand zeigt.
- Aufbau: Zeilen mit `;` sind Kommentare; je Punkt `Punktnummer Rechtswert Hochwert Höhe` (3 Nachkommastellen,
  Werte im Projektmaßstab); `#` beendet eine harte Bruchkante bzw. einen Ring, `##` eine weiche Bruchkante.
  In der Umringdatei ist der erste Ring der Umring, alle weiteren sind Inringe (höchstens 16, wie GM9).
- Einlesen (Modell → Bruchkanten/Ringe bzw. Daten → Import): Zuordnung je Punkt
  1. gleiche Nummer und Lage innerhalb 5 mm (oder Zeile ohne Koordinaten, wie in GM2/GM9) → dieser Punkt,
  2. sonst ein Punkt an derselben Lage (5 mm) → dieser Punkt (Nummer darf abweichen),
  3. sonst wird ein neuer Punkt angelegt (bei vergebener Nummer mit der nächsten freien Nummer).
  Bruchkanten werden ersetzt oder angehängt (Abfrage, wenn schon welche vorhanden sind); Ringe werden ersetzt.
  Danach wird neu vermascht; Rückgängig ist möglich.

### Punkttabelle und „Punkt bearbeiten“
- Punkttabelle (Modell → Punkte, oder „Tabelle …“ in der Ebenen-Leiste): Nummer, Rechtswert, Hochwert, Höhe,
  Code und Status; Zelle anklicken, Eingabe übernimmt, Esc verwirft. Bearbeiten nur bis **10 000 Punkte**;
  darüber ist die Tabelle nur lesbar und ein Hinweis verweist auf „Punkt bearbeiten“.
- „Punkt bearbeiten“: Werkzeug, Punkt in der Karte anklicken (auch gelöschte Punkte), Werte in der Maske ändern.
- Regeln für beide: Punktnummer nicht leer, eindeutig, ohne Leerzeichen und nicht mit `#`/`;` beginnend; Code ohne
  Leerzeichen; Dezimalkomma erlaubt. Lage oder Status geändert → neu vermaschen; nur die Höhe geändert → Modell aus
  den bisherigen Dreiecken neu rechnen (von Hand bearbeitete Dreiecke bleiben).

### Höhe angleichen
- Hauptmodell oder zweites Modell (Vergleich) um einen festen Betrag dZ verschieben (Feld, Knöpfe ±0,01/±0,10 m).
  Ist ein Vergleichsergebnis vorhanden, zeigt die Maske die mittlere Höhendifferenz zweites − Hauptmodell im
  gemeinsamen Umring vor und nach dem Angleichen und schlägt dZ zum Ausgleich vor.
- Ergebnis ist immer eine **Kopie** als eigenständiges Projekt (Standardname `<Name>_dH+0,250`): GM1, GM0, GM2,
  GM9, GMG, Bruchkanten- und Umringdatei und `.dgmnt.json` (zuletzt geschrieben, damit beim Öffnen bevorzugt).
  Verschoben werden Punkthöhen, manuelle Höhenlinienbeschriftungen und – falls gesetzt – der Höhenbereich der
  Parameter. Das Original bleibt unverändert. Wahlweise wird die Kopie danach als Projekt geöffnet bzw. als zweites
  Modell geladen; dann beginnt dZ wieder bei null.

### Farben der Oberfläche
- Ablaufbalken: jede Phase hat eine Grundfarbe (Daten blau, Modell grün, Auswerten orange, Vergleichen rosa,
  Ausgeben violett). Noch nicht erledigte Phasen sind pastell, erledigte kräftig mit Häkchen, die gewählte trägt einen
  dunklen Rahmen. Knöpfe der Kopfzeile sind pastell, bis sie in der Sitzung einmal benutzt wurden.
- Aufgabenfeld: jede Gruppe (Kategorie) hat eine eigene Farbe; aktive Werkzeuge/Fenster erscheinen in der Grundfarbe.

### Dreiecksvermaschung als Datei (neu in 0.7.1)
- `<Projekt>_Dreiecke.txt`: je Zeile `Punktnummer1 Punktnummer2 Punktnummer3 Status` (1 = aktiv, 0 = gelöscht).
- Geschrieben beim Verlassen der Werkzeuge „Dreieck aus / an“, „Dreiecke tauschen“ und „Dreieck erzeugen“, wenn
  dabei etwas geändert wurde (zugleich wird der Projektstand gespeichert), außerdem bei jedem Autospeichern und in der
  Kopie von „Höhe angleichen“. Ohne Vermaschung wird keine Datei geschrieben.
- Gelesen beim Öffnen eines Projekts: aus den Originaldateien immer, beim Autospeicherstand nur, wenn die Datei
  mindestens so neu ist wie `.dgmnt.json`. Ebenso beim Laden eines zweiten Modells (Vergleich). Passt eine Punktnummer
  nicht mehr zum Projekt, wird die Datei nicht verwendet und das Modell wie bisher vermascht (Meldung in der Statuszeile).
- „Originale neu laden“ und ein ausdrückliches „Vermaschen“ bilden die Dreiecke weiterhin neu (gelöschte bleiben gelöscht).

### Modellvergleich auf der gewölbten Fläche (neu in 0.7.1)
- Schalter „Gewölbte Modellfläche“ im Fenster „Analyse – Modellvergleich“ (nur bei Unterteilung ≠ 0, Vorgabe aus).
- Beide Modelle werden wie für die Höhenlinien in Teildreiecke zerlegt (Teilung der Parameter, beim Vergleich höchstens
  4, weil die Verschneidung mit dem Quadrat der Teilung wächst); Teilpunkte auf gemeinsamen Kanten werden geteilt, so
  bleibt der Modellrand unverändert. Danach rechnet der Vergleich wie bisher exakt mit Prismen über den Teildreiecken.
- „Punkte im anderen Modell“ zählt weiterhin nur die Projektpunkte. Aus: ebene Dreiecke wie bisher.

### Gittermodell (3D): Gitterlinien ohne Artefakte (neu in 0.7.1)
- Gitterlinien werden als dünne Vierecke je Kante gezeichnet (`push_segment`), nicht mehr als geschlossene Linienzüge.
  Geschlossene Linienzüge erzeugten an fast entarteten Projektionsvierecken (steile Flanken, flacher Blickwinkel)
  lange Gehrungsspitzen, die als strahlenförmige Linien durch das Bild liefen.
- Füllung und Gitter liegen in einem gemeinsamen Mesh in Malerreihenfolge, so verdecken vordere Flächen auch die
  Gitterlinien dahinter.
- Ausdünnung: Liegen die Gitterlinien auf dem Bildschirm enger als 4 px, wird nur jede k-te Linie gezeichnet
  (Anzeige „Gitter: jede k. Linie“); Außenkanten des Modells werden immer gezeichnet. Das Modell wirkt dadurch bei
  kleiner Maschenweite nicht mehr schwarz. Der PDF-Export bleibt unverändert.

### Versionen eines Modells (Module `versions.rs`, `app/versions_ui.rs`)
- Fenster „Versionen“ (Daten → Projekt, Vergleichen → Modell, Befehlspalette „Versionen“): aktuellen Stand unter einer
  Bezeichnung und optionalen Bemerkung speichern.
- Ablage: `<Projektordner>/<Projekt>_Versionen/<JJJJ-MM-TT_hh-mm-ss> <Bezeichnung>/` mit allen Projektdateien unter dem
  Projektnamen (GM1, GM0, GM2, GM9, GMG, Bruchkanten-, Umring- und Dreiecksdatei, `.dgmnt.json`) und `Version.json`
  (Bezeichnung, Bemerkung, Ortszeit, Punkte, aktive Dreiecke, Bruchkanten, Ringe). Jede Version ist damit auch ein
  eigenständiges Projekt. Verbotene Zeichen der Bezeichnung werden im Ordnernamen durch `_` ersetzt (höchstens 40
  Zeichen); gleiche Ordnernamen werden mit „(2)“, „(3)“ … unterschieden.
- Liste: neueste Version oben; Ordner ohne `Version.json` werden übergangen.
- **Wiederherstellen:** ersetzt den Projektstand durch den der Version (Projektname bleibt), rechnet das Modell neu und
  speichert sofort. Vorher wird der aktuelle Stand automatisch als Version „Stand vor Wiederherstellen“ gesichert
  (abschaltbar); zusätzlich Rückgängig mit Strg+Z.
- **Vergleichen:** lädt die GM1 der Version als zweites Modell (mit ihrer Dreiecksvermaschung); Bezeichnung im
  Vergleich = Versionsbezeichnung mit Zeitpunkt.
- **Bemerkung …:** Bezeichnung und Bemerkung nachträglich ändern (der Ordnername bleibt). **Löschen** entfernt den
  Versionsordner nach Rückfrage, aber nur einen Ordner mit `Version.json` direkt im Versionsordner des Projekts.

### Modellvergleich: Höhenschieber für das zweite Modell (neu in 0.7.3)
- Schalter „Zweites Modell … in der Höhe verschieben“ im Fenster „Analyse – Modellvergleich“. Schieber ±2 m in
  1-mm-Schritten; im Zahlenfeld sind auch größere Werte möglich; Knöpfe −0,10 / −0,01 / +0,01 / +0,10 / 0.
- Die Verschiebung wirkt nur auf die Punkte des zweiten Modells im Speicher (`Second::dz` = angewendete
  Verschiebung, bei Änderung wird nur der Unterschied addiert); die Dateien bleiben unverändert. Ausschalten stellt
  die ursprünglichen Höhen wieder her. Während der Schieber gezogen wird, wird nicht gerechnet, erst beim Loslassen.
- „Ausgleichen“: schlägt dZ so vor, dass die mittlere Höhendifferenz im gemeinsamen Umring null wird
  (dZ_neu = dZ − mittlere Differenz zweites − Hauptmodell).
- „Verschobenes Modell speichern…“: Dateiname wählen (Vorschlag `<Name>_dH+0,250.gm1` im Ordner des zweiten Modells);
  geschrieben wird wie bei „Höhe angleichen“ eine eigenständige Kopie aller Projektdateien.
- Profile mit zweitem Gelände rechnen die Oberfläche bei geänderter Verschiebung neu.

### Hintergrundbild aus geokodierten TIFF-Dateien (neu in 0.7.5, Module `ortho.rs`, `app/bg_ui.rs`)
- Befehl „Hintergrundbild (GeoTIFF)“ unter Vergleichen → Hintergrund (auch Daten → Einlesen und Strg+K). Eine oder
  mehrere Dateien wählen (z. B. DOP20-Kacheln, 5000 × 5000 RGB, 0,20 m). Lage aus den GeoTIFF-Kennungen
  (ModelPixelScale/Tiepoint oder Transformationsmatrix, „Pixel ist Punkt“ berücksichtigt), sonst aus der Weltdatei
  (.tfw/.tifw/.wld: Mitte des linken oberen Bildpunkts). Nur nordorientierte Bilder; Grau, Grau+Alpha, RGB, RGBA mit
  8 oder 16 Bit (16 Bit auf 8 Bit verkürzt); getrennte Farbebenen werden abgelehnt.
- Ausschnitt wie bei „XYZ → GM1“ (gemeinsame Auswahl `xyz_ui::area_ui`): ganzes Bild, Projektbereich mit Rand
  (Vorgabe 10 m), Koordinatenfenster der Parameter oder eigene Koordinaten. Der Ausschnitt wird nach außen auf das
  Bildpunktraster der ersten Datei gerundet (Kantenkoordinaten auf Mikrometer gerundet). Gelesen werden nur die
  Streifen/Kacheln der TIFF-Datei, die den Ausschnitt berühren (DOP-Ausschnitt 60 × 60 m: wenige Millisekunden;
  ganze Kachel: 0,6 s). Mehrere Dateien werden nebeneinandergesetzt (feinste Bildpunktgröße, nächster Bildpunkt);
  Flächen ohne Bilddaten bleiben durchsichtig. Über 64 Mio. Bildpunkte wird ganzzahlig gröber abgetastet (Hinweis im Fenster).
- Anzeige: verkleinerte Vorschau als Textur (höchstens 4096 Bildpunkte Seitenlänge bzw. die Grenze der Grafikkarte),
  gezeichnet wird nur der sichtbare Teil unter dem Modell. Beim Vergleichen immer; mit „auch bei der Modellerstellung
  anzeigen“ in allen Phasen. Das Bild gehört nicht zum Modell (nicht in PDF/DXF/Übersichtskarte); seit 0.7.6 steht es in der
  Ebenendatei des Ordners (siehe unten).
- Bedienfeld rechts neben den Zoom-Werkzeugen (nur bei geladenem Bild): Augensymbol ein/aus, Schieberegler
  „Bild“ = Transparenz des Bildes und „Modell“ = Transparenz aller Modelldaten (Höhenfarben, Linien, Punkte,
  Vergleichsdarstellung) in %, 0 % = deckend. Die Modelltransparenz wirkt nur, solange das Bild gezeigt wird. Beide
  Werte und der Schalter werden in den Einstellungen gespeichert (Vorgabe Bild 0 %, Modell 40 %).
- „Als GeoTIFF speichern…“: der geladene Ausschnitt in voller Auflösung als RGB-GeoTIFF (Deflate) mit
  ModelPixelScale, Tiepoint (Bildecke) und den GeoKeys der Quelle (Bezugssystem, Rastertyp auf „Fläche“ gesetzt),
  dazu eine Weltdatei .tfw; Bildpunkte ohne Bilddaten werden weiß. Das Quellbild kann nicht überschrieben werden.

### DXF-Zeichnung als eigene Ebene mit Unterlayern (neu in 0.7.5, Module `dxf_layer.rs`, `app/dxf_ui.rs`)
- Befehl „DXF-Zeichnung (Layer)“ unter Daten → Einlesen und Vergleichen → Hintergrund. Die Datei wird im Hintergrund
  gelesen (ASCII-DXF; UTF-8, sonst Codepage 1252; binäre DXF werden abgelehnt). Übernommen werden LINE,
  LWPOLYLINE/POLYLINE (Bogensegmente über die Ausbuchtung als Linienzug in 5°-Schritten), CIRCLE, ARC, ELLIPSE,
  SPLINE (Linienzug durch Stütz-, sonst Kontrollpunkte), POINT, TEXT, ATTRIB (sichtbare), MTEXT (ohne
  Formatierungen), SOLID/TRACE (Fläche), 3DFACE (Umriss), HATCH (Umrandungen aus Polylinien oder Kanten; bei
  Vollschraffur die äußere Umrandung als Fläche, Löcher werden nicht ausgespart) und INSERT (Blöcke aufgelöst, auch
  verschachtelt bis Tiefe 8, mit Basispunkt, Skalierung, Drehung und Reihen/Spalten; Elemente auf Layer 0 erben den
  Layer der Einfügung, Farbe „VonBlock“ die Farbe der Einfügung). Nicht gelesene Typen werden mit Anzahl gemeldet.
- Farben: ACI aus Element bzw. Layer (VonLayer), Echtfarbe (420) geht vor; ACI 7 wird schwarz gezeichnet. Layer, die
  in der DXF ausgeschaltet sind (negative Farbe), sind zu Beginn aus.
- Ausschnitt wie bei XYZ und Hintergrundbild (ganze Zeichnung, Projektbereich mit Rand, Koordinatenfenster der
  Parameter, eigene Koordinaten). Zuschnitt: Linienzüge nach Liang-Barsky in Teilstücke, Flächen nach
  Sutherland-Hodgman (neu trianguliert), Kreise/Bögen ganz innen bleiben Kreise/Bögen, angeschnittene werden
  Linienzüge, Punkte und Texte bleiben, wenn ihr Einfügepunkt innen liegt. Der Ausschnitt kann ohne erneutes Lesen
  mit anderem Fenster neu übernommen werden.
- Seitenleiste „Darstellung“: Ebene „DXF: <Datei>“ (an/aus) mit allen belegten DXF-Layern als Unterlayer
  (Farbfeld, an/aus, „alle“/„keine“). Gezeichnet wird über dem Modell (Linien 1,2 px, Flächen mit 45 % Deckkraft,
  Texte maßstäblich ab 4 px Höhe). Die Zeichnung gehört nicht zum Modell; seit 0.7.6 steht sie in der Ebenendatei.
- „Als DXF speichern…“: DXF R12 (ASCII) mit Layertabelle; Linienzüge als POLYLINE, Kreise, Bögen, Punkte und Texte
  bleiben erhalten (MTEXT als TEXT je Zeile), Flächen werden SOLID-Dreiecke. Wahlweise nur eingeschaltete
  Unterlayer. Die eingelesene Datei kann nicht überschrieben werden.

### Mehrere Bilder und Zeichnungen, Ebenendatei, Farbflächen im DXF (neu in 0.7.6, Modul `app/layers_file.rs`)
- **Bis zu 10 Hintergrundbilder:** jedes Laden („Bild hinzufügen“) legt ein weiteres Bild an (Name „Ordner/Datei“,
  bei mehreren Kacheln mit Anzahl). Jedes Bild hat einen eigenen Schalter: im Fenster „Hintergrundbilder“, in der
  Seitenleiste „Hintergrundbilder (n)“ und als nummerierte Knöpfe 1…n im Bedienfeld neben den Zoom-Werkzeugen.
  Gezeichnet werden alle eingeschalteten Bilder in Ladereihenfolge (spätere liegen oben); die Schieberegler „Bild“
  und „Modell“ gelten für alle. Je Bild „GeoTIFF speichern …“ und „Entfernen“.
- **Bis zu 10 DXF-Zeichnungen:** jede mit eigenem Schalter („DXF: <Datei>“) und eigenen Unterlayern; je Zeichnung
  „Ausschnitt …“ (neu übernehmen, ausgeschaltete Unterlayer bleiben aus), „Als DXF speichern …“ und „Entfernen“.
- **Ebenendatei `DGM-NT-Ebenen.json`** im Ordner des Projekts (nicht an ein Modell gebunden, gilt für alle Projekte
  dieses Ordners): je Bild die Quelldateien, der Ausschnitt und der Schalter; je Zeichnung Datei, Ausschnitt,
  Schalter und die ausgeschalteten Unterlayer; dazu Bild- und Modelltransparenz und „auch bei der Modellerstellung“.
  Pfade innerhalb des Ordners werden relativ gespeichert (der Ordner kann verschoben werden), andere absolut.
  Geschrieben wird bei jeder Änderung (nicht während ein Schieber gezogen wird); ohne Ebenen und ohne vorhandene
  Datei wird keine angelegt. Beim Öffnen eines Projekts in einem anderen Ordner werden die Ebenen aus dessen Datei im
  Hintergrund wieder geladen; gibt es dort keine Datei, bleiben die geladenen Ebenen und werden dort gespeichert.
  Nicht mehr lesbare Dateien werden in der Statuszeile gemeldet und bleiben in der Ebenendatei eingetragen.
- **Farbflächen im DXF:** ja, R12 kennt gefüllte Flächen als SOLID (Drei-/Vierecke, im CAD gefüllt dargestellt) mit
  ACI-Farbe (62) und Echtfarbe (420). Beim Speichern einer Zeichnung („Farbflächen (Schraffuren, Flächen)
  mitspeichern“, Vorgabe an) wird jede Fläche als SOLID-Dreiecke in ihrer Farbe geschrieben, sonst nur als
  geschlossene Umrisslinie.
- **DXF-Export der Bildschirmdarstellung:** neue Schalter „eingelesene DXF-Zeichnungen mitschreiben (eingeschaltete
  Unterlayer)“ und darunter „mit ihren Farbflächen … als farbige SOLID“ (beide Vorgabe an). Die Zeichnungen werden auf
  den sichtbaren Ausschnitt zugeschnitten; ihre Layer heißen `<Dateiname>-<Layer>` (unzulässige Zeichen → `_`) und
  stehen zusätzlich in der Layertabelle. Die Farbflächen des Modells (Höhenfarben/Analyse) bleiben ein eigener Schalter.
