//! Hintergrundbilder aus geokodierten TIFF-Dateien (Orthophotos): bis zu zehn Bilder, jedes mit
//! eigenem Schalter. Fenster zum Hinzufügen (Dateien und Ausschnitt: ganzes Bild, Projektbereich
//! mit Rand, Koordinatenfenster der Parameter oder eigene Koordinaten), Speichern eines Bildes als
//! neues GeoTIFF, Zeichnen unter dem Modell, Liste in der Seitenleiste und das Bedienfeld neben den
//! Zoom-Werkzeugen mit den Bildschaltern und den Schiebereglern für die Transparenz von Bild und
//! Modell. Lesen und Schreiben der Bilder steht in `crate::ortho`.
//! Hardware: keine. Autor: Johann Gerner

use super::xyz_ui::{area_ui, fmt_rect, ordered, Area};
use super::*;
use crate::ortho::{self, Raster};

/// Höchstzahl gleichzeitig geladener Hintergrundbilder
pub const MAX_IMAGES: usize = 10;
/// Vorgabe für den Rand um das geladene Projekt (m)
const DEFAULT_MARGIN_M: f64 = 10.0;
/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 560.0;
/// So viele Dateinamen werden im Fenster einzeln gezeigt
const MAX_LISTED_FILES: usize = 6;
/// Hinweisfarbe
const WARN_COLOR: Color32 = Color32::from_rgb(190, 30, 30);
/// Höchster Wert der Transparenzregler (%)
pub const TRANSP_MAX: f32 = 100.0;
/// Breite der Schieberegler im Bedienfeld (Bildschirmpunkte)
const SLIDER_W: f32 = 90.0;
/// Rand beim Einpassen der Ansicht auf das Bild (Bildschirmpunkte)
const FIT_MARGIN_PX: f32 = 20.0;
/// Phase „Vergleichen“ im Ablaufbalken
const PHASE_COMPARE: usize = 3;
/// Bytes je Megabyte (Anzeige der Dateigröße)
const BYTES_PER_MB: f64 = 1e6;
/// Farbe der eingeschalteten Bildschalter im Bedienfeld
const BG_ACCENT: Color32 = Color32::from_rgb(13, 148, 136);
/// Seitenlänge der Bildschalter im Bedienfeld (Bildschirmpunkte)
const TOGGLE_SIZE: f32 = 22.0;

#[derive(Default)]
pub struct BgState {
    /// Fenster „Hintergrundbilder“ offen
    pub open: bool,
    /// gewählte Dateien für ein neues Bild
    pub form: Option<BgForm>,
    /// geladene Bilder (gezeichnet in dieser Reihenfolge, das letzte oben)
    pub layers: Vec<BgLayer>,
}

pub struct BgForm {
    inputs: Vec<PathBuf>,
    area: Area,
    margin: f64,
    /// eigene Koordinaten [xmin, ymin, xmax, ymax]
    win: [f64; 4],
    /// Umfang aller gewählten Bilder und Bildpunktgröße (oder Fehler beim Lesen der Lage)
    extent: Result<([f64; 4], f64), String>,
    msg: String,
}

pub struct BgLayer {
    pub name: String,
    pub raster: Arc<Raster>,
    /// Vorschau, die noch als Textur hochgeladen werden muss
    pub pending: Option<egui::ColorImage>,
    pub tex: Option<egui::TextureHandle>,
    pub sources: Vec<PathBuf>,
    /// Ausschnitt, mit dem das Bild geladen wurde (`None` = ganze Bilder)
    pub window: Option<[f64; 4]>,
    pub visible: bool,
}

/// Ergebnis der Hintergrundarbeit
pub struct BgDone {
    pub result: Result<(Raster, egui::ColorImage), String>,
    pub sources: Vec<PathBuf>,
    pub window: Option<[f64; 4]>,
}

/// Bild und Vorschau laden (auch beim Wiederherstellen aus der Ebenendatei)
pub fn load_image(inputs: &[PathBuf], window: Option<[f64; 4]>, max_side: usize, progress: crate::job::ProgressFn) -> Result<(Raster, egui::ColorImage), String> {
    let r = ortho::load(inputs, window, progress).map_err(|e| e.to_string())?;
    let img = ortho::preview(&r, max_side);
    Ok((r, img))
}

/// Anzeigename eines Bildes: Ordner/Datei der ersten Datei (DOP-Kacheln verschiedener Jahre heißen gleich)
pub fn image_name(sources: &[PathBuf]) -> String {
    let Some(first) = sources.first() else { return String::new() };
    let stem = first.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let dir = first.parent().and_then(|d| d.file_name()).map(|s| s.to_string_lossy().to_string());
    let mut n = match dir {
        Some(d) => format!("{}/{}", d, stem),
        None => stem,
    };
    if sources.len() > 1 {
        n += &format!(" + {}", sources.len() - 1);
    }
    n
}

impl BgLayer {
    pub fn new(raster: Raster, img: egui::ColorImage, sources: Vec<PathBuf>, window: Option<[f64; 4]>, visible: bool) -> Self {
        BgLayer { name: image_name(&sources), raster: Arc::new(raster), pending: Some(img), tex: None, sources, window, visible }
    }
}

/// Gemeinsamer Umfang der Bilder und feinste Bildpunktgröße
fn extent_of(inputs: &[PathBuf]) -> Result<([f64; 4], f64), String> {
    let mut all: Option<([f64; 4], f64)> = None;
    for p in inputs {
        let (b, px) = ortho::bounds_of(p).map_err(|e| e.to_string())?;
        all = Some(match all {
            None => (b, px),
            Some((a, q)) => ([a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])], q.min(px)),
        });
    }
    all.ok_or_else(|| "Keine Datei gewählt.".to_string())
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Bildpunktgröße mit Dezimalkomma
fn fmt_m(v: f64) -> String {
    format!("{:.2} m", v).replace('.', ",")
}

fn layer_info(r: &Raster) -> String {
    let mut s = format!("{} × {} Bildpunkte zu {}, {}", r.width, r.height, fmt_m(r.px), fmt_rect(r.bounds));
    if r.coarsen > 1.0 {
        s += &format!(" – gröber abgetastet (Faktor {:.0})", r.coarsen);
    }
    s
}

fn source_list(sources: &[PathBuf]) -> String {
    sources.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")
}

impl DgmApp {
    /// Werden Hintergrundbilder in dieser Phase gezeigt? Beim Vergleichen immer, sonst nur, wenn gewünscht.
    fn bg_phase_ok(&self) -> bool {
        self.settings.bg_always || self.shell.phase == PHASE_COMPARE
    }

    /// Ist gerade mindestens ein Hintergrundbild zu sehen?
    pub(super) fn bg_visible(&self) -> bool {
        self.bg_phase_ok() && self.bg.layers.iter().any(|l| l.visible)
    }

    /// Bedienfeld neben den Zoom-Werkzeugen anbieten? (Bilder geladen und in dieser Phase vorgesehen)
    pub(super) fn bg_panel_shown(&self) -> bool {
        !self.bg.layers.is_empty() && self.bg_phase_ok()
    }

    /// Befehl „Hintergrundbilder“: Fenster öffnen; ohne Bilder gleich die Dateiauswahl zeigen.
    pub(super) fn open_bg(&mut self) {
        self.bg.open = true;
        if self.bg.layers.is_empty() && self.bg.form.is_none() {
            self.bg_pick_files();
        }
    }

    fn bg_pick_files(&mut self) {
        let mut dlg = rfd::FileDialog::new().add_filter("Geokodiertes TIFF", &["tif", "tiff", "TIF", "TIFF"]).set_title("Ein Bild (eine oder mehrere Kacheln) auswählen");
        if !self.settings.data_dir.is_empty() && Path::new(&self.settings.data_dir).is_dir() {
            dlg = dlg.set_directory(&self.settings.data_dir);
        }
        if let Some(inputs) = dlg.pick_files().filter(|v| !v.is_empty()) {
            self.open_bg_with(inputs);
        }
    }

    /// Dateien für ein neues Bild vormerken (auch für den Testhaken).
    pub(super) fn open_bg_with(&mut self, inputs: Vec<PathBuf>) {
        let project_rect = self.xyz_project_rect(DEFAULT_MARGIN_M);
        self.bg.open = true;
        self.bg.form = Some(BgForm {
            area: if project_rect.is_some() { Area::Project } else { Area::All },
            margin: DEFAULT_MARGIN_M,
            win: project_rect.unwrap_or_default(),
            extent: extent_of(&inputs),
            msg: String::new(),
            inputs,
        });
    }

    /// Testhaken: Bild mit Projektbereich laden und die Phase „Vergleichen“ wählen.
    pub(super) fn test_background(&mut self, tif: PathBuf) {
        self.open_bg_with(vec![tif]);
        self.shell.phase = PHASE_COMPARE;
        self.start_bg();
    }

    pub(super) fn bg_window_ui(&mut self, ctx: &egui::Context) {
        if !self.bg.open {
            return;
        }
        let (window, project_rect) = match &self.bg.form {
            Some(f) => (self.area_rect(f.area, f.margin, f.win), self.xyz_project_rect(f.margin)),
            None => (Ok(None), None),
        };
        let params_rect = ordered(self.params_edit.win);
        let busy = self.job.is_some();
        let full = self.bg.layers.len() >= MAX_IMAGES;
        let mut open = true;
        let (mut load, mut pick, mut save, mut remove) = (false, false, None, None);
        let mut always = self.settings.bg_always;
        let (mut ti, mut tm) = (self.settings.bg_image_transp, self.settings.bg_model_transp);
        let layers = &mut self.bg.layers;
        let form = &mut self.bg.form;
        egui::Window::new(format!("Hintergrundbilder ({} von {})", layers.len(), MAX_IMAGES)).id(egui::Id::unique("bg_window")).open(&mut open).default_width(WIN_W).resizable(false).show(ctx, |ui| {
            ui.label("Orthophotos oder andere geokodierte TIFF-Bilder (GeoTIFF oder TIFF mit Weltdatei .tfw) unter das Modell legen – ganz oder nur einen Ausschnitt. Jedes Bild hat einen eigenen Schalter.");
            if !layers.is_empty() {
                ui.add_space(4.0);
                egui::Grid::new("bg_list").num_columns(2).striped(true).spacing([8.0, 6.0]).show(ui, |ui| {
                    for (i, l) in layers.iter_mut().enumerate() {
                        ui.checkbox(&mut l.visible, format!("{}  {}", i + 1, l.name)).on_hover_text(source_list(&l.sources));
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!busy, egui::Button::new("GeoTIFF speichern …").small()).on_hover_text("Bild bzw. Ausschnitt in voller Auflösung als neues GeoTIFF (mit Weltdatei .tfw) speichern").clicked() {
                                save = Some(i);
                            }
                            if ui.small_button("Entfernen").clicked() {
                                remove = Some(i);
                            }
                        });
                        ui.end_row();
                        ui.label("");
                        ui.weak(format!("{}{}", if l.window.is_some() { "Ausschnitt: " } else { "" }, layer_info(&l.raster)));
                        ui.end_row();
                    }
                });
                ui.checkbox(&mut always, "auch bei der Modellerstellung anzeigen (sonst nur beim Vergleichen)");
                egui::Grid::new("bg_sliders").num_columns(2).show(ui, |ui| {
                    ui.label("Transparenz Bild");
                    ui.add(egui::Slider::new(&mut ti, 0.0..=TRANSP_MAX).suffix(" %").integer());
                    ui.end_row();
                    ui.label("Transparenz Modell");
                    ui.add(egui::Slider::new(&mut tm, 0.0..=TRANSP_MAX).suffix(" %").integer());
                    ui.end_row();
                });
            }
            ui.separator();
            ui.label(egui::RichText::new("Bild hinzufügen").strong());
            if full {
                ui.colored_label(WARN_COLOR, format!("Es sind bereits {} Bilder geladen – zuerst eines entfernen.", MAX_IMAGES));
            }
            match form {
                None => {
                    pick = ui.add_enabled(!full, egui::Button::new("Dateien wählen …")).clicked();
                }
                Some(f) => {
                    egui::Grid::new("bg_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                        ui.label("Dateien");
                        ui.vertical(|ui| {
                            for p in f.inputs.iter().take(MAX_LISTED_FILES) {
                                let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                                ui.label(format!("{}  ({:.1} MB)", file_name(p), size as f64 / BYTES_PER_MB)).on_hover_text(p.display().to_string());
                            }
                            if f.inputs.len() > MAX_LISTED_FILES {
                                ui.weak(format!("… und {} weitere", f.inputs.len() - MAX_LISTED_FILES));
                            }
                            match &f.extent {
                                Ok((b, px)) => ui.weak(format!("Umfang {}, Bildpunkt {}", fmt_rect(*b), fmt_m(*px))),
                                Err(e) => ui.colored_label(WARN_COLOR, e),
                            };
                            pick = ui.small_button("Andere Dateien …").clicked();
                        });
                        ui.end_row();

                        ui.label("Ausschnitt");
                        area_ui(ui, "bg_win", "ganzes Bild", &mut f.area, &mut f.margin, &mut f.win, project_rect, params_rect, window.as_ref().err().map(|e| e.as_str()));
                        ui.end_row();
                    });
                    let ok = window.is_ok() && f.extent.is_ok() && !f.inputs.is_empty() && !busy && !full;
                    load = ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Bild laden").strong())).clicked();
                    if !f.msg.is_empty() {
                        ui.label(&f.msg);
                    }
                }
            }
        });
        self.settings.bg_always = always;
        self.settings.bg_image_transp = ti;
        self.settings.bg_model_transp = tm;
        if !open {
            self.bg.open = false;
            self.bg.form = None;
            return;
        }
        if let Some(i) = remove {
            let l = self.bg.layers.remove(i);
            self.status = format!("Hintergrundbild {} entfernt.", l.name);
        }
        if let Some(i) = save {
            self.save_bg(i);
        }
        if pick {
            self.bg_pick_files();
        }
        if load {
            self.start_bg();
        }
    }

    fn start_bg(&mut self) {
        let Some(f) = &self.bg.form else { return };
        if self.bg.layers.len() >= MAX_IMAGES {
            self.status = format!("Es sind bereits {} Hintergrundbilder geladen.", MAX_IMAGES);
            return;
        }
        let window = match self.area_rect(f.area, f.margin, f.win) {
            Ok(w) => w,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let inputs = f.inputs.clone();
        let max_side = ortho::PREVIEW_MAX_SIDE.min(self.max_texture_side);
        self.spawn_job("Hintergrundbild laden", move |prog| {
            let result = load_image(&inputs, window, max_side, &mut |fr, st| prog.set(fr, st));
            Ok(JobDone::Background(Box::new(BgDone { result, sources: inputs, window })))
        });
    }

    /// Geladenes Bild übernehmen; ohne Projekt die Ansicht auf das Bild einpassen.
    pub(super) fn finish_bg(&mut self, d: BgDone) {
        match d.result {
            Ok((raster, img)) => {
                let b = raster.bounds;
                self.status = format!("Hintergrundbild geladen: {} × {} Bildpunkte zu {}.", raster.width, raster.height, fmt_m(raster.px));
                if let Some(dir) = d.sources.first().and_then(|p| p.parent()) {
                    self.settings.data_dir = dir.display().to_string();
                }
                self.bg.layers.push(BgLayer::new(raster, img, d.sources, d.window, true));
                self.bg.form = None;
                if !self.bg_phase_ok() {
                    self.status += " Es wird beim Vergleichen gezeigt (oder überall, wenn „auch bei der Modellerstellung“ gewählt ist).";
                }
                if self.project.is_none() {
                    self.view.fit(self.map_rect, b, FIT_MARGIN_PX, true);
                }
            }
            Err(e) => {
                self.status = format!("Hintergrundbild: {}", e);
                if let Some(f) = &mut self.bg.form {
                    f.msg = self.status.clone();
                }
            }
        }
    }

    /// Ein Bild (bzw. seinen Ausschnitt) als GeoTIFF speichern (im Hintergrund).
    fn save_bg(&mut self, i: usize) {
        let Some(l) = self.bg.layers.get(i) else { return };
        let first = l.sources.first().cloned().unwrap_or_default();
        let stem = first.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Hintergrund".into());
        let mut dlg = rfd::FileDialog::new().add_filter("GeoTIFF", &["tif"]).set_title("Bild als GeoTIFF speichern").set_file_name(format!("{}-Ausschnitt.tif", stem));
        if let Some(d) = first.parent().filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(d);
        }
        let Some(path) = dlg.save_file() else { return };
        if l.sources.iter().any(|s| s == &path || matches!((s.canonicalize(), path.canonicalize()), (Ok(a), Ok(b)) if a == b)) {
            self.status = "Das Quellbild darf nicht überschrieben werden – anderen Dateinamen wählen.".into();
            return;
        }
        let raster = l.raster.clone();
        self.spawn_job("GeoTIFF speichern", move |prog| {
            prog.set_indeterminate("GeoTIFF schreiben");
            let msg = match ortho::save_geotiff(&raster, &path) {
                Ok(()) => format!("GeoTIFF gespeichert: {} ({} × {} Bildpunkte, Weltdatei .tfw daneben).", path.display(), raster.width, raster.height),
                Err(e) => format!("GeoTIFF konnte nicht gespeichert werden: {}", e),
            };
            Ok(JobDone::Message(msg))
        });
    }

    /// Eingeschaltete Hintergrundbilder zeichnen (nur der sichtbare Teil, damit die Bildschirmkoordinaten klein bleiben).
    pub(super) fn draw_background(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        if !self.bg_phase_ok() {
            return;
        }
        let alpha = 1.0 - self.settings.bg_image_transp / TRANSP_MAX;
        if alpha <= 0.0 {
            return;
        }
        let vis = self.view.world_rect(rect);
        let view = self.view;
        for l in self.bg.layers.iter_mut().filter(|l| l.visible) {
            if let Some(img) = l.pending.take() {
                l.tex = Some(ctx.load_texture(format!("hintergrundbild-{}", l.name), img, egui::TextureOptions::LINEAR));
            }
            let Some(tex) = &l.tex else { continue };
            let b = l.raster.bounds;
            let r = [b[0].max(vis[0]), b[1].max(vis[1]), b[2].min(vis[2]), b[3].min(vis[3])];
            if r[2] <= r[0] || r[3] <= r[1] {
                continue;
            }
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            let uv = Rect::from_min_max(Pos2::new(((r[0] - b[0]) / w) as f32, ((b[3] - r[3]) / h) as f32), Pos2::new(((r[2] - b[0]) / w) as f32, ((b[3] - r[1]) / h) as f32));
            let screen = Rect::from_two_pos(view.to_screen(rect, r[0], r[3]), view.to_screen(rect, r[2], r[1]));
            painter.image(tex.id(), screen, uv, Color32::WHITE.gamma_multiply(alpha));
        }
    }

    /// Deckkraft, mit der das Modell über den Hintergrundbildern gezeichnet wird
    pub(super) fn model_opacity(&self) -> f32 {
        if self.bg_visible() {
            1.0 - self.settings.bg_model_transp / TRANSP_MAX
        } else {
            1.0
        }
    }

    /// Sichtbare Hintergrundbilder für die PDF-Ausgabe: auf den Druckausschnitt `region` zugeschnitten und
    /// auf etwa 200 dpi bei Maßstab 1:`scale_n` verkleinert (Blockmittel), mit der Bildtransparenz der Einstellungen.
    pub(super) fn bg_export_images(&self, region: [f64; 4], scale_n: f64) -> Vec<crate::scene::Image> {
        const DPI: f64 = 200.0;
        const MAX_SIDE: usize = 4000;
        let mut out = Vec::new();
        if !self.bg_phase_ok() {
            return out;
        }
        let opacity = 1.0 - self.settings.bg_image_transp as f64 / TRANSP_MAX as f64;
        if opacity <= 0.0 {
            return out;
        }
        let target_m = scale_n / 1000.0 * 25.4 / DPI;
        for l in self.bg.layers.iter().filter(|l| l.visible) {
            let r = &*l.raster;
            let b = r.bounds;
            let w = [b[0].max(region[0]), b[1].max(region[1]), b[2].min(region[2]), b[3].min(region[3])];
            if w[2] <= w[0] || w[3] <= w[1] || r.width == 0 || r.height == 0 {
                continue;
            }
            // Bildpunktbereich des Ausschnitts (Zeile 0 = Norden)
            let x0 = (((w[0] - b[0]) / r.px).floor().max(0.0) as usize).min(r.width - 1);
            let x1 = (((w[2] - b[0]) / r.px).ceil() as usize).clamp(x0 + 1, r.width);
            let y0 = (((b[3] - w[3]) / r.py).floor().max(0.0) as usize).min(r.height - 1);
            let y1 = (((b[3] - w[1]) / r.py).ceil() as usize).clamp(y0 + 1, r.height);
            let mut step = ((target_m / r.px.min(r.py)).floor() as usize).max(1);
            step = step.max((x1 - x0).max(y1 - y0).div_ceil(MAX_SIDE));
            let (ow, oh) = ((x1 - x0).div_ceil(step), (y1 - y0).div_ceil(step));
            let mut rgb = Vec::with_capacity(ow * oh * 3);
            let mut alpha = Vec::with_capacity(ow * oh);
            let mut any_clear = false;
            for by in 0..oh {
                for bx in 0..ow {
                    let (mut s, mut sa, mut cnt) = ([0u32; 3], 0u32, 0u32);
                    for y in (y0 + by * step)..(y0 + (by + 1) * step).min(y1) {
                        for x in (x0 + bx * step)..(x0 + (bx + 1) * step).min(x1) {
                            let o = (y * r.width + x) * 4;
                            let a = r.rgba[o + 3] as u32;
                            for c in 0..3 {
                                s[c] += r.rgba[o + c] as u32 * a;
                            }
                            sa += a;
                            cnt += 1;
                        }
                    }
                    let div = sa.max(1);
                    rgb.extend_from_slice(&[(s[0] / div) as u8, (s[1] / div) as u8, (s[2] / div) as u8]);
                    let a = (sa / cnt.max(1)) as u8;
                    any_clear |= a < 255;
                    alpha.push(a);
                }
            }
            // Außenkanten der zugeschnittenen Bildpunkte (letzter Block kann kürzer sein)
            let bounds = [b[0] + x0 as f64 * r.px, b[3] - y1 as f64 * r.py, b[0] + x1 as f64 * r.px, b[3] - y0 as f64 * r.py];
            out.push(crate::scene::Image { name: format!("Hintergrundbild {}", l.name), width: ow, height: oh, rgb, alpha: any_clear.then_some(alpha), bounds, opacity });
        }
        out
    }

    /// Hintergrundbilder in der Seitenleiste (je Bild ein Schalter).
    pub(super) fn bg_side_panel(&mut self, ui: &mut Ui) {
        if self.bg.layers.is_empty() {
            return;
        }
        let shown = self.bg_phase_ok();
        let mut open_window = false;
        ui.horizontal(|ui| {
            ui.label(format!("Hintergrundbilder ({})", self.bg.layers.len()));
            open_window = ui.small_button("…").on_hover_text("Bilder hinzufügen, speichern, entfernen").clicked();
        });
        ui.indent("bg_side", |ui| {
            for l in &mut self.bg.layers {
                ui.checkbox(&mut l.visible, &l.name).on_hover_text(source_list(&l.sources));
            }
            if !shown {
                ui.weak("sichtbar beim Vergleichen (oder „auch bei der Modellerstellung“ wählen)");
            }
        });
        if open_window {
            self.bg.open = true;
        }
    }

    /// Bedienfeld neben den Zoom-Werkzeugen: Schalter je Bild und Transparenz von Bild und Modell.
    pub(super) fn bg_tools(&mut self, ui: &mut Ui) {
        egui::Frame::popup(ui.style()).corner_radius(10).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = SLIDER_W;
                icons::icon(ui, "ortho", 20.0, BG_ACCENT);
                for (i, l) in self.bg.layers.iter_mut().enumerate() {
                    let text = egui::RichText::new(format!("{}", i + 1)).strong();
                    let text = if l.visible { text.color(Color32::WHITE) } else { text };
                    let b = egui::Button::new(text).fill(if l.visible { BG_ACCENT } else { Color32::TRANSPARENT }).min_size(Vec2::splat(TOGGLE_SIZE));
                    if ui.add(b).on_hover_text(format!("{} – {}", l.name, if l.visible { "ausblenden" } else { "einblenden" })).clicked() {
                        l.visible = !l.visible;
                    }
                }
                let any = self.bg.layers.iter().any(|l| l.visible);
                ui.add_space(4.0);
                ui.add_enabled_ui(any, |ui| {
                    ui.label("Bild");
                    ui.add(egui::Slider::new(&mut self.settings.bg_image_transp, 0.0..=TRANSP_MAX).suffix(" %").integer()).on_hover_text("Transparenz der Hintergrundbilder (0 % = deckend)");
                    ui.add_space(6.0);
                    ui.label("Modell");
                    ui.add(egui::Slider::new(&mut self.settings.bg_model_transp, 0.0..=TRANSP_MAX).suffix(" %").integer()).on_hover_text("Transparenz der Modelldaten über dem Bild (0 % = deckend)");
                });
            });
        });
    }
}
