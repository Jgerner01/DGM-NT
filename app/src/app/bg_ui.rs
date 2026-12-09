//! Hintergrundbild aus geokodierten TIFF-Dateien (Orthophotos): Fenster zum Wählen der Dateien
//! und des Ausschnitts (ganzes Bild, Projektbereich mit Rand, Koordinatenfenster der Parameter
//! oder eigene Koordinaten), Speichern des Ausschnitts als neues GeoTIFF, Zeichnen unter dem
//! Modell und das Bedienfeld neben den Zoom-Werkzeugen mit den Schiebereglern für die
//! Transparenz von Bild und Modell. Lesen und Schreiben der Bilder steht in `crate::ortho`.
//! Hardware: keine. Autor: Johann Gerner

use super::xyz_ui::{area_ui, fmt_rect, Area};
use super::*;
use crate::ortho::{self, Raster};

/// Vorgabe für den Rand um das geladene Projekt (m)
const DEFAULT_MARGIN_M: f64 = 10.0;
/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 520.0;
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
/// Farbe des Augensymbols im Bedienfeld
const BG_ACCENT: Color32 = Color32::from_rgb(13, 148, 136);

#[derive(Default)]
pub struct BgState {
    /// offenes Fenster
    pub form: Option<BgForm>,
    /// geladenes Hintergrundbild
    pub layer: Option<BgLayer>,
    /// mit dem Augensymbol ausgeblendet
    pub hidden: bool,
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
    raster: Arc<Raster>,
    /// Vorschau, die noch als Textur hochgeladen werden muss
    pending: Option<egui::ColorImage>,
    tex: Option<egui::TextureHandle>,
    sources: Vec<PathBuf>,
    /// nur ein Ausschnitt (sonst ganze Bilder)
    cut: bool,
}

/// Ergebnis der Hintergrundarbeit
pub struct BgDone {
    pub result: Result<(Raster, egui::ColorImage), String>,
    pub sources: Vec<PathBuf>,
    pub cut: bool,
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

impl DgmApp {
    /// Wird das Hintergrundbild jetzt gezeigt? Beim Vergleichen immer, sonst nur, wenn gewünscht.
    pub(super) fn bg_visible(&self) -> bool {
        self.bg.layer.is_some() && !self.bg.hidden && (self.settings.bg_always || self.shell.phase == PHASE_COMPARE)
    }

    /// Bedienfeld neben den Zoom-Werkzeugen anbieten? (Bild geladen und in dieser Phase vorgesehen)
    pub(super) fn bg_panel_shown(&self) -> bool {
        self.bg.layer.is_some() && (self.settings.bg_always || self.shell.phase == PHASE_COMPARE)
    }

    /// Befehl „Hintergrundbild“: Fenster öffnen, ohne Dateien gleich die Dateiauswahl zeigen.
    pub(super) fn open_bg(&mut self) {
        if self.bg.form.is_some() {
            return;
        }
        let sources = self.bg.layer.as_ref().map(|l| l.sources.clone()).unwrap_or_default();
        if sources.is_empty() {
            self.bg_pick_files();
        } else {
            self.open_bg_with(sources);
        }
    }

    fn bg_pick_files(&mut self) {
        let mut dlg = rfd::FileDialog::new().add_filter("Geokodiertes TIFF", &["tif", "tiff", "TIF", "TIFF"]).set_title("Ein oder mehrere geokodierte TIFF-Bilder auswählen");
        if !self.settings.data_dir.is_empty() && Path::new(&self.settings.data_dir).is_dir() {
            dlg = dlg.set_directory(&self.settings.data_dir);
        }
        if let Some(inputs) = dlg.pick_files().filter(|v| !v.is_empty()) {
            self.open_bg_with(inputs);
        }
    }

    /// Fenster mit den gewählten Dateien öffnen (auch für den Testhaken).
    pub(super) fn open_bg_with(&mut self, inputs: Vec<PathBuf>) {
        let project_rect = self.xyz_project_rect(DEFAULT_MARGIN_M);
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
        let Some(f) = &self.bg.form else { return };
        let window = self.area_rect(f.area, f.margin, f.win);
        let project_rect = self.xyz_project_rect(f.margin);
        let params_rect = super::xyz_ui::ordered(self.params_edit.win);
        let busy = self.job.is_some();
        let info = self.bg.layer.as_ref().map(|l| {
            let r = &l.raster;
            let mut s = format!("{} × {} Bildpunkte zu {}, {}", r.width, r.height, fmt_m(r.px), fmt_rect(r.bounds));
            if r.coarsen > 1.0 {
                s += &format!(" – gröber abgetastet (Faktor {:.0}), weil das Bild sonst zu groß würde", r.coarsen);
            }
            (s, l.sources.iter().map(|p| file_name(p)).collect::<Vec<_>>().join(", "), l.cut)
        });
        let Some(f) = &mut self.bg.form else { return };
        let mut open = true;
        let (mut load, mut pick, mut save, mut remove) = (false, false, false, false);
        let mut always = self.settings.bg_always;
        let mut shown = !self.bg.hidden;
        let (mut ti, mut tm) = (self.settings.bg_image_transp, self.settings.bg_model_transp);
        egui::Window::new("Hintergrundbild – geokodiertes TIFF").open(&mut open).default_width(WIN_W).resizable(false).show(ctx, |ui| {
            ui.label("Orthophotos oder andere geokodierte TIFF-Bilder (GeoTIFF oder TIFF mit Weltdatei .tfw) als Hintergrund unter das Modell legen – ganz oder nur einen Ausschnitt.");
            ui.add_space(4.0);
            egui::Grid::new("bg_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Bilder");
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
                    pick = ui.small_button("Andere Bilder …").clicked();
                });
                ui.end_row();

                ui.label("Ausschnitt");
                area_ui(ui, "bg_win", "ganzes Bild", &mut f.area, &mut f.margin, &mut f.win, project_rect, params_rect, window.as_ref().err().map(|e| e.as_str()));
                ui.end_row();
            });
            ui.add_space(4.0);
            let ok = window.is_ok() && f.extent.is_ok() && !f.inputs.is_empty() && !busy;
            load = ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Bild laden").strong())).clicked();
            if !f.msg.is_empty() {
                ui.label(&f.msg);
            }
            if let Some((s, names, cut)) = &info {
                ui.separator();
                ui.label(egui::RichText::new(if *cut { "Geladen (Ausschnitt)" } else { "Geladen" }).strong());
                ui.weak(names);
                ui.weak(s);
                ui.checkbox(&mut shown, "Hintergrundbild anzeigen");
                ui.checkbox(&mut always, "auch bei der Modellerstellung anzeigen (sonst nur beim Vergleichen)");
                egui::Grid::new("bg_sliders").num_columns(2).show(ui, |ui| {
                    ui.label("Transparenz Bild");
                    ui.add(egui::Slider::new(&mut ti, 0.0..=TRANSP_MAX).suffix(" %").integer());
                    ui.end_row();
                    ui.label("Transparenz Modell");
                    ui.add(egui::Slider::new(&mut tm, 0.0..=TRANSP_MAX).suffix(" %").integer());
                    ui.end_row();
                });
                ui.horizontal(|ui| {
                    save = ui.add_enabled(!busy, egui::Button::new("Als GeoTIFF speichern …")).on_hover_text("Den geladenen Ausschnitt in voller Auflösung als neues GeoTIFF (mit Weltdatei .tfw) speichern").clicked();
                    remove = ui.button("Bild entfernen").clicked();
                });
            }
        });
        self.settings.bg_always = always;
        self.bg.hidden = !shown;
        self.settings.bg_image_transp = ti;
        self.settings.bg_model_transp = tm;
        if !open {
            self.bg.form = None;
            return;
        }
        if pick {
            self.bg_pick_files();
            return;
        }
        if remove {
            self.bg.layer = None;
            self.status = "Hintergrundbild entfernt.".into();
        }
        if save {
            self.save_bg();
        }
        if load {
            self.start_bg();
        }
    }

    fn start_bg(&mut self) {
        let Some(f) = &self.bg.form else { return };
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
            let result = ortho::load(&inputs, window, &mut |fr, st| prog.set(fr, st)).map_err(|e| e.to_string()).map(|r| {
                prog.set_indeterminate("Vorschau bilden");
                let img = ortho::preview(&r, max_side);
                (r, img)
            });
            Ok(JobDone::Background(Box::new(BgDone { result, sources: inputs, cut: window.is_some() })))
        });
    }

    /// Geladenes Bild übernehmen; ohne Projekt die Ansicht auf das Bild einpassen.
    pub(super) fn finish_bg(&mut self, d: BgDone) {
        match d.result {
            Ok((raster, img)) => {
                let b = raster.bounds;
                self.status = format!("Hintergrundbild geladen: {} × {} Bildpunkte zu {}.", raster.width, raster.height, fmt_m(raster.px));
                if let Some(f) = &mut self.bg.form {
                    f.msg.clear();
                }
                if let Some(dir) = d.sources.first().and_then(|p| p.parent()) {
                    self.settings.data_dir = dir.display().to_string();
                }
                self.bg.layer = Some(BgLayer { raster: Arc::new(raster), pending: Some(img), tex: None, sources: d.sources, cut: d.cut });
                self.bg.hidden = false;
                if !self.settings.bg_always && self.shell.phase != PHASE_COMPARE {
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

    /// Den geladenen Ausschnitt als GeoTIFF speichern (im Hintergrund).
    fn save_bg(&mut self) {
        let Some(l) = &self.bg.layer else { return };
        let first = l.sources.first().cloned().unwrap_or_default();
        let stem = first.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "Hintergrund".into());
        let mut dlg = rfd::FileDialog::new().add_filter("GeoTIFF", &["tif"]).set_title("Ausschnitt als GeoTIFF speichern").set_file_name(format!("{}-Ausschnitt.tif", stem));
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

    /// Hintergrundbild zeichnen (nur der sichtbare Teil, damit die Bildschirmkoordinaten klein bleiben).
    pub(super) fn draw_background(&mut self, ctx: &egui::Context, painter: &egui::Painter, rect: Rect) {
        if !self.bg_visible() {
            return;
        }
        let alpha = 1.0 - self.settings.bg_image_transp / TRANSP_MAX;
        let vis = self.view.world_rect(rect);
        let Some(l) = &mut self.bg.layer else { return };
        if let Some(img) = l.pending.take() {
            l.tex = Some(ctx.load_texture("hintergrundbild", img, egui::TextureOptions::LINEAR));
        }
        let Some(tex) = &l.tex else { return };
        let b = l.raster.bounds;
        let r = [b[0].max(vis[0]), b[1].max(vis[1]), b[2].min(vis[2]), b[3].min(vis[3])];
        if r[2] <= r[0] || r[3] <= r[1] || alpha <= 0.0 {
            return;
        }
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let uv = Rect::from_min_max(Pos2::new(((r[0] - b[0]) / w) as f32, ((b[3] - r[3]) / h) as f32), Pos2::new(((r[2] - b[0]) / w) as f32, ((b[3] - r[1]) / h) as f32));
        let screen = Rect::from_two_pos(self.view.to_screen(rect, r[0], r[3]), self.view.to_screen(rect, r[2], r[1]));
        painter.image(tex.id(), screen, uv, Color32::WHITE.gamma_multiply(alpha));
    }

    /// Deckkraft, mit der das Modell über dem Hintergrundbild gezeichnet wird
    pub(super) fn model_opacity(&self) -> f32 {
        if self.bg_visible() {
            1.0 - self.settings.bg_model_transp / TRANSP_MAX
        } else {
            1.0
        }
    }

    /// Bedienfeld neben den Zoom-Werkzeugen: Bild ein/aus und Transparenz von Bild und Modell.
    pub(super) fn bg_tools(&mut self, ui: &mut Ui) {
        egui::Frame::popup(ui.style()).corner_radius(10).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = SLIDER_W;
                let shown = !self.bg.hidden;
                let tip = if shown { "Hintergrundbild ausblenden" } else { "Hintergrundbild einblenden" };
                if icons::button(ui, "ortho", 20.0, tip, shown, true, BG_ACCENT).clicked() {
                    self.bg.hidden = shown;
                }
                ui.add_enabled_ui(shown, |ui| {
                    ui.label("Bild");
                    ui.add(egui::Slider::new(&mut self.settings.bg_image_transp, 0.0..=TRANSP_MAX).suffix(" %").integer()).on_hover_text("Transparenz des Hintergrundbildes (0 % = deckend)");
                    ui.add_space(6.0);
                    ui.label("Modell");
                    ui.add(egui::Slider::new(&mut self.settings.bg_model_transp, 0.0..=TRANSP_MAX).suffix(" %").integer()).on_hover_text("Transparenz der Modelldaten über dem Bild (0 % = deckend)");
                });
            });
        });
    }
}
