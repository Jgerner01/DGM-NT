//! Sichtbare Texte der neuen Oberfläche, getrennt von den Aktions- und Zustandskennungen.
//! Jeder Text hat einen stabilen Schlüssel (`cmd.model.break.hard`, `ui.step`, …); weitere Sprachen
//! lassen sich später als zweite Tabelle ergänzen. Zurzeit gibt es nur Deutsch.
//! Hardware: keine. Autor: Johann Gerner

use std::collections::HashMap;
use std::sync::OnceLock;

static DE: &[(&str, &str)] = &[
    // ---- Befehle (Namen) -----------------------------------------------------------------
    ("cmd.data.project.open", "Projekt öffnen"),
    ("cmd.data.points.open", "Punktdatei (GM1)"),
    ("cmd.data.geotiff", "GEO-TIFF → GM1"),
    ("cmd.data.xyz", "XYZ → GM1"),
    ("cmd.data.dxf.addz", "DXF mit Höhen"),
    ("cmd.data.points.read", "Punkte einlesen"),
    ("cmd.data.original.reload", "Originale neu laden"),
    ("cmd.data.save", "Jetzt speichern"),
    ("cmd.data.versions", "Versionen"),
    ("cmd.data.legacy.write", "GM-Dateien Altprogramm"),
    ("cmd.data.points.dups", "Identische Punkte"),
    ("cmd.data.points.codes", "Code-Auswahl"),
    ("cmd.data.window.pick", "Koordinatenfenster"),
    ("cmd.data.window.save", "Ausschnitt als GM1"),
    ("cmd.data.params", "DGM-Parameter"),
    ("cmd.data.settings", "Voreinstellungen"),
    ("cmd.model.mesh.build", "Vermaschen"),
    ("cmd.model.mesh.breaklines", "Bruchkanten einbeziehen"),
    ("cmd.model.auto.run", "Automatischer Ablauf"),
    ("cmd.model.contour.params", "Höhenlinien-Parameter"),
    ("cmd.model.contour.labels", "Beschriftung"),
    ("cmd.model.contour.manual", "Beschriftung manuell"),
    ("cmd.model.pt.toggle", "Punkt aus / an"),
    ("cmd.model.pt.line", "Punkte auf Linie"),
    ("cmd.model.pt.free", "Punkt erzeugen"),
    ("cmd.model.pt.label", "Punktnummer-Position"),
    ("cmd.model.pt.table", "Punkttabelle"),
    ("cmd.model.pt.edit", "Punkt bearbeiten"),
    ("cmd.model.height.adjust", "Höhe angleichen"),
    ("cmd.model.tri.toggle", "Dreieck aus / an"),
    ("cmd.model.tri.flip", "Dreiecke tauschen"),
    ("cmd.model.tri.create", "Dreieck erzeugen"),
    ("cmd.model.break.hard", "Bruchkante hart"),
    ("cmd.model.break.soft", "Bruchkante weich"),
    ("cmd.model.break.toggle", "Hart / weich wechseln"),
    ("cmd.model.break.delete", "Bruchkante löschen"),
    ("cmd.model.break.show", "Bruchkante anzeigen"),
    ("cmd.model.break.list", "Bruchkantenliste"),
    ("cmd.model.break.import", "Bruchkanten einlesen (TXT)"),
    ("cmd.model.ring.create", "Ring zeichnen"),
    ("cmd.model.ring.delete", "Ring löschen"),
    ("cmd.model.ring.hull", "Umring aus Hülle"),
    ("cmd.model.ring.import", "Umring einlesen (TXT)"),
    ("cmd.model.water.create", "Wasserfläche"),
    ("cmd.model.water.table", "Tabelle und Protokoll"),
    ("cmd.model.plan.create", "Grundriss zeichnen"),
    ("cmd.model.plan.delete", "Grundriss löschen"),
    ("cmd.model.plan.clear", "Grundriss: alle löschen"),
    ("cmd.model.plan.frombreak", "Aus Bruchkanten"),
    ("cmd.ana.height", "Punkthöhen · KOR"),
    ("cmd.ana.slope", "Steigungen"),
    ("cmd.ana.volume", "Volumen"),
    ("cmd.ana.view3d", "3D-Gittermodell"),
    ("cmd.ana.profile.long", "Längsprofil · LNG"),
    ("cmd.ana.profile.cross", "Querprofil"),
    ("cmd.ana.profile.dim", "Bemaßte Profile"),
    ("cmd.cmp.load", "Zweites Modell laden"),
    ("cmd.cmp.remove", "Zweites Modell entfernen"),
    ("cmd.cmp.overlap", "Überschneidung"),
    ("cmd.cmp.volume", "Auftrag / Abtrag"),
    ("cmd.cmp.diff", "Höhendifferenz"),
    ("cmd.cmp.save", "Differenzmodell GM1"),
    ("cmd.cmp.background", "Hintergrundbilder (GeoTIFF)"),
    ("cmd.data.dxf.layer", "DXF-Zeichnungen (Layer)"),
    ("cmd.out.pdf.print", "Plan als PDF"),
    ("cmd.out.dxf.screen", "Ansicht als DXF"),
    ("cmd.out.dxf.plan", "Höhenlinienplan DXF"),
    ("cmd.out.dxf.tri3d", "3D-Dreiecke DXF"),
    ("cmd.out.svg", "Ausschnitt als SVG"),
    ("cmd.out.png", "Ausschnitt als PNG"),
    ("cmd.out.pdf.grid3d", "3D-Gitter als PDF"),
    ("cmd.out.profile", "Profile PDF / DXF"),
    ("cmd.view.pan", "Verschieben"),
    ("cmd.view.zoom.in", "Vergrößern"),
    ("cmd.view.zoom.out", "Verkleinern"),
    ("cmd.view.zoom.rect", "Ausschnitt wählen"),
    ("cmd.view.zoom.fit", "Ganzes Modell"),
    ("cmd.view.layers", "Ebenen"),
    ("cmd.edit.undo", "Rückgängig"),
    ("cmd.edit.redo", "Wiederholen"),
    ("cmd.help.manual", "Bedienung"),
    ("cmd.help.update", "Nach Updates suchen"),
    ("cmd.help.about", "Über DGM-NT"),
    ("cmd.app.exit", "Beenden"),
    ("cmd.app.search", "Befehlssuche"),
    // ---- Arbeitsphasen und Gruppen -----------------------------------------------------------
    ("phase.data", "Daten"),
    ("phase.model", "Modell"),
    ("phase.analyse", "Auswerten"),
    ("phase.compare", "Vergleichen"),
    ("phase.output", "Ausgeben"),
    ("phase.data.sub", "Projekt und Punkte"),
    ("phase.model.sub", "Gelände und Linien"),
    ("phase.analyse.sub", "Höhen, Profile, Volumen"),
    ("phase.compare.sub", "Zweites Modell"),
    ("phase.output.sub", "Plan und Export"),
    ("group.data.project", "Projekt"),
    ("group.data.import", "Import"),
    ("group.data.check", "Prüfen"),
    ("group.model.mesh", "Vermaschen"),
    ("group.model.points", "Punkte"),
    ("group.model.tri", "Dreiecke"),
    ("group.model.break", "Bruchkanten"),
    ("group.model.ring", "Ringe"),
    ("group.model.water", "Wasser"),
    ("group.model.plan", "Grundriss"),
    ("group.model.contour", "Höhenlinien"),
    ("group.model.params", "Parameter"),
    ("group.ana.query", "Abfragen"),
    ("group.ana.profile", "Profile"),
    ("group.ana.volume", "Volumen und 3D"),
    ("group.cmp.model", "Zweites Modell"),
    ("group.cmp.result", "Auswertung"),
    ("group.cmp.save", "Ergebnis"),
    ("group.cmp.background", "Hintergrund"),
    ("group.out.plan", "Plan (PDF)"),
    ("group.out.cad", "CAD (DXF)"),
    ("group.out.image", "Bild"),
    ("group.out.data", "Daten"),
    // ---- Oberfläche ---------------------------------------------------------------------------
    ("ui.app", "DGM-NT"),
    ("ui.no_project", "kein Projekt"),
    ("ui.search_hint", "Alle Funktionen suchen …"),
    ("ui.search_ph", "Funktion suchen, z. B. bruch, pdf, höhe …"),
    ("ui.search_none", "Keine Funktion gefunden"),
    ("ui.search_recent", "Zuletzt benutzt"),
    ("ui.search_keys", "↑ ↓ wählen   ⏎ ausführen   Esc schließen"),
    ("ui.step", "Schritt"),
    ("ui.step_of", "SCHRITT {0} VON {1}"),
    ("ui.tasks", "Aufgaben"),
    ("ui.more", "Weitere Funktionen"),
    ("ui.next", "Weiter: {0}"),
    ("ui.finish", "Fertig: Projekt speichern"),
    ("ui.optional", "optional"),
    ("ui.recommended", "empfohlen"),
    ("ui.done_step", "Schritt abgeschlossen – weiter mit dem nächsten Schritt"),
    ("ui.next_task", "Die nächste nötige Aufgabe wird für dich gewählt"),
    ("ui.tool_active", "Werkzeug aktiv"),
    ("ui.finish_input", "Fertig"),
    ("ui.cancel_input", "Abbrechen"),
    ("ui.picked", "{0} Punkte gewählt"),
    ("ui.soft", "Weiche Bruchkante"),
    ("ui.profile_step", "m Punktabstand"),
    ("ui.profile_calc", "Profil rechnen"),
    ("ui.layers", "Ebenen"),
    ("ui.fill", "Darstellung"),
    ("ui.fill_height", "Höhenfarben"),
    ("ui.fill_slope", "Neigung"),
    ("ui.fill_none", "keine"),
    ("ui.shade", "Schummerung (Licht von NW)"),
    ("ui.icons_only", "Nur Symbole"),
    ("ui.classic", "Klassische Oberfläche (Menüleiste)"),
    ("ui.requires", "Voraussetzung"),
    ("ui.status_ready", "Bereit"),
    ("ui.save", "Speichern (Strg+S)"),
    ("ui.undo", "Rückgängig (Strg+Z)"),
    ("ui.redo", "Wiederholen (Strg+Y)"),
    ("ui.settings", "Voreinstellungen"),
    ("ui.help", "Bedienung und Hilfe"),
    ("ui.project", "Projekt"),
    ("ui.points", "{0} Punkte"),
    ("ui.tris", "{0} Dreiecke"),
    ("ui.contours", "{0} Höhenlinien"),
    ("ui.not_meshed", "noch nicht vermascht"),
    ("ui.second_loaded", "Zweites Modell geladen"),
    ("ui.second_none", "kein zweites Modell"),
    ("ui.panel_open", "Aufgabenfeld einblenden"),
    ("ui.panel_close", "Aufgabenfeld ausblenden"),
    ("ui.context", "Kontext"),
    ("ui.actions", "Aktionen"),
    ("ui.idle_task", "Wähle eine Werkzeuggruppe, um ihre Aktionen zu sehen."),
    // ---- Voraussetzungen ----------------------------------------------------------------------
    ("req.project", "Zuerst ein Projekt öffnen."),
    ("req.model", "Zuerst vermaschen (Modell)."),
    ("req.second", "Zuerst das zweite Modell laden (Vergleichen)."),
    ("req.result", "Noch kein Ergebnis: zuerst die Überschneidung prüfen."),
    ("req.undo", "Es gibt nichts zum Rückgängigmachen."),
    ("req.redo", "Es gibt nichts zum Wiederholen."),
    ("req.busy", "Eine Hintergrundarbeit läuft."),
    ("req.water_max", "Es sind bereits alle Wasserflächen belegt."),
    // ---- Aufgaben (Beschreibungen) ----------------------------------------------------------
    ("task.data.open", "Punktdatei wählen"),
    ("task.data.dups", "auf identische Punkte prüfen"),
    ("task.data.geotiff", "Höhenraster als Punktdatei"),
    ("task.cmp.background", "Orthophoto unterlegen, Ausschnitt als GeoTIFF"),
    ("task.data.xyz", "XYZ-Höhendaten als Punktdatei, Ausschnitt einlesen"),
    ("task.model.mesh", "Dreiecke aus den Punkten bilden"),
    ("task.model.contour", "Abstand und Glättung einstellbar"),
    ("task.model.break", "Gelände auf Knicke untersuchen"),
    ("task.model.ring", "schneidet Randdreiecke ab"),
    ("task.ana.profile", "Achse im Plan anklicken"),
    ("task.ana.volume", "über einer Bezugshöhe"),
    ("task.ana.height", "Höhe aus dem Modell abfragen"),
    ("task.out.pdf", "Rahmen, Maßstab, Legende"),
    ("task.out.dxf", "Schrift, Kreise, Farben aus Parametern"),
    ("task.out.svg", "Ausschnitt als Vektorgrafik"),
];

static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

/// Text zu einem Schlüssel; unbekannte Schlüssel liefern „?“.
pub fn t(key: &str) -> &'static str {
    MAP.get_or_init(|| DE.iter().copied().collect()).get(key).copied().unwrap_or("?")
}

/// Text mit eingesetzten Werten ({0}, {1}, …).
pub fn tf(key: &str, args: &[&str]) -> String {
    let mut s = t(key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{}}}", i), a);
    }
    s
}

/// Name eines Befehls aus seiner Kennung (`model.break.hard`).
pub fn cmd(key: &str) -> &'static str {
    t(&format!("cmd.{}", key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_unique_and_text_is_not_empty() {
        let mut seen = std::collections::HashSet::new();
        for (k, v) in DE {
            assert!(seen.insert(*k), "Schlüssel doppelt: {}", k);
            assert!(!v.is_empty(), "Text leer: {}", k);
        }
        assert_eq!(tf("ui.step_of", &["2", "4"]), "SCHRITT 2 VON 4");
        assert_eq!(t("gibt.es.nicht"), "?");
    }
}
