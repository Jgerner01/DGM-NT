//! Geführter Ablauf (Vorschlag C): Kopfzeile mit Ablaufbalken, Aufgabenfeld rechts,
//! Befehlspalette (Strg+K) und schwebende Ansichtswerkzeuge. Alle Aktionen laufen über `cmd_run`.
//! Hardware: keine. Autor: Johann Gerner

use super::texts::{t, tf};
use super::*;

const ACCENT: Color32 = Color32::from_rgb(37, 99, 235);
const DONE: Color32 = Color32::from_rgb(22, 163, 74);

pub const PHASES: [&str; 5] = ["data", "model", "analyse", "compare", "output"];

pub struct ShellState {
    pub layers_open: bool,
    pub palette: bool,
    pub query: String,
    pub sel: usize,
    pub recent: Vec<Cmd>,
    /// gewählte Phase im Ablaufbalken (0..5)
    pub phase: usize,
    pub task_open: bool,
    pub classic: bool,
    /// letzter Arbeitsstand (0 kein Projekt, 1 Projekt, 2 Modell) – steuert das Weiterschalten
    stage: u8,
}

impl Default for ShellState {
    fn default() -> Self {
        // Testhaken für Bildschirmfotos: DGMNT_TEST_PALETTE=<Suchtext>, DGMNT_TEST_PHASE=<0..4>
        let q = std::env::var("DGMNT_TEST_PALETTE").ok();
        let ph = std::env::var("DGMNT_TEST_PHASE").ok().and_then(|v| v.parse().ok());
        Self { layers_open: true, palette: q.is_some(), query: q.unwrap_or_default(), sel: 0, recent: Vec::new(), phase: ph.unwrap_or(0), task_open: true, classic: false, stage: if ph.is_some() { 2 } else { 0 } }
    }
}

impl ShellState {
    pub fn remember(&mut self, c: Cmd) {
        self.recent.retain(|&x| x != c);
        self.recent.insert(0, c);
        self.recent.truncate(12);
    }
    pub fn palette_open(&mut self) {
        self.palette = true;
        self.query.clear();
        self.sel = 0;
    }
}

/// Aufgabengruppen einer Phase: (Gruppenschlüssel, Befehle).
fn groups(phase: usize) -> Vec<(&'static str, Vec<Cmd>)> {
    use Cmd::*;
    match phase {
        0 => vec![
            ("group.data.project", vec![ProjectOpen, PointsOpen, SaveNow, LegacyWrite]),
            ("group.data.import", vec![GeotiffToGm1, DxfAddZ, PointsRead, OriginalReload]),
            ("group.data.check", vec![PointsDups, PointCodes, WindowPick, WindowSave]),
            ("group.model.params", vec![Params, Settings]),
        ],
        1 => vec![
            ("group.model.mesh", vec![AutoRun, MeshBuild, UseBreaklines]),
            ("group.model.break", vec![BkHard, BkSoft, BkToggle, BkDelete, BkShow, BkList]),
            ("group.model.points", vec![PtToggle, PtAddLine, PtAddFree, PNrPos]),
            ("group.model.tri", vec![TriToggle, TriFlip, TriCreate]),
            ("group.model.ring", vec![RingCreate, RingDelete, RingHull]),
            ("group.model.water", vec![WaterCreate, WaterTable]),
            ("group.model.plan", vec![PlanCreate, PlanDelete, PlanClear, PlanFromBreaks]),
            ("group.model.contour", vec![ContourParams, ContourLabels, LabelManual]),
        ],
        2 => vec![
            ("group.ana.query", vec![HeightPick, Slope]),
            ("group.ana.profile", vec![ProfileLong, ProfileCross, ProfileDim]),
            ("group.ana.volume", vec![Volume, View3d]),
        ],
        3 => vec![
            ("group.cmp.model", vec![CmpLoad, CmpRemove]),
            ("group.cmp.result", vec![CmpOverlap, CmpVolume, CmpDiff]),
            ("group.cmp.save", vec![CmpSave]),
        ],
        _ => vec![
            ("group.out.plan", vec![PrintPdf]),
            ("group.out.cad", vec![DxfScreen, DxfPlan, Dxf3d]),
            ("group.out.image", vec![Svg, Png]),
            ("group.out.data", vec![Grid3dPdf, ProfileOut]),
        ],
    }
}

fn phase_cmds(phase: usize) -> Vec<Cmd> {
    groups(phase).into_iter().flat_map(|g| g.1).collect()
}

impl DgmApp {
    fn phase_done(&self, i: usize) -> bool {
        match i {
            0 => self.project.is_some(),
            1 => self.surface.is_some(),
            2 => self.shell.recent.iter().any(|c| c.phase() == "analyse"),
            3 => self.cmp.is_loaded(),
            _ => self.shell.recent.iter().any(|c| c.phase() == "output"),
        }
    }

    /// Phase, die als Nächstes sinnvoll ist.
    fn next_phase(&self) -> usize {
        if self.project.is_none() {
            0
        } else if self.surface.is_none() {
            1
        } else {
            2
        }
    }

    /// Hauptoberfläche außerhalb der Karte: Kopfzeile, Aufgabenfeld, Statusleiste.
    pub(super) fn shell_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // Weiterschalten, wenn sich der Arbeitsstand ändert (Projekt geöffnet, vermascht)
        let stage = if self.surface.is_some() { 2 } else if self.project.is_some() { 1 } else { 0 };
        if stage != self.shell.stage {
            if stage > self.shell.stage {
                self.shell.phase = self.next_phase();
            }
            self.shell.stage = stage;
        }
        // Kürzel
        let (pal, esc) = ctx.input(|i| (i.modifiers.command && i.key_pressed(Key::K), i.key_pressed(Key::Escape)));
        if pal {
            self.shell.palette_open();
        }
        if esc && self.shell.palette {
            self.shell.palette = false;
        }

        egui::Panel::top("kopf").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(10, 6))).show(ui, |ui| {
            self.head_bar(ui);
            ui.add_space(4.0);
            self.stepper(ui);
        });
        if self.shell.classic {
            egui::Panel::top("menu").show(ui, |ui| {
                self.menu_bar(ui);
                self.toolbar(ui);
            });
        }
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        if self.shell.layers_open {
            egui::Panel::left("side").resizable(true).default_size(230.0).show(ui, |ui| self.side_panel(ui));
        }
        if self.shell.task_open {
            egui::Panel::right("aufgaben").resizable(true).default_size(300.0).min_size(240.0).show(ui, |ui| self.task_panel(ui, &ctx));
        }
    }

    /// Schwebende Teile über der Karte; nach dem zentralen Panel aufrufen.
    pub(super) fn shell_overlay(&mut self, ctx: &egui::Context) {
        self.view_tools(ctx);
        self.palette(ctx);
    }

    fn head_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let muted = ui.visuals().weak_text_color();
        ui.horizontal(|ui| {
            icons::icon(ui, "mesh", 22.0, ACCENT);
            ui.label(egui::RichText::new(t("ui.app")).strong().size(16.0));
            let name = self.project.as_ref().map(|p| p.st.name.clone()).unwrap_or_else(|| t("ui.no_project").to_string());
            ui.label(egui::RichText::new(name).color(muted));
            ui.add_space(8.0);
            // Suchfeld (öffnet die Palette)
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(280.0, 26.0), Sense::click());
            let p = ui.painter();
            p.rect_filled(rect, 6, ui.visuals().extreme_bg_color);
            p.rect_stroke(rect, 6, Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color), StrokeKind::Inside);
            icons::paint(p, "search", Rect::from_center_size(rect.left_center() + Vec2::new(14.0, 0.0), Vec2::splat(15.0)), muted);
            p.text(rect.left_center() + Vec2::new(28.0, 0.0), Align2::LEFT_CENTER, t("ui.search_hint"), FontId::proportional(13.0), muted);
            p.text(rect.right_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, "Strg+K", FontId::proportional(11.0), muted);
            if resp.on_hover_text(t("cmd.app.search")).clicked() {
                self.shell.palette_open();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.cmd_button(ui, &ctx, Cmd::Help, 20.0);
                self.cmd_button(ui, &ctx, Cmd::Update, 20.0);
                self.cmd_button(ui, &ctx, Cmd::Settings, 20.0);
                ui.add_space(8.0);
                if icons::button(ui, "layers", 20.0, t("cmd.view.layers"), self.shell.layers_open, true, ACCENT).clicked() {
                    self.shell.layers_open = !self.shell.layers_open;
                }
                let tip = if self.shell.task_open { t("ui.panel_close") } else { t("ui.panel_open") };
                if icons::button(ui, "list", 20.0, tip, self.shell.task_open, true, ACCENT).clicked() {
                    self.shell.task_open = !self.shell.task_open;
                }
                ui.add_space(8.0);
                self.cmd_button(ui, &ctx, Cmd::Redo, 20.0);
                self.cmd_button(ui, &ctx, Cmd::Undo, 20.0);
                self.cmd_button(ui, &ctx, Cmd::SaveNow, 20.0);
                ui.add_space(8.0);
                ui.toggle_value(&mut self.shell.classic, "Menü").on_hover_text(t("ui.classic"));
            });
        });
    }

    /// Symbolknopf für einen Befehl mit Name und – falls nicht möglich – dem Grund als Hinweis.
    fn cmd_button(&mut self, ui: &mut Ui, ctx: &egui::Context, c: Cmd, size: f32) {
        let avail = self.cmd_avail(c);
        let tip = match avail {
            Avail::Ok => c.name().to_string(),
            Avail::Off(r) => format!("{}\n{}", c.name(), r),
        };
        if icons::button(ui, c.icon(), size, &tip, self.cmd_active(c), avail == Avail::Ok, ACCENT).clicked() {
            self.cmd_run(ctx, c);
        }
    }

    /// Ablaufbalken: fünf Schritte, der gewählte ist hervorgehoben, erledigte tragen ein Häkchen.
    fn stepper(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::hover());
        let n = PHASES.len();
        let seg = w / n as f32;
        let muted = ui.visuals().weak_text_color();
        let text = ui.visuals().text_color();
        let line = ui.visuals().widgets.noninteractive.bg_stroke.color;
        for (i, key) in PHASES.iter().enumerate() {
            let r = Rect::from_min_size(rect.min + Vec2::new(seg * i as f32, 0.0), Vec2::new(seg, rect.height()));
            let id = ui.id().with(("phase", i));
            let resp = ui.interact(r, id, Sense::click());
            let selected = self.shell.phase == i;
            let done = self.phase_done(i);
            let locked = (i >= 1 && self.project.is_none()) || (i >= 2 && self.surface.is_none());
            let p = ui.painter();
            if i + 1 < n {
                let y = r.center().y;
                p.line_segment([Pos2::new(r.left() + 28.0 + 90.0, y), Pos2::new(r.right() - 10.0, y)], Stroke::new(2.0, if done { DONE } else { line }));
            }
            if selected || resp.hovered() {
                p.rect_filled(r.shrink2(Vec2::new(2.0, 1.0)), 8, if selected { ACCENT.gamma_multiply(0.12) } else { ui.visuals().widgets.hovered.weak_bg_fill });
            }
            let c = Pos2::new(r.left() + 22.0, r.center().y);
            let col = if done && !selected { DONE } else if selected { ACCENT } else { muted };
            if done {
                p.circle_filled(c, 11.0, DONE);
                icons::paint(p, "check", Rect::from_center_size(c, Vec2::splat(14.0)), Color32::WHITE);
            } else if selected {
                p.circle_filled(c, 11.0, ACCENT);
                p.text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional(12.0), Color32::WHITE);
            } else {
                p.circle_stroke(c, 11.0, Stroke::new(1.5, col));
                p.text(c, Align2::CENTER_CENTER, (i + 1).to_string(), FontId::proportional(12.0), col);
            }
            let tc = if locked && !selected { muted.gamma_multiply(0.7) } else if selected { text } else { text.gamma_multiply(0.85) };
            p.text(Pos2::new(c.x + 18.0, r.center().y - 7.0), Align2::LEFT_CENTER, t(&format!("phase.{}", key)), FontId::proportional(14.0), tc);
            p.text(Pos2::new(c.x + 18.0, r.center().y + 8.0), Align2::LEFT_CENTER, t(&format!("phase.{}.sub", key)), FontId::proportional(10.5), muted);
            if resp.clicked() {
                self.shell.phase = i;
            }
        }
    }

    /// Aufgabenfeld der gewählten Phase: Hinweis auf den nächsten Schritt, aktives Werkzeug, Kacheln.
    fn task_panel(&mut self, ui: &mut Ui, ctx: &egui::Context) {
        let phase = self.shell.phase.min(PHASES.len() - 1);
        let muted = ui.visuals().weak_text_color();
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tf("ui.step_of", &[&(phase + 1).to_string(), &PHASES.len().to_string()])).size(11.0).color(muted));
        ui.label(egui::RichText::new(t(&format!("phase.{}", PHASES[phase]))).strong().size(18.0));
        ui.label(egui::RichText::new(t(&format!("phase.{}.sub", PHASES[phase]))).color(muted));
        ui.add_space(6.0);

        // aktives Werkzeug
        if self.tool != Tool::View {
            let name = Cmd::ALL.iter().find(|&&c| self.cmd_active(c) && !matches!(c, Cmd::Pan)).map(|c| c.name()).unwrap_or(t("ui.tool_active"));
            egui::Frame::new().fill(ACCENT.gamma_multiply(0.12)).corner_radius(8).inner_margin(8).show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::icon(ui, "pan", 18.0, ACCENT);
                    ui.label(egui::RichText::new(format!("{}: {}", t("ui.tool_active"), name)).strong());
                });
                if ui.button(t("ui.finish_input")).clicked() {
                    self.cmd_run(ctx, Cmd::Pan);
                }
            });
            ui.add_space(6.0);
        }

        // nächster Schritt
        let big = |label: String| egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong()).fill(ACCENT);
        if phase_done_hint(self, phase) {
            let next = (phase + 1).min(PHASES.len() - 1);
            if next != phase {
                let label = tf("ui.next", &[t(&format!("phase.{}", PHASES[next]))]);
                if ui.add_sized([ui.available_width(), 30.0], big(label)).clicked() {
                    self.shell.phase = next;
                }
                ui.add_space(6.0);
            }
        } else if let Some(first) = phase_cmds(phase).into_iter().find(|&c| self.cmd_avail(c) != Avail::Ok).and_then(|c| self.cmd_prereq(c)) {
            if self.cmd_avail(first) == Avail::Ok {
                let label = format!("{}: {}", t("ui.requires"), first.name());
                if ui.add_sized([ui.available_width(), 30.0], big(label)).clicked() {
                    self.cmd_run(ctx, first);
                }
                ui.add_space(6.0);
            }
        }

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for (gkey, cmds) in groups(phase) {
                ui.label(egui::RichText::new(t(gkey).to_uppercase()).size(11.0).color(muted).strong());
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                    for c in cmds {
                        self.tile(ui, ctx, c);
                    }
                });
                ui.add_space(8.0);
            }
        });
    }

    fn tile(&mut self, ui: &mut Ui, ctx: &egui::Context, c: Cmd) {
        let avail = self.cmd_avail(c);
        let on = self.cmd_active(c);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(86.0, 68.0), Sense::click());
        let v = ui.visuals();
        let ok = avail == Avail::Ok;
        let fill = if on { ACCENT.gamma_multiply(0.15) } else if resp.hovered() && ok { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill };
        let stroke = if on { Stroke::new(1.5, ACCENT) } else { Stroke::new(1.0, v.widgets.noninteractive.bg_stroke.color) };
        let tcol = if ok { v.text_color() } else { v.weak_text_color().gamma_multiply(0.8) };
        let icol = if on { ACCENT } else if ok { v.text_color() } else { v.weak_text_color().gamma_multiply(0.7) };
        let p = ui.painter();
        p.rect_filled(rect, 8, fill);
        p.rect_stroke(rect, 8, stroke, StrokeKind::Inside);
        icons::paint(p, c.icon(), Rect::from_center_size(rect.center_top() + Vec2::new(0.0, 20.0), Vec2::splat(24.0)), icol);
        let galley = p.layout(c.name().to_string(), FontId::proportional(11.5), tcol, rect.width() - 8.0);
        let pos = Pos2::new(rect.center().x - galley.size().x / 2.0, rect.top() + 36.0);
        p.galley(pos, galley, tcol);
        let tip = match avail {
            Avail::Ok => c.name().to_string(),
            Avail::Off(r) => format!("{}\n{}", c.name(), r),
        };
        if resp.on_hover_text(tip).clicked() {
            self.cmd_run(ctx, c);
        }
    }

    /// Schwebende Ansichtswerkzeuge oben links auf der Karte.
    fn view_tools(&mut self, ctx: &egui::Context) {
        let r = self.map_rect;
        if r.width() < 10.0 {
            return;
        }
        egui::Area::new(egui::Id::new("ansicht")).order(egui::Order::Foreground).fixed_pos(r.left_top() + Vec2::new(10.0, 10.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).corner_radius(10).inner_margin(4).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for c in [Cmd::Pan, Cmd::ZoomIn, Cmd::ZoomOut, Cmd::ZoomRect, Cmd::ZoomFit] {
                        self.cmd_button(ui, ctx, c, 20.0);
                    }
                });
            });
        });
    }

    /// Befehlspalette: Suche über alle Befehle, Pfeiltasten und Eingabe.
    fn palette(&mut self, ctx: &egui::Context) {
        if !self.shell.palette {
            return;
        }
        let q = self.shell.query.to_lowercase();
        let mut list: Vec<Cmd> = if q.is_empty() {
            let mut l = self.shell.recent.clone();
            for &c in Cmd::ALL {
                if !l.contains(&c) {
                    l.push(c);
                }
            }
            l
        } else {
            Cmd::ALL
                .iter()
                .copied()
                .filter(|c| c.name().to_lowercase().contains(&q) || c.key().contains(&q) || t(&format!("phase.{}", c.phase())).to_lowercase().contains(&q))
                .collect()
        };
        list.retain(|&c| c != Cmd::Search);
        let (down, up, enter) = ctx.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter)));
        if down {
            self.shell.sel += 1;
        }
        if up {
            self.shell.sel = self.shell.sel.saturating_sub(1);
        }
        self.shell.sel = self.shell.sel.min(list.len().saturating_sub(1));
        let mut run = None;
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("palette_bg")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(rect, 0, Color32::from_black_alpha(90));
            if resp.clicked() {
                self.shell.palette = false;
            }
        });
        egui::Window::new("palette")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 80.0))
            .fixed_size(Vec2::new(520.0, 0.0))
            .show(ctx, |ui| {
                let te = ui.add(egui::TextEdit::singleline(&mut self.shell.query).hint_text(t("ui.search_ph")).desired_width(f32::INFINITY).font(FontId::proportional(16.0)));
                te.request_focus();
                if te.changed() {
                    self.shell.sel = 0;
                }
                ui.add_space(4.0);
                if q.is_empty() && !self.shell.recent.is_empty() {
                    ui.label(egui::RichText::new(t("ui.search_recent")).size(11.0).color(ui.visuals().weak_text_color()));
                }
                if list.is_empty() {
                    ui.label(t("ui.search_none"));
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for (i, &c) in list.iter().enumerate() {
                        let avail = self.cmd_avail(c);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
                        let sel = i == self.shell.sel;
                        if sel {
                            ui.painter().rect_filled(rect, 6, ACCENT.gamma_multiply(0.15));
                            ui.scroll_to_rect(rect, None);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(rect, 6, ui.visuals().widgets.hovered.weak_bg_fill);
                        }
                        let ok = avail == Avail::Ok;
                        let col = if ok { ui.visuals().text_color() } else { ui.visuals().weak_text_color().gamma_multiply(0.8) };
                        let weak = ui.visuals().weak_text_color();
                        let p = ui.painter();
                        icons::paint(p, c.icon(), Rect::from_center_size(rect.left_center() + Vec2::new(16.0, 0.0), Vec2::splat(18.0)), col);
                        p.text(rect.left_center() + Vec2::new(34.0, 0.0), Align2::LEFT_CENTER, c.name(), FontId::proportional(14.0), col);
                        let right = match avail {
                            Avail::Ok => t(&format!("phase.{}", c.phase())).to_string(),
                            Avail::Off(r) => r.to_string(),
                        };
                        p.text(rect.right_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, right, FontId::proportional(11.0), weak);
                        if resp.clicked() || (sel && enter) {
                            run = Some(c);
                        }
                    }
                });
                ui.add_space(2.0);
                ui.label(egui::RichText::new(t("ui.search_keys")).size(10.5).color(ui.visuals().weak_text_color()));
            });
        if let Some(c) = run {
            self.shell.palette = false;
            self.cmd_run(ctx, c);
        }
    }
}

/// Die Phase ist so weit, dass der nächste Schritt angeboten wird.
fn phase_done_hint(app: &DgmApp, phase: usize) -> bool {
    match phase {
        0 => app.project.is_some(),
        1 => app.surface.is_some(),
        _ => false,
    }
}
