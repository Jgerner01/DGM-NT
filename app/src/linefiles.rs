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
//! Hardware: keine. Autor: Johann Gerner

use std::path::{Path, PathBuf};

use crate::files;

/// Dateiendung (an den Projektnamen angehängt) der Bruchkantendatei
pub const BREAK_SUFFIX: &str = "_Bruchkanten.txt";
/// Dateiendung (an den Projektnamen angehängt) der Umringdatei
pub const RING_SUFFIX: &str = "_Umring.txt";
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
    fn rejects_bad_coordinates() {
        assert!(parse("1 a b c\n#\n").is_err());
    }
}
