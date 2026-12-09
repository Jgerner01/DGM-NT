//! DXF-Zeichnung als eigene Darstellungsebene: ASCII-DXF lesen (z. B. ALKIS-Auszüge), die Elemente
//! je DXF-Layer sammeln (Unterlayer einzeln schaltbar), auf ein Koordinatenfenster zuschneiden und
//! wieder als DXF (R12, ASCII) speichern.
//! Gelesen werden: LINE, LWPOLYLINE und POLYLINE (mit Bogensegmenten), CIRCLE, ARC, ELLIPSE, SPLINE
//! (als Linienzug durch Stütz- bzw. Kontrollpunkte), POINT, TEXT, ATTRIB, MTEXT, SOLID, TRACE, 3DFACE,
//! HATCH (Umrandung; ausgefüllt bei Vollschraffur) und INSERT (Blöcke werden aufgelöst, auch verschachtelt).
//! Hardware: keine. Autor: Johann Gerner

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::rc::Rc;

use crate::files::DxfWriter;
use crate::water::triangulate;

/// Winkelschritt für Kreise, Bögen und Ellipsen als Linienzug (Grad)
const ARC_STEP_DEG: f64 = 5.0;
/// Größte Schachtelungstiefe von Blöcken
const MAX_BLOCK_DEPTH: usize = 8;
/// ACI „VonLayer“
const ACI_BYLAYER: i32 = 256;
/// ACI „VonBlock“
const ACI_BYBLOCK: i32 = 0;
/// ACI 7: Weiß/Schwarz – auf hellem Grund schwarz gezeichnet
const ACI_WHITE: i32 = 7;
/// Polylinienschalter: geschlossen
const FLAG_CLOSED: i32 = 1;
/// Polylinienschalter: Netz oder Vielflächennetz (wird nicht gelesen)
const FLAG_MESH: i32 = 16 | 64;
/// Scheitelpunktschalter: Flächendefinition eines Vielflächennetzes
const VERTEX_FACE: i32 = 128;
/// Attributschalter: unsichtbar
const ATTRIB_INVISIBLE: i32 = 1;
/// Schraffur-Umrandung: Polylinie
const HATCH_PATH_POLYLINE: i32 = 2;
/// Schraffur-Umrandung: äußere Umrandung
const HATCH_PATH_EXTERNAL: i32 = 1;
/// Kleinste Ausdehnung, unter der ein Rechteck als leer gilt
const EPS: f64 = 1e-9;
/// Höchstwert eines Farbkanals
const CH_MAX: f64 = 255.0;

/// Ein DXF-Layer (in DGM-NT: Unterlayer der Zeichnung)
#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub aci: i32,
    pub rgb: [u8; 3],
    /// im DXF ausgeschaltet (negative Farbnummer)
    pub off_in_file: bool,
    /// Anzahl der Elemente nach dem Zuschnitt
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    Poly { pts: Vec<[f64; 2]>, closed: bool },
    /// gefüllte Fläche: Umriss und Dreiecke (Indizes in den Umriss)
    Fill { pts: Vec<[f64; 2]>, tris: Vec<[usize; 3]> },
    Circle { c: [f64; 2], r: f64 },
    /// Bogen gegen den Uhrzeigersinn von `a0` bis `a1` (Grad)
    Arc { c: [f64; 2], r: f64, a0: f64, a1: f64 },
    Point([f64; 2]),
    /// Text: Einfügepunkt, Höhe (m), Drehung (Grad), Ausrichtung ax 0/0,5/1, ay 0 Grundlinie/0,5/1 oben
    Text { pos: [f64; 2], h: f64, rot: f64, ax: f64, ay: f64, text: String },
}

#[derive(Clone, Debug)]
pub struct Item {
    pub layer: usize,
    pub aci: i32,
    pub rgb: [u8; 3],
    pub geom: Geom,
    pub bbox: [f64; 4],
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub layers: Vec<Layer>,
    pub items: Vec<Item>,
    /// Ausdehnung aller Elemente [x0, y0, x1, y1]
    pub bounds: Option<[f64; 4]>,
    /// nicht gelesene Elementtypen mit Anzahl
    pub skipped: BTreeMap<String, usize>,
}

// ---------------------------------------------------------------- Farben

/// RGB einer AutoCAD-Farbnummer (ACI). 1–9 fest, 10–249 nach Farbton/Helligkeit, 250–255 Graustufen.
pub fn aci_rgb(aci: i32) -> [u8; 3] {
    const FIXED: [[u8; 3]; 10] = [[0, 0, 0], [255, 0, 0], [255, 255, 0], [0, 255, 0], [0, 255, 255], [0, 0, 255], [255, 0, 255], [0, 0, 0], [128, 128, 128], [192, 192, 192]];
    const GREYS: [u8; 6] = [51, 91, 132, 173, 214, 255];
    /// Helligkeit der zehn Stufen je Farbton
    const VALUE: [f64; 10] = [1.0, 1.0, 0.8, 0.8, 0.6, 0.6, 0.5, 0.5, 0.3, 0.3];
    /// Sättigung der ungeraden Stufen
    const PALE: f64 = 0.5;
    const FIRST_HUE: i32 = 10;
    const FIRST_GREY: i32 = 250;
    const HUE_STEP_DEG: f64 = 15.0;
    let a = aci.abs();
    if (0..FIRST_HUE).contains(&a) {
        return FIXED[a as usize];
    }
    if (FIRST_GREY..=255).contains(&a) {
        let g = GREYS[(a - FIRST_GREY) as usize];
        return [g, g, g];
    }
    if !(FIRST_HUE..FIRST_GREY).contains(&a) {
        return [0, 0, 0];
    }
    let hue = ((a - FIRST_HUE) / 10) as f64 * HUE_STEP_DEG;
    let k = ((a - FIRST_HUE) % 10) as usize;
    let v = VALUE[k];
    let s = if k % 2 == 1 { PALE } else { 1.0 };
    let c = v * s;
    let hp = hue / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [((r + m) * CH_MAX) as u8, ((g + m) * CH_MAX) as u8, ((b + m) * CH_MAX) as u8]
}

// ---------------------------------------------------------------- Gruppen

type Pairs = Vec<(i32, String)>;

/// Text der Datei: UTF-8, sonst Windows-1252/Latin-1 (ältere DXF mit $DWGCODEPAGE ANSI_1252)
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| cp1252(b)).collect(),
    }
}

/// Zeichen der Codepage 1252 (Bereich 0x80–0x9F abweichend von Latin-1)
fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&b) {
        HIGH[(b - 0x80) as usize]
    } else {
        b as char
    }
}

fn read_pairs(text: &str) -> Result<Pairs, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len() / 2);
    for (n, ch) in lines.chunks(2).enumerate() {
        if ch.len() < 2 {
            break;
        }
        let code = ch[0].trim().parse::<i32>().map_err(|_| format!("Keine gültige ASCII-DXF-Datei (Gruppencode in Zeile {}).", n * 2 + 1))?;
        out.push((code, ch[1].trim_end().to_string()));
    }
    Ok(out)
}

/// Ein Element mit seinen Gruppen (ohne die 0-Gruppe)
struct Raw {
    kind: String,
    g: Pairs,
}

impl Raw {
    fn s(&self, code: i32) -> Option<&str> {
        self.g.iter().find(|p| p.0 == code).map(|p| p.1.as_str())
    }
    fn f(&self, code: i32) -> Option<f64> {
        self.s(code).and_then(|v| v.trim().parse().ok())
    }
    fn fd(&self, code: i32, d: f64) -> f64 {
        self.f(code).unwrap_or(d)
    }
    fn i(&self, code: i32) -> i32 {
        self.s(code).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
    }
    fn xy(&self, cx: i32) -> [f64; 2] {
        [self.fd(cx, 0.0), self.fd(cx + 10, 0.0)]
    }
}

/// Gruppen in Elemente zerlegen (jedes beginnt mit Gruppe 0)
fn split_entities(p: &[(i32, String)]) -> Vec<Raw> {
    let mut out: Vec<Raw> = Vec::new();
    for (c, v) in p {
        if *c == 0 {
            out.push(Raw { kind: v.trim().to_string(), g: Vec::new() });
        } else if let Some(last) = out.last_mut() {
            last.g.push((*c, v.clone()));
        }
    }
    out
}

/// Abschnitt (HEADER, TABLES, BLOCKS, ENTITIES) als Gruppenfolge
fn section<'a>(p: &'a [(i32, String)], name: &str) -> &'a [(i32, String)] {
    let mut i = 0;
    while i + 1 < p.len() {
        if p[i].0 == 0 && p[i].1.trim() == "SECTION" && p[i + 1].0 == 2 && p[i + 1].1.trim() == name {
            let start = i + 2;
            let end = p[start..].iter().position(|q| q.0 == 0 && q.1.trim() == "ENDSEC").map_or(p.len(), |k| start + k);
            return &p[start..end];
        }
        i += 1;
    }
    &[]
}

// ---------------------------------------------------------------- Geometrie

/// Ebene Abbildung eines Blocks: Skalierung, Drehung, Verschiebung
#[derive(Clone, Copy, Debug)]
struct Xf {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Xf {
    const ID: Xf = Xf { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };
    fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        [self.a * p[0] + self.b * p[1] + self.tx, self.c * p[0] + self.d * p[1] + self.ty]
    }
    /// self ∘ o (erst o, dann self)
    fn then(&self, o: &Xf) -> Xf {
        Xf {
            a: self.a * o.a + self.b * o.c,
            b: self.a * o.b + self.b * o.d,
            c: self.c * o.a + self.d * o.c,
            d: self.c * o.b + self.d * o.d,
            tx: self.a * o.tx + self.b * o.ty + self.tx,
            ty: self.c * o.tx + self.d * o.ty + self.ty,
        }
    }
    /// gleichförmig (Kreise bleiben Kreise), ohne Spiegelung
    fn uniform(&self) -> Option<f64> {
        let sx = (self.a * self.a + self.c * self.c).sqrt();
        let sy = (self.b * self.b + self.d * self.d).sqrt();
        let det = self.a * self.d - self.b * self.c;
        ((sx - sy).abs() <= 1e-9 * sx.max(1.0) && det > 0.0).then_some(sx)
    }
    fn rot_deg(&self) -> f64 {
        self.c.atan2(self.a).to_degrees()
    }
    fn scale_y(&self) -> f64 {
        (self.b * self.b + self.d * self.d).sqrt()
    }
}

/// Bogen als Punktfolge (Mittelpunkt, Radius, Start- und Endwinkel in Grad, gegen den Uhrzeigersinn)
pub fn arc_points(c: [f64; 2], r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let mut sweep = a1 - a0;
    while sweep <= 0.0 {
        sweep += 360.0;
    }
    let n = ((sweep / ARC_STEP_DEG).ceil() as usize).max(2);
    (0..=n)
        .map(|k| {
            let a = (a0 + sweep * k as f64 / n as f64).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// Bogensegment zwischen zwei Punkten mit Ausbuchtung (bulge = tan(Winkel/4)); ohne Endpunkt
fn bulge_points(p: [f64; 2], q: [f64; 2], bulge: f64, out: &mut Vec<[f64; 2]>) {
    out.push(p);
    if bulge.abs() < EPS {
        return;
    }
    let ang = 4.0 * bulge.atan();
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let chord = (dx * dx + dy * dy).sqrt();
    if chord < EPS {
        return;
    }
    let r = chord / (2.0 * (ang / 2.0).sin());
    // Mittelpunkt: von der Sehnenmitte senkrecht
    let h = r * (ang / 2.0).cos();
    let (mx, my) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
    let c = [mx - h * dy / chord, my + h * dx / chord];
    let a0 = (p[1] - c[1]).atan2(p[0] - c[0]);
    let n = ((ang.abs().to_degrees() / ARC_STEP_DEG).ceil() as usize).max(2);
    for k in 1..n {
        let a = a0 + ang * k as f64 / n as f64;
        out.push([c[0] + r.abs() * a.cos(), c[1] + r.abs() * a.sin()]);
    }
}

/// Punktfolge mit Ausbuchtungen zu einem Linienzug
fn with_bulges(v: &[([f64; 2], f64)], closed: bool) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let n = v.len();
    for i in 0..n {
        let last = i + 1 == n;
        if last && !closed {
            out.push(v[i].0);
            break;
        }
        let q = v[(i + 1) % n].0;
        bulge_points(v[i].0, q, v[i].1, &mut out);
    }
    out
}

fn bbox_of(pts: &[[f64; 2]]) -> [f64; 4] {
    pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

fn geom_bbox(g: &Geom) -> [f64; 4] {
    match g {
        Geom::Poly { pts, .. } | Geom::Fill { pts, .. } => bbox_of(pts),
        Geom::Circle { c, r } | Geom::Arc { c, r, .. } => [c[0] - r, c[1] - r, c[0] + r, c[1] + r],
        Geom::Point(p) => [p[0], p[1], p[0], p[1]],
        Geom::Text { pos, h, text, .. } => {
            // grobe Ausdehnung für die Sichtbarkeitsprüfung
            let w = h * text.chars().count().max(1) as f64;
            [pos[0] - w, pos[1] - w, pos[0] + w, pos[1] + w]
        }
    }
}

/// Fläche dreieckig zerlegen (Koordinaten relativ zum ersten Punkt, wegen der Genauigkeit)
fn fill_of(pts: Vec<[f64; 2]>) -> Option<Geom> {
    let mut pts = pts;
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    if pts.len() < 3 {
        return None;
    }
    let o = pts[0];
    let rel: Vec<(f64, f64)> = pts.iter().map(|p| (p[0] - o[0], p[1] - o[1])).collect();
    let tris = triangulate(&rel);
    (!tris.is_empty()).then_some(Geom::Fill { pts, tris })
}

/// MTEXT-Formatierungen entfernen (\P Zeilenwechsel, {\f…;} Schriften, \~ geschütztes Leerzeichen)
fn mtext_plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(ch) = it.next() {
        match ch {
            '{' | '}' => {}
            '\\' => match it.next() {
                Some('P') | Some('X') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                Some('A' | 'C' | 'F' | 'f' | 'H' | 'Q' | 'T' | 'W' | 'p') => {
                    for c in it.by_ref() {
                        if c == ';' {
                            break;
                        }
                    }
                }
                Some('S') => {
                    for c in it.by_ref() {
                        if c == ';' {
                            break;
                        }
                        out.push(if c == '^' || c == '#' { '/' } else { c });
                    }
                }
                Some(_) | None => {}
            },
            _ => out.push(ch),
        }
    }
    out
}

/// Sonderzeichen der DXF-Texte (%%c Durchmesser, %%d Grad, %%p Plusminus, %%u/%%o Unter-/Überstrich)
fn text_plain(s: &str) -> String {
    s.replace("%%c", "Ø").replace("%%C", "Ø").replace("%%d", "°").replace("%%D", "°").replace("%%p", "±").replace("%%P", "±").replace("%%u", "").replace("%%U", "").replace("%%o", "").replace("%%O", "").replace("%%%", "%")
}

// ---------------------------------------------------------------- Einlesen

struct Builder<'a> {
    blocks: HashMap<String, (Rc<Vec<Raw>>, [f64; 2])>,
    layer_index: HashMap<String, usize>,
    d: &'a mut Drawing,
}

impl Builder<'_> {
    fn layer(&mut self, name: &str) -> usize {
        let name = if name.is_empty() { "0" } else { name };
        if let Some(&i) = self.layer_index.get(name) {
            return i;
        }
        let i = self.d.layers.len();
        self.d.layers.push(Layer { name: name.to_string(), aci: ACI_WHITE, rgb: aci_rgb(ACI_WHITE), off_in_file: false, count: 0 });
        self.layer_index.insert(name.to_string(), i);
        i
    }

    fn push(&mut self, layer: usize, aci: i32, rgb: [u8; 3], geom: Geom) {
        let bbox = geom_bbox(&geom);
        if bbox.iter().all(|v| v.is_finite()) {
            self.d.items.push(Item { layer, aci, rgb, geom, bbox });
        }
    }

    /// Kurve unter einer Abbildung ablegen: bei gleichförmiger Skalierung als Kreis/Bogen, sonst als Linienzug
    #[allow(clippy::too_many_arguments)]
    fn push_arc(&mut self, layer: usize, aci: i32, rgb: [u8; 3], xf: &Xf, c: [f64; 2], r: f64, angles: Option<(f64, f64)>) {
        if let Some(s) = xf.uniform() {
            let rot = xf.rot_deg();
            let geom = match angles {
                None => Geom::Circle { c: xf.apply(c), r: r * s },
                Some((a0, a1)) => Geom::Arc { c: xf.apply(c), r: r * s, a0: a0 + rot, a1: a1 + rot },
            };
            self.push(layer, aci, rgb, geom);
        } else {
            let (a0, a1) = angles.unwrap_or((0.0, 360.0));
            let pts: Vec<[f64; 2]> = arc_points(c, r, a0, a1).into_iter().map(|p| xf.apply(p)).collect();
            self.push(layer, aci, rgb, Geom::Poly { pts, closed: angles.is_none() });
        }
    }

    /// Elementfolge (Abschnitt ENTITIES oder Inhalt eines Blocks) übernehmen
    fn entities(&mut self, ents: &[Raw], xf: &Xf, parent: Option<(usize, i32, [u8; 3])>, depth: usize) {
        let mut i = 0;
        while i < ents.len() {
            let e = &ents[i];
            i += 1;
            // Layer und Farbe: Elemente auf Layer 0 im Block erben den Layer der Einfügung
            let lname = e.s(8).unwrap_or("0").trim().to_string();
            let layer = match parent {
                Some((pl, _, _)) if lname == "0" => pl,
                _ => self.layer(&lname),
            };
            let aci_raw = e.s(62).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(ACI_BYLAYER);
            let (aci, mut rgb) = match aci_raw {
                ACI_BYLAYER => (self.d.layers[layer].aci, self.d.layers[layer].rgb),
                ACI_BYBLOCK => parent.map_or((ACI_WHITE, aci_rgb(ACI_WHITE)), |p| (p.1, p.2)),
                a => (a.abs(), aci_rgb(a)),
            };
            if let Some(tc) = e.s(420).and_then(|v| v.trim().parse::<u32>().ok()) {
                rgb = [(tc >> 16) as u8, (tc >> 8) as u8, tc as u8];
            }
            match e.kind.as_str() {
                "LINE" => {
                    let pts = vec![xf.apply(e.xy(10)), xf.apply(e.xy(11))];
                    self.push(layer, aci, rgb, Geom::Poly { pts, closed: false });
                }
                "LWPOLYLINE" => {
                    let closed = e.i(70) & FLAG_CLOSED != 0;
                    let mut v: Vec<([f64; 2], f64)> = Vec::new();
                    let mut x = None;
                    for (c, val) in &e.g {
                        let num = val.trim().parse::<f64>().unwrap_or(0.0);
                        match c {
                            10 => x = Some(num),
                            20 => {
                                if let Some(xx) = x.take() {
                                    v.push(([xx, num], 0.0));
                                }
                            }
                            42 => {
                                if let Some(last) = v.last_mut() {
                                    last.1 = num;
                                }
                            }
                            _ => {}
                        }
                    }
                    if v.len() >= 2 {
                        let pts = with_bulges(&v, closed).into_iter().map(|p| xf.apply(p)).collect();
                        self.push(layer, aci, rgb, Geom::Poly { pts, closed });
                    }
                }
                "POLYLINE" => {
                    let flags = e.i(70);
                    let mut v: Vec<([f64; 2], f64)> = Vec::new();
                    while i < ents.len() && ents[i].kind == "VERTEX" {
                        let vx = &ents[i];
                        if vx.i(70) & VERTEX_FACE == 0 {
                            v.push((vx.xy(10), vx.fd(42, 0.0)));
                        }
                        i += 1;
                    }
                    if i < ents.len() && ents[i].kind == "SEQEND" {
                        i += 1;
                    }
                    if flags & FLAG_MESH != 0 {
                        *self.d.skipped.entry("POLYLINE (Netz)".into()).or_default() += 1;
                    } else if v.len() >= 2 {
                        let closed = flags & FLAG_CLOSED != 0;
                        let pts = with_bulges(&v, closed).into_iter().map(|p| xf.apply(p)).collect();
                        self.push(layer, aci, rgb, Geom::Poly { pts, closed });
                    }
                }
                "CIRCLE" => self.push_arc(layer, aci, rgb, xf, e.xy(10), e.fd(40, 0.0), None),
                "ARC" => self.push_arc(layer, aci, rgb, xf, e.xy(10), e.fd(40, 0.0), Some((e.fd(50, 0.0), e.fd(51, 360.0)))),
                "ELLIPSE" => {
                    let c = e.xy(10);
                    let m = e.xy(11);
                    let ratio = e.fd(40, 1.0);
                    let (t0, t1) = (e.fd(41, 0.0), e.fd(42, std::f64::consts::TAU));
                    let mut sweep = t1 - t0;
                    while sweep <= 0.0 {
                        sweep += std::f64::consts::TAU;
                    }
                    let n = ((sweep.to_degrees() / ARC_STEP_DEG).ceil() as usize).max(2);
                    let minor = [-m[1] * ratio, m[0] * ratio];
                    let pts = (0..=n)
                        .map(|k| {
                            let t = t0 + sweep * k as f64 / n as f64;
                            xf.apply([c[0] + m[0] * t.cos() + minor[0] * t.sin(), c[1] + m[1] * t.cos() + minor[1] * t.sin()])
                        })
                        .collect();
                    self.push(layer, aci, rgb, Geom::Poly { pts, closed: false });
                }
                "SPLINE" => {
                    // Stützpunkte (11/21), sonst Kontrollpunkte (10/20) als Linienzug
                    let take = |cx: i32| -> Vec<[f64; 2]> {
                        let mut out = Vec::new();
                        let mut x = None;
                        for (c, val) in &e.g {
                            let num = val.trim().parse::<f64>().unwrap_or(0.0);
                            if *c == cx {
                                x = Some(num);
                            } else if *c == cx + 10 {
                                if let Some(xx) = x.take() {
                                    out.push([xx, num]);
                                }
                            }
                        }
                        out
                    };
                    let fit = take(11);
                    let pts: Vec<[f64; 2]> = if fit.len() >= 2 { fit } else { take(10) };
                    if pts.len() >= 2 {
                        let closed = e.i(70) & FLAG_CLOSED != 0;
                        self.push(layer, aci, rgb, Geom::Poly { pts: pts.into_iter().map(|p| xf.apply(p)).collect(), closed });
                    }
                }
                "POINT" => self.push(layer, aci, rgb, Geom::Point(xf.apply(e.xy(10)))),
                "TEXT" | "ATTRIB" => {
                    if e.kind == "ATTRIB" && e.i(70) & ATTRIB_INVISIBLE != 0 {
                        continue;
                    }
                    let text = text_plain(e.s(1).unwrap_or(""));
                    if text.trim().is_empty() {
                        continue;
                    }
                    let (h72, v73) = (e.i(72), e.i(if e.kind == "ATTRIB" { 74 } else { 73 }));
                    let pos = if h72 != 0 || v73 != 0 { e.xy(11) } else { e.xy(10) };
                    let ax = match h72 {
                        1 | 4 => 0.5,
                        2 => 1.0,
                        _ => 0.0,
                    };
                    let ay = match (h72, v73) {
                        (4, _) => 0.5,
                        (_, 1) => 0.0,
                        (_, 2) => 0.5,
                        (_, 3) => 1.0,
                        _ => 0.0,
                    };
                    let geom = Geom::Text { pos: xf.apply(pos), h: e.fd(40, 1.0) * xf.scale_y(), rot: e.fd(50, 0.0) + xf.rot_deg(), ax, ay, text };
                    self.push(layer, aci, rgb, geom);
                }
                "MTEXT" => {
                    let mut raw = String::new();
                    for (c, v) in &e.g {
                        if *c == 3 {
                            raw += v;
                        }
                    }
                    raw += e.s(1).unwrap_or("");
                    let text = text_plain(&mtext_plain(&raw));
                    if text.trim().is_empty() {
                        continue;
                    }
                    let att = e.i(71).clamp(1, 9) - 1;
                    let ax = [0.0, 0.5, 1.0][(att % 3) as usize];
                    let ay = [1.0, 0.5, 0.0][(att / 3) as usize];
                    let rot = match (e.f(11), e.f(21)) {
                        (Some(dx), Some(dy)) => dy.atan2(dx).to_degrees(),
                        _ => e.fd(50, 0.0),
                    };
                    let geom = Geom::Text { pos: xf.apply(e.xy(10)), h: e.fd(40, 1.0) * xf.scale_y(), rot: rot + xf.rot_deg(), ax, ay, text };
                    self.push(layer, aci, rgb, geom);
                }
                "SOLID" | "TRACE" => {
                    // Eckenfolge 1, 2, 4, 3
                    let p = [e.xy(10), e.xy(11), e.xy(13), e.xy(12)];
                    let mut pts: Vec<[f64; 2]> = p.iter().map(|q| xf.apply(*q)).collect();
                    pts.dedup();
                    if let Some(g) = fill_of(pts) {
                        self.push(layer, aci, rgb, g);
                    }
                }
                "3DFACE" => {
                    let mut pts: Vec<[f64; 2]> = [e.xy(10), e.xy(11), e.xy(12), e.xy(13)].iter().map(|q| xf.apply(*q)).collect();
                    pts.dedup();
                    if pts.len() >= 2 {
                        self.push(layer, aci, rgb, Geom::Poly { pts, closed: true });
                    }
                }
                "HATCH" => {
                    let solid = e.i(70) == 1;
                    for (outer, pts) in hatch_loops(e) {
                        let pts: Vec<[f64; 2]> = pts.into_iter().map(|p| xf.apply(p)).collect();
                        if pts.len() < 3 {
                            continue;
                        }
                        let fill = if solid && outer { fill_of(pts.clone()) } else { None };
                        match fill {
                            Some(g) => self.push(layer, aci, rgb, g),
                            None => self.push(layer, aci, rgb, Geom::Poly { pts, closed: true }),
                        }
                    }
                }
                "INSERT" => {
                    let name = e.s(2).unwrap_or("").trim().to_string();
                    let ins = e.xy(10);
                    let (sx, sy) = (e.fd(41, 1.0), e.fd(42, 1.0));
                    let rot = e.fd(50, 0.0).to_radians();
                    let (cols, rows) = (e.i(70).max(1), e.i(71).max(1));
                    let (dcol, drow) = (e.fd(44, 0.0), e.fd(45, 0.0));
                    // Attribute folgen der Einfügung
                    let attribs_start = i;
                    while i < ents.len() && ents[i].kind == "ATTRIB" {
                        i += 1;
                    }
                    let attribs = &ents[attribs_start..i];
                    if i < ents.len() && ents[i].kind == "SEQEND" && e.i(66) == 1 {
                        i += 1;
                    }
                    let block = self.blocks.get(&name).map(|(b, base)| (Rc::clone(b), *base));
                    if depth < MAX_BLOCK_DEPTH {
                        if let Some((block, base)) = block {
                            // Welt = Einfügepunkt + R·(S·(p − Basispunkt) + Versatz der Reihe/Spalte)
                            let (cs, sn) = (rot.cos(), rot.sin());
                            let lin = Xf { a: cs * sx, b: -sn * sy, c: sn * sx, d: cs * sy, tx: 0.0, ty: 0.0 };
                            let lb = lin.apply(base);
                            for r in 0..rows {
                                for c in 0..cols {
                                    let off = [c as f64 * dcol, r as f64 * drow];
                                    let ro = [cs * off[0] - sn * off[1], sn * off[0] + cs * off[1]];
                                    let l = Xf { tx: ins[0] + ro[0] - lb[0], ty: ins[1] + ro[1] - lb[1], ..lin };
                                    let full = xf.then(&l);
                                    self.entities(&block, &full, Some((layer, aci, rgb)), depth + 1);
                                }
                            }
                        } else if !name.is_empty() {
                            *self.d.skipped.entry(format!("Block {} fehlt", name)).or_default() += 1;
                        }
                    }
                    // Attribute stehen bereits in Weltkoordinaten der Einfügung
                    self.entities(attribs, xf, parent, depth);
                }
                "VERTEX" | "SEQEND" | "ENDBLK" | "BLOCK" | "ATTDEF" | "VIEWPORT" => {}
                other => *self.d.skipped.entry(other.to_string()).or_default() += 1,
            }
        }
    }
}

/// Umrandungen einer Schraffur: (äußere Umrandung?, Punktfolge)
fn hatch_loops(e: &Raw) -> Vec<(bool, Vec<[f64; 2]>)> {
    let g = &e.g;
    let num = |k: usize| g.get(k).and_then(|p| p.1.trim().parse::<f64>().ok()).unwrap_or(0.0);
    let int = |k: usize| num(k) as i32;
    let Some(start) = g.iter().position(|p| p.0 == 91) else { return Vec::new() };
    let loops = int(start);
    let mut k = start + 1;
    let mut out = Vec::new();
    // nächste Gruppe mit Code `code` ab `k` (innerhalb der Umrandungsdaten)
    let find = |k: usize, code: i32| -> Option<usize> { (k..g.len()).find(|&j| g[j].0 == code) };
    for _ in 0..loops {
        let Some(k92) = find(k, 92) else { break };
        let flags = int(k92);
        k = k92 + 1;
        let mut pts: Vec<[f64; 2]> = Vec::new();
        if flags & HATCH_PATH_POLYLINE != 0 {
            let Some(k93) = find(k, 93) else { break };
            let has_bulge = find(k, 72).is_some_and(|j| j < k93 && int(j) != 0);
            let n = int(k93).max(0) as usize;
            k = k93 + 1;
            let mut v: Vec<([f64; 2], f64)> = Vec::new();
            while v.len() < n && k < g.len() {
                if g[k].0 == 10 {
                    let p = [num(k), num(k + 1)];
                    k += 2;
                    let b = if has_bulge && g.get(k).is_some_and(|q| q.0 == 42) {
                        k += 1;
                        num(k - 1)
                    } else {
                        0.0
                    };
                    v.push((p, b));
                } else {
                    k += 1;
                }
            }
            // Schraffurumrandungen sind immer geschlossen
            pts = with_bulges(&v, true);
        } else {
            let Some(k93) = find(k, 93) else { break };
            let n = int(k93).max(0) as usize;
            k = k93 + 1;
            for _ in 0..n {
                let Some(k72) = find(k, 72) else { break };
                let kind = int(k72);
                k = k72 + 1;
                let val = |code: i32, k: usize| find(k, code).map(num).unwrap_or(0.0);
                match kind {
                    1 => {
                        let p = [val(10, k), val(20, k)];
                        let q = [val(11, k), val(21, k)];
                        pts.push(p);
                        pts.push(q);
                        k = find(k, 21).map_or(k, |j| j + 1);
                    }
                    2 => {
                        let c = [val(10, k), val(20, k)];
                        let r = val(40, k);
                        let (a0, a1) = (val(50, k), val(51, k));
                        let ccw = find(k, 73).map(int).unwrap_or(1) != 0;
                        // im Uhrzeigersinn: die Winkel beschreiben den gespiegelten Bogen, Richtung umkehren
                        let mut arc = if ccw { arc_points(c, r, a0, a1) } else { arc_points(c, r, 360.0 - a1, 360.0 - a0).into_iter().rev().collect() };
                        pts.append(&mut arc);
                        k = find(k, 73).map_or(k, |j| j + 1);
                    }
                    3 => {
                        let c = [val(10, k), val(20, k)];
                        let m = [val(11, k), val(21, k)];
                        let ratio = val(40, k);
                        let (t0, t1) = (val(50, k).to_radians(), val(51, k).to_radians());
                        let mut sweep = t1 - t0;
                        while sweep <= 0.0 {
                            sweep += std::f64::consts::TAU;
                        }
                        let n = ((sweep.to_degrees() / ARC_STEP_DEG).ceil() as usize).max(2);
                        let minor = [-m[1] * ratio, m[0] * ratio];
                        for s in 0..=n {
                            let t = t0 + sweep * s as f64 / n as f64;
                            pts.push([c[0] + m[0] * t.cos() + minor[0] * t.sin(), c[1] + m[1] * t.cos() + minor[1] * t.sin()]);
                        }
                        k = find(k, 73).map_or(k, |j| j + 1);
                    }
                    _ => {
                        // Spline-Kante: Kontrollpunkte übernehmen
                        let nk = find(k, 96).map(int).unwrap_or(0).max(0) as usize;
                        let mut j = k;
                        let mut got = 0;
                        while got < nk && j < g.len() {
                            if g[j].0 == 10 {
                                pts.push([num(j), num(j + 1)]);
                                got += 1;
                            }
                            j += 1;
                        }
                        k = j;
                    }
                }
            }
            pts.dedup();
        }
        // Verweise auf Quellumrandungen überspringen
        if let Some(k97) = find(k, 97) {
            k = k97 + 1 + int(k97).max(0) as usize;
        }
        out.push((flags & HATCH_PATH_EXTERNAL != 0 || loops == 1, pts));
    }
    out
}

/// DXF-Datei lesen
pub fn read(path: &Path) -> Result<Drawing, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    parse(&bytes)
}

pub fn parse(bytes: &[u8]) -> Result<Drawing, String> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err("Binäre DXF-Dateien werden nicht unterstützt – bitte als ASCII-DXF speichern.".into());
    }
    let pairs = read_pairs(&decode(bytes))?;
    let mut d = Drawing::default();
    let mut b = Builder { blocks: HashMap::new(), layer_index: HashMap::new(), d: &mut d };
    // Layertabelle
    for e in split_entities(section(&pairs, "TABLES")) {
        if e.kind == "LAYER" {
            if let Some(name) = e.s(2) {
                let i = b.layer(name.trim());
                let aci = e.s(62).and_then(|v| v.trim().parse::<i32>().ok()).unwrap_or(ACI_WHITE);
                let l = &mut b.d.layers[i];
                l.aci = aci.abs();
                l.rgb = aci_rgb(aci);
                l.off_in_file = aci < 0;
                if let Some(tc) = e.s(420).and_then(|v| v.trim().parse::<u32>().ok()) {
                    l.rgb = [(tc >> 16) as u8, (tc >> 8) as u8, tc as u8];
                }
            }
        }
    }
    // Blöcke
    let mut cur: Option<(String, [f64; 2], Vec<Raw>)> = None;
    for e in split_entities(section(&pairs, "BLOCKS")) {
        match e.kind.as_str() {
            "BLOCK" => cur = Some((e.s(2).unwrap_or("").trim().to_string(), e.xy(10), Vec::new())),
            "ENDBLK" => {
                if let Some((n, base, ents)) = cur.take() {
                    b.blocks.insert(n, (Rc::new(ents), base));
                }
            }
            _ => {
                if let Some(c) = &mut cur {
                    c.2.push(e);
                }
            }
        }
    }
    let ents = split_entities(section(&pairs, "ENTITIES"));
    if ents.is_empty() {
        return Err("Die Datei enthält keinen ENTITIES-Abschnitt.".into());
    }
    b.entities(&ents, &Xf::ID, None, 0);
    finish(&mut d);
    if d.items.is_empty() {
        return Err("Die DXF-Datei enthält keine lesbaren Elemente.".into());
    }
    Ok(d)
}

/// Anzahlen je Layer und Gesamtausdehnung neu bestimmen
fn finish(d: &mut Drawing) {
    for l in &mut d.layers {
        l.count = 0;
    }
    let mut b: Option<[f64; 4]> = None;
    for it in &d.items {
        d.layers[it.layer].count += 1;
        // Texte nur mit ihrem Einfügepunkt (die grobe Textausdehnung würde den Umfang aufblähen)
        let r = match &it.geom {
            Geom::Text { pos, .. } => [pos[0], pos[1], pos[0], pos[1]],
            _ => it.bbox,
        };
        b = Some(match b {
            None => r,
            Some(a) => [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])],
        });
    }
    d.bounds = b;
}

// ---------------------------------------------------------------- Zuschneiden

fn inside(p: [f64; 2], w: [f64; 4]) -> bool {
    p[0] >= w[0] && p[0] <= w[2] && p[1] >= w[1] && p[1] <= w[3]
}

/// Strecke am Rechteck abschneiden (Liang-Barsky); `None`, wenn sie ganz außerhalb liegt
fn clip_segment(a: [f64; 2], b: [f64; 2], w: [f64; 4]) -> Option<([f64; 2], [f64; 2])> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a[0] - w[0]), (dx, w[2] - a[0]), (-dy, a[1] - w[1]), (dy, w[3] - a[1])] {
        if p.abs() < EPS {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                return None;
            }
        }
    }
    Some(([a[0] + t0 * dx, a[1] + t0 * dy], [a[0] + t1 * dx, a[1] + t1 * dy]))
}

/// Linienzug am Rechteck abschneiden: zusammenhängende Teile innerhalb
fn clip_polyline(pts: &[[f64; 2]], closed: bool, w: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let mut seq: Vec<[f64; 2]> = pts.to_vec();
    if closed && seq.first() != seq.last() {
        seq.push(seq[0]);
    }
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    for s in seq.windows(2) {
        match clip_segment(s[0], s[1], w) {
            Some((p, q)) => {
                if cur.last() != Some(&p) {
                    if cur.len() >= 2 {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                    cur.push(p);
                }
                cur.push(q);
            }
            None => {
                if cur.len() >= 2 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 {
        out.push(cur);
    }
    // ein geschlossener Zug ganz innen bleibt ein Teil; Anfang und Ende zusammenfügen, wenn sie sich treffen
    if closed && out.len() > 1 && out[0].first() == out.last().and_then(|l| l.last()) {
        let first = out.remove(0);
        out.last_mut().unwrap().extend(first.into_iter().skip(1));
    }
    out
}

/// Fläche am Rechteck abschneiden (Sutherland-Hodgman)
fn clip_polygon(pts: &[[f64; 2]], w: [f64; 4]) -> Vec<[f64; 2]> {
    let mut poly = pts.to_vec();
    // Kante: (Achse, Grenze, innen ist größer?)
    for (axis, lim, keep_greater) in [(0usize, w[0], true), (0, w[2], false), (1, w[1], true), (1, w[3], false)] {
        if poly.is_empty() {
            break;
        }
        let ins = |p: &[f64; 2]| if keep_greater { p[axis] >= lim } else { p[axis] <= lim };
        let mut out = Vec::new();
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            let (ia, ib) = (ins(&a), ins(&b));
            if ia {
                out.push(a);
            }
            if ia != ib {
                let t = (lim - a[axis]) / (b[axis] - a[axis]);
                out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            }
        }
        poly = out;
    }
    poly
}

/// Zeichnung auf das Rechteck [x0, y0, x1, y1] zuschneiden. Kreise und Bögen, die das Rechteck
/// schneiden, werden zu Linienzügen; Punkte und Texte bleiben, wenn ihr Einfügepunkt innen liegt.
pub fn clip(d: &Drawing, w: [f64; 4]) -> Drawing {
    let mut out = Drawing { layers: d.layers.clone(), items: Vec::new(), bounds: None, skipped: d.skipped.clone() };
    let disjoint = |b: [f64; 4]| b[2] < w[0] || b[0] > w[2] || b[3] < w[1] || b[1] > w[3];
    let contained = |b: [f64; 4]| b[0] >= w[0] && b[2] <= w[2] && b[1] >= w[1] && b[3] <= w[3];
    for it in &d.items {
        let mut add = |g: Geom| {
            let bbox = geom_bbox(&g);
            out.items.push(Item { layer: it.layer, aci: it.aci, rgb: it.rgb, geom: g, bbox });
        };
        match &it.geom {
            Geom::Point(p) | Geom::Text { pos: p, .. } => {
                if inside(*p, w) {
                    add(it.geom.clone());
                }
            }
            _ if disjoint(it.bbox) => {}
            _ if contained(it.bbox) => add(it.geom.clone()),
            Geom::Poly { pts, closed } => {
                for part in clip_polyline(pts, *closed, w) {
                    add(Geom::Poly { pts: part, closed: false });
                }
            }
            Geom::Fill { pts, .. } => {
                if let Some(g) = fill_of(clip_polygon(pts, w)) {
                    add(g);
                }
            }
            Geom::Circle { c, r } => {
                for part in clip_polyline(&arc_points(*c, *r, 0.0, 360.0), true, w) {
                    add(Geom::Poly { pts: part, closed: false });
                }
            }
            Geom::Arc { c, r, a0, a1 } => {
                for part in clip_polyline(&arc_points(*c, *r, *a0, *a1), false, w) {
                    add(Geom::Poly { pts: part, closed: false });
                }
            }
        }
    }
    finish(&mut out);
    out
}

// ---------------------------------------------------------------- Speichern

/// Zeichen, die in DXF-Layernamen nicht erlaubt sind
const BAD_LAYER_CHARS: &[char] = &['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', '=', '`', ','];

/// Layername für die Ausgabe, wahlweise mit Vorsatz (z. B. Dateiname), ohne unzulässige Zeichen
fn out_layer_name(prefix: Option<&str>, name: &str) -> String {
    let n = match prefix {
        Some(p) => format!("{}-{}", p, name),
        None => name.to_string(),
    };
    n.chars().map(|c| if BAD_LAYER_CHARS.contains(&c) { '_' } else { c }).collect()
}

/// Ausgabe-Layer (Name, ACI) der gewählten und belegten Layer
pub fn layer_table(d: &Drawing, visible: &[bool], prefix: Option<&str>) -> Vec<(String, i32)> {
    (0..d.layers.len())
        .filter(|&i| visible.get(i).copied().unwrap_or(true) && d.layers[i].count > 0)
        .map(|i| (out_layer_name(prefix, &d.layers[i].name), d.layers[i].aci))
        .collect()
}

/// Elemente der gewählten Layer in einen DXF-Schreiber übernehmen. Mit `fills` werden gefüllte
/// Flächen als SOLID-Dreiecke in ihrer Farbe geschrieben, sonst nur ihr Umriss als geschlossene Polylinie.
pub fn write_into(w: &mut DxfWriter, d: &Drawing, visible: &[bool], fills: bool, prefix: Option<&str>) -> usize {
    let mut n = 0;
    for it in &d.items {
        if !visible.get(it.layer).copied().unwrap_or(true) {
            continue;
        }
        let ln = out_layer_name(prefix, &d.layers[it.layer].name);
        let (aci, rgb) = (it.aci, it.rgb);
        match &it.geom {
            Geom::Poly { pts, closed } => {
                let p3: Vec<[f64; 3]> = pts.iter().map(|p| [p[0], p[1], 0.0]).collect();
                w.polyline_c(&ln, aci, rgb, &p3, *closed);
            }
            Geom::Fill { pts, tris } => {
                if fills {
                    for t in tris {
                        w.solid_c(&ln, aci, rgb, pts[t[0]], pts[t[1]], pts[t[2]]);
                    }
                } else {
                    let p3: Vec<[f64; 3]> = pts.iter().map(|p| [p[0], p[1], 0.0]).collect();
                    w.polyline_c(&ln, aci, rgb, &p3, true);
                }
            }
            Geom::Circle { c, r } => w.circle_c(&ln, aci, rgb, *c, *r),
            Geom::Arc { c, r, a0, a1 } => w.arc_c(&ln, aci, rgb, *c, *r, *a0, *a1),
            Geom::Point(p) => w.point(&ln, aci, [p[0], p[1], 0.0]),
            Geom::Text { pos, h, rot, ax, ay, text } => {
                for (k, line) in text.lines().enumerate() {
                    // weitere Zeilen eines MTEXT unter die erste (Zeilenabstand 1,5 × Höhe)
                    let (s, c) = rot.to_radians().sin_cos();
                    let dy = k as f64 * h * 1.5;
                    let p = [pos[0] + s * dy, pos[1] - c * dy];
                    w.text_c(&ln, aci, rgb, p, *h, *rot, *ax, *ay, line);
                }
            }
        }
        n += 1;
    }
    n
}

/// Zeichnung als DXF (R12, ASCII) schreiben; `visible[i]` wählt die Layer. Kreise, Bögen und Texte
/// bleiben erhalten; ausgefüllte Flächen werden mit `fills` zu farbigen SOLID-Dreiecken, sonst zum Umriss.
pub fn write(d: &Drawing, visible: &[bool], fills: bool, path: &Path) -> std::io::Result<usize> {
    let mut w = DxfWriter::with_layers(&layer_table(d, visible, None));
    let n = write_into(&mut w, d, visible, fills, None);
    crate::files::write_text(path, &w.finish())?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dxf(tables: &str, blocks: &str, entities: &str) -> Vec<u8> {
        format!("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n{}0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", tables, blocks, entities).into_bytes()
    }

    #[test]
    fn aci_colours() {
        assert_eq!(aci_rgb(1), [255, 0, 0]);
        assert_eq!(aci_rgb(10), [255, 0, 0]);
        assert_eq!(aci_rgb(30), [255, 127, 0]);
        assert_eq!(aci_rgb(252), [132, 132, 132]);
        assert_eq!(aci_rgb(-3), [0, 255, 0]);
    }

    #[test]
    fn layers_colours_and_entities_are_read() {
        let d = parse(&dxf(
            "0\nLAYER\n2\nGrenze\n70\n0\n62\n1\n0\nLAYER\n2\nAus\n70\n0\n62\n-5\n",
            "",
            "0\nLINE\n8\nGrenze\n10\n0\n20\n0\n11\n10\n21\n0\n0\nLWPOLYLINE\n8\nAus\n62\n3\n90\n3\n70\n1\n10\n0\n20\n0\n10\n5\n20\n0\n42\n1\n10\n5\n20\n5\n0\nTEXT\n8\nNr\n10\n1\n20\n2\n40\n2.5\n1\n533/3\n72\n1\n11\n3\n21\n4\n73\n2\n0\nHATCH\n8\nGrenze\n",
        ))
        .unwrap();
        let names: Vec<&str> = d.layers.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Grenze", "Aus", "Nr"]);
        assert!(d.layers[1].off_in_file);
        assert_eq!(d.items[0].rgb, [255, 0, 0]);
        // Bogensegment mit Ausbuchtung 1 (Halbkreis) zwischen (5,0) und (5,5)
        match &d.items[1].geom {
            Geom::Poly { pts, closed } => {
                assert!(*closed);
                assert!(pts.len() > 10);
                assert!(pts.iter().any(|p| p[0] > 7.4), "Halbkreis nach rechts");
            }
            g => panic!("{:?}", g),
        }
        assert_eq!(d.items[1].rgb, [0, 255, 0]);
        match &d.items[2].geom {
            Geom::Text { pos, ax, ay, text, .. } => {
                assert_eq!((pos[0], pos[1], *ax, *ay, text.as_str()), (3.0, 4.0, 0.5, 0.5, "533/3"));
            }
            g => panic!("{:?}", g),
        }
        assert_eq!(d.skipped.get("HATCH"), None);
    }

    #[test]
    fn blocks_are_resolved_with_scale_rotation_and_layer_zero() {
        let blocks = "0\nBLOCK\n2\nSym\n10\n1\n20\n0\n0\nCIRCLE\n8\n0\n62\n0\n10\n1\n20\n0\n40\n0.5\n0\nLINE\n8\nFest\n10\n1\n20\n0\n11\n2\n21\n0\n0\nENDBLK\n";
        let ents = "0\nINSERT\n8\nPunkte\n62\n5\n2\nSym\n10\n100\n20\n200\n41\n2\n42\n2\n50\n90\n";
        let d = parse(&dxf("", blocks, ents)).unwrap();
        assert_eq!(d.items.len(), 2);
        match &d.items[0].geom {
            Geom::Circle { c, r } => {
                assert!((c[0] - 100.0).abs() < 1e-9 && (c[1] - 200.0).abs() < 1e-9 && (*r - 1.0).abs() < 1e-9);
            }
            g => panic!("{:?}", g),
        }
        assert_eq!(d.layers[d.items[0].layer].name, "Punkte");
        assert_eq!(d.items[0].rgb, aci_rgb(5), "VonBlock");
        assert_eq!(d.layers[d.items[1].layer].name, "Fest");
        match &d.items[1].geom {
            // (1,0)…(2,0) relativ zum Basispunkt (1,0), × 2, um 90° gedreht: (100,200)…(100,202)
            Geom::Poly { pts, .. } => {
                assert!((pts[1][0] - 100.0).abs() < 1e-9 && (pts[1][1] - 202.0).abs() < 1e-9, "{:?}", pts);
            }
            g => panic!("{:?}", g),
        }
    }

    #[test]
    fn solid_hatch_is_filled_and_clipped() {
        let ents = "0\nHATCH\n8\nHaus\n62\n252\n10\n0\n20\n0\n2\nSOLID\n70\n1\n71\n0\n91\n1\n92\n2\n72\n0\n73\n1\n93\n4\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n97\n0\n75\n0\n76\n1\n98\n1\n10\n5\n20\n5\n";
        let d = parse(&dxf("", "", ents)).unwrap();
        assert_eq!(d.items.len(), 1);
        let Geom::Fill { pts, tris } = &d.items[0].geom else { panic!() };
        assert_eq!((pts.len(), tris.len()), (4, 2));
        let c = clip(&d, [5.0, -1.0, 20.0, 20.0]);
        let Geom::Fill { pts, .. } = &c.items[0].geom else { panic!() };
        let area: f64 = (0..pts.len()).map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            a[0] * b[1] - b[0] * a[1]
        }).sum::<f64>().abs() / 2.0;
        assert!((area - 50.0).abs() < 1e-9);
    }

    #[test]
    fn clipping_cuts_lines_and_keeps_points_inside() {
        let ents = "0\nLINE\n8\nA\n10\n-5\n20\n5\n11\n15\n21\n5\n0\nLINE\n8\nA\n10\n20\n20\n20\n11\n30\n21\n30\n0\nPOINT\n8\nP\n10\n1\n20\n1\n0\nPOINT\n8\nP\n10\n11\n20\n1\n0\nCIRCLE\n8\nK\n10\n10\n20\n5\n40\n2\n0\nCIRCLE\n8\nK\n10\n5\n20\n5\n40\n1\n";
        let d = parse(&dxf("", "", ents)).unwrap();
        let c = clip(&d, [0.0, 0.0, 10.0, 10.0]);
        let polys: Vec<&Geom> = c.items.iter().map(|i| &i.geom).collect();
        assert_eq!(polys[0], &Geom::Poly { pts: vec![[0.0, 5.0], [10.0, 5.0]], closed: false });
        assert_eq!(c.items.iter().filter(|i| matches!(i.geom, Geom::Point(_))).count(), 1);
        // Kreis am Rand: Halbkreis als Linienzug; Kreis ganz innen bleibt Kreis
        assert!(c.items.iter().any(|i| matches!(i.geom, Geom::Circle { .. })));
        let half = c.items.iter().find(|i| c.layers[i.layer].name == "K" && matches!(i.geom, Geom::Poly { .. })).unwrap();
        assert!(half.bbox[2] <= 10.0 + 1e-9 && half.bbox[0] >= 8.0 - 1e-9);
        assert_eq!(c.layers.iter().find(|l| l.name == "A").unwrap().count, 1);
    }

    #[test]
    fn fills_are_written_as_coloured_solids_or_as_outline() {
        let ents = "0\nHATCH\n8\nHaus\n62\n252\n2\nSOLID\n70\n1\n91\n1\n92\n2\n72\n0\n73\n1\n93\n4\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n97\n0\n";
        let d = parse(&dxf("", "", ents)).unwrap();
        let mut w = DxfWriter::with_layers(&layer_table(&d, &[true], Some("Plan")));
        write_into(&mut w, &d, &[true], true, Some("Plan"));
        let with = w.finish();
        assert_eq!(with.matches("SOLID").count(), 2);
        assert!(with.contains("Plan-Haus"));
        assert!(with.contains("62\n252\n"));
        let mut w = DxfWriter::with_layers(&layer_table(&d, &[true], None));
        write_into(&mut w, &d, &[true], false, None);
        let without = w.finish();
        assert_eq!(without.matches("SOLID").count(), 0);
        assert_eq!(without.matches("POLYLINE").count(), 1);
        // die farbigen Flächen kommen beim Wiedereinlesen als Flächen zurück
        let back = parse(with.as_bytes()).unwrap();
        assert!(back.items.iter().all(|i| matches!(i.geom, Geom::Fill { .. }) && i.rgb == aci_rgb(252)));
    }

    #[test]
    fn written_dxf_reads_back() {
        let ents = "0\nLINE\n8\nA\n62\n1\n10\n0\n20\n0\n11\n10\n21\n0\n0\nARC\n8\nB\n10\n0\n20\n0\n40\n3\n50\n0\n51\n90\n0\nTEXT\n8\nB\n10\n1\n20\n1\n40\n2\n1\nÄnderung\n";
        let d = parse(&dxf("", "", ents)).unwrap();
        let dir = std::env::temp_dir().join(format!("dgmnt_dxflayer_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("t.dxf");
        assert_eq!(write(&d, &[true, true], true, &p).unwrap(), 3);
        let back = read(&p).unwrap();
        assert_eq!(back.items.len(), 3);
        assert!(matches!(back.items[1].geom, Geom::Arc { .. }));
        assert!(matches!(&back.items[2].geom, Geom::Text { text, .. } if text == "Änderung"));
        // nur Layer A
        assert_eq!(write(&d, &[true, false], true, &p).unwrap(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
