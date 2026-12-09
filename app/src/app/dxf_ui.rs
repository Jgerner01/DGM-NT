//! DXF-Zeichnungen als eigene Darstellungsebenen: bis zu zehn DXF-Dateien, jede als Ebene „DXF: Datei“
//! mit ihren DXF-Layern als einzeln schaltbare Unterlayer in der Seitenleiste. Fenster zum Einlesen
//! mit Ausschnitt (ganze Zeichnung, Projektbereich mit Rand, Koordinatenfenster der Parameter oder
//! eigene Koordinaten), Zeichnen auf der Karte und Speichern als DXF – wahlweise mit Farbflächen.
//! Lesen, Zuschneiden und Schreiben stehen in `crate::dxf_layer`.
//! Hardware: keine. Autor: Johann Gerner

use super::xyz_ui::{area_ui, fmt_rect, ordered, Area};
use super::*;
use crate::dxf_layer::{self, Drawing, Geom};

/// Höchstzahl gleichzeitig geladener DXF-Zeichnungen
pub const MAX_DRAWINGS: usize = 10;
/// Vorgabe für den Rand um das geladene Projekt (m)
const DEFAULT_MARGIN_M: f64 = 10.0;
/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 560.0;
/// Hinweisfarbe
const WARN_COLOR: Color32 = Color32::from_rgb(190, 30, 30);
/// Linienbreite der DXF-Elemente (Bildschirmpunkte)
const LINE_W: f32 = 1.2;
/// Deckkraft ausgefüllter Flächen (Schraffuren), damit das Modell darunter sichtbar bleibt
const FILL_ALPHA: f32 = 0.45;
/// Halbmesser eines DXF-Punkts (Bildschirmpunkte)
const POINT_R: f32 = 1.8;
/// Kreise unter diesem Halbmesser (Bildschirmpunkte) werden als Punkt gezeichnet
const MIN_CIRCLE_PX: f32 = 1.0;
/// Texte unter dieser Höhe (Bildschirmpunkte) werden nicht gezeichnet
const MIN_TEXT_PX: f32 = 4.0;
/// größte gezeichnete Texthöhe (Bildschirmpunkte)
const MAX_TEXT_PX: f32 = 300.0;
/// Schriftgröße je Höhe der Großbuchstaben (DXF-Texthöhe)
const EM_PER_CAP: f32 = 1.4;
/// Größe des Farbfelds in der Layerliste
const SWATCH: f32 = 10.0;
/// Rand beim Einpassen der Ansicht auf die Zeichnung (Bildschirmpunkte)
const FIT_MARGIN_PX: f32 = 20.0;
/// Bytes je Megabyte (Anzeige der Dateigröße)
const BYTES_PER_MB: f64 = 1e6;

pub struct DxfLayerState {
    /// Fenster „DXF-Zeichnungen“ offen
    pub open: bool,
    pub form: Option<DxfForm>,
    pub drawings: Vec<DxfLoaded>,
    /// beim Speichern nur die eingeschalteten Unterlayer schreiben
    pub save_visible_only: bool,
    /// beim Speichern Farbflächen (Schraffuren, Flächen) als farbige SOLID schreiben
    pub save_fills: bool,
}

impl Default for DxfLayerState {
    fn default() -> Self {
        DxfLayerState { open: false, form: None, drawings: Vec::new(), save_visible_only: true, save_fills: true }
    }
}

pub struct DxfForm {
    input: PathBuf,
    /// ganze gelesene Zeichnung (`None`, solange sie gelesen wird)
    full: Option<Result<Drawing, String>>,
    area: Area,
    margin: f64,
    win: [f64; 4],
    msg: String,
    /// diese geladene Zeichnung ersetzen (neuer Ausschnitt), sonst hinzufügen
    target: Option<usize>,
    /// Testhaken: nach dem Lesen gleich übernehmen und das Fenster schließen
    auto_apply: bool,
}

pub struct DxfLoaded {
    pub d: Drawing,
    /// Unterlayer eingeschaltet (je DXF-Layer)
    pub visible: Vec<bool>,
    pub source: PathBuf,
    pub cut: Option<[f64; 4]>,
    /// Ebene eingeschaltet
    pub on: bool,
}

impl DxfLoaded {
    /// Neue Ebene; Unterlayer nach `hidden` (Namen) bzw. dem Zustand in der DXF ausgeschaltet
    pub fn new(d: Drawing, source: PathBuf, cut: Option<[f64; 4]>, on: bool, hidden: Option<&[String]>) -> Self {
        let visible = d.layers.iter().map(|l| hidden.map_or(!l.off_in_file, |h| !h.contains(&l.name))).collect();
        DxfLoaded { d, visible, source, cut, on }
    }
    /// Namen der ausgeschalteten Unterlayer
    pub fn hidden(&self) -> Vec<String> {
        self.d.layers.iter().zip(&self.visible).filter(|(l, v)| !**v && l.count > 0).map(|(l, _)| l.name.clone()).collect()
    }
    pub fn name(&self) -> String {
        file_name(&self.source)
    }
}

/// Ergebnis des Lesens im Hintergrund
pub struct DxfRead {
    pub path: PathBuf,
    pub result: Result<Drawing, String>,
}

/// Zeichnung lesen und wahlweise zuschneiden (auch beim Wiederherstellen aus der Ebenendatei)
pub fn load_drawing(path: &Path, window: Option<[f64; 4]>) -> Result<Drawing, String> {
    let d = dxf_layer::read(path)?;
    Ok(match window {
        Some(w) => dxf_layer::clip(&d, w),
        None => d,
    })
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// Kurzbeschreibung einer Zeichnung
fn summary(d: &Drawing) -> String {
    let used = d.layers.iter().filter(|l| l.count > 0).count();
    let mut s = format!("{} Elemente in {} Layern", d.items.len(), used);
    if let Some(b) = d.bounds {
        s += &format!(", {}", fmt_rect(b));
    }
    if !d.skipped.is_empty() {
        let list: Vec<String> = d.skipped.iter().map(|(k, n)| format!("{} ({})", k, n)).collect();
        s += &format!("\nNicht übernommen: {}", list.join(", "));
    }
    s
}

impl DgmApp {
    /// Befehl „DXF-Zeichnungen“: Fenster öffnen; ohne Zeichnung gleich die Dateiauswahl.
    pub(super) fn open_dxf_layer(&mut self) {
        self.dxl.open = true;
        if self.dxl.drawings.is_empty() && self.dxl.form.is_none() {
            self.dxf_layer_pick();
        }
    }

    fn dxf_layer_pick(&mut self) {
        let mut dlg = rfd::FileDialog::new().add_filter("DXF-Zeichnung", &["dxf", "DXF"]).set_title("DXF-Zeichnung einlesen");
        if !self.settings.data_dir.is_empty() && Path::new(&self.settings.data_dir).is_dir() {
            dlg = dlg.set_directory(&self.settings.data_dir);
        }
        if let Some(p) = dlg.pick_file() {
            self.open_dxf_layer_with(p, None, false);
        }
    }

    /// Datei im Hintergrund lesen und im Fenster vorlegen (auch für den Testhaken).
    pub(super) fn open_dxf_layer_with(&mut self, input: PathBuf, target: Option<usize>, auto_apply: bool) {
        let project_rect = self.xyz_project_rect(DEFAULT_MARGIN_M);
        let cut = target.and_then(|t| self.dxl.drawings.get(t)).and_then(|l| l.cut);
        self.dxl.open = true;
        self.dxl.form = Some(DxfForm {
            input: input.clone(),
            full: None,
            area: if cut.is_some() { Area::Manual } else if project_rect.is_some() { Area::Project } else { Area::All },
            margin: DEFAULT_MARGIN_M,
            win: cut.or(project_rect).unwrap_or_default(),
            msg: String::new(),
            target,
            auto_apply,
        });
        self.spawn_job("DXF-Zeichnung lesen", move |prog| {
            prog.set_indeterminate("DXF lesen");
            let result = dxf_layer::read(&input);
            Ok(JobDone::DxfRead(Box::new(DxfRead { path: input, result })))
        });
    }

    /// Gelesene Zeichnung ins Fenster übernehmen.
    pub(super) fn finish_dxf_read(&mut self, r: DxfRead) {
        let Some(f) = &mut self.dxl.form else { return };
        if f.input != r.path {
            return;
        }
        if let Err(e) = &r.result {
            self.status = format!("DXF-Zeichnung: {}", e);
        }
        f.full = Some(r.result);
        if f.auto_apply {
            self.dxf_layer_apply();
            self.dxl.form = None;
            self.dxl.open = false;
        }
    }

    /// Zeichnung (oder ihren Ausschnitt) als Ebene hinzufügen bzw. die gewählte Ebene ersetzen.
    fn dxf_layer_apply(&mut self) {
        let Some(f) = &self.dxl.form else { return };
        if f.target.is_none() && self.dxl.drawings.len() >= MAX_DRAWINGS {
            self.status = format!("Es sind bereits {} DXF-Zeichnungen geladen.", MAX_DRAWINGS);
            return;
        }
        let window = match self.area_rect(f.area, f.margin, f.win) {
            Ok(w) => w,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let Some(Ok(full)) = &f.full else { return };
        let d = match window {
            Some(w) => dxf_layer::clip(full, w),
            None => full.clone(),
        };
        if d.items.is_empty() {
            if let Some(f) = &mut self.dxl.form {
                f.msg = "Im Ausschnitt liegen keine Elemente der Zeichnung.".into();
            }
            return;
        }
        let (source, target) = (f.input.clone(), f.target);
        self.status = format!("DXF-Zeichnung {} übernommen: {}.", file_name(&source), summary(&d).lines().next().unwrap_or_default());
        if let Some(dir) = source.parent() {
            self.settings.data_dir = dir.display().to_string();
        }
        if self.project.is_none() && !self.bg_visible() {
            if let Some(b) = d.bounds {
                self.view.fit(self.map_rect, b, FIT_MARGIN_PX, true);
            }
        }
        match target.filter(|&t| t < self.dxl.drawings.len()) {
            Some(t) => {
                // neuer Ausschnitt: Schalter der Unterlayer beibehalten
                let hidden = self.dxl.drawings[t].hidden();
                let on = self.dxl.drawings[t].on;
                self.dxl.drawings[t] = DxfLoaded::new(d, source, window, on, Some(&hidden));
            }
            None => self.dxl.drawings.push(DxfLoaded::new(d, source, window, true, None)),
        }
        self.dxl.form = None;
    }

    pub(super) fn dxf_layer_window(&mut self, ctx: &egui::Context) {
        if !self.dxl.open {
            return;
        }
        let (window, project_rect) = match &self.dxl.form {
            Some(f) => (self.area_rect(f.area, f.margin, f.win), self.xyz_project_rect(f.margin)),
            None => (Ok(None), None),
        };
        let params_rect = ordered(self.params_edit.win);
        let busy = self.job.is_some();
        let full_list = self.dxl.drawings.len() >= MAX_DRAWINGS;
        let st = &mut self.dxl;
        let mut open = true;
        let (mut apply, mut pick, mut save, mut remove, mut recut) = (false, false, None, None, None);
        egui::Window::new(format!("DXF-Zeichnungen ({} von {})", st.drawings.len(), MAX_DRAWINGS)).id(egui::Id::unique("dxl_window")).open(&mut open).default_width(WIN_W).resizable(false).show(ctx, |ui| {
            ui.label("DXF-Zeichnungen (z. B. ALKIS-Auszüge) als eigene Ebenen einlesen. Jede Zeichnung erscheint in der Seitenleiste mit ihren Layern als Unterlayer, die sich einzeln schalten lassen.");
            if !st.drawings.is_empty() {
                ui.add_space(4.0);
                egui::Grid::new("dxl_list").num_columns(2).striped(true).spacing([8.0, 6.0]).show(ui, |ui| {
                    for (i, l) in st.drawings.iter_mut().enumerate() {
                        let (label, tip) = (format!("{}  {}", i + 1, l.name()), l.source.display().to_string());
                        ui.checkbox(&mut l.on, label).on_hover_text(tip);
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!busy, egui::Button::new("Ausschnitt …").small()).on_hover_text("Datei neu lesen und mit anderem Ausschnitt übernehmen").clicked() {
                                recut = Some(i);
                            }
                            if ui.small_button("Als DXF speichern …").clicked() {
                                save = Some(i);
                            }
                            if ui.small_button("Entfernen").clicked() {
                                remove = Some(i);
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        ui.weak(format!("{}{}", if l.cut.is_some() { "Ausschnitt: " } else { "" }, summary(&l.d)));
                        ui.end_row();
                    }
                });
                ui.label(egui::RichText::new("Speichern").strong());
                ui.checkbox(&mut st.save_visible_only, "nur eingeschaltete Unterlayer");
                ui.checkbox(&mut st.save_fills, "Farbflächen (Schraffuren, Flächen) mitspeichern").on_hover_text("Ein: als farbige SOLID-Flächen in ihrer Farbe. Aus: nur der Umriss der Fläche als geschlossene Polylinie.");
            }
            ui.separator();
            ui.label(egui::RichText::new("Zeichnung hinzufügen").strong());
            if full_list {
                ui.colored_label(WARN_COLOR, format!("Es sind bereits {} Zeichnungen geladen – zuerst eine entfernen.", MAX_DRAWINGS));
            }
            match &mut st.form {
                None => {
                    pick = ui.add_enabled(!full_list && !busy, egui::Button::new("DXF-Datei wählen …")).clicked();
                }
                Some(f) => {
                    if let Some(t) = f.target {
                        ui.label(format!("Neuer Ausschnitt für Zeichnung {}", t + 1));
                    }
                    egui::Grid::new("dxl_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Datei");
                        ui.vertical(|ui| {
                            let size = f.input.metadata().map(|m| m.len()).unwrap_or(0);
                            ui.label(format!("{}  ({:.1} MB)", file_name(&f.input), size as f64 / BYTES_PER_MB)).on_hover_text(f.input.display().to_string());
                            match &f.full {
                                None => {
                                    ui.weak("wird gelesen …");
                                }
                                Some(Ok(d)) => {
                                    ui.weak(summary(d));
                                }
                                Some(Err(e)) => {
                                    ui.colored_label(WARN_COLOR, e);
                                }
                            }
                            if f.target.is_none() {
                                pick = ui.add_enabled(!busy, egui::Button::new("Andere Datei …").small()).clicked();
                            }
                        });
                        ui.end_row();

                        ui.label("Ausschnitt");
                        area_ui(ui, "dxl_win", "ganze Zeichnung", &mut f.area, &mut f.margin, &mut f.win, project_rect, params_rect, window.as_ref().err().map(|e| e.as_str()));
                        ui.end_row();
                    });
                    let ok = window.is_ok() && matches!(f.full, Some(Ok(_))) && (f.target.is_some() || !full_list);
                    apply = ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Übernehmen").strong())).clicked();
                    if !f.msg.is_empty() {
                        ui.colored_label(WARN_COLOR, &f.msg);
                    }
                }
            }
        });
        if !open {
            self.dxl.open = false;
            self.dxl.form = None;
            return;
        }
        if let Some(i) = remove {
            let l = self.dxl.drawings.remove(i);
            self.status = format!("DXF-Zeichnung {} entfernt.", l.name());
            self.dxl.form = None;
        }
        if let Some(i) = save {
            self.dxf_layer_save(i);
        }
        if let Some(i) = recut {
            let src = self.dxl.drawings[i].source.clone();
            self.open_dxf_layer_with(src, Some(i), false);
        }
        if pick {
            self.dxf_layer_pick();
        }
        if apply {
            self.dxf_layer_apply();
        }
    }

    /// Eine geladene Zeichnung (Ausschnitt) als DXF speichern.
    fn dxf_layer_save(&mut self, i: usize) {
        let Some(l) = self.dxl.drawings.get(i) else { return };
        let stem = l.source.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Zeichnung".into());
        let name = if l.cut.is_some() { format!("{}-Ausschnitt.dxf", stem) } else { format!("{}-Kopie.dxf", stem) };
        let mut dlg = rfd::FileDialog::new().add_filter("DXF-Zeichnung", &["dxf"]).set_title("DXF-Zeichnung speichern").set_file_name(name);
        if let Some(d) = l.source.parent().filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(d);
        }
        let Some(path) = dlg.save_file() else { return };
        if path == l.source || matches!((path.canonicalize(), l.source.canonicalize()), (Ok(a), Ok(b)) if a == b) {
            self.status = "Die eingelesene DXF-Datei darf nicht überschrieben werden – anderen Dateinamen wählen.".into();
            return;
        }
        let vis: Vec<bool> = if self.dxl.save_visible_only { l.visible.clone() } else { vec![true; l.d.layers.len()] };
        let fills = self.dxl.save_fills;
        self.status = match dxf_layer::write(&l.d, &vis, fills, &path) {
            Ok(n) => format!("DXF gespeichert: {} ({} Elemente{}).", path.display(), n, if fills { ", mit Farbflächen" } else { ", Flächen als Umriss" }),
            Err(e) => format!("DXF konnte nicht gespeichert werden: {}", e),
        };
    }

    /// Eingeschaltete DXF-Zeichnungen, zugeschnitten auf `region`, für den DXF-Export der Ansicht:
    /// (Zeichnung, Schalter der Unterlayer, Dateiname als Layer-Vorsatz).
    pub(super) fn dxf_layers_for_export(&self, region: [f64; 4]) -> Vec<(Drawing, Vec<bool>, String)> {
        self.dxl
            .drawings
            .iter()
            .filter(|l| l.on)
            .map(|l| {
                let stem = l.source.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "DXF".into());
                (dxf_layer::clip(&l.d, region), l.visible.clone(), stem)
            })
            .collect()
    }

    /// Ebenen „DXF“ mit ihren Unterlayern in der Seitenleiste.
    pub(super) fn dxf_layer_panel(&mut self, ui: &mut Ui) {
        let mut open_window = false;
        for (k, l) in self.dxl.drawings.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let (label, tip) = (format!("DXF: {}", l.name()), l.source.display().to_string());
                ui.checkbox(&mut l.on, label).on_hover_text(tip);
                open_window |= ui.small_button("…").on_hover_text("Einlesen, Ausschnitt, Speichern").clicked();
            });
            ui.add_enabled_ui(l.on, |ui| {
                ui.indent(("dxl", k), |ui| {
                    let used = l.d.layers.iter().filter(|x| x.count > 0).count();
                    egui::CollapsingHeader::new(format!("Unterlayer ({})", used)).id_salt(("dxl_sub", k)).default_open(false).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button("alle").clicked() {
                                l.visible.iter_mut().for_each(|v| *v = true);
                            }
                            if ui.small_button("keine").clicked() {
                                l.visible.iter_mut().for_each(|v| *v = false);
                            }
                        });
                        for (i, layer) in l.d.layers.iter().enumerate() {
                            if layer.count == 0 {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(SWATCH), Sense::hover());
                                ui.painter().rect_filled(r, 2.0, color(layer.rgb));
                                ui.painter().rect_stroke(r, 2.0, Stroke::new(0.5, Color32::GRAY), StrokeKind::Inside);
                                ui.checkbox(&mut l.visible[i], &layer.name).on_hover_text(format!("{} Elemente", layer.count));
                            });
                        }
                    });
                });
            });
        }
        if open_window {
            self.dxl.open = true;
        }
    }

    /// Eingeschaltete DXF-Zeichnungen auf der Karte zeichnen (über dem Modell).
    pub(super) fn draw_dxf_layer(&self, painter: &egui::Painter, rect: Rect) {
        let v = &self.view;
        let vis = v.world_rect(rect);
        let ppm = v.ppm as f32;
        let mut shapes = Vec::new();
        for l in self.dxl.drawings.iter().filter(|l| l.on) {
            for it in &l.d.items {
                if !l.visible.get(it.layer).copied().unwrap_or(true) {
                    continue;
                }
                let b = it.bbox;
                if b[2] < vis[0] || b[0] > vis[2] || b[3] < vis[1] || b[1] > vis[3] {
                    continue;
                }
                let col = color(it.rgb);
                let stroke = Stroke::new(LINE_W, col);
                match &it.geom {
                    Geom::Poly { pts, closed } => {
                        let sp: Vec<Pos2> = pts.iter().map(|p| v.to_screen(rect, p[0], p[1])).collect();
                        shapes.push(if *closed { Shape::closed_line(sp, stroke) } else { Shape::line(sp, stroke) });
                    }
                    Geom::Fill { pts, tris } => {
                        let mut mesh = egui::Mesh::default();
                        let fill = col.gamma_multiply(FILL_ALPHA);
                        for p in pts {
                            mesh.colored_vertex(v.to_screen(rect, p[0], p[1]), fill);
                        }
                        for t in tris {
                            mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
                        }
                        shapes.push(Shape::mesh(mesh));
                    }
                    Geom::Circle { c, r } => {
                        let sc = v.to_screen(rect, c[0], c[1]);
                        let rp = *r as f32 * ppm;
                        shapes.push(if rp < MIN_CIRCLE_PX { Shape::circle_filled(sc, POINT_R / 2.0, col) } else { Shape::circle_stroke(sc, rp, stroke) });
                    }
                    Geom::Arc { c, r, a0, a1 } => {
                        let sp: Vec<Pos2> = dxf_layer::arc_points(*c, *r, *a0, *a1).into_iter().map(|p| v.to_screen(rect, p[0], p[1])).collect();
                        shapes.push(Shape::line(sp, stroke));
                    }
                    Geom::Point(p) => shapes.push(Shape::circle_filled(v.to_screen(rect, p[0], p[1]), POINT_R, col)),
                    Geom::Text { pos, h, rot, ax, ay, text } => {
                        let px = *h as f32 * ppm;
                        if !(MIN_TEXT_PX..=MAX_TEXT_PX).contains(&px) {
                            continue;
                        }
                        let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(px * EM_PER_CAP), col);
                        let hx = if *ax < 0.25 { egui::Align::Min } else if *ax < 0.75 { egui::Align::Center } else { egui::Align::Max };
                        let vy = if *ay < 0.25 { egui::Align::Max } else if *ay < 0.75 { egui::Align::Center } else { egui::Align::Min };
                        let sp = v.to_screen(rect, pos[0], pos[1]);
                        shapes.push(Shape::Text(egui::epaint::TextShape::new(sp, galley, col).with_angle_and_anchor(-(rot.to_radians() as f32), Align2([hx, vy]))));
                    }
                }
            }
        }
        painter.extend(shapes);
    }
}
