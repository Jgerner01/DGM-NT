//! Fenster „XYZ → GM1“: XYZ-Höhendateien wählen, Spaltenaufbau und automatische Nummerierung
//! einstellen, einen Ausschnitt festlegen (ganze Datei, Bereich des geladenen Projekts mit Rand,
//! Koordinatenfenster der Parameter oder eigene Koordinaten), als GM1 schreiben und gleich einlesen:
//! als Projekt öffnen oder als zweites Modell für den Vergleich laden.
//! Die Umwandlung selbst steht in `crate::xyz`.
//! Hardware: keine. Autor: Johann Gerner

use super::*;
use crate::xyz::{self, Columns};

/// Vorgabe für den Rand um das geladene Projekt (m)
const DEFAULT_MARGIN_M: f64 = 10.0;
/// Ziehgeschwindigkeit der Koordinatenfelder (m je Bildschirmpunkt)
const COORD_DRAG_SPEED: f64 = 1.0;
/// Nachkommastellen der Koordinatenfelder
const COORD_DECIMALS: usize = 3;
/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 520.0;
/// So viele Dateinamen werden im Fenster einzeln gezeigt
const MAX_LISTED_FILES: usize = 6;
/// Hinweisfarbe
const WARN_COLOR: Color32 = Color32::from_rgb(190, 30, 30);

/// Welcher Ausschnitt geschrieben wird
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Area {
    All,
    Project,
    ParamsWindow,
    Manual,
}

/// Was nach dem Umwandeln geschieht
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Then {
    Open,
    Second,
    Nothing,
}

pub struct XyzForm {
    inputs: Vec<PathBuf>,
    columns: Columns,
    start_number: u64,
    area: Area,
    margin: f64,
    /// eigene Koordinaten [xmin, ymin, xmax, ymax]
    win: [f64; 4],
    output: PathBuf,
    /// Dateiname wurde von Hand gewählt (dann nicht mehr automatisch anpassen)
    output_chosen: bool,
    then: Then,
    msg: String,
}

/// Ergebnis der Hintergrundarbeit
pub struct XyzDone {
    pub result: Result<xyz::Report, String>,
    pub inputs: usize,
    pub output: PathBuf,
    pub then: Then,
}

/// Rechteck aus zwei beliebigen Ecken [x0, y0, x1, y1] ordnen; `None`, wenn es keine Fläche hat.
pub(super) fn ordered(w: [f64; 4]) -> Option<[f64; 4]> {
    let r = [w[0].min(w[2]), w[1].min(w[3]), w[0].max(w[2]), w[1].max(w[3])];
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

/// Zahlenfeld für eine Koordinate
fn coord_value(v: &mut f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v).speed(COORD_DRAG_SPEED).fixed_decimals(COORD_DECIMALS)
}

pub(super) fn fmt_rect(r: [f64; 4]) -> String {
    format!("R {:.1} … {:.1}   H {:.1} … {:.1}   ({:.0} × {:.0} m)", r[0], r[2], r[1], r[3], r[2] - r[0], r[3] - r[1])
}

/// Auswahl des Ausschnitts (gemeinsam für „XYZ → GM1“ und das Hintergrundbild): ganze Datei,
/// Bereich des geladenen Projekts mit Rand, Koordinatenfenster der Parameter oder eigene Koordinaten.
#[allow(clippy::too_many_arguments)]
pub(super) fn area_ui(ui: &mut Ui, id: &str, all_label: &str, area: &mut Area, margin: &mut f64, win: &mut [f64; 4], project_rect: Option<[f64; 4]>, params_rect: Option<[f64; 4]>, err: Option<&str>) {
    ui.vertical(|ui| {
        ui.radio_value(area, Area::All, all_label);
        ui.add_enabled_ui(project_rect.is_some(), |ui| {
            ui.horizontal(|ui| {
                ui.radio_value(area, Area::Project, "Bereich des geladenen Projekts, Rand");
                ui.add(egui::DragValue::new(margin).range(0.0..=f64::MAX).speed(0.5).suffix(" m"));
            });
        });
        if let (Area::Project, Some(r)) = (*area, project_rect) {
            ui.weak(fmt_rect(r));
        }
        ui.add_enabled_ui(params_rect.is_some(), |ui| {
            ui.radio_value(area, Area::ParamsWindow, "Koordinatenfenster der Parameter");
        });
        if let (Area::ParamsWindow, Some(r)) = (*area, params_rect) {
            ui.weak(fmt_rect(r));
        }
        ui.radio_value(area, Area::Manual, "eigene Koordinaten");
        if *area == Area::Manual {
            egui::Grid::new(id).num_columns(3).show(ui, |ui| {
                ui.label("");
                ui.label("Rechtswert");
                ui.label("Hochwert");
                ui.end_row();
                ui.label("von");
                ui.add(coord_value(&mut win[0]));
                ui.add(coord_value(&mut win[1]));
                ui.end_row();
                ui.label("bis");
                ui.add(coord_value(&mut win[2]));
                ui.add(coord_value(&mut win[3]));
                ui.end_row();
            });
        }
        if let Some(e) = err {
            ui.colored_label(WARN_COLOR, e);
        }
    });
}

/// Vorschlag für den Namen der GM1-Datei: neben der ersten XYZ-Datei, bei Ausschnitt mit Zusatz.
fn default_output(inputs: &[PathBuf], area: Area) -> PathBuf {
    let first = &inputs[0];
    let stem = first.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "xyz".into());
    let more = if inputs.len() > 1 { "-Kacheln" } else { "" };
    let cut = if area == Area::All { "" } else { "-Ausschnitt" };
    first.with_file_name(format!("{}{}{}.gm1", stem, more, cut))
}

impl DgmApp {
    /// Bereich des geladenen Projekts mit Rand
    pub(super) fn xyz_project_rect(&self, margin: f64) -> Option<[f64; 4]> {
        self.project.as_ref().and_then(|p| p.bbox()).map(|b| [b[0] - margin, b[1] - margin, b[2] + margin, b[3] + margin])
    }

    /// Rechteck des gewählten Ausschnitts; `Err` mit Begründung, wenn es keins gibt.
    fn xyz_window(&self, f: &XyzForm) -> Result<Option<[f64; 4]>, String> {
        self.area_rect(f.area, f.margin, f.win)
    }

    /// Rechteck eines Ausschnitts; `Err` mit Begründung, wenn es keins gibt.
    pub(super) fn area_rect(&self, area: Area, margin: f64, win: [f64; 4]) -> Result<Option<[f64; 4]>, String> {
        match area {
            Area::All => Ok(None),
            Area::Project => self.xyz_project_rect(margin).map(Some).ok_or_else(|| "Kein Projekt geladen.".to_string()),
            Area::ParamsWindow => ordered(self.params_edit.win).map(Some).ok_or_else(|| "Das Koordinatenfenster der Parameter ist nicht gesetzt.".to_string()),
            Area::Manual => ordered(win).map(Some).ok_or_else(|| "Die eigenen Koordinaten ergeben kein Rechteck.".to_string()),
        }
    }

    pub(super) fn open_xyz(&mut self) {
        let mut dlg = rfd::FileDialog::new()
            .add_filter("XYZ-Höhendaten", &["xyz", "XYZ", "txt", "TXT", "csv", "CSV", "asc", "ASC"])
            .set_title("Eine oder mehrere XYZ-Dateien auswählen");
        if !self.settings.data_dir.is_empty() && Path::new(&self.settings.data_dir).is_dir() {
            dlg = dlg.set_directory(&self.settings.data_dir);
        }
        let Some(inputs) = dlg.pick_files().filter(|v| !v.is_empty()) else { return };
        self.open_xyz_with(inputs);
    }

    /// Fenster mit den gewählten Dateien öffnen (auch für den Testhaken).
    pub(super) fn open_xyz_with(&mut self, inputs: Vec<PathBuf>) {
        let project_rect = self.xyz_project_rect(DEFAULT_MARGIN_M);
        let area = if project_rect.is_some() { Area::Project } else { Area::All };
        let then = if self.project.is_some() { Then::Second } else { Then::Open };
        self.xyz = Some(XyzForm {
            columns: xyz::detect_columns(&inputs[0]),
            start_number: 1,
            area,
            margin: DEFAULT_MARGIN_M,
            win: project_rect.unwrap_or_default(),
            output: default_output(&inputs, area),
            output_chosen: false,
            then,
            msg: String::new(),
            inputs,
        });
    }

    pub(super) fn xyz_window_ui(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.xyz else { return };
        let window = self.xyz_window(f);
        let project_rect = self.xyz_project_rect(f.margin);
        let params_rect = ordered(self.params_edit.win);
        let has_project = self.project.is_some();
        let loaded_gm1 = self.project.as_ref().and_then(|p| files::find_ext(&p.dir, &p.st.name, "gm1"));
        let busy = self.job.is_some();
        let Some(f) = &mut self.xyz else { return };
        let area_before = f.area;
        let mut open = true;
        let (mut run, mut pick_out, mut pick_in) = (false, false, false);
        egui::Window::new("XYZ-Höhendaten → GM1").open(&mut open).default_width(WIN_W).resizable(false).show(ctx, |ui| {
            ui.label("XYZ-Dateien (Rechtswert Hochwert Höhe je Zeile) in eine GM1-Punktdatei umwandeln, wahlweise nur einen Ausschnitt, und gleich einlesen.");
            ui.add_space(4.0);
            egui::Grid::new("xyz_form").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Dateien");
                ui.vertical(|ui| {
                    for p in f.inputs.iter().take(MAX_LISTED_FILES) {
                        let size = p.metadata().map(|m| m.len()).unwrap_or(0);
                        ui.label(format!("{}  ({:.1} MB)", p.file_name().map(|s| s.to_string_lossy()).unwrap_or_default(), size as f64 / 1e6));
                    }
                    if f.inputs.len() > MAX_LISTED_FILES {
                        ui.weak(format!("… und {} weitere", f.inputs.len() - MAX_LISTED_FILES));
                    }
                    pick_in = ui.small_button("Andere Dateien …").clicked();
                });
                ui.end_row();

                ui.label("Spalten");
                ui.vertical(|ui| {
                    ui.radio_value(&mut f.columns, Columns::Xyz, "X Y Z – Punktnummern automatisch vergeben");
                    ui.radio_value(&mut f.columns, Columns::NrXyz, "Nr X Y Z – Punktnummer aus der ersten Spalte");
                });
                ui.end_row();

                if f.columns == Columns::Xyz {
                    ui.label("Nummerierung");
                    ui.horizontal(|ui| {
                        ui.label("ab");
                        ui.add(egui::DragValue::new(&mut f.start_number).range(1..=u64::MAX / 2));
                        ui.weak("fortlaufend über alle Dateien, nur Punkte im Ausschnitt");
                    });
                    ui.end_row();
                } else if f.inputs.len() > 1 {
                    ui.label("Nummerierung");
                    ui.weak("bei mehreren Dateien mit Präfix „Datei_“, z. B. 2_17");
                    ui.end_row();
                }

                ui.label("Ausschnitt");
                area_ui(ui, "xyz_win", "ganze Datei", &mut f.area, &mut f.margin, &mut f.win, project_rect, params_rect, window.as_ref().err().map(|e| e.as_str()));
                ui.end_row();

                ui.label("GM1-Datei");
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(f.output.display().to_string()).small());
                    pick_out = ui.small_button("Speichern unter …").clicked();
                });
                ui.end_row();

                ui.label("Danach");
                ui.vertical(|ui| {
                    ui.radio_value(&mut f.then, Then::Open, "als Projekt öffnen");
                    ui.add_enabled_ui(has_project, |ui| {
                        ui.radio_value(&mut f.then, Then::Second, "als zweites Modell laden (Vergleichen)");
                    });
                    ui.radio_value(&mut f.then, Then::Nothing, "nur speichern");
                });
                ui.end_row();
            });
            if f.area == Area::All {
                ui.weak(format!("Hinweis: Ganze Kacheln ergeben oft mehr als {} Punkte; dann rechnet DGM-NT nicht automatisch. Mit einem Ausschnitt bleibt das Modell handlich.", WARN_POINTS));
            }
            if f.output.exists() {
                ui.colored_label(WARN_COLOR, "Die GM1-Datei gibt es schon – sie wird überschrieben.");
            }
            ui.add_space(4.0);
            let ok = window.is_ok() && !busy;
            run = ui.add_enabled(ok, egui::Button::new(egui::RichText::new("Umwandeln").strong())).clicked();
            if !f.msg.is_empty() {
                ui.label(&f.msg);
            }
        });
        if !f.output_chosen && f.area != area_before && !f.inputs.is_empty() {
            f.output = default_output(&f.inputs, f.area);
        }
        if pick_out {
            let mut dlg = rfd::FileDialog::new().add_filter("GM1-Punktdatei", &["gm1"]).set_title("GM1-Datei speichern");
            if let Some(d) = f.output.parent().filter(|d| d.is_dir()) {
                dlg = dlg.set_directory(d);
            }
            if let Some(n) = f.output.file_name() {
                dlg = dlg.set_file_name(n.to_string_lossy());
            }
            if let Some(p) = dlg.save_file() {
                f.output = p;
                f.output_chosen = true;
            }
        }
        if !open {
            self.xyz = None;
            return;
        }
        if pick_in {
            self.open_xyz();
            return;
        }
        if run {
            let same = loaded_gm1.is_some_and(|g| g == f.output || matches!((g.canonicalize(), f.output.canonicalize()), (Ok(a), Ok(b)) if a == b));
            if same {
                f.msg = "Die GM1-Datei des geladenen Projekts darf nicht überschrieben werden – anderen Dateinamen wählen.".into();
                return;
            }
            self.start_xyz();
        }
    }

    fn start_xyz(&mut self) {
        let Some(f) = &self.xyz else { return };
        let window = match self.xyz_window(f) {
            Ok(w) => w,
            Err(e) => {
                self.status = e;
                return;
            }
        };
        let opt = xyz::Options { columns: f.columns, start_number: f.start_number, window };
        let (inputs, output, then) = (f.inputs.clone(), f.output.clone(), f.then);
        let n = inputs.len();
        self.spawn_job("XYZ in GM1 umwandeln", move |prog| {
            let result = xyz::write_gm1(&inputs, &output, &opt, &mut |fr, st| prog.set(fr, st)).map_err(|e| e.to_string());
            Ok(JobDone::Xyz(Box::new(XyzDone { result, inputs: n, output, then })))
        });
    }

    /// Ergebnis der Umwandlung übernehmen und die GM1 gleich einlesen.
    pub(super) fn finish_xyz(&mut self, d: XyzDone) {
        let rep = match d.result {
            Ok(r) => r,
            Err(e) => {
                self.status = format!("XYZ-Umwandlung fehlgeschlagen: {}", e);
                if let Some(f) = &mut self.xyz {
                    f.msg = self.status.clone();
                }
                return;
            }
        };
        let mut msg = rep.message(d.inputs, &d.output);
        if rep.written > WARN_POINTS {
            msg += &format!(" Mehr als {} Punkte: Vermaschung und Höhenlinien nicht automatisch – mit dem Koordinatenfenster einen Ausschnitt wählen.", WARN_POINTS);
        }
        self.xyz = None;
        let dir = d.output.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let stem = d.output.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        match d.then {
            Then::Open => {
                self.settings.data_dir = dir.display().to_string();
                self.open_project(dir, &stem);
                // die Meldung des Einlesens folgt; die Umwandlung bleibt als Hinweis sichtbar
                self.notice = Some(msg);
            }
            Then::Second if rep.written > WARN_POINTS => {
                self.status = format!("{} Für den Vergleich zu groß – bitte einen Ausschnitt wählen oder die Datei als Projekt öffnen.", msg);
            }
            Then::Second => {
                let Some(params) = self.project.as_ref().map(|p| p.st.params.clone()) else {
                    self.status = msg;
                    return;
                };
                if self.calc_blocked() {
                    self.status = format!("{} {}", msg, self.blocked_text());
                    return;
                }
                self.status = match self.cmp.load(&d.output, &params) {
                    Ok(m) => {
                        self.cmp.show_tab(CmpTab::Overview);
                        format!("{} {}", msg, m)
                    }
                    Err(e) => format!("{} Zweites Modell: {}", msg, e),
                };
            }
            Then::Nothing => self.status = msg,
        }
    }
}
