//! Bearbeiten von Punkten und Modellen:
//! - Punkttabelle (bis `MAX_TABLE_EDIT_POINTS` Punkte bearbeitbar, darüber nur lesbar)
//! - Maske „Punkt bearbeiten“ für einen in der Karte angeklickten Punkt
//! - Höhe angleichen: Hauptmodell oder zweites Modell um dZ verschieben und als eigenständige
//!   Kopie aller Projektdateien speichern
//! - Bruchkanten- und Umringdatei (TXT) einlesen
//! Hardware: keine. Autor: Johann Gerner

use super::colors;
use super::*;
use crate::linefiles::{self, LineGroup};

/// Bis zu so vielen Punkten lässt sich die Punkttabelle bearbeiten; darüber ist sie nur lesbar.
pub const MAX_TABLE_EDIT_POINTS: usize = 10_000;
/// Zeilenhöhe der Punkttabelle (Bildschirmpunkte)
const ROW_H: f32 = 22.0;
/// Spaltenbreiten: lfd. Nr., Punktnummer, Rechtswert, Hochwert, Höhe, Code
const W_NR: f32 = 52.0;
const W_NAME: f32 = 96.0;
const W_COORD: f32 = 112.0;
const W_Z: f32 = 84.0;
const W_CODE: f32 = 64.0;
/// Nachkommastellen von Koordinaten und Höhen in Tabelle und Maske
const DECIMALS: usize = 3;
/// Größe der kleinen Symbolknöpfe in der Tabelle
const ROW_ICON: f32 = 13.0;
/// Schrittweiten der Knöpfe zum Verschieben der Höhe (m)
const DZ_STEPS: [f64; 4] = [-0.10, -0.01, 0.01, 0.10];
/// Ziehgeschwindigkeit des dZ-Felds (m je Bildschirmpunkt)
const DZ_DRAG_SPEED: f64 = 0.001;
/// Markierung des gewählten Punkts in der Karte
const MARK_R: f32 = 11.0;
const MARK_COLOR: Color32 = Color32::from_rgb(219, 39, 119);
/// Vergrößerung (Bildschirmpunkte je m), auf die „In der Karte zeigen“ mindestens zoomt
const SHOW_MIN_PPM: f64 = 4.0;
/// Hinweisfarbe (Fehler, gesperrte Tabelle)
const WARN_COLOR: Color32 = Color32::from_rgb(190, 30, 30);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Col {
    Name,
    X,
    Y,
    Z,
    Code,
}

/// Eine Zelle der Punkttabelle wird gerade bearbeitet.
struct CellEdit {
    idx: usize,
    col: Col,
    buf: String,
    focused: bool,
}

/// Maske „Punkt bearbeiten“
struct PointForm {
    idx: usize,
    name: String,
    x: String,
    y: String,
    z: String,
    code: String,
    active: bool,
    msg: String,
}

/// Maske „Höhe angleichen“
pub struct HeightForm {
    /// das zweite Modell (Vergleich) verschieben, sonst das Hauptmodell
    second: bool,
    dz: f64,
    name: String,
    /// der Name wurde von Hand geändert und folgt nicht mehr dZ
    name_edited: bool,
    dir: PathBuf,
    /// die Kopie danach verwenden (Hauptmodell: öffnen, zweites Modell: als zweites Modell laden)
    use_copy: bool,
    msg: String,
    /// Prüfung „gibt es schon“ für (Ordner, Name)
    exists_for: Option<(PathBuf, String)>,
    exists: bool,
}

#[derive(Default)]
pub struct EditState {
    /// Testhaken für Bildschirmfotos: DGMNT_TEST_EDIT=tabelle|punkt|hoehe|versionen|xyz:<Datei>|bg:<TIFF>|dxfl:<DXF> öffnet das Fenster nach dem Laden
    test_hook: Option<String>,
    pub table_open: bool,
    filter: String,
    cell: Option<CellEdit>,
    /// in der Tabelle gewählter Punkt (in der Karte markiert)
    sel: Option<usize>,
    table_msg: String,
    point: Option<PointForm>,
    pub height: Option<HeightForm>,
    /// eingelesene Bruchkanten, die auf die Wahl „ersetzen/anhängen“ warten
    bk_pending: Option<(PathBuf, Vec<LineGroup>)>,
}

/// Aktion aus der Punkttabelle, nach dem Zeichnen ausgeführt.
enum TableAct {
    Start(usize, Col, String),
    Commit(usize, Col),
    Cancel(usize, Col),
    Active(usize, bool),
    Select(usize),
    Show(usize),
    Form(usize),
}

/// Ereignis einer Tabellenzelle
enum CellEv {
    None,
    Start,
    Commit,
    Cancel,
}

fn fmt_c(v: f64) -> String {
    format!("{:.d$}", v, d = DECIMALS)
}

fn parse_num(s: &str, what: &str) -> Result<f64, String> {
    match s.trim().replace(',', ".").parse::<f64>() {
        Ok(v) if v.is_finite() => Ok(v),
        _ => Err(format!("{}: „{}“ ist keine Zahl.", what, s.trim())),
    }
}

/// Punktnummer und Code dürfen keine Leerzeichen enthalten (GM1 trennt Felder durch Leerzeichen)
/// und nicht mit den Trennzeichen der Linien-Dateien beginnen.
fn check_token(s: &str, what: &str, allow_empty: bool) -> Result<(), String> {
    if s.is_empty() {
        return if allow_empty { Ok(()) } else { Err(format!("{} darf nicht leer sein.", what)) };
    }
    if s.chars().any(char::is_whitespace) {
        return Err(format!("{} darf keine Leerzeichen enthalten.", what));
    }
    if s.starts_with('#') || s.starts_with(';') {
        return Err(format!("{} darf nicht mit # oder ; beginnen.", what));
    }
    Ok(())
}

/// Vorschlag für den Namen der Kopie: `<Name>_dH+0,250`
pub(super) fn copy_name(src: &str, dz: f64) -> String {
    format!("{}_dH{}", src, format!("{:+.d$}", dz, d = DECIMALS).replace('.', ","))
}

/// Zelle zeichnen: im Bearbeitungszustand ein Eingabefeld, sonst Text (anklickbar, wenn bearbeitbar).
fn table_cell(ui: &mut Ui, w: f32, text: &str, right: bool, edit: Option<&mut CellEdit>, editable: bool) -> CellEv {
    if let Some(e) = edit {
        let resp = ui.add_sized([w, ROW_H - 2.0], egui::TextEdit::singleline(&mut e.buf).align(if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }));
        if !e.focused {
            resp.request_focus();
            e.focused = true;
        }
        if resp.lost_focus() {
            return if ui.input(|i| i.key_pressed(Key::Escape)) { CellEv::Cancel } else { CellEv::Commit };
        }
        return CellEv::None;
    }
    let sense = if editable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, ROW_H - 2.0), sense);
    if editable && resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, ui.visuals().widgets.hovered.weak_bg_fill);
    }
    let (pos, al) = if right { (rect.right_center() - Vec2::new(4.0, 0.0), Align2::RIGHT_CENTER) } else { (rect.left_center() + Vec2::new(4.0, 0.0), Align2::LEFT_CENTER) };
    ui.painter().with_clip_rect(rect).text(pos, al, text, FontId::proportional(13.0), ui.visuals().text_color());
    if editable && resp.on_hover_text("Anklicken zum Ändern").clicked() {
        CellEv::Start
    } else {
        CellEv::None
    }
}

impl DgmApp {
    // ------------------------------------------------------------------ Punkt ändern

    /// Neue Werte eines Punkts prüfen und übernehmen (mit Rückgängig-Schritt). Lage oder Status
    /// geändert → neu vermaschen; nur die Höhe geändert → Modell aus den bisherigen Dreiecken neu
    /// rechnen (von Hand bearbeitete Dreiecke bleiben erhalten).
    fn set_point(&mut self, i: usize, np: Point) -> Result<String, String> {
        if self.job.is_some() {
            return Err(texts::t("req.busy").to_string());
        }
        let pr = self.project.as_ref().ok_or("Kein Projekt geladen.")?;
        let old = pr.st.points.get(i).ok_or("Diesen Punkt gibt es nicht mehr.")?.clone();
        let name = np.name.trim().to_string();
        let code = np.code.trim().to_string();
        check_token(&name, "Die Punktnummer", false)?;
        check_token(&code, "Der Code", true)?;
        if name != old.name && pr.index.contains_key(&name) {
            return Err(format!("Die Punktnummer {} gibt es schon.", name));
        }
        if ![np.x, np.y, np.z].iter().all(|v| v.is_finite()) {
            return Err("Koordinaten und Höhe müssen Zahlen sein.".into());
        }
        let geom = old.x != np.x || old.y != np.y || old.active != np.active;
        let height = old.z != np.z;
        let renamed = old.name != name;
        if !geom && !height && !renamed && old.code == code {
            return Ok(format!("Punkt {}: keine Änderung.", name));
        }
        self.checkpoint();
        let pr = self.project.as_mut().unwrap();
        let p = &mut pr.st.points[i];
        p.name = name.clone();
        p.x = np.x;
        p.y = np.y;
        p.z = np.z;
        p.code = code;
        p.active = np.active;
        if renamed {
            pr.rebuild_index();
        }
        let msg = format!("Punkt {} geändert.", name);
        if geom {
            self.remesh();
            if self.job.is_none() && !self.status.starts_with("Vermaschung") {
                return Ok(format!("{} {}", msg, self.status));
            }
        } else if height {
            self.recompute();
        }
        Ok(msg)
    }

    // ------------------------------------------------------------------ Punkttabelle

    pub(super) fn open_point_table(&mut self) {
        let n = self.project.as_ref().map_or(0, |p| p.st.points.len());
        self.ed.table_open = true;
        self.ed.table_msg.clear();
        self.ed.cell = None;
        if n > MAX_TABLE_EDIT_POINTS {
            self.status = format!(
                "{} Punkte: mehr als {} – die Punkttabelle ist nur lesbar. Einzelne Punkte mit „Punkt bearbeiten“ in der Karte ändern.",
                n,
                group_thousands(MAX_TABLE_EDIT_POINTS as u64)
            );
        }
    }

    fn show_point(&mut self, i: usize) {
        if let Some(p) = self.project.as_ref().and_then(|pr| pr.st.points.get(i)) {
            let ppm = self.view.ppm.max(SHOW_MIN_PPM);
            self.view.animate_to(p.x, p.y, ppm);
        }
    }

    fn commit_cell(&mut self) {
        let Some(e) = self.ed.cell.take() else { return };
        let Some(mut np) = self.project.as_ref().and_then(|p| p.st.points.get(e.idx)).cloned() else { return };
        let parsed = match e.col {
            Col::Name => {
                np.name = e.buf.clone();
                Ok(())
            }
            Col::Code => {
                np.code = e.buf.clone();
                Ok(())
            }
            Col::X => parse_num(&e.buf, "Rechtswert").map(|v| np.x = v),
            Col::Y => parse_num(&e.buf, "Hochwert").map(|v| np.y = v),
            Col::Z => parse_num(&e.buf, "Höhe").map(|v| np.z = v),
        };
        self.ed.table_msg = match parsed.and_then(|_| self.set_point(e.idx, np)) {
            Ok(m) => m,
            Err(m) => m,
        };
    }

    fn point_table_window(&mut self, ctx: &egui::Context) {
        if !self.ed.table_open {
            return;
        }
        let Some(pr) = &self.project else {
            self.ed.table_open = false;
            return;
        };
        let n = pr.st.points.len();
        let too_many = n > MAX_TABLE_EDIT_POINTS;
        let busy = self.job.is_some();
        let editable = !too_many && !busy;
        let mut open = true;
        let mut acts: Vec<TableAct> = Vec::new();
        let ed = &mut self.ed;
        let accent = colors::group("group.model.points");
        egui::Window::new("Punkttabelle").open(&mut open).default_size([700.0, 480.0]).resizable(true).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{} Punkte", group_thousands(n as u64)));
                ui.separator();
                ui.label("Filter (Nummer oder Code):");
                ui.add(egui::TextEdit::singleline(&mut ed.filter).desired_width(140.0));
                if !ed.filter.is_empty() && ui.small_button("×").clicked() {
                    ed.filter.clear();
                }
            });
            if too_many {
                ui.colored_label(
                    WARN_COLOR,
                    format!(
                        "Mehr als {} Punkte: Bearbeiten in der Tabelle ist gesperrt (nur lesen). Einzelne Punkte mit „Punkt bearbeiten“ in der Karte ändern.",
                        group_thousands(MAX_TABLE_EDIT_POINTS as u64)
                    ),
                );
            } else if busy {
                ui.colored_label(WARN_COLOR, "Eine Berechnung läuft – die Tabelle ist so lange nur lesbar.");
            } else {
                ui.label(egui::RichText::new("Zelle anklicken zum Ändern · Eingabe übernimmt · Esc verwirft · Rückgängig mit Strg+Z").small().weak());
            }
            if !ed.table_msg.is_empty() {
                ui.label(egui::RichText::new(&ed.table_msg).small());
            }
            ui.separator();
            let head = |ui: &mut Ui, w: f32, t: &str| {
                ui.add_sized([w, ROW_H - 4.0], egui::Label::new(egui::RichText::new(t).strong()));
            };
            ui.horizontal(|ui| {
                head(ui, W_NR, "Nr.");
                head(ui, W_NAME, "Punktnummer");
                head(ui, W_COORD, "Rechtswert");
                head(ui, W_COORD, "Hochwert");
                head(ui, W_Z, "Höhe");
                head(ui, W_CODE, "Code");
                head(ui, 40.0, "aktiv");
            });
            let f = ed.filter.trim().to_lowercase();
            let rows: Vec<usize> = if f.is_empty() {
                (0..n).collect()
            } else {
                pr.st.points.iter().enumerate().filter(|(_, p)| p.name.to_lowercase().contains(&f) || p.code.to_lowercase().contains(&f)).map(|(i, _)| i).collect()
            };
            egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, ROW_H, rows.len(), |ui, range| {
                for r in range {
                    let i = rows[r];
                    let p = &pr.st.points[i];
                    let row_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(ui.available_width(), ROW_H));
                    if ed.sel == Some(i) {
                        ui.painter().rect_filled(row_rect, 3.0, colors::pastel(accent, colors::PASTEL_WHITE));
                    }
                    ui.horizontal(|ui| {
                        ui.set_height(ROW_H);
                        let nr = ui.add_sized([W_NR, ROW_H - 2.0], egui::Label::new(egui::RichText::new((i + 1).to_string()).weak()).sense(Sense::click()));
                        if nr.on_hover_text("Zeile wählen (Punkt in der Karte markieren)").clicked() {
                            acts.push(TableAct::Select(i));
                        }
                        let cols: [(Col, f32, String, bool); 5] = [
                            (Col::Name, W_NAME, p.name.clone(), false),
                            (Col::X, W_COORD, fmt_c(p.x), true),
                            (Col::Y, W_COORD, fmt_c(p.y), true),
                            (Col::Z, W_Z, fmt_c(p.z), true),
                            (Col::Code, W_CODE, p.code.clone(), false),
                        ];
                        for (col, w, text, right) in cols {
                            let edit = ed.cell.as_mut().filter(|e| e.idx == i && e.col == col);
                            match table_cell(ui, w, &text, right, edit, editable) {
                                CellEv::Start => acts.push(TableAct::Start(i, col, text)),
                                CellEv::Commit => acts.push(TableAct::Commit(i, col)),
                                CellEv::Cancel => acts.push(TableAct::Cancel(i, col)),
                                CellEv::None => {}
                            }
                        }
                        let mut a = p.active;
                        ui.add_space(12.0);
                        if ui.add_enabled(editable, egui::Checkbox::without_text(&mut a)).on_hover_text("aktiv = im Modell verwendet").changed() {
                            acts.push(TableAct::Active(i, a));
                        }
                        if icons::button(ui, "fit", ROW_ICON, "In der Karte zeigen", false, true, accent).clicked() {
                            acts.push(TableAct::Show(i));
                        }
                        if icons::button(ui, "pt-edit", ROW_ICON, "In der Maske „Punkt bearbeiten“ öffnen", false, true, accent).clicked() {
                            acts.push(TableAct::Form(i));
                        }
                    });
                }
            });
        });
        for a in acts {
            match a {
                TableAct::Start(i, col, text) => {
                    // ein anderes Feld war noch offen: erst übernehmen
                    self.commit_cell();
                    self.ed.sel = Some(i);
                    self.ed.cell = Some(CellEdit { idx: i, col, buf: text, focused: false });
                }
                // nur für die Zelle, die gerade bearbeitet wird
                TableAct::Commit(i, col) if self.ed.cell.as_ref().is_some_and(|e| e.idx == i && e.col == col) => self.commit_cell(),
                TableAct::Cancel(i, col) if self.ed.cell.as_ref().is_some_and(|e| e.idx == i && e.col == col) => {
                    self.ed.cell = None;
                    self.ed.table_msg = "Änderung verworfen.".into();
                }
                TableAct::Commit(..) | TableAct::Cancel(..) => {}
                TableAct::Active(i, a) => {
                    if let Some(mut np) = self.project.as_ref().and_then(|p| p.st.points.get(i)).cloned() {
                        np.active = a;
                        self.ed.table_msg = self.set_point(i, np).unwrap_or_else(|e| e);
                    }
                }
                TableAct::Select(i) => self.ed.sel = Some(i),
                TableAct::Show(i) => {
                    self.ed.sel = Some(i);
                    self.show_point(i);
                }
                TableAct::Form(i) => {
                    self.ed.sel = Some(i);
                    self.open_point_edit(i);
                }
            }
        }
        if !open {
            self.ed.table_open = false;
            self.ed.cell = None;
            self.ed.sel = None;
        }
    }

    // ------------------------------------------------------------------ Maske „Punkt bearbeiten“

    pub(super) fn open_point_edit(&mut self, i: usize) {
        let Some(p) = self.project.as_ref().and_then(|pr| pr.st.points.get(i)) else { return };
        self.ed.point = Some(PointForm {
            idx: i,
            name: p.name.clone(),
            x: fmt_c(p.x),
            y: fmt_c(p.y),
            z: fmt_c(p.z),
            code: p.code.clone(),
            active: p.active,
            msg: String::new(),
        });
        self.status = format!("Punkt {} gewählt – Werte in der Maske ändern und übernehmen.", p.name);
    }

    fn point_form_window(&mut self, ctx: &egui::Context) {
        let n = self.project.as_ref().map_or(0, |p| p.st.points.len());
        let Some(f) = &mut self.ed.point else { return };
        if f.idx >= n {
            self.ed.point = None;
            return;
        }
        let model_z = self.surface.as_ref().and_then(|s| {
            let (x, y) = (parse_num(&f.x, "").ok()?, parse_num(&f.y, "").ok()?);
            s.height(x, y)
        });
        let mut open = true;
        let (mut apply, mut reset, mut show) = (false, false, false);
        egui::Window::new("Punkt bearbeiten").open(&mut open).resizable(false).default_width(300.0).show(ctx, |ui| {
            ui.label(egui::RichText::new(format!("Punkt {} von {}", f.idx + 1, n)).weak());
            egui::Grid::new("punktmaske").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Punktnummer");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Rechtswert");
                ui.text_edit_singleline(&mut f.x);
                ui.end_row();
                ui.label("Hochwert");
                ui.text_edit_singleline(&mut f.y);
                ui.end_row();
                ui.label("Höhe");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.z).desired_width(110.0));
                    if let Some(z) = model_z {
                        if ui.small_button("Modellhöhe").on_hover_text(format!("Höhe aus dem Geländemodell an dieser Lage: {}", fmt_c(z))).clicked() {
                            f.z = fmt_c(z);
                        }
                    }
                });
                ui.end_row();
                ui.label("Code");
                ui.text_edit_singleline(&mut f.code);
                ui.end_row();
                ui.label("Status");
                ui.checkbox(&mut f.active, "aktiv (im Modell verwendet)");
                ui.end_row();
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                apply = ui.button("Übernehmen").clicked();
                reset = ui.button("Zurücksetzen").clicked();
                show = ui.button("In der Karte zeigen").clicked();
            });
            if !f.msg.is_empty() {
                ui.label(egui::RichText::new(&f.msg).small());
            }
            ui.label(egui::RichText::new("Anderen Punkt: Werkzeug „Punkt bearbeiten“ und Punkt in der Karte anklicken.").small().weak());
        });
        let idx = f.idx;
        if apply {
            let f = self.ed.point.as_ref().unwrap();
            let np = (|| -> Result<Point, String> {
                let mut np = self.project.as_ref().unwrap().st.points[idx].clone();
                np.name = f.name.clone();
                np.code = f.code.clone();
                np.x = parse_num(&f.x, "Rechtswert")?;
                np.y = parse_num(&f.y, "Hochwert")?;
                np.z = parse_num(&f.z, "Höhe")?;
                np.active = f.active;
                Ok(np)
            })();
            let msg = np.and_then(|np| self.set_point(idx, np)).unwrap_or_else(|e| e);
            self.status = msg.clone();
            // Maske mit den übernommenen (normierten) Werten neu füllen
            self.open_point_edit(idx);
            if let Some(f) = &mut self.ed.point {
                f.msg = msg;
            }
        } else if reset {
            self.open_point_edit(idx);
        }
        if show {
            self.show_point(idx);
        }
        if !open {
            self.ed.point = None;
        }
    }

    /// Markierung des gewählten Punkts (Tabelle oder Maske) in der Karte.
    pub(super) fn draw_edit_marker(&self, painter: &egui::Painter, rect: Rect) {
        let Some(pr) = &self.project else { return };
        let idx = self.ed.point.as_ref().map(|f| f.idx).or(if self.ed.table_open { self.ed.sel } else { None });
        let Some(p) = idx.and_then(|i| pr.st.points.get(i)) else { return };
        let c = self.view.to_screen(rect, p.x, p.y);
        painter.circle_stroke(c, MARK_R, Stroke::new(3.0, Color32::WHITE));
        painter.circle_stroke(c, MARK_R, Stroke::new(2.0, MARK_COLOR));
        painter.line_segment([c - Vec2::new(MARK_R + 5.0, 0.0), c - Vec2::new(MARK_R - 3.0, 0.0)], Stroke::new(2.0, MARK_COLOR));
        painter.line_segment([c + Vec2::new(MARK_R - 3.0, 0.0), c + Vec2::new(MARK_R + 5.0, 0.0)], Stroke::new(2.0, MARK_COLOR));
        painter.line_segment([c - Vec2::new(0.0, MARK_R + 5.0), c - Vec2::new(0.0, MARK_R - 3.0)], Stroke::new(2.0, MARK_COLOR));
        painter.line_segment([c + Vec2::new(0.0, MARK_R - 3.0), c + Vec2::new(0.0, MARK_R + 5.0)], Stroke::new(2.0, MARK_COLOR));
    }

    // ------------------------------------------------------------------ Höhe angleichen

    pub(super) fn open_height_adjust(&mut self) {
        let Some(pr) = &self.project else { return };
        let second = false;
        self.ed.height = Some(HeightForm {
            second,
            dz: 0.0,
            name: copy_name(&pr.st.name, 0.0),
            name_edited: false,
            dir: pr.dir.clone(),
            use_copy: true,
            msg: String::new(),
            exists_for: None,
            exists: false,
        });
    }

    /// Quellmodell der Höhenangleichung: (Projekt, Bezeichnung)
    fn height_source(&self, second: bool) -> Option<(&Project, String)> {
        if second {
            self.cmp.second.as_ref().map(|s| (&s.pr, s.label.clone()))
        } else {
            self.project.as_ref().map(|p| (p, p.st.name.clone()))
        }
    }

    fn height_window(&mut self, ctx: &egui::Context) {
        let Some(f) = &mut self.ed.height else { return };
        let main_name = self.project.as_ref().map(|p| p.st.name.clone()).unwrap_or_default();
        let second_name = self.cmp.second.as_ref().map(|s| s.label.clone());
        if second_name.is_none() {
            f.second = false;
        }
        let mean = self.cmp.mean_second_minus_main();
        let mut open = true;
        let mut create = false;
        let mut pick_dir = false;
        let was_second = f.second;
        egui::Window::new("Höhe angleichen").open(&mut open).resizable(false).default_width(460.0).show(ctx, |ui| {
            ui.label("Ein Modell um einen festen Betrag dZ heben oder senken und als eigenständige Kopie aller Projektdateien speichern. Das Original bleibt unverändert.");
            ui.add_space(4.0);
            egui::Grid::new("hoehe_angleichen").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Modell");
                ui.vertical(|ui| {
                    ui.radio_value(&mut f.second, false, format!("Hauptmodell „{}“", main_name));
                    match &second_name {
                        Some(s) => {
                            ui.radio_value(&mut f.second, true, format!("Zweites Modell „{}“ (Vergleich)", s));
                        }
                        None => {
                            ui.add_enabled(false, egui::RadioButton::new(false, "Zweites Modell (Vergleichen → zweites Modell laden)"));
                        }
                    }
                });
                ui.end_row();
                ui.label("Verschiebung dZ");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut f.dz).speed(DZ_DRAG_SPEED).fixed_decimals(DECIMALS).suffix(" m"));
                    for s in DZ_STEPS {
                        if ui.small_button(format!("{:+.2}", s).replace('.', ",")).clicked() {
                            f.dz = ((f.dz + s) * 1000.0).round() / 1000.0;
                        }
                    }
                    if ui.small_button("0").clicked() {
                        f.dz = 0.0;
                    }
                });
                ui.end_row();
                if let Some(m) = mean {
                    ui.label("Vergleich");
                    ui.vertical(|ui| {
                        let after = if f.second { m + f.dz } else { m - f.dz };
                        ui.label(format!("mittlere Höhendifferenz zweites − Hauptmodell: {} m", fmt_c(m)));
                        ui.label(egui::RichText::new(format!("nach dem Angleichen: {} m", fmt_c(after))).strong());
                        let suggest = if f.second { -m } else { m };
                        if ui.button(format!("dZ = {} m übernehmen (Differenz ausgleichen)", fmt_c(suggest))).clicked() {
                            f.dz = (suggest * 1000.0).round() / 1000.0;
                        }
                    });
                    ui.end_row();
                }
                ui.label("Name der Kopie");
                if ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(260.0)).changed() {
                    f.name_edited = true;
                }
                ui.end_row();
                ui.label("Ordner");
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(f.dir.display().to_string()).small());
                    pick_dir = ui.small_button("Ordner …").clicked();
                });
                ui.end_row();
            });
            let verb = if f.second { "danach als zweites Modell laden" } else { "danach als Projekt öffnen" };
            ui.checkbox(&mut f.use_copy, format!("Kopie {}", verb));
            ui.label(
                egui::RichText::new("Geschrieben werden GM1 (Punkte), GM0 (Parameter), GM2 (Bruchkanten), GM9 (Umring), GMG (Grundriss), die Bruchkanten- und Umringdatei (TXT) und der Projektstand (.dgmnt.json).")
                    .small()
                    .weak(),
            );
            if f.exists {
                ui.colored_label(WARN_COLOR, format!("Achtung: Dateien „{}“ gibt es in diesem Ordner schon – sie werden überschrieben.", f.name.trim()));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                create = ui.add(egui::Button::new(egui::RichText::new("Kopie erzeugen").strong())).clicked();
            });
            if !f.msg.is_empty() {
                ui.label(&f.msg);
            }
        });
        // Quelle gewechselt: Ordner und Namen neu vorschlagen
        if f.second != was_second {
            f.name_edited = false;
        }
        let second = f.second;
        let src = self.height_source(second).map(|(p, label)| (p.dir.clone(), label));
        let Some(f) = &mut self.ed.height else { return };
        if let Some((dir, label)) = src {
            if f.second != was_second {
                f.dir = dir;
            }
            if !f.name_edited {
                f.name = copy_name(&label, f.dz);
            }
        }
        if pick_dir {
            if let Some(d) = rfd::FileDialog::new().set_directory(&f.dir).set_title("Ordner für die Kopie").pick_folder() {
                f.dir = d;
            }
        }
        let key = (f.dir.clone(), f.name.trim().to_string());
        if f.exists_for.as_ref() != Some(&key) {
            f.exists = !key.1.is_empty() && (files::find_ext(&key.0, &key.1, "gm1").is_some() || key.0.join(format!("{}.dgmnt.json", key.1)).exists());
            f.exists_for = Some(key);
        }
        if create {
            self.create_height_copy();
        }
        if !open {
            self.ed.height = None;
        }
    }

    fn create_height_copy(&mut self) {
        let Some(f) = &self.ed.height else { return };
        let (second, dz, dir, name, use_copy) = (f.second, f.dz, f.dir.clone(), f.name.trim().to_string(), f.use_copy);
        let Some((src, label)) = self.height_source(second) else { return };
        let res = src.write_height_copy(&dir, &name, dz);
        let mut msg = match &res {
            Ok(files) => format!("Kopie „{}“ von „{}“ mit dZ = {} m geschrieben ({} Dateien, {}).", name, label, fmt_c(dz), files.len(), dir.display()),
            Err(e) => e.clone(),
        };
        if res.is_ok() && use_copy {
            if second {
                let params = self.project.as_ref().map(|p| p.st.params.clone()).unwrap_or_default();
                match self.cmp.load(&dir.join(format!("{}.gm1", name)), &params) {
                    Ok(m) => {
                        self.cmp.show_tab(CmpTab::Overview);
                        msg += &format!(" {}", m);
                    }
                    Err(e) => msg += &format!(" Laden als zweites Modell: {}", e),
                }
            } else {
                self.open_project(dir.clone(), &name);
                msg += " Die Kopie wird als Projekt geöffnet.";
            }
        }
        self.status = msg.clone();
        if let Some(f) = &mut self.ed.height {
            f.msg = msg;
            f.exists_for = None;
            if res.is_ok() && use_copy {
                // die Kopie ist jetzt die Quelle: dZ wieder bei null beginnen
                f.dz = 0.0;
                f.name_edited = false;
                f.dir = dir;
            }
        }
    }

    // ------------------------------------------------------------------ Linien-Textdateien einlesen

    fn pick_line_file(&self, title: &str, suggestion: &Path) -> Option<PathBuf> {
        let mut dlg = rfd::FileDialog::new()
            .add_filter("Textdatei", &["txt", "TXT"])
            .add_filter("GM2 / GM9 (nur Punktnummern)", &["gm2", "gm9", "GM2", "GM9"])
            .set_title(title);
        if let Some(d) = suggestion.parent().filter(|d| d.is_dir()) {
            dlg = dlg.set_directory(d);
        }
        if let Some(n) = suggestion.file_name() {
            dlg = dlg.set_file_name(n.to_string_lossy());
        }
        dlg.pick_file()
    }

    pub(super) fn import_breaklines_txt(&mut self) {
        let Some(pr) = &self.project else { return };
        let have = pr.st.breaklines.len();
        let Some(path) = self.pick_line_file("Bruchkanten einlesen", &linefiles::break_path(&pr.dir, &pr.st.name)) else { return };
        match linefiles::read(&path) {
            Err(e) => self.status = format!("Bruchkanten: {}", e),
            Ok(g) if g.is_empty() => self.status = format!("{}: keine Bruchkanten gefunden.", path.display()),
            Ok(g) if have == 0 => self.apply_breaklines(&g, true),
            Ok(g) => self.ed.bk_pending = Some((path, g)),
        }
    }

    fn apply_breaklines(&mut self, g: &[LineGroup], replace: bool) {
        self.checkpoint();
        let Some(pr) = self.project.as_mut() else { return };
        let rep = pr.import_breaklines(g, replace);
        let msg = rep.message(if replace { "Bruchkanten ersetzt" } else { "Bruchkanten angehängt" });
        self.remesh();
        self.status = format!("{} (Rückgängig mit Strg+Z)", msg);
    }

    pub(super) fn import_rings_txt(&mut self) {
        let Some(pr) = &self.project else { return };
        let Some(path) = self.pick_line_file("Umring einlesen", &linefiles::ring_path(&pr.dir, &pr.st.name)) else { return };
        match linefiles::read(&path) {
            Err(e) => self.status = format!("Umring: {}", e),
            Ok(g) if g.is_empty() => self.status = format!("{}: kein Ring gefunden.", path.display()),
            Ok(g) => {
                self.checkpoint();
                let Some(pr) = self.project.as_mut() else { return };
                let rep = pr.import_rings(&g);
                let msg = rep.message("Umring/Inringe ersetzt");
                self.remesh();
                self.status = format!("{} (Rückgängig mit Strg+Z)", msg);
            }
        }
    }

    fn breakline_choice_window(&mut self, ctx: &egui::Context) {
        let Some((path, g)) = &self.ed.bk_pending else { return };
        let have = self.project.as_ref().map_or(0, |p| p.st.breaklines.len());
        let mut answer: Option<Option<bool>> = None;
        egui::Window::new("Bruchkanten einlesen").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.label(format!(
                "{} enthält {} Bruchkanten. Das Projekt hat bereits {} Bruchkanten.",
                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                g.len(),
                have
            ));
            ui.horizontal(|ui| {
                if ui.button("Ersetzen").clicked() {
                    answer = Some(Some(true));
                }
                if ui.button("Anhängen").clicked() {
                    answer = Some(Some(false));
                }
                if ui.button("Abbrechen").clicked() {
                    answer = Some(None);
                }
            });
        });
        if let Some(a) = answer {
            let (_, g) = self.ed.bk_pending.take().unwrap();
            if let Some(replace) = a {
                self.apply_breaklines(&g, replace);
            }
        }
    }

    /// Alle Fenster dieses Moduls (nach den übrigen Dialogen aufrufen).
    pub(super) fn edit_windows(&mut self, ctx: &egui::Context) {
        if self.frame == 1 {
            self.ed.test_hook = std::env::var("DGMNT_TEST_EDIT").ok();
        }
        if self.project.is_some() && self.job.is_none() {
            match self.ed.test_hook.take().as_deref() {
                Some("tabelle") => {
                    self.open_point_table();
                    self.ed.sel = Some(2);
                }
                Some("punkt") => self.open_point_edit(0),
                Some("hoehe") => self.open_height_adjust(),
                Some("versionen") => self.open_versions(),
                Some(h) if h.starts_with("xyz:") => self.open_xyz_with(vec![PathBuf::from(&h[4..])]),
                Some(h) if h.starts_with("bg:") => self.test_background(PathBuf::from(&h[3..])),
                Some(h) if h.starts_with("dxfl:") => self.open_dxf_layer_with(PathBuf::from(&h[5..]), None, true),
                _ => {}
            }
        }
        self.point_table_window(ctx);
        self.point_form_window(ctx);
        self.height_window(ctx);
        self.breakline_choice_window(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_name_uses_comma_and_sign() {
        assert_eq!(copy_name("Gelaende", 0.25), "Gelaende_dH+0,250");
        assert_eq!(copy_name("A", -1.0), "A_dH-1,000");
    }

    #[test]
    fn tokens_without_blanks_and_separators() {
        assert!(check_token("1001", "x", false).is_ok());
        assert!(check_token("", "x", true).is_ok());
        assert!(check_token("", "x", false).is_err());
        assert!(check_token("10 01", "x", false).is_err());
        assert!(check_token("#1", "x", false).is_err());
        assert!(check_token(";1", "x", false).is_err());
    }

    #[test]
    fn numbers_accept_decimal_comma() {
        assert_eq!(parse_num(" 12,5 ", "z").unwrap(), 12.5);
        assert!(parse_num("abc", "z").is_err());
        assert!(parse_num("NaN", "z").is_err());
    }
}
