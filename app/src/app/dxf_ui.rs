//! DXF-Zeichnung als eigene Darstellungsebene: Fenster zum Einlesen einer DXF-Datei mit Ausschnitt
//! (ganze Zeichnung, Projektbereich mit Rand, Koordinatenfenster der Parameter oder eigene
//! Koordinaten), Ebene „DXF“ mit allen DXF-Layern als einzeln schaltbare Unterlayer in der
//! Seitenleiste, Zeichnen auf der Karte und Speichern des Ausschnitts als DXF.
//! Lesen, Zuschneiden und Schreiben stehen in `crate::dxf_layer`.
//! Hardware: keine. Autor: Johann Gerner

use super::xyz_ui::{area_ui, fmt_rect, ordered, Area};
use super::*;
use crate::dxf_layer::{self, Drawing, Geom};

/// Vorgabe für den Rand um das geladene Projekt (m)
const DEFAULT_MARGIN_M: f64 = 10.0;
/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 520.0;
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

#[derive(Default)]
pub struct DxfLayerState {
    pub form: Option<DxfForm>,
    pub loaded: Option<DxfLoaded>,
    /// Ebene „DXF“ eingeschaltet
    pub on: bool,
    /// beim Speichern nur die eingeschalteten Unterlayer schreiben
    pub save_visible_only: bool,
}

pub struct DxfForm {
    input: PathBuf,
    /// ganze gelesene Zeichnung (`None`, solange sie gelesen wird)
    full: Option<Result<Drawing, String>>,
    area: Area,
    margin: f64,
    win: [f64; 4],
    msg: String,
    /// Testhaken: nach dem Lesen gleich übernehmen und das Fenster schließen
    auto_apply: bool,
}

pub struct DxfLoaded {
    pub d: Drawing,
    /// Unterlayer eingeschaltet (je DXF-Layer)
    pub visible: Vec<bool>,
    source: PathBuf,
    cut: Option<[f64; 4]>,
}

/// Ergebnis des Lesens im Hintergrund
pub struct DxfRead {
    pub path: PathBuf,
    pub result: Result<Drawing, String>,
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
    /// Befehl „DXF-Zeichnung“: Fenster öffnen; ohne geladene Zeichnung gleich die Dateiauswahl.
    pub(super) fn open_dxf_layer(&mut self) {
        if self.dxl.form.is_some() {
            return;
        }
        match self.dxl.loaded.as_ref().map(|l| l.source.clone()) {
            Some(src) => self.open_dxf_layer_with(src, false),
            None => self.dxf_layer_pick(),
        }
    }

    fn dxf_layer_pick(&mut self) {
        let mut dlg = rfd::FileDialog::new().add_filter("DXF-Zeichnung", &["dxf", "DXF"]).set_title("DXF-Zeichnung einlesen");
        if !self.settings.data_dir.is_empty() && Path::new(&self.settings.data_dir).is_dir() {
            dlg = dlg.set_directory(&self.settings.data_dir);
        }
        if let Some(p) = dlg.pick_file() {
            self.open_dxf_layer_with(p, false);
        }
    }

    /// Fenster mit einer Datei öffnen und die Datei im Hintergrund lesen (auch für den Testhaken).
    pub(super) fn open_dxf_layer_with(&mut self, input: PathBuf, auto_apply: bool) {
        let project_rect = self.xyz_project_rect(DEFAULT_MARGIN_M);
        self.dxl.form = Some(DxfForm {
            input: input.clone(),
            full: None,
            area: if project_rect.is_some() { Area::Project } else { Area::All },
            margin: DEFAULT_MARGIN_M,
            win: project_rect.unwrap_or_default(),
            msg: String::new(),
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
        }
    }

    /// Zeichnung (oder ihren Ausschnitt) als Ebene übernehmen.
    fn dxf_layer_apply(&mut self) {
        let Some(f) = &self.dxl.form else { return };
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
        let source = f.input.clone();
        self.status = format!("DXF-Zeichnung {} übernommen: {}.", file_name(&source), summary(&d).lines().next().unwrap_or_default());
        if let Some(dir) = source.parent() {
            self.settings.data_dir = dir.display().to_string();
        }
        if self.project.is_none() && !self.bg_visible() {
            if let Some(b) = d.bounds {
                self.view.fit(self.map_rect, b, FIT_MARGIN_PX, true);
            }
        }
        let visible = d.layers.iter().map(|l| !l.off_in_file).collect();
        self.dxl.loaded = Some(DxfLoaded { d, visible, source, cut: window });
        self.dxl.on = true;
        if let Some(f) = &mut self.dxl.form {
            f.msg.clear();
        }
    }

    pub(super) fn dxf_layer_window(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.dxl.form else { return };
        let window = self.area_rect(f.area, f.margin, f.win);
        let project_rect = self.xyz_project_rect(f.margin);
        let params_rect = ordered(self.params_edit.win);
        let busy = self.job.is_some();
        let loaded = self.dxl.loaded.as_ref().map(|l| (summary(&l.d), file_name(&l.source), l.cut.is_some()));
        let mut save_visible_only = self.dxl.save_visible_only;
        let Some(f) = &mut self.dxl.form else { return };
        let mut open = true;
        let (mut apply, mut pick, mut save, mut remove) = (false, false, false, false);
        egui::Window::new("DXF-Zeichnung").open(&mut open).default_width(WIN_W).resizable(false).show(ctx, |ui| {
            ui.label("Eine DXF-Zeichnung (z. B. ALKIS-Auszug) als eigene Ebene „DXF“ einlesen. Ihre Layer erscheinen in der Seitenleiste als Unterlayer und lassen sich einzeln schalten.");
            ui.add_space(4.0);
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
                    pick = ui.small_button("Andere Datei …").clicked();
                });
                ui.end_row();

                ui.label("Ausschnitt");
                area_ui(ui, "dxl_win", "ganze Zeichnung", &mut f.area, &mut f.margin, &mut f.win, project_rect, params_rect, window.as_ref().err().map(|e| e.as_str()));
                ui.end_row();
            });
            ui.add_space(4.0);
            let ok = window.is_ok() && matches!(f.full, Some(Ok(_)));
            apply = ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Übernehmen").strong())).clicked();
            if !f.msg.is_empty() {
                ui.colored_label(WARN_COLOR, &f.msg);
            }
            if let Some((s, name, cut)) = &loaded {
                ui.separator();
                ui.label(egui::RichText::new(if *cut { format!("Geladen: {} (Ausschnitt)", name) } else { format!("Geladen: {}", name) }).strong());
                ui.weak(s);
                ui.checkbox(&mut save_visible_only, "beim Speichern nur eingeschaltete Unterlayer");
                ui.horizontal(|ui| {
                    save = ui.add_enabled(!busy, egui::Button::new("Als DXF speichern …")).on_hover_text("Die geladene Zeichnung bzw. den Ausschnitt als DXF (R12) speichern").clicked();
                    remove = ui.button("Zeichnung entfernen").clicked();
                });
            }
        });
        self.dxl.save_visible_only = save_visible_only;
        if !open {
            self.dxl.form = None;
            return;
        }
        if pick {
            self.dxl.form = None;
            self.dxf_layer_pick();
            return;
        }
        if apply {
            self.dxf_layer_apply();
        }
        if remove {
            self.dxl.loaded = None;
            self.status = "DXF-Zeichnung entfernt.".into();
        }
        if save {
            self.dxf_layer_save();
        }
    }

    /// Geladene Zeichnung (Ausschnitt) als DXF speichern.
    fn dxf_layer_save(&mut self) {
        let Some(l) = &self.dxl.loaded else { return };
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
        self.status = match dxf_layer::write(&l.d, &vis, &path) {
            Ok(n) => format!("DXF gespeichert: {} ({} Elemente).", path.display(), n),
            Err(e) => format!("DXF konnte nicht gespeichert werden: {}", e),
        };
    }

    /// Ebene „DXF“ mit ihren Unterlayern in der Seitenleiste.
    pub(super) fn dxf_layer_panel(&mut self, ui: &mut Ui) {
        let Some(l) = &mut self.dxl.loaded else { return };
        let mut open_window = false;
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.dxl.on, format!("DXF: {}", file_name(&l.source))).on_hover_text(l.source.display().to_string());
            open_window = ui.small_button("…").on_hover_text("Einlesen, Ausschnitt, Speichern").clicked();
        });
        ui.add_enabled_ui(self.dxl.on, |ui| {
            ui.indent("dxl", |ui| {
                let used = l.d.layers.iter().filter(|x| x.count > 0).count();
                egui::CollapsingHeader::new(format!("Unterlayer ({})", used)).id_salt("dxl_sub").default_open(true).show(ui, |ui| {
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
        if open_window {
            self.open_dxf_layer();
        }
    }

    /// DXF-Zeichnung auf der Karte zeichnen (über dem Modell).
    pub(super) fn draw_dxf_layer(&self, painter: &egui::Painter, rect: Rect) {
        if !self.dxl.on {
            return;
        }
        let Some(l) = &self.dxl.loaded else { return };
        let v = &self.view;
        let vis = v.world_rect(rect);
        let ppm = v.ppm as f32;
        let mut shapes = Vec::new();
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
                    let anchor = Align2([hx, vy]);
                    let sp = v.to_screen(rect, pos[0], pos[1]);
                    shapes.push(Shape::Text(egui::epaint::TextShape::new(sp, galley, col).with_angle_and_anchor(-(rot.to_radians() as f32), anchor)));
                }
            }
        }
        painter.extend(shapes);
    }
}
