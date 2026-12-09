//! Minimaler PDF-Schreiber für die Druckausgabe: reine Vektorgrafik (Pfade, Text in Helvetica, Courier oder einer
//! eingebetteten TrueType-Schrift (Normschrift),
//! Gouraud-Dreiecksnetze für Farbflächen). Alle Maße in mm, Ursprung links unten.

use std::fmt::Write as _;
use std::path::Path;

use crate::files::to_cp1252;
use crate::scene::Rgb;

const PT: f64 = 72.0 / 25.4;
/// Höhe der Großbuchstaben von Helvetica (1/1000 der Schriftgröße)
const CAP: f64 = 0.718;
/// Höhe der Großbuchstaben von Courier (1/1000 der Schriftgröße)
const MONO_CAP: f64 = 0.562;
/// Zeichenbreite von Courier (Anteil der Schriftgröße)
const MONO_ADVANCE: f64 = 0.6;

#[rustfmt::skip]
const W_REG: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556,
    278, 278, 584, 584, 584, 556, 1015,
    667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611,
    278, 278, 278, 469, 556, 333,
    556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500,
    334, 260, 334, 584,
];

#[rustfmt::skip]
const W_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556,
    333, 333, 584, 584, 584, 611, 975,
    722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611,
    333, 278, 333, 584, 556, 333,
    556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500,
    389, 280, 389, 584,
];

fn glyph_width(c: char, bold: bool) -> f64 {
    let t = if bold { &W_BOLD } else { &W_REG };
    let w = match c {
        ' '..='~' => t[c as usize - 32],
        'ä' | 'ö' | 'ü' => t[b'a' as usize - 32],
        'Ä' => t[b'A' as usize - 32],
        'Ö' => t[b'O' as usize - 32],
        'Ü' => t[b'U' as usize - 32],
        'ß' => 611,
        '²' | '³' => 333,
        '°' => 400,
        '±' => 584,
        _ => 556,
    };
    w as f64 / 1000.0
}

/// Breite eines Textes bei Schriftgröße `size` (mm).
pub fn text_width(s: &str, size: f64, bold: bool) -> f64 {
    s.chars().map(|c| glyph_width(c, bold)).sum::<f64>() * size
}

/// Schriftgröße für eine Großbuchstabenhöhe `cap_h`.
pub fn font_size_for_cap(cap_h: f64) -> f64 {
    cap_h / CAP
}

fn n(v: f64) -> String {
    let s = format!("{:.3}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" || s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

fn rgb_ops(c: Rgb) -> String {
    format!("{} {} {}", n(c[0] as f64 / 255.0), n(c[1] as f64 / 255.0), n(c[2] as f64 / 255.0))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2 + 2);
    s.push('<');
    for b in bytes {
        let _ = write!(s, "{:02X}", b);
    }
    s.push('>');
    s
}

/// erster und letzter Zeichencode der eingebetteten Schrift (WinAnsi)
const FIRST_CHAR: usize = 32;
const LAST_CHAR: usize = 255;
/// Höhe der Großbuchstaben, wenn die Schrift keine angibt (Anteil der Schriftgröße)
const DEFAULT_CAP: f64 = 0.7;
/// Zeichen der Codes 0x80..0x9F in Windows-1252 (Leerzeichen = nicht belegt)
const CP1252_HIGH: [char; 32] = [
    '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
];
/// Normschriften, die auf Windows-Rechnern mit CAD-Programmen oft vorhanden sind (Dateinamen im Schriftenordner)
const STANDARD_FONT_FILES: [&str; 6] = ["isocpeur.ttf", "ISOCPEUR.TTF", "GENISO.ttf", "NLCS-ISO.ttf", "isocp.ttf", "GOST_Common.ttf"];

/// Eingebettete TrueType-Schrift (z. B. Normschrift ISO 3098) für Text im PDF.
#[derive(Clone)]
pub struct EmbeddedFont {
    pub name: String,
    data: Vec<u8>,
    /// Breiten der Codes FIRST_CHAR..=LAST_CHAR in 1/1000 der Schriftgröße
    widths: Vec<u16>,
    /// Höhe der Großbuchstaben (Anteil der Schriftgröße)
    cap: f64,
    ascent: i32,
    descent: i32,
    bbox: [i32; 4],
}

impl EmbeddedFont {
    fn width(&self, text: &str, size: f64) -> f64 {
        to_cp1252(text).iter().map(|&b| self.widths.get((b as usize).wrapping_sub(FIRST_CHAR)).copied().unwrap_or(0) as f64).sum::<f64>() / 1000.0 * size
    }
}

/// Liest eine TrueType-Schriftdatei; Schriften, die nicht eingebettet werden dürfen, werden abgelehnt.
pub fn load_font(path: &Path) -> Result<EmbeddedFont, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let face = ttf_parser::Face::parse(&data, 0).map_err(|e| format!("{}: keine lesbare TrueType-Schrift ({})", path.display(), e))?;
    if matches!(face.permissions(), Some(ttf_parser::Permissions::Restricted)) {
        return Err(format!("{}: Die Schrift darf nicht in Dokumente eingebettet werden.", path.display()));
    }
    let upem = face.units_per_em() as f64;
    if upem <= 0.0 {
        return Err("Schrift ohne Einheitengröße".into());
    }
    let k = 1000.0 / upem;
    let mut widths = Vec::with_capacity(LAST_CHAR - FIRST_CHAR + 1);
    for code in FIRST_CHAR..=LAST_CHAR {
        let ch = if (0x80..=0x9F).contains(&code) { CP1252_HIGH[code - 0x80] } else { char::from(code as u8) };
        let w = if ch == ' ' && code != 32 { 0.0 } else { face.glyph_index(ch).and_then(|g| face.glyph_hor_advance(g)).map_or(0.0, |a| a as f64 * k) };
        widths.push(w.round() as u16);
    }
    let bb = face.global_bounding_box();
    let name: String = path.file_stem().map(|s| s.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()).unwrap_or_default();
    let cap = face.capital_height().map_or(DEFAULT_CAP, |c| (c as f64 / upem).clamp(0.3, 1.2));
    let (ascent, descent) = ((face.ascender() as f64 * k).round() as i32, (face.descender() as f64 * k).round() as i32);
    let bbox = [(bb.x_min as f64 * k).round() as i32, (bb.y_min as f64 * k).round() as i32, (bb.x_max as f64 * k).round() as i32, (bb.y_max as f64 * k).round() as i32];
    let name = if name.is_empty() { "Normschrift".to_string() } else { name };
    Ok(EmbeddedFont { name, data, widths, cap, ascent, descent, bbox })
}

/// Sucht eine Normschrift im Windows-Schriftenordner.
pub fn find_standard_font() -> Option<EmbeddedFont> {
    let dir = std::env::var_os("WINDIR").map(|w| Path::new(&w).join("Fonts"))?;
    STANDARD_FONT_FILES.iter().find_map(|f| load_font(&dir.join(f)).ok())
}

struct Shading {
    data: Vec<u8>,
    bbox: [f64; 4],
}

#[derive(Default)]
pub struct Content {
    s: String,
    /// Festbreitenschrift (Courier) statt Helvetica
    mono: bool,
    /// eingebettete Schrift anstelle von Courier, wenn `mono` gesetzt ist
    embedded: Option<EmbeddedFont>,
    shadings: Vec<Shading>,
    /// Namen der PDF-Ebenen (Optional Content Groups) in der Reihenfolge ihres ersten Auftretens
    layers: Vec<String>,
    /// gerade geöffnete Ebene (Index in `layers`)
    open_layer: Option<usize>,
    /// eingebettete Rasterbilder
    images: Vec<PdfImage>,
    /// verwendete Deckkraftwerte (Grafikzustände /GS1 …)
    alphas: Vec<f64>,
    /// zuletzt gesetzte Deckkraft
    cur_alpha: f64,
}

/// Rasterbild für die Seite: RGB und optional Deckkraft je Bildpunkt
struct PdfImage {
    w: usize,
    h: usize,
    rgb: Vec<u8>,
    alpha: Option<Vec<u8>>,
}

impl Content {
    /// Deckkraft (0..1) für die folgenden Zeichenbefehle (Flächen, Linien, Text, Bilder, Shadings).
    pub fn opacity(&mut self, a: f64) {
        let a = a.clamp(0.0, 1.0);
        let cur = if self.cur_alpha == 0.0 && self.alphas.is_empty() { 1.0 } else { self.cur_alpha };
        if (cur - a).abs() < 1e-9 {
            return;
        }
        let i = match self.alphas.iter().position(|x| (x - a).abs() < 1e-9) {
            Some(i) => i,
            None => {
                self.alphas.push(a);
                self.alphas.len() - 1
            }
        };
        self.cur_alpha = a;
        let _ = writeln!(self.s, "/GS{} gs", i + 1);
    }

    /// Rasterbild (RGB, zeilenweise von oben) in das Rechteck x, y (links unten), w × h mm setzen.
    pub fn image(&mut self, x: f64, y: f64, w: f64, h: f64, px_w: usize, px_h: usize, rgb: &[u8], alpha: Option<&[u8]>) {
        if px_w == 0 || px_h == 0 || rgb.len() < px_w * px_h * 3 {
            return;
        }
        self.images.push(PdfImage { w: px_w, h: px_h, rgb: rgb.to_vec(), alpha: alpha.map(|a| a.to_vec()) });
        let _ = writeln!(self.s, "q {} 0 0 {} {} {} cm /Im{} Do Q", n(w), n(h), n(x), n(y), self.images.len());
    }

    /// Folgende Zeichenbefehle gehören zur Ebene `name`; `None` beendet die Ebene.
    /// Aufeinanderfolgende Aufrufe mit demselben Namen bleiben in einem Abschnitt.
    pub fn layer(&mut self, name: Option<&str>) {
        let want = name.map(|nm| match self.layers.iter().position(|l| l == nm) {
            Some(i) => i,
            None => {
                self.layers.push(nm.to_string());
                self.layers.len() - 1
            }
        });
        if want == self.open_layer {
            return;
        }
        if self.open_layer.is_some() {
            self.s += "EMC
";
        }
        if let Some(i) = want {
            let _ = writeln!(self.s, "/OC /OC{} BDC", i + 1);
        }
        self.open_layer = want;
    }

    pub fn new() -> Self {
        Self::default()
    }
    pub fn save(&mut self) {
        self.s += "q\n";
    }
    pub fn restore(&mut self) {
        self.s += "Q\n";
    }
    pub fn clip_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let _ = writeln!(self.s, "{} {} {} {} re W n", n(x), n(y), n(w), n(h));
    }
    pub fn stroke_color(&mut self, c: Rgb) {
        let _ = writeln!(self.s, "{} RG", rgb_ops(c));
    }
    pub fn fill_color(&mut self, c: Rgb) {
        let _ = writeln!(self.s, "{} rg", rgb_ops(c));
    }
    pub fn line_width(&mut self, w: f64) {
        let _ = writeln!(self.s, "{} w", n(w.max(0.01)));
    }
    pub fn dash(&mut self, d: Option<(f64, f64)>) {
        match d {
            Some((a, b)) => {
                let _ = writeln!(self.s, "[{} {}] 0 d", n(a), n(b));
            }
            None => self.s += "[] 0 d\n",
        }
    }
    /// Schaltet die Schrift für die folgenden Texte um: Courier (Festbreite) oder Helvetica.
    pub fn set_mono(&mut self, on: bool) {
        self.mono = on;
    }
    /// Eingebettete Schrift (Normschrift) für Text im Modus `set_mono(true)`; None = Courier.
    pub fn set_font(&mut self, f: Option<EmbeddedFont>) {
        self.embedded = f;
    }
    pub fn round_joins(&mut self) {
        self.s += "1 j 1 J\n";
    }
    fn path(&mut self, pts: &[(f64, f64)]) {
        for (i, p) in pts.iter().enumerate() {
            let _ = writeln!(self.s, "{} {} {}", n(p.0), n(p.1), if i == 0 { "m" } else { "l" });
        }
    }
    pub fn polyline(&mut self, pts: &[(f64, f64)], closed: bool) {
        if pts.len() < 2 {
            return;
        }
        self.path(pts);
        self.s += if closed { "s\n" } else { "S\n" };
    }
    pub fn fill_poly(&mut self, pts: &[(f64, f64)]) {
        if pts.len() < 3 {
            return;
        }
        self.path(pts);
        self.s += "f\n";
    }
    /// Geschlossenes Polygon, gefüllt und mit Kontur in der aktuellen Strich- und Füllfarbe.
    pub fn fill_stroke_poly(&mut self, pts: &[(f64, f64)]) {
        if pts.len() < 3 {
            return;
        }
        self.path(pts);
        self.s += "b\n";
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: bool, stroke: bool) {
        let _ = writeln!(self.s, "{} {} {} {} re {}", n(x), n(y), n(w), n(h), match (fill, stroke) {
            (true, true) => "B",
            (true, false) => "f",
            (false, true) => "S",
            _ => "n",
        });
    }
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, fill: bool) {
        let k = 0.552_284_75 * r;
        let _ = writeln!(self.s, "{} {} m", n(cx + r), n(cy));
        for (a, b, c, d, e, f) in [
            (cx + r, cy + k, cx + k, cy + r, cx, cy + r),
            (cx - k, cy + r, cx - r, cy + k, cx - r, cy),
            (cx - r, cy - k, cx - k, cy - r, cx, cy - r),
            (cx + k, cy - r, cx + r, cy - k, cx + r, cy),
        ] {
            let _ = writeln!(self.s, "{} {} {} {} {} {} c", n(a), n(b), n(c), n(d), n(e), n(f));
        }
        self.s += if fill { "f\n" } else { "S\n" };
    }

    /// Text mit Großbuchstabenhöhe `cap_h` (mm). ax: 0 links … 1 rechts; ay: 0 Grundlinie, 0.5 Mitte, 1 oben.
    /// `halo`: weiße Kontur unter dem Text (Lesbarkeit auf Linien).
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, x: f64, y: f64, cap_h: f64, bold: bool, rgb: Rgb, rot_deg: f64, ax: f64, ay: f64, text: &str, halo: bool) {
        if text.is_empty() {
            return;
        }
        let emb = if self.mono { self.embedded.as_ref() } else { None };
        let size = match (self.mono, emb) {
            (true, Some(f)) => cap_h / f.cap,
            (true, None) => cap_h / MONO_CAP,
            _ => font_size_for_cap(cap_h),
        };
        let w = match (self.mono, emb) {
            (true, Some(f)) => f.width(text, size),
            (true, None) => text.chars().count() as f64 * size * MONO_ADVANCE,
            _ => text_width(text, size, bold),
        };
        let (x0, y0) = (-ax * w, -ay * cap_h);
        let (sn, cs) = rot_deg.to_radians().sin_cos();
        let font = match (self.mono, bold) {
            (true, _) if emb.is_some() => "F5",
            (false, false) => "F1",
            (false, true) => "F2",
            (true, false) => "F3",
            (true, true) => "F4",
        };
        let str_hex = hex(&to_cp1252(text));
        let tm = format!("{} {} {} {} {} {} Tm {} {} Td", n(cs), n(sn), n(-sn), n(cs), n(x), n(y), n(x0), n(y0));
        if halo {
            let _ = writeln!(self.s, "q 1 1 1 RG 1 1 1 rg {} w 1 j BT /{} {} Tf 2 Tr {} {} Tj ET Q", n(cap_h * 0.35), font, n(size), tm, str_hex);
        }
        let _ = writeln!(self.s, "q {} rg BT /{} {} Tf 0 Tr {} {} Tj ET Q", rgb_ops(rgb), font, n(size), tm, str_hex);
    }

    /// Gouraud-gefärbte Dreiecke (je 3 aufeinanderfolgende Ecken); als PDF-Shading Typ 4 (Vektor).
    pub fn mesh(&mut self, verts: &[((f64, f64), Rgb)]) {
        if verts.len() < 3 {
            return;
        }
        let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for ((x, y), _) in verts {
            bb = [bb[0].min(*x), bb[1].min(*y), bb[2].max(*x), bb[3].max(*y)];
        }
        if bb[2] - bb[0] < 1e-6 {
            bb[2] = bb[0] + 1e-6;
        }
        if bb[3] - bb[1] < 1e-6 {
            bb[3] = bb[1] + 1e-6;
        }
        let q = |v: f64, lo: f64, hi: f64| (((v - lo) / (hi - lo)).clamp(0.0, 1.0) * 4_294_967_295.0).round() as u32;
        let mut data = Vec::with_capacity(verts.len() * 12);
        for ((x, y), c) in verts {
            data.push(0u8);
            data.extend_from_slice(&q(*x, bb[0], bb[2]).to_be_bytes());
            data.extend_from_slice(&q(*y, bb[1], bb[3]).to_be_bytes());
            data.extend_from_slice(c);
        }
        self.shadings.push(Shading { data, bbox: bb });
        let _ = writeln!(self.s, "q /Sh{} sh Q", self.shadings.len());
    }
}

fn flate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

fn utf16_hex(s: &str) -> String {
    let mut b = vec![0xFE, 0xFF];
    for u in s.encode_utf16() {
        b.extend_from_slice(&u.to_be_bytes());
    }
    hex(&b)
}

/// (Jahr, Monat, Tag, Stunde, Minute, Sekunde) in UTC
fn utc_now() -> (i64, u32, u32, u32, u32, u32) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d, (rem / 3600) as u32, (rem % 3600 / 60) as u32, (rem % 60) as u32)
}

/// Fertige PDF-Datei mit einer Seite `w` × `h` mm.
pub fn build(c: &Content, w: f64, h: f64, title: &str) -> Vec<u8> {
    let mut objs: Vec<Vec<u8>> = Vec::new(); // Objekt i+1 steht an Stelle i
    let nsh = c.shadings.len();
    let first_sh = 9 + if c.embedded.is_some() { 3 } else { 0 };
    let nly = c.layers.len();
    // Bilder (je mit optionaler Maske), Grafikzustände, dann die Ebenen
    let mut next = first_sh + nsh;
    let mut img_ids: Vec<(usize, Option<usize>)> = Vec::new();
    for im in &c.images {
        let id = next;
        next += 1;
        let mask = im.alpha.as_ref().map(|_| {
            next += 1;
            next - 1
        });
        img_ids.push((id, mask));
    }
    let first_gs = next;
    let first_ocg = first_gs + c.alphas.len();
    let info_id = first_ocg + nly;
    if nly == 0 {
        objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    } else {
        let refs: Vec<String> = (0..nly).map(|i| format!("{} 0 R", first_ocg + i)).collect();
        objs.push(format!("<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [{}] /D << /Order [{}] /ListMode /AllPages >> >> >>", refs.join(" "), refs.join(" ")).into_bytes());
    }
    objs.push(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    let mut shres = String::new();
    for i in 0..nsh {
        let _ = write!(shres, "/Sh{} {} 0 R ", i + 1, first_sh + i);
    }
    let mut xres = String::new();
    for (i, (id, _)) in img_ids.iter().enumerate() {
        let _ = write!(xres, "/Im{} {} 0 R ", i + 1, id);
    }
    let mut gres = String::new();
    for i in 0..c.alphas.len() {
        let _ = write!(gres, "/GS{} {} 0 R ", i + 1, first_gs + i);
    }
    let mut props = String::new();
    if nly > 0 {
        props.push_str("/Properties << ");
        for i in 0..nly {
            let _ = write!(props, "/OC{} {} 0 R ", i + 1, first_ocg + i);
        }
        props.push_str(">> ");
    }
    objs.push(
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 7 0 R /F4 8 0 R {}>> /Shading << {}>> /XObject << {}>> /ExtGState << {}>> {}>> >>",
            n(w * PT),
            n(h * PT),
            if c.embedded.is_some() { "/F5 9 0 R " } else { "" },
            shres,
            xres,
            gres,
            props
        )
        .into_bytes(),
    );
    let body = format!("{} 0 0 {} 0 0 cm\n{}", n(PT), n(PT), c.s);
    let z = flate(body.as_bytes());
    let mut st = format!("<< /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
    st.extend_from_slice(&z);
    st.extend_from_slice(b"\nendstream");
    objs.push(st);
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    if let Some(f) = &c.embedded {
        let ws: Vec<String> = f.widths.iter().map(|w| w.to_string()).collect();
        objs.push(format!("<< /Type /Font /Subtype /TrueType /BaseFont /{} /FirstChar {} /LastChar {} /Widths [{}] /Encoding /WinAnsiEncoding /FontDescriptor 10 0 R >>", f.name, FIRST_CHAR, LAST_CHAR, ws.join(" ")).into_bytes());
        objs.push(format!("<< /Type /FontDescriptor /FontName /{} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 11 0 R >>", f.name, f.bbox[0], f.bbox[1], f.bbox[2], f.bbox[3], f.ascent, f.descent, (f.cap * 1000.0).round() as i32).into_bytes());
        let z = flate(&f.data);
        let mut o = format!("<< /Filter /FlateDecode /Length {} /Length1 {} >>\nstream\n", z.len(), f.data.len()).into_bytes();
        o.extend_from_slice(&z);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
    }
    for s in &c.shadings {
        let z = flate(&s.data);
        let mut o = format!(
            "<< /ShadingType 4 /ColorSpace /DeviceRGB /BitsPerCoordinate 32 /BitsPerComponent 8 /BitsPerFlag 8 /AntiAlias true /Decode [{} {} {} {} 0 1 0 1 0 1] /Filter /FlateDecode /Length {} >>\nstream\n",
            n(s.bbox[0]),
            n(s.bbox[2]),
            n(s.bbox[1]),
            n(s.bbox[3]),
            z.len()
        )
        .into_bytes();
        o.extend_from_slice(&z);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
    }
    for (im, (_, mask)) in c.images.iter().zip(&img_ids) {
        let z = flate(&im.rgb);
        let sm = mask.map(|m| format!(" /SMask {} 0 R", m)).unwrap_or_default();
        let mut o = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true{} /Filter /FlateDecode /Length {} >>\nstream\n", im.w, im.h, sm, z.len()).into_bytes();
        o.extend_from_slice(&z);
        o.extend_from_slice(b"\nendstream");
        objs.push(o);
        if let Some(a) = &im.alpha {
            let z = flate(a);
            let mut o = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", im.w, im.h, z.len()).into_bytes();
            o.extend_from_slice(&z);
            o.extend_from_slice(b"\nendstream");
            objs.push(o);
        }
    }
    for a in &c.alphas {
        objs.push(format!("<< /Type /ExtGState /ca {} /CA {} >>", n(*a), n(*a)).into_bytes());
    }
    for name in &c.layers {
        objs.push(format!("<< /Type /OCG /Name {} >>", utf16_hex(name)).into_bytes());
    }
    let (y, mo, d, hh, mi, ss) = utc_now();
    objs.push(format!("<< /Title {} /Creator {} /Producer (DGM-NT) /CreationDate (D:{:04}{:02}{:02}{:02}{:02}{:02}Z) >>", utf16_hex(title), utf16_hex("DGM-NT"), y, mo, d, hh, mi, ss).into_bytes());
    debug_assert_eq!(objs.len(), info_id);

    let mut out: Vec<u8> = b"%PDF-1.5\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in &offs {
        out.extend_from_slice(format!("{:010} 00000 n \n", o).as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info {} 0 R >>\nstartxref\n{}\n%%EOF\n", objs.len() + 1, info_id, xref).as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_with_mask_and_opacity_is_embedded() {
        let mut c = Content::new();
        c.layer(Some("Hintergrundbild"));
        c.opacity(0.5);
        let rgb = vec![200u8, 100, 50, 10, 20, 30, 40, 50, 60, 70, 80, 90];
        c.image(10.0, 10.0, 40.0, 30.0, 2, 2, &rgb, Some(&[255, 0, 255, 128]));
        c.opacity(1.0);
        c.layer(None);
        let pdf = build(&c, 210.0, 297.0, "Bild");
        let doc = lopdf::Document::load_mem(&pdf).expect("PDF lesbar");
        let page = *doc.get_pages().values().next().unwrap();
        let (res, _) = doc.get_page_resources(page).unwrap();
        let res = res.expect("Ressourcen");
        let xo = res.get(b"XObject").unwrap().as_dict().unwrap();
        let im_ref = xo.get(b"Im1").unwrap().as_reference().unwrap();
        let im = doc.get_object(im_ref).unwrap().as_stream().unwrap();
        assert_eq!(im.dict.get(b"Width").unwrap().as_i64().unwrap(), 2);
        assert!(im.dict.get(b"SMask").is_ok(), "Maske fehlt");
        let gs = res.get(b"ExtGState").unwrap().as_dict().unwrap();
        assert!(gs.get(b"GS1").is_ok() && gs.get(b"GS2").is_ok());
        let content = doc.get_page_content(page);
        let text = String::from_utf8_lossy(&content);
        assert!(text.contains("/Im1 Do") && text.contains("/GS1 gs"), "{}", text);
    }

    #[test]
    fn minimal_pdf_is_well_formed() {
        let mut c = Content::new();
        c.stroke_color([200, 0, 0]);
        c.line_width(0.3);
        c.polyline(&[(10.0, 10.0), (100.0, 50.0)], false);
        c.text(20.0, 20.0, 3.0, false, [0, 0, 0], 30.0, 0.5, 0.5, "Höhe 12,5 m² (ä)", true);
        c.mesh(&[((10.0, 10.0), [255, 0, 0]), ((50.0, 10.0), [0, 255, 0]), ((30.0, 40.0), [0, 0, 255])]);
        let pdf = build(&c, 210.0, 297.0, "Prüfung");
        assert!(pdf.starts_with(b"%PDF-1.5"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        // xref-Offsets zeigen auf "n 0 obj" (byteweise, die Streams sind binär)
        let find = |hay: &[u8], needle: &[u8], from: usize| hay[from..].windows(needle.len()).position(|w| w == needle).map(|p| p + from);
        let mut xr = 0;
        while let Some(p) = find(&pdf, b"startxref\n", xr) {
            xr = p + 1;
        }
        let xr = xr - 1;
        let line_end = find(&pdf, b"\n", xr + 10).unwrap();
        let start: usize = std::str::from_utf8(&pdf[xr + 10..line_end]).unwrap().trim().parse().unwrap();
        assert!(pdf[start..].starts_with(b"xref"));
        let table = std::str::from_utf8(&pdf[start..xr]).unwrap();
        for (i, l) in table.lines().skip(3).take(8).enumerate() {
            let off: usize = l[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "Objekt {}", i + 1);
        }
        assert!(text_width("AAA", 10.0, false) > 0.0);
    }
}

/// Datum (UTC) als TT.MM.JJJJ.
pub fn today() -> String {
    let (y, m, d, ..) = utc_now();
    format!("{:02}.{:02}.{:04}", d, m, y)
}
