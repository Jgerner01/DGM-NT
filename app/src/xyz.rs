//! XYZ-Höhendateien (z. B. DGM1 der Vermessungsverwaltung: `Rechtswert Hochwert Höhe` je Zeile)
//! in eine GM1-Punktdatei umwandeln, wahlweise nur einen Ausschnitt (Rechteck).
//!
//! - Trennzeichen: Leerzeichen/Tabulator, Komma oder Semikolon; Dezimalkomma wird erkannt
//!   (bei Semikolon- oder Leerzeichentrennung).
//! - Zeilen mit `#`, `;` oder `//` am Anfang, leere Zeilen und Kopfzeilen ohne Zahlen werden übergangen.
//! - Spalten: `X Y Z` (Punktnummern werden automatisch vergeben) oder `Nr X Y Z` (Nummer aus der Datei).
//! - Automatische Nummerierung: fortlaufend ab einer Startnummer über alle gewählten Dateien hinweg,
//!   gezählt werden nur die geschriebenen Punkte (im Ausschnitt). So bleiben die Nummern eindeutig und
//!   rein numerisch. Nummern aus der Datei erhalten bei mehreren Dateien das Präfix `Datei_` (wie bei
//!   GEO-TIFF-Kacheln), damit gleiche Nummern verschiedener Kacheln nicht zusammenfallen.
//! Hardware: keine. Autor: Johann Gerner

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use crate::files;
use crate::job::ProgressFn;

/// Fortschrittsmeldung alle so viele Zeilen
const PROGRESS_LINES: usize = 1 << 16;
/// So viele Beispiele fehlerhafter Zeilen werden gemeldet
const MAX_BAD_EXAMPLES: usize = 3;
/// So viele Zeilen werden zum Erkennen des Spaltenaufbaus gelesen
const SNIFF_LINES: usize = 50;
/// angenommene mittlere Zeilenlänge (Bytes) für die Fortschrittsschätzung
const AVG_LINE_BYTES: u64 = 24;

/// Spaltenaufbau der XYZ-Datei
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Columns {
    /// `X Y Z` – Punktnummern werden automatisch vergeben
    #[default]
    Xyz,
    /// `Nr X Y Z` – Punktnummer aus der ersten Spalte
    NrXyz,
}

/// Einstellungen der Umwandlung
#[derive(Clone, Debug)]
pub struct Options {
    pub columns: Columns,
    /// erste automatisch vergebene Punktnummer
    pub start_number: u64,
    /// nur Punkte in diesem Rechteck [xmin, ymin, xmax, ymax] (Ränder eingeschlossen)
    pub window: Option<[f64; 4]>,
}

impl Default for Options {
    fn default() -> Self {
        Options { columns: Columns::Xyz, start_number: 1, window: None }
    }
}

/// Ergebnis der Umwandlung
#[derive(Clone, Debug, Default)]
pub struct Report {
    /// geschriebene Punkte
    pub written: usize,
    /// gelesene gültige Punkte (auch außerhalb des Ausschnitts)
    pub read: usize,
    /// übergangene Zeilen (Kopf, Kommentare, nicht lesbar)
    pub skipped: usize,
    /// Beispiele nicht lesbarer Zeilen: (Datei, Zeilennummer, Text)
    pub bad: Vec<(String, usize, String)>,
    /// Ausdehnung der geschriebenen Punkte [xmin, ymin, xmax, ymax]
    pub bbox: Option<[f64; 4]>,
    /// letzte vergebene Punktnummer (automatische Nummerierung)
    pub last_number: Option<u64>,
}

impl Report {
    /// Kurzmeldung für die Statuszeile
    pub fn message(&self, files: usize, output: &Path) -> String {
        let mut s = format!(
            "{} XYZ-Datei{}: {} von {} Punkten nach {} geschrieben",
            files,
            if files == 1 { "" } else { "en" },
            self.written,
            self.read,
            output.display()
        );
        if let Some(n) = self.last_number {
            s += &format!(" (Nummern bis {})", n);
        }
        s.push('.');
        if self.skipped > 0 {
            s += &format!(" {} Zeilen übergangen", self.skipped);
            if let Some((f, l, t)) = self.bad.first() {
                s += &format!(", z. B. {} Zeile {}: „{}“", f, l, t);
            }
            s.push('.');
        }
        s
    }
}

/// Zeile zerlegen: Trennzeichen und Dezimalkomma erkennen. `None` für Kommentar/Leerzeile.
fn tokens(line: &str) -> Option<Vec<String>> {
    let t = line.trim().trim_start_matches('\u{feff}');
    if t.is_empty() || t.starts_with('#') || t.starts_with(';') || t.starts_with("//") {
        return None;
    }
    let parts: Vec<String> = if t.contains(';') {
        t.split(';').map(|s| s.trim().replace(',', ".")).filter(|s| !s.is_empty()).collect()
    } else if t.contains(char::is_whitespace) {
        t.split(|c: char| c.is_whitespace()).filter(|s| !s.is_empty()).map(|s| s.trim_end_matches(',').replace(',', ".")).collect()
    } else {
        t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    };
    Some(parts)
}

fn num(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Eine Datenzeile lesen: (Nummer aus der Datei, x, y, z).
fn parse(t: &[String], columns: Columns) -> Option<(Option<&str>, f64, f64, f64)> {
    match columns {
        Columns::Xyz if t.len() >= 3 => Some((None, num(&t[0])?, num(&t[1])?, num(&t[2])?)),
        Columns::NrXyz if t.len() >= 4 => Some((Some(t[0].as_str()), num(&t[1])?, num(&t[2])?, num(&t[3])?)),
        _ => None,
    }
}

/// Spaltenaufbau aus den ersten Datenzeilen erkennen. Drei Spalten → `X Y Z`. Bei vier und mehr Spalten:
/// erste Spalte keine Zahl → `Nr X Y Z`; sonst entscheidet die betragsgrößte der ersten vier Zahlen
/// (der Hochwert): an dritter Stelle → `Nr X Y Z`, sonst `X Y Z` mit Zusatzspalten.
pub fn detect_columns(path: &Path) -> Columns {
    let Ok(f) = File::open(path) else { return Columns::Xyz };
    for line in BufReader::new(f).lines().take(SNIFF_LINES).map_while(Result::ok) {
        let Some(t) = tokens(&line) else { continue };
        if t.len() < 4 {
            if parse(&t, Columns::Xyz).is_some() {
                return Columns::Xyz;
            }
            continue; // Kopfzeile
        }
        if parse(&t, Columns::NrXyz).is_none() {
            continue;
        }
        let Some(first) = num(&t[0]) else { return Columns::NrXyz };
        let v = [first.abs(), num(&t[1]).unwrap_or(0.0).abs(), num(&t[2]).unwrap_or(0.0).abs(), num(&t[3]).unwrap_or(0.0).abs()];
        let max_at = (0..v.len()).fold(0, |m, i| if v[i] > v[m] { i } else { m });
        return if max_at == 2 { Columns::NrXyz } else { Columns::Xyz };
    }
    Columns::Xyz
}

fn inside(w: &[f64; 4], x: f64, y: f64) -> bool {
    x >= w[0] && x <= w[2] && y >= w[1] && y <= w[3]
}

/// Punkte aus einem Leser umwandeln und schreiben (für Dateien und Tests).
fn convert<R: BufRead>(
    reader: R,
    file_label: &str,
    prefix: Option<usize>,
    opt: &Options,
    next: &mut u64,
    out: &mut dyn Write,
    rep: &mut Report,
    progress: &mut dyn FnMut(usize),
) -> io::Result<()> {
    for (i, line) in reader.lines().enumerate() {
        let line = line?;
        if i % PROGRESS_LINES == 0 {
            progress(i);
        }
        let Some(t) = tokens(&line) else { continue };
        let Some((name, x, y, z)) = parse(&t, opt.columns) else {
            rep.skipped += 1;
            if rep.bad.len() < MAX_BAD_EXAMPLES {
                rep.bad.push((file_label.to_string(), i + 1, line.trim().chars().take(60).collect()));
            }
            continue;
        };
        rep.read += 1;
        if opt.window.is_some_and(|w| !inside(&w, x, y)) {
            continue;
        }
        let name = match (name, prefix) {
            (Some(n), Some(k)) => format!("{}_{}", k, n),
            (Some(n), None) => n.to_string(),
            (None, _) => {
                let n = *next;
                *next += 1;
                rep.last_number = Some(n);
                n.to_string()
            }
        };
        write!(out, "{:>12} {:>15.3} {:>15.3} {:>10.3} \r\n", name, x, y, z)?;
        rep.written += 1;
        rep.bbox = Some(match rep.bbox {
            None => [x, y, x, y],
            Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)],
        });
    }
    Ok(())
}

/// XYZ-Dateien in eine GM1-Datei umwandeln (atomar geschrieben). Fehler, wenn kein Punkt geschrieben wurde.
pub fn write_gm1(inputs: &[PathBuf], output: &Path, opt: &Options, progress: ProgressFn) -> io::Result<Report> {
    if inputs.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Es wurden keine XYZ-Dateien ausgewählt."));
    }
    if inputs.iter().any(|p| p.as_path() == output) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Die GM1-Datei darf keine der XYZ-Dateien überschreiben."));
    }
    let sizes: Vec<u64> = inputs.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0).max(1)).collect();
    let total: u64 = sizes.iter().sum();
    let multiple = inputs.len() > 1;
    let mut rep = Report::default();
    let mut next = opt.start_number;
    files::write_gm1_stream(output, |writer| {
        let mut done = 0u64;
        for (k, path) in inputs.iter().enumerate() {
            let label = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let stage = format!("XYZ {} von {}: {}", k + 1, inputs.len(), label);
            let file = File::open(path).map_err(|e| io::Error::new(e.kind(), format!("{}: {}", path.display(), e)))?;
            // Fortschritt aus der Dateigröße schätzen
            let size = sizes[k];
            let est_lines = (size / AVG_LINE_BYTES).max(1) as f32;
            let base = done as f32 / total as f32;
            let share = size as f32 / total as f32;
            let mut report = |line: usize| progress(base + share * (line as f32 / est_lines).min(1.0), &stage);
            convert(BufReader::new(file), &label, (multiple && opt.columns == Columns::NrXyz).then_some(k + 1), opt, &mut next, writer, &mut rep, &mut report)
                .map_err(|e| io::Error::new(e.kind(), format!("{}: {}", path.display(), e)))?;
            done += size;
        }
        progress(1.0, "XYZ: fertig");
        if rep.written == 0 {
            let why = if rep.read == 0 { "Die Dateien enthalten keine lesbaren Punkte (Spaltenaufbau prüfen)." } else { "Im gewählten Ausschnitt liegen keine Punkte." };
            return Err(io::Error::new(io::ErrorKind::InvalidData, why));
        }
        Ok(())
    })?;
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, opt: &Options, prefix: Option<usize>, next: &mut u64) -> (String, Report) {
        let mut out = Vec::new();
        let mut rep = Report::default();
        convert(text.as_bytes(), "t.xyz", prefix, opt, next, &mut out, &mut rep, &mut |_| {}).unwrap();
        (String::from_utf8(out).unwrap(), rep)
    }

    #[test]
    fn separators_and_decimal_comma() {
        assert_eq!(tokens("699000 5475000 486.420").unwrap(), ["699000", "5475000", "486.420"]);
        assert_eq!(tokens("699000\t5475000\t486,42").unwrap(), ["699000", "5475000", "486.42"]);
        assert_eq!(tokens("699000,5;5475000,5;486,42").unwrap(), ["699000.5", "5475000.5", "486.42"]);
        assert_eq!(tokens("699000.5,5475000.5,486.42").unwrap(), ["699000.5", "5475000.5", "486.42"]);
        assert!(tokens("# Kommentar").is_none());
        assert!(tokens("   ").is_none());
    }

    #[test]
    fn automatic_numbering_counts_only_written_points_and_continues() {
        let text = "X Y Z\r\n0 0 1.0\n1 0 2.0\n5 5 3.0\nkaputt 1 2\n2 0 4.0\n";
        let opt = Options { window: Some([0.0, 0.0, 2.0, 1.0]), start_number: 100, ..Default::default() };
        let mut next = opt.start_number;
        let (out, rep) = run(text, &opt, None, &mut next);
        let names: Vec<&str> = out.lines().map(|l| l.split_whitespace().next().unwrap()).collect();
        assert_eq!(names, ["100", "101", "102"]);
        assert_eq!((rep.written, rep.read, rep.skipped), (3, 4, 2), "Kopfzeile und kaputte Zeile übergangen");
        assert_eq!(rep.last_number, Some(102));
        assert_eq!(rep.bbox, Some([0.0, 0.0, 2.0, 0.0]));
        // zweite Datei zählt weiter
        let (out2, _) = run("2 1 5.0\n", &opt, Some(2), &mut next);
        assert!(out2.trim_start().starts_with("103 "));
        assert!(out.ends_with(" \r\n"));
    }

    #[test]
    fn numbers_from_the_file_get_a_prefix_for_several_files() {
        let opt = Options { columns: Columns::NrXyz, ..Default::default() };
        let mut next = 1;
        let (one, _) = run("17 1.5 2.5 3.25\n", &opt, None, &mut next);
        assert!(one.trim_start().starts_with("17 "));
        let (two, _) = run("17 1.5 2.5 3.25\n", &opt, Some(2), &mut next);
        assert!(two.trim_start().starts_with("2_17 "));
        assert_eq!(next, 1, "keine automatische Nummer verbraucht");
    }

    #[test]
    fn column_layout_is_detected_and_file_is_written() {
        let dir = std::env::temp_dir().join(format!("dgmnt-xyz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.xyz");
        let b = dir.join("b.xyz");
        std::fs::write(&a, "699000 5475000 486.420\n699001 5475000 487.000\n").unwrap();
        std::fs::write(&b, "Nr X Y Z\n1 699000.500 5475000.500 486.420\n").unwrap();
        let c = dir.join("c.xyz");
        std::fs::write(&c, "699000.5 5475000.5 486.420 2\n").unwrap();
        assert_eq!(detect_columns(&a), Columns::Xyz);
        assert_eq!(detect_columns(&b), Columns::NrXyz);
        assert_eq!(detect_columns(&c), Columns::Xyz, "vierte Spalte = Klasse");
        let out = dir.join("a.gm1");
        let rep = write_gm1(&[a.clone()], &out, &Options::default(), &mut |_, _| {}).unwrap();
        assert_eq!(rep.written, 2);
        let pts = files::read_gm1(&out, &crate::model::Params::default()).unwrap();
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[1].name, "2");
        assert!((pts[1].z - 487.0).abs() < 1e-9);
        // leerer Ausschnitt → Fehler, Datei bleibt unberührt
        let none = Options { window: Some([0.0, 0.0, 1.0, 1.0]), ..Default::default() };
        assert!(write_gm1(&[a.clone()], &dir.join("leer.gm1"), &none, &mut |_, _| {}).is_err());
        assert!(!dir.join("leer.gm1").exists());
        assert!(write_gm1(&[a.clone()], &a, &Options::default(), &mut |_, _| {}).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
