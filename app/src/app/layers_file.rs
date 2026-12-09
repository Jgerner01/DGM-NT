//! Ebenendatei im Projektordner (`DGM-NT-Ebenen.json`): welche Hintergrundbilder (TIFF) und welche
//! DXF-Zeichnungen mit welchem Ausschnitt und welchen Schaltern geladen sind, dazu die
//! Transparenzwerte. Die Datei gehört zum Ordner, nicht zu einem Modell: jedes Projekt, das aus
//! diesem Ordner geöffnet wird, bekommt dieselben Ebenen. Sie wird bei jeder Änderung geschrieben
//! und beim Öffnen eines Projekts aus einem anderen Ordner im Hintergrund wieder eingelesen.
//! Hardware: keine. Autor: Johann Gerner

use super::bg_ui::{self, BgLayer, MAX_IMAGES};
use super::dxf_ui::{self, DxfLoaded, MAX_DRAWINGS};
use super::*;

/// Name der Ebenendatei im Projektordner
pub const FILE_NAME: &str = "DGM-NT-Ebenen.json";
/// Fassung des Dateiaufbaus
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct ImageEntry {
    /// Dateien (eine oder mehrere Kacheln), relativ zum Projektordner, wenn sie darin liegen
    pub files: Vec<String>,
    /// Ausschnitt [xmin, ymin, xmax, ymax]; fehlt = ganzes Bild
    pub window: Option<[f64; 4]>,
    pub visible: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct DrawingEntry {
    pub file: String,
    pub window: Option<[f64; 4]>,
    /// Ebene eingeschaltet
    pub on: bool,
    /// ausgeschaltete Unterlayer (DXF-Layernamen)
    pub hidden_layers: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct LayersFile {
    pub version: u32,
    pub images: Vec<ImageEntry>,
    pub drawings: Vec<DrawingEntry>,
    /// Transparenz der Bilder und des Modells (%)
    pub image_transp: f32,
    pub model_transp: f32,
    /// Bilder auch außerhalb des Vergleichens zeigen
    pub always: bool,
}

impl LayersFile {
    fn is_empty(&self) -> bool {
        self.images.is_empty() && self.drawings.is_empty()
    }
}

/// Pfad für die Datei: relativ zum Ordner, wenn die Datei darin liegt, sonst absolut
fn to_entry_path(dir: &Path, p: &Path) -> String {
    match p.strip_prefix(dir) {
        Ok(rel) => rel.display().to_string(),
        Err(_) => p.display().to_string(),
    }
}

fn from_entry_path(dir: &Path, s: &str) -> PathBuf {
    let p = PathBuf::from(s);
    if p.is_absolute() {
        p
    } else {
        dir.join(p)
    }
}

/// Ebenendatei lesen; `None`, wenn es keine gibt oder sie unlesbar ist
pub fn read(dir: &Path) -> Option<LayersFile> {
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn write(dir: &Path, f: &LayersFile) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(f).map_err(std::io::Error::other)?;
    files::write_text(&dir.join(FILE_NAME), &text)
}

/// Im Hintergrund geladene Ebenen eines Ordners
pub struct Restored {
    dir: PathBuf,
    file: LayersFile,
    images: Vec<(ImageEntry, Result<(crate::ortho::Raster, egui::ColorImage), String>)>,
    drawings: Vec<(DrawingEntry, Result<crate::dxf_layer::Drawing, String>)>,
}

/// Zustand der Ebenendatei
#[derive(Default)]
pub struct LayersSync {
    /// Ordner, zu dem die geladenen Ebenen gehören
    dir: Option<PathBuf>,
    /// zuletzt geschriebener bzw. gelesener Inhalt
    saved: Option<LayersFile>,
    /// Einträge, deren Dateien beim Laden fehlten (bleiben in der Datei erhalten)
    missing_images: Vec<ImageEntry>,
    missing_drawings: Vec<DrawingEntry>,
    /// laufendes Wiederherstellen
    rx: Option<mpsc::Receiver<Restored>>,
}

impl DgmApp {
    /// Aktuelle Ebenen als Inhalt der Ebenendatei für den Ordner `dir`
    fn layers_snapshot(&self, dir: &Path) -> LayersFile {
        let mut images: Vec<ImageEntry> = self
            .bg
            .layers
            .iter()
            .map(|l| ImageEntry { files: l.sources.iter().map(|p| to_entry_path(dir, p)).collect(), window: l.window, visible: l.visible })
            .collect();
        images.extend(self.lsync.missing_images.iter().cloned());
        let mut drawings: Vec<DrawingEntry> = self
            .dxl
            .drawings
            .iter()
            .map(|l| DrawingEntry { file: to_entry_path(dir, &l.source), window: l.cut, on: l.on, hidden_layers: l.hidden() })
            .collect();
        drawings.extend(self.lsync.missing_drawings.iter().cloned());
        LayersFile {
            version: FORMAT_VERSION,
            images,
            drawings,
            image_transp: self.settings.bg_image_transp,
            model_transp: self.settings.bg_model_transp,
            always: self.settings.bg_always,
        }
    }

    /// In jedem Bild aufrufen: Ordnerwechsel erkennen (dann die Ebenen des Ordners laden),
    /// fertig geladene Ebenen übernehmen und Änderungen in die Ebenendatei schreiben.
    pub(super) fn sync_layers_file(&mut self, ctx: &egui::Context) {
        let dir = self.project.as_ref().map(|p| p.dir.clone());
        if dir != self.lsync.dir {
            self.lsync.dir = dir.clone();
            self.lsync.saved = None;
            self.lsync.missing_images.clear();
            self.lsync.missing_drawings.clear();
            if let Some(d) = &dir {
                match read(d) {
                    Some(file) => self.restore_layers(d.clone(), file),
                    // Ordner ohne Ebenendatei: geladene Ebenen bleiben, die Datei entsteht erst bei einer Änderung
                    None => self.lsync.saved = Some(self.layers_snapshot(d)),
                }
            }
        }
        if let Some(rx) = &self.lsync.rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.lsync.rx = None;
                    self.finish_restore(r);
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.lsync.rx = None,
            }
        }
        // nicht während Schieberegler gezogen werden und nicht im Bildschirmfoto-Testmodus schreiben
        let Some(dir) = dir else { return };
        if self.screenshot.is_some() || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let snap = self.layers_snapshot(&dir);
        if self.lsync.saved.as_ref() == Some(&snap) {
            return;
        }
        // ohne Ebenen keine neue Datei anlegen
        if snap.is_empty() && !dir.join(FILE_NAME).exists() {
            self.lsync.saved = Some(snap);
            return;
        }
        if let Err(e) = write(&dir, &snap) {
            self.status = format!("Ebenendatei {} konnte nicht geschrieben werden: {}", FILE_NAME, e);
        }
        self.lsync.saved = Some(snap);
    }

    /// Ebenen eines Ordners im Hintergrund laden; die bisherigen Ebenen werden ersetzt.
    fn restore_layers(&mut self, dir: PathBuf, file: LayersFile) {
        self.bg.layers.clear();
        self.dxl.drawings.clear();
        self.lsync.missing_images.clear();
        self.lsync.missing_drawings.clear();
        self.settings.bg_image_transp = file.image_transp;
        self.settings.bg_model_transp = file.model_transp;
        self.settings.bg_always = file.always;
        let max_side = crate::ortho::PREVIEW_MAX_SIDE.min(self.max_texture_side);
        let (tx, rx) = mpsc::channel();
        self.lsync.rx = Some(rx);
        self.status = format!("Ebenen aus {} werden geladen ({} Bilder, {} DXF) …", FILE_NAME, file.images.len(), file.drawings.len());
        std::thread::spawn(move || {
            let images = file
                .images
                .iter()
                .take(MAX_IMAGES)
                .map(|e| {
                    let paths: Vec<PathBuf> = e.files.iter().map(|f| from_entry_path(&dir, f)).collect();
                    (e.clone(), bg_ui::load_image(&paths, e.window, max_side, &mut |_, _| {}))
                })
                .collect();
            let drawings = file.drawings.iter().take(MAX_DRAWINGS).map(|e| (e.clone(), dxf_ui::load_drawing(&from_entry_path(&dir, &e.file), e.window))).collect();
            let _ = tx.send(Restored { dir, file, images, drawings });
        });
    }

    fn finish_restore(&mut self, r: Restored) {
        if self.lsync.dir.as_ref() != Some(&r.dir) {
            return;
        }
        let mut errors = Vec::new();
        for (e, res) in r.images {
            match res {
                Ok((raster, img)) => {
                    let sources = e.files.iter().map(|f| from_entry_path(&r.dir, f)).collect();
                    self.bg.layers.push(BgLayer::new(raster, img, sources, e.window, e.visible));
                }
                Err(err) => {
                    errors.push(format!("{}: {}", e.files.join(", "), err));
                    self.lsync.missing_images.push(e);
                }
            }
        }
        for (e, res) in r.drawings {
            match res {
                Ok(d) => self.dxl.drawings.push(DxfLoaded::new(d, from_entry_path(&r.dir, &e.file), e.window, e.on, Some(&e.hidden_layers))),
                Err(err) => {
                    errors.push(format!("{}: {}", e.file, err));
                    self.lsync.missing_drawings.push(e);
                }
            }
        }
        // gelesener Stand gilt als gespeichert (fehlende Einträge bleiben in der Datei)
        self.lsync.saved = Some(r.file.clone());
        let n = (self.bg.layers.len(), self.dxl.drawings.len());
        self.status = if errors.is_empty() {
            format!("Ebenen aus {} geladen: {} Hintergrundbilder, {} DXF-Zeichnungen.", FILE_NAME, n.0, n.1)
        } else {
            format!("Ebenen aus {} geladen: {} Bilder, {} DXF; nicht gefunden: {}", FILE_NAME, n.0, n.1, errors.join("; "))
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_inside_the_folder_are_relative_and_file_round_trips() {
        let dir = std::env::temp_dir().join(format!("dgmnt_layers_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let inside = dir.join("DOP").join("a.tif");
        assert_eq!(to_entry_path(&dir, &inside), Path::new("DOP").join("a.tif").display().to_string());
        assert_eq!(from_entry_path(&dir, &to_entry_path(&dir, &inside)), inside);
        let outside = PathBuf::from("Z:/Daten/b.dxf");
        assert_eq!(from_entry_path(&dir, &to_entry_path(&dir, &outside)), outside);
        let f = LayersFile {
            version: FORMAT_VERSION,
            images: vec![ImageEntry { files: vec!["DOP/a.tif".into()], window: Some([1.0, 2.0, 3.0, 4.0]), visible: false }],
            drawings: vec![DrawingEntry { file: "x.dxf".into(), window: None, on: true, hidden_layers: vec!["flurstueck".into()] }],
            image_transp: 10.0,
            model_transp: 40.0,
            always: true,
        };
        write(&dir, &f).unwrap();
        assert_eq!(read(&dir), Some(f));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
