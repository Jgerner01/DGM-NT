//! Befehlsschicht der neuen Oberfläche: jede Aktion des bisherigen Menüs, der Leiste und der
//! Tastenkürzel als `Cmd` mit stabiler Kennung und festem Symbol. Menü, Aufgabenfelder,
//! Befehlspalette und Kürzel rufen alle dieselbe Ausführung (`cmd_run`) auf; Verfügbarkeit und
//! Voraussetzungen (`cmd_avail`) stehen an einer Stelle.
//! Hardware: keine. Autor: Johann Gerner

use super::*;

use super::texts;

macro_rules! commands {
    ($($v:ident, $key:literal, $icon:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Cmd { $($v),* }
        impl Cmd {
            pub const ALL: &'static [Cmd] = &[$(Cmd::$v),*];
            /// stabile Kennung, z. B. `model.break.hard`
            pub fn key(self) -> &'static str { match self { $(Cmd::$v => $key),* } }
            /// Symbolname im Katalog (`assets/icons.svg`)
            pub fn icon(self) -> &'static str { match self { $(Cmd::$v => $icon),* } }
        }
    };
}

commands! {
    ProjectOpen, "data.project.open", "folder";
    PointsOpen, "data.points.open", "points-file";
    GeotiffToGm1, "data.geotiff", "raster-import";
    XyzToGm1, "data.xyz", "xyz-import";
    DxfAddZ, "data.dxf.addz", "dxf-z";
    DxfLayer, "data.dxf.layer", "dxf-layer";
    PointsRead, "data.points.read", "import";
    OriginalReload, "data.original.reload", "reload";
    SaveNow, "data.save", "save";
    Versions, "data.versions", "versions";
    LegacyWrite, "data.legacy.write", "save-legacy";
    PointsDups, "data.points.dups", "dup-check";
    PointCodes, "data.points.codes", "filter-tag";
    WindowPick, "data.window.pick", "crop-window";
    WindowSave, "data.window.save", "points-save";
    Params, "data.params", "sliders";
    Settings, "data.settings", "gear";
    MeshBuild, "model.mesh.build", "mesh";
    UseBreaklines, "model.mesh.breaklines", "breakline";
    AutoRun, "model.auto.run", "auto";
    ContourParams, "model.contour.params", "contours";
    ContourLabels, "model.contour.labels", "contour-label";
    LabelManual, "model.contour.manual", "contour-label-manual";
    PtToggle, "model.pt.toggle", "pt-toggle";
    PtAddLine, "model.pt.line", "pt-add-line";
    PtAddFree, "model.pt.free", "pt-add-free";
    PNrPos, "model.pt.label", "pnr-pos";
    PtTable, "model.pt.table", "table";
    PtEdit, "model.pt.edit", "pt-edit";
    HeightAdjust, "model.height.adjust", "height-shift";
    TriToggle, "model.tri.toggle", "tri-toggle";
    TriFlip, "model.tri.flip", "tri-flip";
    TriCreate, "model.tri.create", "tri-new";
    BkHard, "model.break.hard", "breakline";
    BkSoft, "model.break.soft", "breakline-soft";
    BkToggle, "model.break.toggle", "breakline-toggle";
    BkDelete, "model.break.delete", "breakline-del";
    BkShow, "model.break.show", "eye";
    BkList, "model.break.list", "list";
    BkImport, "model.break.import", "breakline-import";
    RingCreate, "model.ring.create", "ring";
    RingDelete, "model.ring.delete", "ring-del";
    RingHull, "model.ring.hull", "hull";
    RingImport, "model.ring.import", "ring-import";
    WaterCreate, "model.water.create", "water";
    WaterTable, "model.water.table", "list";
    PlanCreate, "model.plan.create", "plan";
    PlanDelete, "model.plan.delete", "plan-del";
    PlanClear, "model.plan.clear", "plan-del";
    PlanFromBreaks, "model.plan.frombreak", "plan-from-bk";
    HeightPick, "ana.height", "height";
    Slope, "ana.slope", "slope";
    Volume, "ana.volume", "volume";
    View3d, "ana.view3d", "view3d";
    ProfileLong, "ana.profile.long", "profile";
    ProfileCross, "ana.profile.cross", "cross";
    ProfileDim, "ana.profile.dim", "profile-dim";
    CmpLoad, "cmp.load", "compare-add";
    CmpRemove, "cmp.remove", "compare-remove";
    CmpOverlap, "cmp.overlap", "overlap";
    CmpVolume, "cmp.volume", "cutfill";
    CmpDiff, "cmp.diff", "diff";
    CmpSave, "cmp.save", "diff-save";
    CmpBackground, "cmp.background", "ortho";
    PrintPdf, "out.pdf.print", "pdf";
    DxfScreen, "out.dxf.screen", "dxf";
    DxfPlan, "out.dxf.plan", "dxf";
    Dxf3d, "out.dxf.tri3d", "dxf3d";
    Svg, "out.svg", "svg";
    Png, "out.png", "png";
    Grid3dPdf, "out.pdf.grid3d", "view3d";
    ProfileOut, "out.profile", "profile-dim";
    Pan, "view.pan", "pan";
    ZoomIn, "view.zoom.in", "zoom-in";
    ZoomOut, "view.zoom.out", "zoom-out";
    ZoomRect, "view.zoom.rect", "zoom-rect";
    ZoomFit, "view.zoom.fit", "fit";
    Layers, "view.layers", "layers";
    Undo, "edit.undo", "undo";
    Redo, "edit.redo", "redo";
    Help, "help.manual", "help";
    Update, "help.update", "update";
    About, "help.about", "info";
    Exit, "app.exit", "exit";
    Search, "app.search", "search";
}

impl Cmd {
    /// Sichtbarer Name (Deutsch, aus der Textdatei)
    pub fn name(self) -> &'static str {
        texts::cmd(self.key())
    }
    /// Arbeitsphase aus der Kennung: data, model, analyse, compare, output oder view
    pub fn phase(self) -> &'static str {
        let k = self.key();
        match k.split('.').next().unwrap_or("") {
            "data" => "data",
            "model" => "model",
            "ana" => "analyse",
            "cmp" => "compare",
            "out" => "output",
            _ => "view",
        }
    }
}

/// Verfügbarkeit eines Befehls; bei „Off“ steht der Grund (und der Weg dorthin über `cmd_prereq`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Avail {
    Ok,
    Off(&'static str),
}

impl DgmApp {
    /// Ist der Befehl jetzt ausführbar? Gründe wie im Bestand: Projekt, berechnetes Modell, Vergleichsmodell.
    pub(super) fn cmd_avail(&self, c: Cmd) -> Avail {
        use Cmd::*;
        let proj = self.project.is_some();
        let model = self.surface.is_some();
        let need_project = Avail::Off(texts::t("req.project"));
        let need_model = if !proj { need_project } else { Avail::Off(texts::t("req.model")) };
        let need_second = if !model { need_model } else { Avail::Off(texts::t("req.second")) };
        match c {
            ProjectOpen | PointsOpen | GeotiffToGm1 | XyzToGm1 | CmpBackground | DxfLayer | Settings | Help | About | Update | Exit | Search | Layers | ZoomIn | ZoomOut | ZoomFit | ZoomRect | Pan => {
                if self.job.is_some() && matches!(c, ProjectOpen | PointsOpen | GeotiffToGm1 | XyzToGm1 | DxfLayer) {
                    Avail::Off(texts::t("req.busy"))
                } else {
                    Avail::Ok
                }
            }
            Undo => {
                if self.undo.is_empty() {
                    Avail::Off(texts::t("req.undo"))
                } else {
                    Avail::Ok
                }
            }
            Redo => {
                if self.redo.is_empty() {
                    Avail::Off(texts::t("req.redo"))
                } else {
                    Avail::Ok
                }
            }
            SaveNow | PointsRead | OriginalReload | LegacyWrite | PointsDups | PointCodes | WindowPick | WindowSave | Params | MeshBuild | UseBreaklines | AutoRun
            | ContourParams | ContourLabels | LabelManual | PtToggle | PtAddLine | PtAddFree | PNrPos | TriToggle | TriFlip | TriCreate | BkHard | BkSoft | BkToggle | BkDelete
            | BkShow | BkList | RingCreate | RingDelete | RingHull | WaterTable | PlanCreate | PlanDelete | PlanClear | PlanFromBreaks | PrintPdf | DxfScreen | Png
            | PtTable | PtEdit | HeightAdjust | BkImport | RingImport | Versions => {
                if !proj {
                    need_project
                } else if self.job.is_some() {
                    Avail::Off(texts::t("req.busy"))
                } else {
                    Avail::Ok
                }
            }
            WaterCreate => {
                if !proj {
                    need_project
                } else if self.project.as_ref().map_or(0, |p| p.st.waters.len()) >= water::MAX_WATERS {
                    Avail::Off(texts::t("req.water_max"))
                } else {
                    Avail::Ok
                }
            }
            DxfAddZ | HeightPick | Slope | Volume | View3d | ProfileLong | ProfileCross | ProfileDim | DxfPlan | Dxf3d | Svg | Grid3dPdf | ProfileOut | CmpLoad => {
                if !model {
                    need_model
                } else {
                    Avail::Ok
                }
            }
            CmpOverlap | CmpVolume | CmpDiff | CmpRemove => {
                if !self.cmp.is_loaded() {
                    need_second
                } else {
                    Avail::Ok
                }
            }
            CmpSave => {
                if !self.cmp.is_loaded() {
                    need_second
                } else if !self.cmp.has_result() {
                    Avail::Off(texts::t("req.result"))
                } else {
                    Avail::Ok
                }
            }
        }
    }

    /// Der direkte nächste Schritt, wenn der Befehl noch nicht möglich ist.
    pub(super) fn cmd_prereq(&self, c: Cmd) -> Option<Cmd> {
        if self.cmd_avail(c) == Avail::Ok {
            return None;
        }
        if self.project.is_none() {
            return Some(Cmd::ProjectOpen);
        }
        if self.surface.is_none() {
            return Some(Cmd::AutoRun);
        }
        if !self.cmp.is_loaded() {
            return Some(Cmd::CmpLoad);
        }
        if matches!(c, Cmd::CmpSave) {
            return Some(Cmd::CmpOverlap);
        }
        None
    }

    /// Läuft das Werkzeug bzw. ist die Ansicht/der Dialog gerade aktiv?
    pub(super) fn cmd_active(&self, c: Cmd) -> bool {
        use Cmd::*;
        match c {
            Pan => self.tool == Tool::View,
            ZoomRect => self.tool == Tool::ZoomRect,
            WindowPick => self.tool == Tool::WindowPick,
            PtToggle => self.tool == Tool::PtToggle,
            PtAddLine => self.tool == Tool::PtAddLine,
            PtAddFree => self.tool == Tool::PtAddFree,
            PNrPos => self.tool == Tool::PNrPos,
            PtEdit => self.tool == Tool::PtEdit,
            PtTable => self.ed.table_open,
            HeightAdjust => self.ed.height.is_some(),
            Versions => self.vs.open,
            XyzToGm1 => self.xyz.is_some(),
            CmpBackground => self.bg.form.is_some(),
            DxfLayer => self.dxl.form.is_some(),
            TriToggle => self.tool == Tool::TriToggle,
            TriFlip => self.tool == Tool::TriFlip,
            TriCreate => self.tool == Tool::TriCreate,
            BkHard => self.tool == (Tool::BkCreate { soft: false }),
            BkSoft => self.tool == (Tool::BkCreate { soft: true }),
            BkToggle => self.tool == Tool::BkSoft,
            BkDelete => self.tool == Tool::BkDelete,
            BkShow => self.tool == Tool::BkShow,
            RingCreate => self.tool == Tool::RingCreate,
            RingDelete => self.tool == Tool::RingDelete,
            WaterCreate => self.tool == Tool::WaterCreate,
            PlanCreate => self.tool == Tool::PlanCreate,
            PlanDelete => self.tool == Tool::PlanDelete,
            LabelManual => self.tool == Tool::LabelManual,
            HeightPick => self.tool == Tool::HeightPick,
            ProfileLong => self.tool == Tool::Profile && !self.profile_quer,
            ProfileCross => self.tool == Tool::Profile && self.profile_quer,
            UseBreaklines => self.project.as_ref().map_or(false, |p| p.st.params.use_breaklines),
            ContourLabels => self.settings.layers.labels,
            Slope => self.settings.layers.fill == 2,
            Volume => self.show_volume,
            View3d | Grid3dPdf => self.show_3d,
            ProfileDim | ProfileOut => self.show_profiles,
            BkList => self.show_bklist,
            WaterTable => self.show_water,
            Params | ContourParams | WindowSave => self.show_params,
            Settings => self.show_settings,
            PrintPdf => self.print.open,
            DxfScreen => self.dxf.open,
            DxfAddZ => self.dxfz.open,
            CmpOverlap => self.cmp.open && self.cmp.tab == CmpTab::Overview,
            CmpVolume => self.cmp.open && self.cmp.tab == CmpTab::Volume,
            CmpDiff => self.cmp.open && self.cmp.tab == CmpTab::Diff,
            PointCodes => self.show_codes,
            PointsDups => self.show_dups,
            Help => self.show_help,
            About => self.show_about,
            ProjectOpen => self.show_open,
            _ => false,
        }
    }

    fn open_params(&mut self) {
        if let Some(pr) = &self.project {
            self.params_edit = pr.st.params.clone();
        }
        self.show_params = true;
    }

    /// Befehl ausführen (derselbe Weg für Menü, Aufgabenfelder, Palette und Kürzel).
    pub(super) fn cmd_run(&mut self, ctx: &egui::Context, c: Cmd) {
        use Cmd::*;
        if let Avail::Off(reason) = self.cmd_avail(c) {
            self.status = reason.to_string();
            return;
        }
        self.shell.remember(c);
        match c {
            ProjectOpen => {
                self.dir_edit = self.settings.data_dir.clone();
                self.project_list = files::list_projects(Path::new(&self.settings.data_dir));
                self.show_open = true;
            }
            PointsOpen => {
                if let Some(p) = rfd::FileDialog::new().add_filter("Punktdatei", &["gm1", "GM1"]).pick_file() {
                    self.open_path(&p);
                }
            }
            GeotiffToGm1 => self.geotiff_to_gm1(),
            XyzToGm1 => self.open_xyz(),
            CmpBackground => self.open_bg(),
            DxfLayer => self.open_dxf_layer(),
            DxfAddZ => self.dxfz.open = true,
            PointsRead | OriginalReload => self.confirm = Some(Confirm::ReloadOriginal),
            SaveNow => {
                self.dirty = true;
                if self.autosave() {
                    self.status = "Projektstand gespeichert.".into();
                }
            }
            LegacyWrite => self.confirm = Some(Confirm::WriteOriginal),
            PointsDups => {
                self.find_dups();
                self.show_dups = true;
            }
            PointCodes => self.show_codes = true,
            WindowPick => self.start_window_pick(),
            WindowSave | Params | ContourParams => self.open_params(),
            Settings => self.show_settings = true,
            MeshBuild => self.confirm = Some(Confirm::Remesh),
            UseBreaklines => {
                let ub = self.project.as_ref().map_or(true, |p| p.st.params.use_breaklines);
                self.checkpoint();
                if let Some(p) = self.project.as_mut() {
                    p.st.params.use_breaklines = !ub;
                }
                self.remesh();
            }
            AutoRun => {
                self.checkpoint();
                self.remesh_manual();
            }
            ContourLabels => self.settings.layers.labels = !self.settings.layers.labels,
            LabelManual => self.set_tool(Tool::LabelManual),
            PtToggle => self.set_tool(Tool::PtToggle),
            PtAddLine => self.set_tool(Tool::PtAddLine),
            PtAddFree => self.set_tool(Tool::PtAddFree),
            PNrPos => self.set_tool(Tool::PNrPos),
            PtTable => self.open_point_table(),
            PtEdit => self.set_tool(Tool::PtEdit),
            HeightAdjust => self.open_height_adjust(),
            Versions => self.open_versions(),
            BkImport => self.import_breaklines_txt(),
            RingImport => self.import_rings_txt(),
            TriToggle | TriFlip | TriCreate => {
                self.settings.layers.triangles = true;
                self.set_tool(match c {
                    TriToggle => Tool::TriToggle,
                    TriFlip => Tool::TriFlip,
                    _ => Tool::TriCreate,
                });
            }
            BkHard => self.set_tool(Tool::BkCreate { soft: false }),
            BkSoft => self.set_tool(Tool::BkCreate { soft: true }),
            BkToggle => self.set_tool(Tool::BkSoft),
            BkDelete => self.set_tool(Tool::BkDelete),
            BkShow => self.set_tool(Tool::BkShow),
            BkList => self.show_bklist = true,
            RingCreate => self.set_tool(Tool::RingCreate),
            RingDelete => self.set_tool(Tool::RingDelete),
            RingHull => self.hull_ring(),
            WaterCreate => {
                self.settings.layers.water = true;
                self.set_tool(Tool::WaterCreate);
            }
            WaterTable => self.show_water = true,
            PlanCreate => self.set_tool(Tool::PlanCreate),
            PlanDelete => self.set_tool(Tool::PlanDelete),
            PlanClear => {
                self.checkpoint();
                if let Some(p) = self.project.as_mut() {
                    p.st.plan_lines.clear();
                }
            }
            PlanFromBreaks => {
                self.checkpoint();
                if let Some(pr) = self.project.as_mut() {
                    let b: Vec<Polyline> = pr.st.breaklines.iter().map(|b| Polyline { pts: b.pts.clone(), soft: false }).collect();
                    pr.st.plan_lines.extend(b);
                }
            }
            HeightPick => {
                self.set_tool(Tool::HeightPick);
                self.show_heights = true;
            }
            Slope => {
                self.settings.layers.fill = 2;
                self.rebuild_fill();
            }
            Volume => self.show_volume = true,
            View3d | Grid3dPdf => self.show_3d = true,
            ProfileLong => {
                self.profile_quer = false;
                self.set_tool(Tool::Profile);
            }
            ProfileCross => {
                self.profile_quer = true;
                self.set_tool(Tool::Profile);
            }
            ProfileDim | ProfileOut => self.show_profiles = true,
            CmpLoad => self.load_second(),
            CmpRemove => {
                self.cmp.clear();
                self.status = "Zweites Modell entfernt.".into();
            }
            CmpOverlap => self.cmp.show_tab(CmpTab::Overview),
            CmpVolume => self.cmp.show_tab(CmpTab::Volume),
            CmpDiff => self.cmp.show_tab(CmpTab::Diff),
            CmpSave => self.save_diff_gm1(),
            PrintPdf => {
                self.print.open = true;
                self.print.scale_edit = 0.0;
            }
            DxfScreen => self.dxf.open = true,
            DxfPlan => {
                if let Some(p) = rfd::FileDialog::new().add_filter("DXF", &["dxf"]).set_file_name(self.file_stem() + ".dxf").save_file() {
                    self.export_dxf(&p, false);
                }
            }
            Dxf3d => {
                if let Some(p) = rfd::FileDialog::new().add_filter("DXF", &["dxf"]).set_file_name(self.file_stem() + "_3d.dxf").save_file() {
                    self.export_dxf(&p, true);
                }
            }
            Svg => {
                if let Some(p) = rfd::FileDialog::new().add_filter("SVG", &["svg"]).set_file_name(self.file_stem() + ".svg").save_file() {
                    self.export_svg(&p);
                }
            }
            Png => {
                if let Some(p) = rfd::FileDialog::new().add_filter("PNG", &["png"]).set_file_name(self.file_stem() + ".png").save_file() {
                    self.png_target = Some(p);
                    let shot = self.shot.clone();
                    ctx.request_screenshot(move |img| *shot.lock().unwrap() = Some(img));
                }
            }
            Pan => self.set_tool(Tool::View),
            ZoomIn => {
                let r = self.map_rect;
                self.view.zoom_at(r, r.center(), 2.0);
            }
            ZoomOut => {
                let r = self.map_rect;
                self.view.zoom_at(r, r.center(), 0.5);
            }
            ZoomRect => self.set_tool(Tool::ZoomRect),
            ZoomFit => self.fit(true),
            Layers => self.shell.layers_open = !self.shell.layers_open,
            Undo => self.undo(),
            Redo => self.redo(),
            Help => self.show_help = true,
            About => self.show_about = true,
            Update => self.updater.open_and_search(ctx),
            Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Search => self.shell.palette_open(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_has_icon_name_and_unique_key() {
        let mut seen = std::collections::HashSet::new();
        for &c in Cmd::ALL {
            assert!(seen.insert(c.key()), "Kennung doppelt: {}", c.key());
            assert!(super::super::icons::exists(c.icon()), "Symbol {} für {} fehlt", c.icon(), c.key());
            assert_ne!(c.name(), "?", "Name fehlt für {}", c.key());
        }
        assert!(Cmd::ALL.len() >= 70);
    }
}
