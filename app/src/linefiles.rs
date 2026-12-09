//! Bruchkanten und Umring/Inringe als eigene Textdateien (`<Projekt>_Bruchkanten.txt`,
//! `<Projekt>_Umring.txt`). Sie werden mit dem Projektstand gespeichert und lassen sich einzeln
//! wieder einlesen – auch in ein anderes Projekt, weil jede Zeile neben der Punktnummer die
//! Koordinaten trägt.
//!
//! Aufbau (Windows-1252, CR/LF):
//! ```text
//! ; Kommentarzeile
//! <Punktnummer> <Rechtswert> <Hochwert> <Höhe>
//! ...
//! #        Ende einer harten Bruchkante bzw. eines Rings
//! ##       Ende einer weichen Bruchkante
//! ```
//! Zeilen nur mit Punktnummer (wie in GM2/GM9) werden ebenfalls gelesen.
//!
//! Dazu die Dreiecksvermaschung `<Projekt>_Dreiecke.txt`: je Zeile drei Punktnummern und der Status
//! (`1` = aktiv, `0` = gelöscht), damit getauschte, gelöschte und erzeugte Dreiecke erhalten bleiben.
//! Hardware: keine. Autor: Johann Gerner

use std::path::{Path, PathBuf};

use crate::files;

/// Dateiendung (an den Projektnamen angehängt) der Bruchkantendatei
pub const BREAK_SUFFIX: &str = "_Bruchkanten.txt";
/// Dateiendung (an den Projektnamen angehängt) der Umringdatei
pub const RING_SUFFIX: &str = "_Umring.txt";
/// Dateiendung (an den Projektnamen angehängt) der Dreiecksdatei
pub const TRI_SUFFIX: &str = "_Dreiecke.txt";
/// Kommentarzeichen am Zeilenanfang
const COMMENT: char = ';';
/// Nachkommastellen der Koordinaten und Höhen
const DECIMALS: usize = 3;

/// Ein Linienpunkt: Nummer und – falls in der Datei vorhanden – Koordinaten.
#[derive(Clone, Debug, PartialEq)]
pub struct LinePoint {
    pub name: String,
    pub xyz: Option<[f64; 3]>,
}

/// Ein Linienzug (Bruchkante oder Ring).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct LineGroup {
    pub pts: Vec<LinePoint>,
    pub soft: bool,
}

pub fn break_path(dir: &Path, project: &str) -> PathBuf {
    dir.join(format!("{}{}", project, BREAK_SUFFIX))
}

pub fn ring_path(dir: &Path, project: &str) -> PathBuf {
    dir.join(format!("{}{}", project, RING_SUFFIX))
}

pub fn tri_path(dir: &Path, project: &str) -> PathBuf {
    dir.join(format!("{}{}", project, TRI_SUFFIX))
}

/// Ein Dreieck der Datei: drei Punktnummern und Status (aktiv)
pub type TriRow = ([String; 3], bool);

/// Dreiecke mit Kopfzeilen schreiben.
pub fn write_tris(path: &Path, header: &[String], tris: &[TriRow]) -> std::io::Result<()> {
    let mut s = String::with_capacity(tris.len() * 24);
    for h in header {
        s.push(COMMENT);
        s.push(' ');
        s += h;
        s.push('\n');
    }
    for (v, active) in tris {
        s += &format!("{} {} {} {}\n", v[0], v[1], v[2], if *active { 1 } else { 0 });
    }
    files::write_text(path, &s)
}

/// Dreiecke einlesen. Fehler: Datei nicht lesbar oder Zeile nicht im Aufbau `N1 N2 N3 Status`.
pub fn read_tris(path: &Path) -> Result<Vec<TriRow>, String> {
    let text = files::read_text(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    parse_tris(&text)
}

pub fn parse_tris(text: &str) -> Result<Vec<TriRow>, String> {
    let mut out = Vec::new();
    for (ln, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(COMMENT) {
            continue;
        }
        let f: Vec<&str> = t.split_whitespace().collect();
        let active = match f.get(3).copied() {
            Some("1") | None => true,
            Some("0") => false,
            Some(_) => return Err(format!("Zeile {}: Status muss 0 oder 1 sein: „{}“", ln + 1, t)),
        };
        if f.len() < 3 || f.len() > 4 {
            return Err(format!("Zeile {}: erwartet drei Punktnummern und Status: „{}“", ln + 1, t));
        }
        out.push(([f[0].to_string(), f[1].to_string(), f[2].to_string()], active));
    }
    Ok(out)
}

/// Linienzüge mit Kopfzeilen (ohne Kommentarzeichen übergeben) schreiben.
pub fn write(path: &Path, header: &[String], groups: &[LineGroup]) -> std::io::Result<()> {
    let mut s = String::new();
    for h in header {
        s.push(COMMENT);
        s.push(' ');
        s += h;
        s.push('\n');
    }
    for g in groups {
        for p in &g.pts {
            match p.xyz {
                Some([x, y, z]) => s += &format!("{} {:.d$} {:.d$} {:.d$}\n", p.name, x, y, z, d = DECIMALS),
                None => s += &format!("{}\n", p.name),
            }
        }
        s += if g.soft { "##\n" } else { "#\n" };
    }
    files::write_text(path, &s)
}

/// Linienzüge einlesen. Fehler: Datei nicht lesbar oder Zeile mit unlesbaren Koordinaten.
pub fn read(path: &Path) -> Result<Vec<LineGroup>, String> {
    let text = files::read_text(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    parse(&text)
}

pub fn parse(text: &str) -> Result<Vec<LineGroup>, String> {
    let mut out = Vec::new();
    let mut cur = LineGroup::default();
    for (ln, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with(COMMENT) {
            continue;
        }
        if t.starts_with('#') {
            cur.soft = t.starts_with("##");
            if !cur.pts.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.soft = false;
            continue;
        }
        let f: Vec<&str> = t.split_whitespace().collect();
        let xyz = if f.len() >= 4 {
            let v: Result<Vec<f64>, _> = f[1..4].iter().map(|s| s.replace(',', ".").parse::<f64>()).collect();
            match v {
                Ok(v) if v.iter().all(|x| x.is_finite()) => Some([v[0], v[1], v[2]]),
                _ => return Err(format!("Zeile {}: Koordinaten nicht lesbar: „{}“", ln + 1, t)),
            }
        } else {
            None
        };
        cur.pts.push(LinePoint { name: f[0].to_string(), xyz });
    }
    if !cur.pts.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_and_read_back() {
        let g = vec![
            LineGroup { pts: vec![LinePoint { name: "1".into(), xyz: Some([1.0, 2.0, 3.5]) }, LinePoint { name: "2".into(), xyz: Some([4.0, 5.0, 6.25]) }], soft: false },
            LineGroup { pts: vec![LinePoint { name: "7".into(), xyz: Some([7.0, 8.0, 9.0]) }, LinePoint { name: "8".into(), xyz: Some([1.5, 2.5, 3.5]) }], soft: true },
        ];
        let dir = std::env::temp_dir().join(format!("dgmnt-linefiles-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = break_path(&dir, "Test");
        write(&p, &["Kopf".to_string()], &g).unwrap();
        assert_eq!(read(&p).unwrap(), g);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_names_only_and_unterminated_last_line() {
        let g = parse("; x\n10\n11\n##\n12\n13\n").unwrap();
        assert_eq!(g.len(), 2);
        assert!(g[0].soft);
        assert!(!g[1].soft);
        assert_eq!(g[1].pts[1], LinePoint { name: "13".into(), xyz: None });
    }

    #[test]
    fn triangles_round_trip() {
        let t: Vec<TriRow> = vec![(["1".into(), "2".into(), "3".into()], true), (["3".into(), "2".into(), "4".into()], false)];
        let dir = std::env::temp_dir().join(format!("dgmnt-tris-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = tri_path(&dir, "Test");
        write_tris(&p, &["Kopf".to_string()], &t).unwrap();
        assert_eq!(read_tris(&p).unwrap(), t);
        assert!(parse_tris("1 2\n").is_err());
        assert!(parse_tris("1 2 3 7\n").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_bad_coordinates() {
        assert!(parse("1 a b c\n#\n").is_err());
    }
}
