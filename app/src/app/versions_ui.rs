//! Fenster „Versionen“: verschiedene Stände eines Modells unter einer Bezeichnung speichern,
//! auflisten, wiederherstellen, als zweites Modell vergleichen, kommentieren und löschen.
//! Die Dateiablage steht in `crate::versions`.
//! Hardware: keine. Autor: Johann Gerner

use super::*;
use crate::versions::{self, VersionEntry};

/// Breite des Fensters (Bildschirmpunkte)
const WIN_W: f32 = 560.0;
/// Höhe der Versionsliste (Bildschirmpunkte)
const LIST_H: f32 = 360.0;
/// Breite der Eingabefelder für Bezeichnung und Bemerkung
const FIELD_W: f32 = 400.0;
/// Zeilen des Bemerkungsfelds
const COMMENT_ROWS: usize = 2;
/// Bezeichnung der automatischen Sicherung vor dem Wiederherstellen
const BACKUP_LABEL: &str = "Stand vor Wiederherstellen";
/// Hinweisfarbe (Fehler, Rückfrage)
const WARN_COLOR: Color32 = Color32::from_rgb(190, 30, 30);

/// Rückfrage vor einer folgenschweren Aktion
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    Restore(usize),
    Delete(usize),
}

/// Aktion aus der Versionsliste, nach dem Zeichnen ausgeführt
enum Act {
    Save,
    Ask(Ask),
    Confirm(Ask),
    Compare(usize),
    EditComment(usize),
    StoreComment,
    OpenFolder,
}

#[derive(Default)]
pub struct VersionsState {
    pub open: bool,
    label: String,
    comment: String,
    list: Vec<VersionEntry>,
    /// Projekt (Ordner, Name), für das die Liste gelesen wurde
    listed_for: Option<(PathBuf, String)>,
    msg: String,
    ask: Option<Ask>,
    /// aktuellen Stand vor dem Wiederherstellen als Version sichern
    no_backup: bool,
    /// Bemerkung in Bearbeitung: (Listenindex, Bezeichnung, Bemerkung)
    editing: Option<(usize, String, String)>,
}

impl DgmApp {
    pub(super) fn open_versions(&mut self) {
        self.vs.open = true;
        self.vs.listed_for = None;
        self.vs.ask = None;
        self.vs.editing = None;
        self.vs.msg.clear();
    }

    fn reload_version_list(&mut self) {
        let Some(pr) = &self.project else { return };
        self.vs.list = versions::list(&pr.dir, &pr.st.name);
        self.vs.listed_for = Some((pr.dir.clone(), pr.st.name.clone()));
    }

    pub(super) fn versions_window(&mut self, ctx: &egui::Context) {
        if !self.vs.open {
            return;
        }
        let Some(pr) = &self.project else {
            self.vs.open = false;
            return;
        };
        let key = (pr.dir.clone(), pr.st.name.clone());
        let name = pr.st.name.clone();
        let folder = versions::versions_dir(&pr.dir, &pr.st.name);
        if self.vs.listed_for.as_ref() != Some(&key) {
            self.reload_version_list();
        }
        let busy = self.job.is_some();
        let vs = &mut self.vs;
        let mut open = true;
        let mut act: Option<Act> = None;
        egui::Window::new(format!("Versionen – {}", name)).open(&mut open).default_width(WIN_W).resizable(true).show(ctx, |ui| {
            ui.label("Den aktuellen Stand des Modells unter einer Bezeichnung sichern. Jede Version ist eine vollständige Kopie aller Projektdateien und lässt sich später wiederherstellen oder als zweites Modell vergleichen.");
            ui.add_space(4.0);
            egui::Grid::new("version_neu").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.label("Bezeichnung");
                ui.add(egui::TextEdit::singleline(&mut vs.label).hint_text("z. B. nach Geländeaufnahme").desired_width(FIELD_W));
                ui.end_row();
                ui.label("Bemerkung");
                ui.add(egui::TextEdit::multiline(&mut vs.comment).desired_rows(COMMENT_ROWS).desired_width(FIELD_W));
                ui.end_row();
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!busy, egui::Button::new(egui::RichText::new("Aktuellen Stand als Version speichern").strong())).clicked() {
                    act = Some(Act::Save);
                }
                if ui.small_button("Ordner öffnen").on_hover_text(folder.display().to_string()).clicked() {
                    act = Some(Act::OpenFolder);
                }
            });
            if !vs.msg.is_empty() {
                ui.label(&vs.msg);
            }
            ui.separator();
            ui.label(egui::RichText::new(format!("Gespeicherte Versionen ({})", vs.list.len())).strong());
            if vs.list.is_empty() {
                ui.label(egui::RichText::new("Noch keine Version gespeichert.").weak());
            }
            egui::ScrollArea::vertical().max_height(LIST_H).auto_shrink([false, true]).show(ui, |ui| {
                for (i, e) in vs.list.iter().enumerate() {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&e.meta.label).strong());
                            ui.label(egui::RichText::new(&e.meta.created).weak());
                        });
                        let m = &e.meta;
                        ui.label(
                            egui::RichText::new(format!("{} Punkte · {} Dreiecke · {} Bruchkanten · {}", m.points, m.triangles, m.breaklines, rings_text(m.rings)))
                                .small(),
                        );
                        match &mut vs.editing {
                            Some((j, label, comment)) if *j == i => {
                                ui.add(egui::TextEdit::singleline(label).desired_width(FIELD_W));
                                ui.add(egui::TextEdit::multiline(comment).desired_rows(COMMENT_ROWS).desired_width(FIELD_W));
                                ui.horizontal(|ui| {
                                    if ui.button("Übernehmen").clicked() {
                                        act = Some(Act::StoreComment);
                                    }
                                    if ui.button("Abbrechen").clicked() {
                                        act = Some(Act::EditComment(usize::MAX));
                                    }
                                });
                            }
                            _ => {
                                if !m.comment.is_empty() {
                                    ui.label(&m.comment);
                                }
                            }
                        }
                        if vs.ask == Some(Ask::Restore(i)) {
                            ui.colored_label(WARN_COLOR, "Den aktuellen Stand durch diese Version ersetzen? (Rückgängig mit Strg+Z)");
                            ui.checkbox(&mut vs.no_backup, "aktuellen Stand vorher nicht als Version sichern");
                            ui.horizontal(|ui| {
                                if ui.button(egui::RichText::new("Wiederherstellen").strong()).clicked() {
                                    act = Some(Act::Confirm(Ask::Restore(i)));
                                }
                                if ui.button("Abbrechen").clicked() {
                                    vs.ask = None;
                                }
                            });
                        } else if vs.ask == Some(Ask::Delete(i)) {
                            ui.colored_label(WARN_COLOR, "Diese Version mit allen Dateien endgültig löschen?");
                            ui.horizontal(|ui| {
                                if ui.button(egui::RichText::new("Löschen").strong().color(WARN_COLOR)).clicked() {
                                    act = Some(Act::Confirm(Ask::Delete(i)));
                                }
                                if ui.button("Abbrechen").clicked() {
                                    vs.ask = None;
                                }
                            });
                        } else {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!busy, egui::Button::new("Wiederherstellen")).clicked() {
                                    act = Some(Act::Ask(Ask::Restore(i)));
                                }
                                if ui.add_enabled(!busy, egui::Button::new("Vergleichen")).on_hover_text("Als zweites Modell laden (Vergleichen)").clicked() {
                                    act = Some(Act::Compare(i));
                                }
                                if ui.button("Bemerkung …").clicked() {
                                    act = Some(Act::EditComment(i));
                                }
                                if ui.button("Löschen").clicked() {
                                    act = Some(Act::Ask(Ask::Delete(i)));
                                }
                            });
                        }
                    });
                }
            });
        });
        if !open {
            self.vs.open = false;
            return;
        }
        match act {
            Some(Act::Save) => self.save_version(),
            Some(Act::Ask(a)) => self.vs.ask = Some(a),
            Some(Act::Confirm(Ask::Restore(i))) => self.restore_version(i),
            Some(Act::Confirm(Ask::Delete(i))) => self.delete_version(i),
            Some(Act::Compare(i)) => self.compare_version(i),
            Some(Act::EditComment(i)) => {
                self.vs.editing = self.vs.list.get(i).map(|e| (i, e.meta.label.clone(), e.meta.comment.clone()));
            }
            Some(Act::StoreComment) => self.store_version_comment(),
            Some(Act::OpenFolder) => {
                let _ = std::fs::create_dir_all(&folder);
                let _ = std::process::Command::new("explorer").arg(&folder).spawn();
            }
            None => {}
        }
    }

    fn save_version(&mut self) {
        let Some(pr) = &self.project else { return };
        match versions::save(pr, &self.vs.label, &self.vs.comment) {
            Ok(e) => {
                self.vs.msg = format!("Version „{}“ gespeichert ({}).", e.meta.label, e.dir.display());
                self.status = self.vs.msg.clone();
                self.vs.label.clear();
                self.vs.comment.clear();
            }
            Err(err) => self.vs.msg = format!("Version nicht gespeichert: {}", err),
        }
        self.reload_version_list();
    }

    fn restore_version(&mut self, i: usize) {
        self.vs.ask = None;
        let Some(e) = self.vs.list.get(i).cloned() else { return };
        let mut st = match e.load_state() {
            Ok(st) => st,
            Err(err) => {
                self.vs.msg = format!("Version nicht lesbar: {}", err);
                return;
            }
        };
        let mut note = String::new();
        if !self.vs.no_backup {
            let Some(pr) = &self.project else { return };
            let comment = format!("automatisch vor dem Wiederherstellen von „{}“ ({})", e.meta.label, e.meta.created);
            match versions::save(pr, BACKUP_LABEL, &comment) {
                Ok(_) => note = format!(" Der bisherige Stand ist als Version „{}“ gesichert.", BACKUP_LABEL),
                Err(err) => {
                    self.vs.msg = format!("Sicherung des aktuellen Stands fehlgeschlagen – nichts wiederhergestellt: {}", err);
                    return;
                }
            }
        }
        // Werkzeuge halten Punkt- und Dreiecksnummern: vorher in die Ansicht wechseln
        self.set_tool(Tool::View);
        self.checkpoint();
        let Some(pr) = self.project.as_mut() else { return };
        st.name = pr.st.name.clone();
        pr.st = st;
        pr.rebuild_index();
        self.pick.clear();
        self.tri_edited = false;
        self.recompute();
        self.autosave();
        self.vs.msg = format!("Version „{}“ vom {} wiederhergestellt.{}", e.meta.label, e.meta.created, note);
        self.status = format!("{} (Rückgängig mit Strg+Z)", self.vs.msg);
        self.reload_version_list();
    }

    fn compare_version(&mut self, i: usize) {
        let Some(e) = self.vs.list.get(i).cloned() else { return };
        if self.calc_blocked() {
            self.vs.msg = self.blocked_text();
            return;
        }
        let Some(params) = self.project.as_ref().map(|p| p.st.params.clone()) else { return };
        match self.cmp.load(&e.gm1_path(), &params) {
            Ok(m) => {
                if let Some(s) = &mut self.cmp.second {
                    s.label = format!("{} ({})", e.meta.label, e.meta.created);
                }
                self.cmp.show_tab(CmpTab::Overview);
                self.vs.msg = format!("Version „{}“ als zweites Modell geladen.", e.meta.label);
                self.status = m;
            }
            Err(err) => self.vs.msg = format!("Vergleich: {}", err),
        }
    }

    fn store_version_comment(&mut self) {
        let Some((i, label, comment)) = self.vs.editing.take() else { return };
        let Some(e) = self.vs.list.get_mut(i) else { return };
        let label = label.trim();
        if !label.is_empty() {
            e.meta.label = label.to_string();
        }
        e.meta.comment = comment.trim().to_string();
        self.vs.msg = match versions::update_meta(e) {
            Ok(()) => format!("Version „{}“ geändert.", e.meta.label),
            Err(err) => format!("Nicht gespeichert: {}", err),
        };
    }

    fn delete_version(&mut self, i: usize) {
        self.vs.ask = None;
        self.vs.editing = None;
        let Some(pr) = &self.project else { return };
        let Some(e) = self.vs.list.get(i) else { return };
        self.vs.msg = match versions::delete(e, &pr.dir, &pr.st.name) {
            Ok(()) => format!("Version „{}“ vom {} gelöscht.", e.meta.label, e.meta.created),
            Err(err) => format!("Nicht gelöscht: {}", err),
        };
        self.reload_version_list();
    }
}

/// Ringe einer Version in Worten: erster Ring = Umring, weitere = Inringe.
fn rings_text(n: usize) -> String {
    match n {
        0 => "kein Umring".into(),
        1 => "Umring".into(),
        2 => "Umring + 1 Inring".into(),
        _ => format!("Umring + {} Inringe", n - 1),
    }
}
