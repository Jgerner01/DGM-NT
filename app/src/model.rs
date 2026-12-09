//! Project data: parameters, points, breaklines, rings, plan lines, triangles.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::files;
use crate::linefiles::{self, LineGroup, LinePoint};
use crate::job::ProgressFn;

/// Limits of the GM9 reader in the original (0x50793c).
pub const MAX_UMRING_POINTS: usize = 8000;
pub const MAX_INRING_POINTS: usize = 100;
pub const MAX_INRINGS: usize = 16;

/// Ab dieser Punktzahl werden Vermaschung und Höhenlinien nicht mehr automatisch gerechnet.
pub const AUTO_CALC_LIMIT_POINTS: usize = 11_000;
/// Ab dieser Punktzahl wird beim Einlesen eine Warnung ausgegeben.
pub const WARN_POINTS: usize = 50_000;
/// Vorgabe der einstellbaren Rechengrenze: darüber sind alle weiteren Berechnungen abgeschaltet.
pub const DEFAULT_MAX_CALC_POINTS: u32 = 100_000;

/// Values of the GM0 parameter file (defaults from 0x51322c, see MECHANICS.md).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Params {
    pub contour_interval: f64,
    pub max_side: f64,
    pub min_angle_gon: f64,
    pub subdivision: u32,
    pub scale_xy: f64,
    pub scale_h: f64,
    pub win: [f64; 4],
    pub h_low: f64,
    pub h_high: f64,
    pub decimals_h: u32,
    pub decimals_index: u32,
    pub scale: f64,
    pub v16: f64,
    pub v17: f64,
    pub border_mm: f64,
    pub grid_mm: f64,
    pub thin_mm: f64,
    pub min_dist_mm: f64,
    pub separator: String,
    pub smoothing: u32,
    pub path_line: String,
    pub layers: [i32; 13],
    /// Every n-th contour is an index contour (Zähllinie). Estimated, see MECHANICS.md.
    pub index_every: u32,
    pub use_breaklines: bool,
    /// Auflockerungsfaktor Abtrag (Analyse, Modellvergleich); Standard 1.1
    pub loosen_cut: f64,
    /// Auflockerungsfaktor Auftrag (Analyse, Modellvergleich); Standard 1.5
    pub loosen_fill: f64,
    /// Export (DXF/PDF), Zeilen 38.. der Parameterdatei: Radius der Punktkreise (mm auf dem Papier)
    pub exp_circle_mm: f64,
    /// Schrifthöhen (mm auf dem Papier): Punktnummer, Punkthöhe, Zähllinien, Gitter/Koordinaten
    pub exp_text_nr_mm: f64,
    pub exp_text_h_mm: f64,
    pub exp_text_index_mm: f64,
    pub exp_text_grid_mm: f64,
    /// CAD-Farbnummern (CADdy 1..12) je Element, Reihenfolge siehe `EXP_COLOR_NAMES`
    pub exp_colors: [i32; 13],
    /// Rechengrenze: bei mehr Punkten sind Vermaschung, Höhenlinien und Analysen abgeschaltet (Zeile 56 der Parameterdatei)
    pub max_calc_points: u32,
    /// Farbe der Wasserflächen (RGB), nur in der Projektdatei .dgmnt.json gespeichert
    pub water_rgb: [u8; 3],
    /// Maschenweite des Gittermodells (3D) in m; 0 = automatisch. Nur in der Projektdatei .dgmnt.json gespeichert
    pub mesh_width_3d: f64,
    /// Farbe der Bruchkanten (RGB) in Karte und PDF; im DXF gilt die CAD-Farbnummer. Nur in der Projektdatei .dgmnt.json gespeichert
    pub break_rgb: [u8; 3],
    /// Schriftdatei (TTF) für das Profil-PDF; leer = Normschrift automatisch suchen, „-“ = Courier
    pub profile_font: String,
    /// Querprofile aus einem Längsprofil: Abstand der Profile (m)
    pub qs_step: f64,
    /// Querprofile aus einem Längsprofil: halbe Breite links und rechts der Achse (m)
    pub qs_half: f64,
    /// Querprofile aus einem Längsprofil: Maßstabszahl N (1:N); 0 = Vorschlag aus dem Gelände
    pub qs_scale_n: f64,
    /// Querprofile aus einem Längsprofil: Überhöhung; 0 = Vorschlag aus dem Gelände
    pub qs_exag: f64,
}

/// Größte Dreiecksunterteilung (Teilung je Dreiecksseite)
pub const MAX_SUBDIVISION: u32 = 15;
/// Kleinste Teilung einer gewölbten Fläche: bei 1 würden nur die Ecken abgetastet und die Wölbung ginge verloren
pub const MIN_CURVED_STEPS: usize = 2;

impl Params {
    /// Gewölbte Modellfläche (Dreiecksunterteilung ≠ 0), sonst ebene Dreiecke.
    pub fn curved(&self) -> bool {
        self.subdivision > 0
    }

    /// Teilung je Dreiecksseite – dieselbe für Höhenlinien, Farbfläche, Volumen und Vergleich:
    /// 0 = eben (keine Teilung), sonst der eingestellte Wert, mindestens `MIN_CURVED_STEPS`.
    pub fn sub_steps(&self) -> usize {
        if self.curved() {
            (self.subdivision.min(MAX_SUBDIVISION) as usize).max(MIN_CURVED_STEPS)
        } else {
            1
        }
    }
}

/// Standardfarbe der Bruchkanten: Grün
pub const DEFAULT_BREAK_RGB: [u8; 3] = [0, 150, 0];
/// Standardabstand der Querprofile (m)
pub const QS_STEP_DEFAULT_M: f64 = 10.0;
/// Standardwert der halben Querprofilbreite (m)
pub const QS_HALF_DEFAULT_M: f64 = 15.0;

/// Namen der Farbfelder in `Params::exp_colors` (Reihenfolge = Zeilen 43..55 der Parameterdatei).
pub const EXP_COLOR_NAMES: [&str; 13] = [
    "Punktsymbole",
    "Punktnummern",
    "Punkthöhen",
    "Umring / Inringe",
    "Höhenlinien",
    "Zähllinien",
    "Bruchkanten",
    "Koordinatengitter",
    "Dreiecke",
    "Grundriss",
    "Abtrag (Isolinien)",
    "Auftrag (Isolinien)",
    "Schnittkante",
];

impl Default for Params {
    fn default() -> Self {
        Params {
            contour_interval: 10.0,
            max_side: 100.0,
            min_angle_gon: 5.0,
            subdivision: 10,
            scale_xy: 1.0,
            scale_h: 1.0,
            win: [0.0, 0.0, 10.0, 10.0],
            h_low: 0.0,
            h_high: 0.0,
            decimals_h: 2,
            decimals_index: 0,
            scale: 1000.0,
            v16: 2.0,
            v17: 3.0,
            border_mm: 20.0,
            grid_mm: 100.0,
            thin_mm: 0.05,
            min_dist_mm: 2.0,
            separator: String::new(),
            smoothing: 0,
            path_line: String::new(),
            layers: [11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23],
            index_every: 5,
            use_breaklines: true,
            loosen_cut: 1.1,
            loosen_fill: 1.5,
            exp_circle_mm: 0.6,
            exp_text_nr_mm: 1.5,
            exp_text_h_mm: 1.5,
            exp_text_index_mm: 2.0,
            exp_text_grid_mm: 2.0,
            // dgm.sys: Punkte 1, Nummern 1, Höhe 6, Umring 5, Höhenlinien 2, Zähllinien 3, Bruchkanten 11,
            // Gitter 4, Dreiecke 6, Grundriss 7; dazu Abtrag 9, Auftrag 12, Schnittkante 7
            exp_colors: [1, 1, 6, 5, 2, 3, 2, 4, 6, 7, 9, 12, 7],
            max_calc_points: DEFAULT_MAX_CALC_POINTS,
            water_rgb: crate::water::DEFAULT_WATER_RGB,
            mesh_width_3d: 0.0,
            break_rgb: DEFAULT_BREAK_RGB,
            profile_font: String::new(),
            qs_step: QS_STEP_DEFAULT_M,
            qs_half: QS_HALF_DEFAULT_M,
            qs_scale_n: 0.0,
            qs_exag: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Point {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    #[serde(default)]
    pub code: String,
    pub active: bool,
    #[serde(default)]
    pub label_pos: u8,
    #[serde(default)]
    pub added: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Polyline {
    pub pts: Vec<usize>,
    #[serde(default)]
    pub soft: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Tri {
    pub v: [usize; 3],
    pub active: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManualLabel {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f32,
}

/// Everything that is saved (manually or automatically) for a project.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ProjectState {
    pub name: String,
    pub params: Params,
    pub points: Vec<Point>,
    pub breaklines: Vec<Polyline>,
    pub umring: Vec<usize>,
    pub inrings: Vec<Vec<usize>>,
    /// Wasserflächen (bis `water::MAX_WATERS`)
    pub waters: Vec<crate::water::Water>,
    /// Profile (Längs- und Querprofile) mit Schnittlinie und Darstellungswünschen
    pub profiles: Vec<crate::profile::ProfileDef>,
    pub plan_lines: Vec<Polyline>,
    pub triangles: Vec<Tri>,
    pub manual_labels: Vec<ManualLabel>,
    pub code_filter: Vec<String>,
    pub saved_unix: u64,
}

/// Lagetoleranz (m), innerhalb der ein Linienpunkt aus einer Textdatei einem Projektpunkt entspricht.
pub const LINE_MATCH_TOL_M: f64 = 0.005;

/// Ergebnis des Einlesens einer Bruchkanten- oder Umringdatei.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineImport {
    /// übernommene Linien bzw. Ringe
    pub lines: usize,
    /// Linien mit zu wenigen zuordenbaren Punkten
    pub skipped: usize,
    /// über die Lage (andere Nummer) zugeordnete Punkte
    pub by_position: usize,
    /// neu angelegte Punkte (Nummer und Lage unbekannt)
    pub added: usize,
    /// Punkte ohne Koordinaten, deren Nummer es im Projekt nicht gibt
    pub missing: usize,
}

impl LineImport {
    pub fn message(&self, what: &str) -> String {
        let mut s = format!("{}: {} übernommen", what, self.lines);
        if self.skipped > 0 {
            s += &format!(", {} übergangen (weniger als nötig Punkte)", self.skipped);
        }
        if self.by_position > 0 {
            s += &format!(", {} Punkte über die Lage zugeordnet", self.by_position);
        }
        if self.added > 0 {
            s += &format!(", {} Punkte neu angelegt", self.added);
        }
        if self.missing > 0 {
            s += &format!(", {} Punktnummern nicht gefunden", self.missing);
        }
        s + "."
    }
}

/// Alle Höhen eines Projektstands um `dz` verschieben (Punkte, manuelle Beschriftungen,
/// Höhenbereich der Parameter, falls gesetzt).
pub fn shift_heights(st: &mut ProjectState, dz: f64) {
    for p in &mut st.points {
        p.z += dz;
    }
    for l in &mut st.manual_labels {
        l.z += dz;
    }
    if st.params.h_low != 0.0 || st.params.h_high != 0.0 {
        st.params.h_low += dz;
        st.params.h_high += dz;
    }
}

pub struct Project {
    pub dir: PathBuf,
    pub st: ProjectState,
    pub index: HashMap<String, usize>,
}

impl Project {
    pub fn rebuild_index(&mut self) {
        self.index.clear();
        for (i, p) in self.st.points.iter().enumerate() {
            self.index.entry(p.name.clone()).or_insert(i);
        }
    }

    pub fn autosave_path(&self) -> PathBuf {
        self.dir.join(format!("{}.dgmnt.json", self.st.name))
    }

    /// Load from the old files of a data folder (GM0, GM1, GM2, GM9, GMG).
    pub fn load_original(dir: PathBuf, name: &str) -> Result<Project, String> {
        Self::load_original_progress(dir, name, &mut |_, _| {})
    }

    /// Wie `load_original`, meldet aber den Fortschritt (Anteil 0..1 je Arbeitsschritt).
    pub fn load_original_progress(dir: PathBuf, name: &str, progress: ProgressFn) -> Result<Project, String> {
        let params = files::find_ext(&dir, name, "gm0")
            .and_then(|p| files::read_gm0(&p))
            .unwrap_or_default();
        let gm1 = files::find_ext(&dir, name, "gm1").ok_or_else(|| format!("Keine Punktdatei {}.gm1 gefunden", name))?;
        let points = files::read_gm1_progress(&gm1, &params, progress).map_err(|e| format!("{}: {}", gm1.display(), e))?;
        let mut pr = Project {
            dir: dir.clone(),
            st: ProjectState { name: name.to_string(), params, points, ..Default::default() },
            index: HashMap::new(),
        };
        pr.rebuild_index();
        if let Some(p) = files::find_ext(&dir, name, "gm2") {
            for (names, soft) in files::read_polylines(&p) {
                let pts: Vec<usize> = names.iter().filter_map(|n| pr.index.get(n).copied()).collect();
                if pts.len() >= 2 {
                    pr.st.breaklines.push(Polyline { pts, soft });
                }
            }
        }
        if let Some(p) = files::find_ext(&dir, name, "gm9") {
            // 0x50793c: first group = Umring, following groups = Inringe (with the original's limits).
            for (gi, (names, _)) in files::read_polylines(&p).into_iter().enumerate() {
                if gi > MAX_INRINGS {
                    break;
                }
                let limit = if gi == 0 { MAX_UMRING_POINTS } else { MAX_INRING_POINTS };
                let mut pts: Vec<usize> = names.iter().take(limit).filter_map(|n| pr.index.get(n).copied()).collect();
                if pts.len() > 1 && pts.first() == pts.last() {
                    pts.pop();
                }
                pts.dedup();
                if pts.len() < 3 {
                    continue;
                }
                if gi == 0 {
                    pr.st.umring = pts;
                } else {
                    pr.st.inrings.push(pts);
                }
            }
        }
        if let Some(p) = files::find_ext(&dir, name, "gmg") {
            for (names, _) in files::read_polylines(&p) {
                let pts: Vec<usize> = names.iter().filter_map(|n| pr.index.get(n).copied()).collect();
                if pts.len() >= 2 {
                    pr.st.plan_lines.push(Polyline { pts, soft: false });
                }
            }
        }
        Ok(pr)
    }

    /// Write the ASCII files of the original (GM0, GM2, GM9, GMG) so the old program can read them.
    pub fn write_original_files(&self) -> std::io::Result<()> {
        let nm = |i: &usize| self.st.points[*i].name.clone();
        let gm0 = files::find_ext(&self.dir, &self.st.name, "gm0").unwrap_or(self.dir.join(format!("{}.gm0", self.st.name)));
        files::write_gm0(&gm0, &self.st.params)?;
        let bl: Vec<(Vec<String>, bool)> = self.st.breaklines.iter().map(|b| (b.pts.iter().map(nm).collect(), b.soft)).collect();
        let gm2 = files::find_ext(&self.dir, &self.st.name, "gm2").unwrap_or(self.dir.join(format!("{}.gm2", self.st.name)));
        files::write_polylines(&gm2, &bl, true)?;
        let mut rings: Vec<(Vec<String>, bool)> = Vec::new();
        if !self.st.umring.is_empty() || !self.st.inrings.is_empty() {
            let mut u = self.st.umring.clone();
            if self.ring_area(&u) > 0.0 {
                u.reverse(); // Umring clockwise
            }
            rings.push((u.iter().map(nm).collect(), false));
            for r in &self.st.inrings {
                let mut r = r.clone();
                if self.ring_area(&r) < 0.0 {
                    r.reverse(); // Inring counter-clockwise
                }
                rings.push((r.iter().map(nm).collect(), false));
            }
            let gm9 = files::find_ext(&self.dir, &self.st.name, "gm9").unwrap_or(self.dir.join(format!("{}.gm9", self.st.name)));
            files::write_polylines(&gm9, &rings, rings.len() > 1)?;
        }
        if !self.st.plan_lines.is_empty() {
            let gl: Vec<(Vec<String>, bool)> = self.st.plan_lines.iter().map(|b| (b.pts.iter().map(nm).collect(), false)).collect();
            let gmg = files::find_ext(&self.dir, &self.st.name, "gmg").unwrap_or(self.dir.join(format!("{}.gmg", self.st.name)));
            files::write_polylines(&gmg, &gl, true)?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- Linien als Textdateien

    fn line_group(&self, idx: &[usize], soft: bool) -> LineGroup {
        let pts = idx
            .iter()
            .map(|&i| {
                let p = &self.st.points[i];
                LinePoint { name: p.name.clone(), xyz: Some([p.x, p.y, p.z]) }
            })
            .collect();
        LineGroup { pts, soft }
    }

    /// Bruchkanten- und Umringdatei neben die Projektdateien schreiben (auch leer, damit die Dateien
    /// immer den aktuellen Stand zeigen).
    pub fn write_line_files(&self) -> std::io::Result<()> {
        let bl: Vec<LineGroup> = self.st.breaklines.iter().map(|b| self.line_group(&b.pts, b.soft)).collect();
        let head = |what: &str| {
            vec![
                format!("DGM-NT {} – Projekt {}", what, self.st.name),
                "Punktnummer Rechtswert Hochwert Höhe; # = Ende (hart), ## = Ende (weich)".to_string(),
            ]
        };
        linefiles::write(&linefiles::break_path(&self.dir, &self.st.name), &head("Bruchkanten"), &bl)?;
        let mut rings = Vec::new();
        if !self.st.umring.is_empty() || !self.st.inrings.is_empty() {
            rings.push(self.line_group(&self.st.umring, false));
            for r in &self.st.inrings {
                rings.push(self.line_group(r, false));
            }
        }
        let mut h = head("Umring");
        h.push("erster Ring = Umring, weitere Ringe = Inringe".to_string());
        linefiles::write(&linefiles::ring_path(&self.dir, &self.st.name), &h, &rings)
    }

    /// Dreiecksvermaschung als Textdatei schreiben (nur wenn vermascht ist).
    pub fn write_tri_file(&self) -> std::io::Result<()> {
        if self.st.triangles.is_empty() {
            return Ok(());
        }
        let nm = |i: usize| self.st.points[i].name.clone();
        let rows: Vec<linefiles::TriRow> = self.st.triangles.iter().map(|t| ([nm(t.v[0]), nm(t.v[1]), nm(t.v[2])], t.active)).collect();
        let head = vec![
            format!("DGM-NT Dreiecke – Projekt {}", self.st.name),
            "Punktnummer1 Punktnummer2 Punktnummer3 Status (1 = aktiv, 0 = gelöscht)".to_string(),
        ];
        linefiles::write_tris(&linefiles::tri_path(&self.dir, &self.st.name), &head, &rows)
    }

    /// Dreiecksvermaschung aus der Textdatei übernehmen. `Ok(None)`: keine Datei; `Ok(Some(n))`: n Dreiecke
    /// übernommen; `Err`: Datei passt nicht zu den Punkten (die bisherigen Dreiecke bleiben).
    pub fn load_tri_file(&mut self) -> Result<Option<usize>, String> {
        let path = linefiles::tri_path(&self.dir, &self.st.name);
        if !path.exists() {
            return Ok(None);
        }
        let rows = linefiles::read_tris(&path)?;
        let mut tris = Vec::with_capacity(rows.len());
        for (names, active) in &rows {
            let mut v = [0usize; 3];
            for (k, n) in names.iter().enumerate() {
                v[k] = *self.index.get(n).ok_or_else(|| format!("{}: Punkt {} gibt es im Projekt nicht.", path.display(), n))?;
            }
            if v[0] == v[1] || v[1] == v[2] || v[0] == v[2] {
                return Err(format!("{}: Dreieck {} {} {} hat einen Punkt doppelt.", path.display(), names[0], names[1], names[2]));
            }
            tris.push(Tri { v, active: *active });
        }
        if tris.is_empty() {
            return Ok(None);
        }
        let n = tris.len();
        self.st.triangles = tris;
        Ok(Some(n))
    }

    /// Freie Punktnummer: die gewünschte, sonst die nächste freie Zahl nach der größten Nummer.
    pub fn unique_name(&self, want: &str) -> String {
        if !want.is_empty() && !self.index.contains_key(want) {
            return want.to_string();
        }
        let mut n = self.st.points.iter().filter_map(|p| p.name.parse::<u64>().ok()).max().unwrap_or(0) + 1;
        while self.index.contains_key(&n.to_string()) {
            n += 1;
        }
        n.to_string()
    }

    /// Punkt in der Nähe einer Lage (innerhalb `tol`), der nächste gewinnt.
    fn point_near(&self, x: f64, y: f64, tol: f64) -> Option<usize> {
        let mut best: Option<(f64, usize)> = None;
        for (i, p) in self.st.points.iter().enumerate() {
            let d = (p.x - x).hypot(p.y - y);
            if d <= tol && best.map_or(true, |b| d < b.0) {
                best = Some((d, i));
            }
        }
        best.map(|b| b.1)
    }

    /// Linienpunkte den Projektpunkten zuordnen: gleiche Nummer an gleicher Lage, sonst gleiche Lage,
    /// sonst wird ein neuer Punkt angelegt. Punkte ohne Koordinaten und ohne passende Nummer fehlen.
    fn resolve_line(&mut self, g: &LineGroup, rep: &mut LineImport) -> Vec<usize> {
        let mut out = Vec::with_capacity(g.pts.len());
        for lp in &g.pts {
            let by_name = self.index.get(&lp.name).copied();
            let idx = match (by_name, lp.xyz) {
                (Some(i), None) => Some(i),
                (Some(i), Some([x, y, _])) if (self.st.points[i].x - x).hypot(self.st.points[i].y - y) <= LINE_MATCH_TOL_M => Some(i),
                (_, Some([x, y, z])) => match self.point_near(x, y, LINE_MATCH_TOL_M) {
                    Some(i) => {
                        rep.by_position += 1;
                        Some(i)
                    }
                    None => {
                        let name = self.unique_name(&lp.name);
                        self.st.points.push(Point { name: name.clone(), x, y, z, code: String::new(), active: true, label_pos: 0, added: true });
                        let i = self.st.points.len() - 1;
                        self.index.insert(name, i);
                        rep.added += 1;
                        Some(i)
                    }
                },
                (None, None) => {
                    rep.missing += 1;
                    None
                }
            };
            if let Some(i) = idx {
                if out.last() != Some(&i) {
                    out.push(i);
                }
            }
        }
        out
    }

    /// Bruchkanten aus einer Textdatei übernehmen (ersetzen oder anhängen).
    pub fn import_breaklines(&mut self, groups: &[LineGroup], replace: bool) -> LineImport {
        let mut rep = LineImport::default();
        if replace {
            self.st.breaklines.clear();
        }
        for g in groups {
            let pts = self.resolve_line(g, &mut rep);
            if pts.len() >= 2 {
                self.st.breaklines.push(Polyline { pts, soft: g.soft });
                rep.lines += 1;
            } else {
                rep.skipped += 1;
            }
        }
        rep
    }

    /// Umring und Inringe aus einer Textdatei übernehmen (ersetzt die bisherigen Ringe).
    pub fn import_rings(&mut self, groups: &[LineGroup]) -> LineImport {
        let mut rep = LineImport::default();
        let mut rings = Vec::new();
        for g in groups.iter().take(MAX_INRINGS + 1) {
            let mut pts = self.resolve_line(g, &mut rep);
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() >= 3 {
                rings.push(pts);
                rep.lines += 1;
            } else {
                rep.skipped += 1;
            }
        }
        rep.skipped += groups.len().saturating_sub(MAX_INRINGS + 1);
        let mut it = rings.into_iter();
        self.st.umring = it.next().unwrap_or_default();
        self.st.inrings = it.collect();
        rep
    }

    // ---------------------------------------------------------------- Höhenangleichung

    /// Kopie des Modells mit um `dz` verschobenen Höhen als eigenständiges Projekt schreiben:
    /// GM0, GM1, GM2, GM9, GMG, Bruchkanten- und Umringdatei und der Projektstand (.dgmnt.json).
    /// Gibt die geschriebenen Dateien zurück.
    pub fn write_height_copy(&self, dir: &Path, name: &str, dz: f64) -> Result<Vec<PathBuf>, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Kein Name für die Kopie angegeben.".into());
        }
        if name.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
            return Err(format!("Der Name „{}“ enthält Zeichen, die in Dateinamen nicht erlaubt sind.", name));
        }
        if dir == self.dir && name.eq_ignore_ascii_case(&self.st.name) {
            return Err("Die Kopie braucht einen anderen Namen als das Original.".into());
        }
        let mut st = self.st.clone();
        st.name = name.to_string();
        shift_heights(&mut st, dz);
        st.saved_unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let copy = Project { dir: dir.to_path_buf(), st, index: self.index.clone() };
        let err = |e: std::io::Error| format!("Kopie {}: {}", name, e);
        std::fs::create_dir_all(dir).map_err(err)?;
        let gm1 = dir.join(format!("{}.gm1", name));
        files::write_gm1_points(&gm1, copy.st.points.iter(), copy.st.params.scale_xy, copy.st.params.scale_h).map_err(err)?;
        copy.write_original_files().map_err(err)?;
        copy.write_line_files().map_err(err)?;
        copy.write_tri_file().map_err(err)?;
        // Projektstand zuletzt: er ist dann neuer als die GM1 und wird beim Öffnen bevorzugt
        let json = serde_json::to_string(&copy.st).map_err(|e| format!("Kopie {}: {}", name, e))?;
        let auto = copy.autosave_path();
        std::fs::write(&auto, json).map_err(err)?;
        let mut out = vec![gm1];
        for ext in ["gm0", "gm2", "gm9", "gmg"] {
            if let Some(p) = files::find_ext(dir, name, ext) {
                out.push(p);
            }
        }
        out.push(linefiles::break_path(dir, name));
        out.push(linefiles::ring_path(dir, name));
        if !copy.st.triangles.is_empty() {
            out.push(linefiles::tri_path(dir, name));
        }
        out.push(auto);
        Ok(out)
    }

    /// Signed area (positive = counter-clockwise).
    pub fn ring_area(&self, r: &[usize]) -> f64 {
        let mut a = 0.0;
        for i in 0..r.len() {
            let p = &self.st.points[r[i]];
            let q = &self.st.points[r[(i + 1) % r.len()]];
            a += p.x * q.y - q.x * p.y;
        }
        a * 0.5
    }

    pub fn bbox(&self) -> Option<[f64; 4]> {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut any = false;
        for p in &self.st.points {
            any = true;
            b[0] = b[0].min(p.x);
            b[1] = b[1].min(p.y);
            b[2] = b[2].max(p.x);
            b[3] = b[3].max(p.y);
        }
        if any {
            Some(b)
        } else {
            None
        }
    }

    pub fn z_range(&self) -> (f64, f64) {
        let mut lo = f64::MAX;
        let mut hi = f64::MIN;
        for p in self.st.points.iter().filter(|p| p.active) {
            lo = lo.min(p.z);
            hi = hi.max(p.z);
        }
        if lo > hi {
            (0.0, 1.0)
        } else {
            (lo, hi)
        }
    }

    /// Points whose code passes the code selection (Code-Auswahl).
    pub fn code_ok(&self, p: &Point) -> bool {
        self.st.code_filter.is_empty() || self.st.code_filter.iter().any(|c| *c == p.code)
    }

    /// A synthetic demo terrain, used when no data folder exists.
    pub fn demo() -> Project {
        let mut pts = Vec::new();
        let mut seed: u64 = 12345;
        let mut rnd = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as f64) / (1u64 << 31) as f64
        };
        let h = |x: f64, y: f64| {
            420.0 + 35.0 * (-(((x - 140.0).powi(2) + (y - 160.0).powi(2)) / 9000.0)).exp()
                + 18.0 * (-(((x - 300.0).powi(2) + (y - 90.0).powi(2)) / 6000.0)).exp()
                + 0.06 * x
                - 8.0 * ((x * 0.015).sin() * (y * 0.02).cos())
        };
        for i in 0..900 {
            let x = rnd() * 400.0;
            let y = rnd() * 300.0;
            pts.push(Point {
                name: format!("{}", 1000 + i),
                x: 4500000.0 + x,
                y: 5400000.0 + y,
                z: h(x, y),
                code: "GP".into(),
                active: true,
                label_pos: 0,
                added: false,
            });
        }
        let mut params = Params::default();
        params.contour_interval = 2.0;
        params.max_side = 60.0;
        params.subdivision = 6;
        params.smoothing = 3;
        let mut pr = Project {
            dir: std::env::temp_dir(),
            st: ProjectState { name: "Beispiel".into(), params, points: pts, ..Default::default() },
            index: HashMap::new(),
        };
        pr.rebuild_index();
        pr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> Project {
        let mut pr = Project::demo();
        pr.st.points.truncate(20);
        pr.st.breaklines = vec![Polyline { pts: vec![0, 1, 2], soft: true }];
        pr.st.umring = vec![3, 4, 5, 6];
        pr.st.inrings = vec![vec![7, 8, 9]];
        pr.rebuild_index();
        pr
    }

    #[test]
    fn subdivision_steps_are_consistent() {
        let mut p = Params::default();
        p.subdivision = 0;
        assert!(!p.curved());
        assert_eq!(p.sub_steps(), 1);
        p.subdivision = 1;
        assert!(p.curved());
        assert_eq!(p.sub_steps(), MIN_CURVED_STEPS);
        p.subdivision = 10;
        assert_eq!(p.sub_steps(), 10);
        p.subdivision = 99;
        assert_eq!(p.sub_steps(), MAX_SUBDIVISION as usize);
    }

    #[test]
    fn line_files_round_trip_by_name() {
        let dir = std::env::temp_dir().join(format!("dgmnt-model-lines-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut pr = small();
        pr.dir = dir.clone();
        pr.write_line_files().unwrap();
        let bl = linefiles::read(&linefiles::break_path(&dir, &pr.st.name)).unwrap();
        let rg = linefiles::read(&linefiles::ring_path(&dir, &pr.st.name)).unwrap();
        let mut other = small();
        other.st.breaklines.clear();
        other.st.umring.clear();
        other.st.inrings.clear();
        let r1 = other.import_breaklines(&bl, true);
        let r2 = other.import_rings(&rg);
        assert_eq!(r1, LineImport { lines: 1, ..Default::default() });
        assert_eq!(r2, LineImport { lines: 2, ..Default::default() });
        assert_eq!(other.st.breaklines[0].pts, vec![0, 1, 2]);
        assert!(other.st.breaklines[0].soft);
        assert_eq!(other.st.umring, vec![3, 4, 5, 6]);
        assert_eq!(other.st.inrings, vec![vec![7, 8, 9]]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn line_import_matches_position_and_adds_unknown_points() {
        let mut pr = small();
        let p0 = pr.st.points[0].clone();
        let g = LineGroup {
            pts: vec![
                LinePoint { name: "X1".into(), xyz: Some([p0.x + 0.001, p0.y, p0.z]) },
                LinePoint { name: p0.name.clone(), xyz: Some([p0.x + 50.0, p0.y + 50.0, 1.0]) },
            ],
            soft: false,
        };
        let n = pr.st.points.len();
        let rep = pr.import_breaklines(&[g], false);
        assert_eq!(rep.by_position, 1);
        assert_eq!(rep.added, 1);
        assert_eq!(pr.st.points.len(), n + 1);
        // die neue Lage bekommt eine freie Nummer, weil die Nummer schon vergeben ist
        assert_ne!(pr.st.points[n].name, p0.name);
        assert_eq!(pr.st.breaklines.last().unwrap().pts, vec![0, n]);
    }

    #[test]
    fn triangle_file_restores_edited_triangles() {
        let dir = std::env::temp_dir().join(format!("dgmnt-model-tris-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let plain = || {
            let mut p = Project::demo();
            p.st.points.truncate(60);
            p.rebuild_index();
            p
        };
        let mut pr = plain();
        pr.dir = dir.clone();
        let (mut t, _) = crate::tin::triangulate(&pr);
        assert!(t.len() > 2);
        t[0].active = false;
        t[1].v = [t[1].v[1], t[1].v[0], t[1].v[2]];
        pr.st.triangles = t.clone();
        pr.write_tri_file().unwrap();
        let mut other = plain();
        other.dir = dir.clone();
        assert_eq!(other.load_tri_file().unwrap(), Some(t.len()));
        assert!(!other.st.triangles[0].active);
        assert_eq!(other.st.triangles[1].v, t[1].v);
        // passt nicht mehr zu den Punkten: Fehler, bisherige Dreiecke bleiben
        other.st.points[t[0].v[0]].name = "neu".into();
        other.rebuild_index();
        other.st.triangles.clear();
        assert!(other.load_tri_file().is_err());
        assert!(other.st.triangles.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn height_copy_writes_all_files_with_shifted_heights() {
        let dir = std::env::temp_dir().join(format!("dgmnt-model-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut pr = small();
        pr.dir = dir.clone();
        let files_out = pr.write_height_copy(&dir, "Kopie", 0.25).unwrap();
        for f in &files_out {
            assert!(f.exists(), "fehlt: {}", f.display());
        }
        let copy = Project::load_original(dir.clone(), "Kopie").unwrap();
        assert_eq!(copy.st.points.len(), pr.st.points.len());
        assert!((copy.st.points[0].z - (pr.st.points[0].z + 0.25)).abs() < 0.001);
        assert_eq!(copy.st.breaklines.len(), 1);
        assert_eq!(copy.st.umring.len(), 4);
        let st: ProjectState = serde_json::from_str(&std::fs::read_to_string(dir.join("Kopie.dgmnt.json")).unwrap()).unwrap();
        assert_eq!(st.name, "Kopie");
        assert!(pr.write_height_copy(&dir, &pr.st.name.clone(), 1.0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
