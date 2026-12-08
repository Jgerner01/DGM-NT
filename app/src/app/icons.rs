//! Symbolbibliothek: liest die SVG-Symbole des Katalogs (24er Raster, Linienstil, `assets/icons.svg`)
//! und zeichnet sie mit egui. Linien haben runde Enden; scharfe Ecken werden einzeln gezeichnet, damit
//! keine langen Eckspitzen entstehen. Ein Symbol wird über seinen Namen (ohne „i-“) angesprochen.
//! Hardware: keine. Autor: Johann Gerner

use std::collections::HashMap;
use std::sync::OnceLock;

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

const SOURCE: &str = include_str!("../../assets/icons.svg");

enum Prim {
    /// Linienzug (in Symbolkoordinaten), Strichbreite, Strichmuster
    Poly { pts: Vec<[f32; 2]>, closed: bool, w: f32, dash: Option<(f32, f32)> },
    Dot { c: [f32; 2], r: f32, fill: bool, w: f32 },
    Rect { x: f32, y: f32, w: f32, h: f32, r: f32, sw: f32 },
    Text { x: f32, y: f32, size: f32, text: String },
}

struct Icon {
    prims: Vec<Prim>,
}

static LIB: OnceLock<HashMap<String, Icon>> = OnceLock::new();

fn lib() -> &'static HashMap<String, Icon> {
    LIB.get_or_init(parse_all)
}

// ------------------------------------------------------------------ Einlesen

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let pat = format!(" {}=\"", name);
    let i = tag.find(&pat)? + pat.len();
    let j = tag[i..].find('"')? + i;
    Some(&tag[i..j])
}

fn num(tag: &str, name: &str) -> f32 {
    attr(tag, name).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0)
}

fn parse_all() -> HashMap<String, Icon> {
    let mut map = HashMap::new();
    let mut rest = SOURCE;
    while let Some(i) = rest.find("<symbol id=\"i-") {
        let after = &rest[i + 14..];
        let Some(q) = after.find('"') else { break };
        let name = after[..q].to_string();
        let Some(end) = after.find("</symbol>") else { break };
        let body = &after[q..end];
        map.insert(name, Icon { prims: parse_body(body) });
        rest = &after[end + 9..];
    }
    map
}

fn parse_body(body: &str) -> Vec<Prim> {
    let mut out = Vec::new();
    let mut stroke_w = 1.75f32;
    let mut fill_all = false;
    let mut p = 0;
    while let Some(lt) = body[p..].find('<') {
        let s = p + lt;
        let Some(gt) = body[s..].find('>') else { break };
        let tag = &body[s..s + gt + 1];
        p = s + gt + 1;
        if tag.starts_with("</") || tag.starts_with("<!--") {
            continue;
        }
        let name_end = tag[1..].find(|c: char| c.is_whitespace() || c == '/' || c == '>').map_or(tag.len(), |k| k + 1);
        let name = &tag[1..name_end];
        match name {
            "g" => {
                if let Some(w) = attr(tag, "stroke-width").and_then(|v| v.parse::<f32>().ok()) {
                    stroke_w = w;
                }
                fill_all = attr(tag, "fill") == Some("currentColor");
            }
            "path" => {
                if attr(tag, "opacity") == Some("0") {
                    continue;
                }
                let dash = attr(tag, "stroke-dasharray").and_then(|v| {
                    let n: Vec<f32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    (n.len() >= 2).then(|| (n[0], n[1]))
                });
                if let Some(d) = attr(tag, "d") {
                    for (pts, closed) in path_polys(d) {
                        if pts.len() >= 2 {
                            out.push(Prim::Poly { pts, closed, w: stroke_w, dash });
                        }
                    }
                }
            }
            "circle" => {
                let filled = fill_all || attr(tag, "fill") == Some("currentColor");
                out.push(Prim::Dot { c: [num(tag, "cx"), num(tag, "cy")], r: num(tag, "r"), fill: filled, w: stroke_w });
            }
            "rect" => out.push(Prim::Rect { x: num(tag, "x"), y: num(tag, "y"), w: num(tag, "width"), h: num(tag, "height"), r: num(tag, "rx"), sw: stroke_w }),
            "text" => {
                if let Some(e) = body[p..].find("</text>") {
                    out.push(Prim::Text { x: num(tag, "x"), y: num(tag, "y"), size: num(tag, "font-size"), text: body[p..p + e].trim().to_string() });
                    p += e + 7;
                }
            }
            _ => {}
        }
    }
    out
}

/// SVG-Pfaddaten in Linienzüge umwandeln (Kurven und Bögen werden in Strecken zerlegt).
fn path_polys(d: &str) -> Vec<(Vec<[f32; 2]>, bool)> {
    let b = d.as_bytes();
    let mut i = 0;
    let mut out: Vec<(Vec<[f32; 2]>, bool)> = Vec::new();
    let (mut cur, mut start) = ([0.0f32; 2], [0.0f32; 2]);
    let mut last_ctrl: Option<[f32; 2]> = None;
    let mut cmd = b'M';
    let mut pts: Vec<[f32; 2]> = Vec::new();
    let skip = |i: &mut usize| {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',' || b[*i] == b'\n' || b[*i] == b'\t' || b[*i] == b'\r') {
            *i += 1;
        }
    };
    let number = |i: &mut usize| -> Option<f32> {
        skip(i);
        let s = *i;
        if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
            *i += 1;
        }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
            if b[*i] == b'.' {
                dot = true;
            }
            *i += 1;
        }
        if *i == s {
            return None;
        }
        d[s..*i].parse::<f32>().ok()
    };
    let flush = |pts: &mut Vec<[f32; 2]>, closed: bool, out: &mut Vec<(Vec<[f32; 2]>, bool)>| {
        if pts.len() >= 2 {
            out.push((std::mem::take(pts), closed));
        } else {
            pts.clear();
        }
    };
    loop {
        skip(&mut i);
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd == b'z' || cmd == b'Z' {
                flush(&mut pts, true, &mut out);
                cur = start;
                last_ctrl = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let (ox, oy) = if rel { (cur[0], cur[1]) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (Some(x), Some(y)) = (number(&mut i), number(&mut i)) else { break };
                flush(&mut pts, false, &mut out);
                cur = [ox + x, oy + y];
                start = cur;
                pts.push(cur);
                cmd = if rel { b'l' } else { b'L' };
                last_ctrl = None;
            }
            b'L' => {
                let (Some(x), Some(y)) = (number(&mut i), number(&mut i)) else { break };
                cur = [ox + x, oy + y];
                pts.push(cur);
                last_ctrl = None;
            }
            b'H' => {
                let Some(x) = number(&mut i) else { break };
                cur[0] = ox + x;
                pts.push(cur);
                last_ctrl = None;
            }
            b'V' => {
                let Some(y) = number(&mut i) else { break };
                cur[1] = oy + y;
                pts.push(cur);
                last_ctrl = None;
            }
            b'C' | b'S' => {
                let smooth = cmd.to_ascii_uppercase() == b'S';
                let c1 = if smooth {
                    last_ctrl.map_or(cur, |c| [2.0 * cur[0] - c[0], 2.0 * cur[1] - c[1]])
                } else {
                    let (Some(x1), Some(y1)) = (number(&mut i), number(&mut i)) else { break };
                    [ox + x1, oy + y1]
                };
                let (Some(x2), Some(y2), Some(x), Some(y)) = (number(&mut i), number(&mut i), number(&mut i), number(&mut i)) else { break };
                let (c2, e) = ([ox + x2, oy + y2], [ox + x, oy + y]);
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    pts.push([
                        u * u * u * cur[0] + 3.0 * u * u * t * c1[0] + 3.0 * u * t * t * c2[0] + t * t * t * e[0],
                        u * u * u * cur[1] + 3.0 * u * u * t * c1[1] + 3.0 * u * t * t * c2[1] + t * t * t * e[1],
                    ]);
                }
                cur = e;
                last_ctrl = Some(c2);
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rot), Some(fa), Some(fs), Some(x), Some(y)) =
                    (number(&mut i), number(&mut i), number(&mut i), number(&mut i), number(&mut i), number(&mut i), number(&mut i))
                else {
                    break;
                };
                let e = [ox + x, oy + y];
                arc(&mut pts, cur, e, rx, ry, rot, fa != 0.0, fs != 0.0);
                cur = e;
                last_ctrl = None;
            }
            _ => break,
        }
    }
    flush(&mut pts, false, &mut out);
    out
}

/// Elliptischer Bogen (SVG-Endpunktform) in Strecken.
#[allow(clippy::too_many_arguments)]
fn arc(pts: &mut Vec<[f32; 2]>, p0: [f32; 2], p1: [f32; 2], rx: f32, ry: f32, rot_deg: f32, large: bool, sweep: bool) {
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 || (p0[0] == p1[0] && p0[1] == p1[1]) {
        pts.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (cp, sp) = (phi.cos(), phi.sin());
    let dx = (p0[0] - p1[0]) / 2.0;
    let dy = (p0[1] - p1[1]) / 2.0;
    let x1 = cp * dx + sp * dy;
    let y1 = -sp * dx + cp * dy;
    let lam = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = if den.abs() < 1e-9 { 0.0 } else { (num / den).max(0.0).sqrt() };
    if large == sweep {
        co = -co;
    }
    let cxp = co * rx * y1 / ry;
    let cyp = -co * ry * x1 / rx;
    let cx = cp * cxp - sp * cyp + (p0[0] + p1[0]) / 2.0;
    let cy = sp * cxp + cp * cyp + (p0[1] + p1[1]) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        a
    };
    let th1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut dth = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / (std::f32::consts::PI / 10.0)).ceil() as usize).max(2);
    for k in 1..=n {
        let t = th1 + dth * k as f32 / n as f32;
        let (ex, ey) = (rx * t.cos(), ry * t.sin());
        pts.push([cp * ex - sp * ey + cx, sp * ex + cp * ey + cy]);
    }
}

// ------------------------------------------------------------------ Zeichnen

fn stroke_poly(out: &mut Vec<Shape>, pts: &[Pos2], closed: bool, stroke: Stroke) {
    let mut v: Vec<Pos2> = pts.to_vec();
    if closed && v.first() != v.last() {
        v.push(v[0]);
    }
    if v.len() < 2 {
        return;
    }
    let r = stroke.width / 2.0;
    // an scharfen Ecken (> 40°) getrennt zeichnen und mit einer Rundung verbinden
    let mut run: Vec<Pos2> = vec![v[0]];
    out.push(Shape::circle_filled(v[0], r, stroke.color));
    for k in 1..v.len() {
        run.push(v[k]);
        let sharp = if k + 1 < v.len() {
            let a = (v[k] - v[k - 1]).normalized();
            let b = (v[k + 1] - v[k]).normalized();
            a.dot(b) < 0.76
        } else {
            false
        };
        if sharp || k + 1 == v.len() {
            if run.len() >= 2 {
                out.push(Shape::line(std::mem::take(&mut run), stroke));
            }
            out.push(Shape::circle_filled(v[k], r, stroke.color));
            run = vec![v[k]];
        }
    }
}

/// Symbol `name` in `rect` zeichnen (unbekannte Namen als leeres Kästchen).
pub fn paint(painter: &Painter, name: &str, rect: Rect, color: Color32) {
    let Some(icon) = lib().get(name) else {
        painter.rect_stroke(rect.shrink(rect.width() * 0.2), 2.0, Stroke::new(1.0, color), StrokeKind::Middle);
        return;
    };
    let s = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - Vec2::splat(12.0 * s);
    let p = |q: [f32; 2]| Pos2::new(o.x + q[0] * s, o.y + q[1] * s);
    let mut shapes: Vec<Shape> = Vec::with_capacity(icon.prims.len() * 3);
    for prim in &icon.prims {
        match prim {
            Prim::Poly { pts, closed, w, dash } => {
                let px: Vec<Pos2> = pts.iter().map(|&q| p(q)).collect();
                let stroke = Stroke::new((w * s).max(1.0), color);
                match dash {
                    Some((a, g)) => {
                        let mut v = px.clone();
                        if *closed {
                            v.push(v[0]);
                        }
                        shapes.extend(Shape::dashed_line(&v, stroke, a * s, g * s));
                    }
                    None => stroke_poly(&mut shapes, &px, *closed, stroke),
                }
            }
            Prim::Dot { c, r, fill, w } => {
                if *fill {
                    shapes.push(Shape::circle_filled(p(*c), r * s, color));
                } else {
                    shapes.push(Shape::circle_stroke(p(*c), r * s, Stroke::new((w * s).max(1.0), color)));
                }
            }
            Prim::Rect { x, y, w, h, r, sw } => {
                let rc = Rect::from_min_max(p([*x, *y]), p([x + w, y + h]));
                painter.rect_stroke(rc, r * s, Stroke::new((sw * s).max(1.0), color), StrokeKind::Middle);
            }
            Prim::Text { x, y, size, text } => {
                painter.text(p([*x, *y]), Align2::CENTER_BOTTOM, text, FontId::proportional((size * s).max(5.0)), color);
            }
        }
    }
    painter.extend(shapes);
}

/// Symbol als eigenes Element (reserviert Platz).
pub fn icon(ui: &mut Ui, name: &str, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint(ui.painter(), name, rect, color);
    resp
}

/// Symbolschaltfläche mit Tooltip. `on` hebt das Symbol hervor (aktives Werkzeug), `enabled = false` graut es aus.
pub fn button(ui: &mut Ui, name: &str, size: f32, tip: &str, on: bool, enabled: bool, accent: Color32) -> Response {
    let pad = 6.0;
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size + 2.0 * pad), sense);
    let hover = enabled && resp.hovered();
    let bg = if on {
        accent.gamma_multiply(0.18)
    } else if hover {
        Color32::from_gray(228)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 8.0, bg);
    if on {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.4, accent), StrokeKind::Inside);
    }
    let col = if !enabled { Color32::from_gray(185) } else if on { accent } else { Color32::from_gray(75) };
    paint(ui.painter(), name, rect.shrink(pad), col);
    resp.on_hover_text(tip)
}

/// Gibt es das Symbol? (für Tests)
#[allow(dead_code)]
pub fn exists(name: &str) -> bool {
    lib().contains_key(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_is_complete() {
        for n in ["folder", "mesh", "breakline", "breakline-soft", "volume", "pdf", "pan", "zoom-in", "undo", "check", "logo", "search", "layers"] {
            assert!(exists(n), "Symbol {} fehlt", n);
        }
        assert!(lib().len() >= 80, "nur {} Symbole", lib().len());
        // jedes Symbol enthält mindestens ein Zeichenelement
        for (n, i) in lib() {
            assert!(!i.prims.is_empty(), "Symbol {} ist leer", n);
        }
    }

    #[test]
    fn path_parser_handles_arcs_and_relative_moves() {
        let v = path_polys("M3 7a2 2 0 0 1 2-2h4l2 2h8");
        assert_eq!(v.len(), 1);
        let (pts, closed) = &v[0];
        assert!(!closed && pts.len() > 8);
        let last = pts.last().unwrap();
        assert!((last[0] - 19.0).abs() < 1e-3 && (last[1] - 7.0).abs() < 1e-3, "{:?}", last);
        // Viertelkreis liegt auf dem Radius 2 um (5,7)
        let mid = pts[1..6].iter().all(|q| ((q[0] - 5.0).powi(2) + (q[1] - 7.0).powi(2)).sqrt() < 2.01);
        assert!(mid);
        let z = path_polys("M3 3h5v5z");
        assert!(z[0].1, "geschlossen");
    }
}
