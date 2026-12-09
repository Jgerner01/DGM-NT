//! Versionen eines Modells: benannte Schnappschüsse des Projektstands.
//!
//! Jede Version liegt als eigenständige, vollständige Kopie aller Projektdateien in einem eigenen
//! Ordner neben dem Projekt:
//! ```text
//! <Projektordner>/<Projekt>_Versionen/<JJJJ-MM-TT_hh-mm-ss> <Bezeichnung>/
//!     <Projekt>.gm1 .gm0 .gm2 .gm9 .gmg, <Projekt>_Bruchkanten.txt, _Umring.txt, _Dreiecke.txt,
//!     <Projekt>.dgmnt.json   (Projektstand, daraus wird wiederhergestellt)
//!     Version.json           (Bezeichnung, Bemerkung, Zeitpunkt, Kennzahlen)
//! ```
//! Eine Version lässt sich wiederherstellen, als zweites Modell vergleichen oder mit dem Ordner
//! direkt in jedem Programm öffnen, das GM-Dateien liest.
//! Hardware: keine. Autor: Johann Gerner

use crate::model::{Project, ProjectState};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Endung des Versionsordners hinter dem Projektnamen
pub const VERSIONS_SUFFIX: &str = "_Versionen";
/// Beschreibungsdatei in jedem Versionsordner
pub const META_FILE: &str = "Version.json";
/// Bezeichnung, wenn keine angegeben wurde
pub const DEFAULT_LABEL: &str = "Version";
/// Höchstlänge der Bezeichnung im Ordnernamen (Zeichen)
const MAX_LABEL_IN_DIR: usize = 40;
/// So viele gleichnamige Ordner werden höchstens durchnummeriert
const MAX_SAME_NAME: usize = 1000;
/// Zeichen, die in Windows-Dateinamen nicht erlaubt sind
const FORBIDDEN: &str = "\\/:*?\"<>|";

/// Beschreibung einer Version (Datei `Version.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionMeta {
    /// Projektname, unter dem die Dateien im Versionsordner liegen
    pub project: String,
    pub label: String,
    pub comment: String,
    /// Ortszeit als Text, z. B. „09.12.2026 14:30:05“
    pub created: String,
    pub created_unix: u64,
    pub points: usize,
    pub triangles: usize,
    pub breaklines: usize,
    pub rings: usize,
}

/// Eine gefundene Version: Ordner und Beschreibung.
#[derive(Clone, Debug)]
pub struct VersionEntry {
    pub dir: PathBuf,
    pub meta: VersionMeta,
}

impl VersionEntry {
    /// Punktdatei der Version (für den Vergleich als zweites Modell).
    pub fn gm1_path(&self) -> PathBuf {
        self.dir.join(format!("{}.gm1", self.meta.project))
    }

    /// Projektstand der Version einlesen.
    pub fn load_state(&self) -> Result<ProjectState, String> {
        let path = self.dir.join(format!("{}.dgmnt.json", self.meta.project));
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {}", path.display(), e))
    }
}

/// Ordner, in dem die Versionen eines Projekts liegen.
pub fn versions_dir(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}{}", name, VERSIONS_SUFFIX))
}

/// Bezeichnung für den Ordnernamen: verbotene Zeichen ersetzen, Länge begrenzen.
fn dir_label(label: &str) -> String {
    let s: String = label.chars().map(|c| if FORBIDDEN.contains(c) || c.is_control() { '_' } else { c }).take(MAX_LABEL_IN_DIR).collect();
    // Windows mag keine Ordnernamen, die auf Punkt oder Leerzeichen enden
    let s = s.trim_end_matches(['.', ' ']).trim().to_string();
    if s.is_empty() {
        DEFAULT_LABEL.to_string()
    } else {
        s
    }
}

/// Ortszeit jetzt: (Jahr, Monat, Tag, Stunde, Minute, Sekunde).
#[cfg(windows)]
fn local_now() -> [u16; 6] {
    #[repr(C)]
    #[derive(Default)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        millis: u16,
    }
    extern "system" {
        fn GetLocalTime(st: *mut SystemTime);
    }
    let mut st = SystemTime::default();
    // SAFETY: GetLocalTime füllt nur die übergebene, gültige Struktur.
    unsafe { GetLocalTime(&mut st) };
    [st.year, st.month, st.day, st.hour, st.minute, st.second]
}

/// Ohne Windows: koordinierte Weltzeit (UTC).
#[cfg(not(windows))]
fn local_now() -> [u16; 6] {
    const SECS_PER_DAY: u64 = 86_400;
    let secs = unix_now();
    let (y, m, d) = civil_from_days((secs / SECS_PER_DAY) as i64);
    let s = secs % SECS_PER_DAY;
    [y as u16, m as u16, d as u16, (s / 3600) as u16, (s / 60 % 60) as u16, (s % 60) as u16]
}

/// Tage seit 1970-01-01 → Kalenderdatum (Algorithmus von H. Hinnant).
#[cfg(not(windows))]
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Aktuellen Projektstand als neue Version speichern. Das Projekt selbst bleibt unverändert.
pub fn save(pr: &Project, label: &str, comment: &str) -> Result<VersionEntry, String> {
    let label = label.trim();
    let label = if label.is_empty() { DEFAULT_LABEL } else { label };
    let [y, mo, d, h, mi, s] = local_now();
    let base = versions_dir(&pr.dir, &pr.st.name);
    let stem = format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02} {}", y, mo, d, h, mi, s, dir_label(label));
    let mut dir = base.join(&stem);
    let mut n = 2;
    while dir.exists() {
        if n > MAX_SAME_NAME {
            return Err(format!("Zu viele Versionen „{}“ im selben Augenblick.", stem));
        }
        dir = base.join(format!("{} ({})", stem, n));
        n += 1;
    }
    pr.write_height_copy(&dir, &pr.st.name, 0.0)?;
    let meta = VersionMeta {
        project: pr.st.name.clone(),
        label: label.to_string(),
        comment: comment.trim().to_string(),
        created: format!("{:02}.{:02}.{:04} {:02}:{:02}:{:02}", d, mo, y, h, mi, s),
        created_unix: unix_now(),
        points: pr.st.points.len(),
        triangles: pr.st.triangles.iter().filter(|t| t.active).count(),
        breaklines: pr.st.breaklines.len(),
        rings: usize::from(!pr.st.umring.is_empty()) + pr.st.inrings.len(),
    };
    write_meta(&dir, &meta)?;
    Ok(VersionEntry { dir, meta })
}

fn write_meta(dir: &Path, meta: &VersionMeta) -> Result<(), String> {
    let path = dir.join(META_FILE);
    let json = serde_json::to_string_pretty(meta).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| format!("{}: {}", path.display(), e))
}

/// Bezeichnung und Bemerkung einer Version ändern (der Ordnername bleibt).
pub fn update_meta(e: &VersionEntry) -> Result<(), String> {
    write_meta(&e.dir, &e.meta)
}

/// Alle Versionen eines Projekts, neueste zuerst. Ordner ohne `Version.json` werden übergangen.
pub fn list(dir: &Path, name: &str) -> Vec<VersionEntry> {
    let Ok(rd) = std::fs::read_dir(versions_dir(dir, name)) else { return Vec::new() };
    let mut out: Vec<VersionEntry> = rd
        .flatten()
        .map(|d| d.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| {
            let text = std::fs::read_to_string(p.join(META_FILE)).ok()?;
            let meta: VersionMeta = serde_json::from_str(&text).ok()?;
            Some(VersionEntry { dir: p, meta })
        })
        .collect();
    out.sort_by(|a, b| b.meta.created_unix.cmp(&a.meta.created_unix).then_with(|| b.dir.cmp(&a.dir)));
    out
}

/// Version löschen. Nur Ordner mit `Version.json` direkt im Versionsordner des Projekts.
pub fn delete(e: &VersionEntry, dir: &Path, name: &str) -> Result<(), String> {
    let base = versions_dir(dir, name);
    if e.dir.parent() != Some(base.as_path()) || !e.dir.join(META_FILE).is_file() {
        return Err(format!("{} ist kein Versionsordner dieses Projekts.", e.dir.display()));
    }
    std::fs::remove_dir_all(&e.dir).map_err(|err| format!("{}: {}", e.dir.display(), err))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(tag: &str) -> Project {
        let dir = std::env::temp_dir().join(format!("dgmnt-versions-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut pr = Project::demo();
        pr.st.points.truncate(20);
        pr.st.name = "Gelaende".into();
        pr.dir = dir;
        pr.rebuild_index();
        pr
    }

    #[test]
    fn labels_are_safe_folder_names() {
        assert_eq!(dir_label("vor Abtrag: 1/2"), "vor Abtrag_ 1_2");
        assert_eq!(dir_label("  "), DEFAULT_LABEL);
        assert_eq!(dir_label("Ende..."), "Ende");
        assert_eq!(dir_label(&"x".repeat(100)).chars().count(), MAX_LABEL_IN_DIR);
    }

    #[test]
    fn save_list_restore_and_delete() {
        let mut pr = project("rund");
        let first = save(&pr, "Aufnahme", "erste Messung").unwrap();
        pr.st.points[0].z += 1.5;
        let second = save(&pr, "Aufnahme", "").unwrap();
        assert_ne!(first.dir, second.dir, "gleiche Bezeichnung im selben Augenblick braucht einen eigenen Ordner");
        assert!(first.gm1_path().is_file());
        let all = list(&pr.dir, &pr.st.name);
        assert_eq!(all.len(), 2);
        assert_eq!(all.iter().filter(|e| e.meta.comment == "erste Messung").count(), 1);
        assert_eq!(all[0].meta.points, 20);
        // der Projektstand der ersten Version hat die alte Höhe
        let old = first.load_state().unwrap();
        assert!((old.points[0].z + 1.5 - pr.st.points[0].z).abs() < 1e-9);
        assert_eq!(old.name, pr.st.name);
        // Bemerkung nachträglich ändern
        let mut e = all[0].clone();
        e.meta.comment = "geändert".into();
        update_meta(&e).unwrap();
        assert!(list(&pr.dir, &pr.st.name).iter().any(|v| v.meta.comment == "geändert"));
        // Löschen nur im eigenen Versionsordner
        let foreign = VersionEntry { dir: pr.dir.clone(), meta: VersionMeta::default() };
        assert!(delete(&foreign, &pr.dir, &pr.st.name).is_err());
        delete(&first, &pr.dir, &pr.st.name).unwrap();
        assert_eq!(list(&pr.dir, &pr.st.name).len(), 1);
        let _ = std::fs::remove_dir_all(&pr.dir);
    }
}
