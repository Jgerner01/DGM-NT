//! Hintergrundbild aus geokodierten TIFF-Dateien (z. B. Digitale Orthophotos DOP20):
//! Georeferenz aus den GeoTIFF-Kennungen oder einer Weltdatei (.tfw/.wld) lesen, einen Ausschnitt
//! (oder das ganze Bild) aus einer oder mehreren Kacheln zu einem Bild zusammensetzen, eine
//! verkleinerte Vorschau für die Karte bilden und den Ausschnitt als neues GeoTIFF speichern.
//! Gelesen werden nur die Streifen bzw. Kacheln der TIFF-Datei, die den Ausschnitt berühren.
//! Hardware: keine. Autor: Johann Gerner

use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::encoder::{colortype, Compression, DeflateLevel, TiffEncoder};
use tiff::tags::Tag;
use tiff::ColorType;

use crate::geotiff::{geo_key_value, geo_keys, GeoTransform};
use crate::job::ProgressFn;

/// Höchstzahl der Bildpunkte des zusammengesetzten Bildes; darüber wird gröber abgetastet
/// (4 Byte je Bildpunkt: 64 Mio. Bildpunkte belegen 256 MB).
pub const MAX_PIXELS: usize = 64_000_000;
/// Größte Seitenlänge der Vorschau auf der Karte (Bildpunkte, begrenzt auch durch die Grafikkarte)
pub const PREVIEW_MAX_SIDE: usize = 4096;
/// GeoKey: Rastertyp (1 = Fläche, 2 = Punkt)
const KEY_RASTER_TYPE: u16 = 1025;
/// Rastertyp „Pixel ist Fläche“
const RASTER_PIXEL_IS_AREA: u16 = 1;
/// Rastertyp „Pixel ist Punkt“
const RASTER_PIXEL_IS_POINT: u16 = 2;
/// Mindestgröße einer GeoKey-Liste (Kopf aus vier Werten)
const GEOKEY_HEADER: usize = 4;
/// Koordinaten der Bildkanten werden auf diese Teile eines Meters gerundet (Mikrometer),
/// damit Rundungsreste der Bildpunktgröße (0,2 ist binär nicht exakt) nicht weiterwandern
const COORD_ROUND: f64 = 1e6;
/// Toleranz, unter der eine Drehung in der Transformationsmatrix als null gilt (relativ zur Pixelgröße)
const ROTATION_TOL: f64 = 1e-9;
/// Endungen der Weltdateien zu einem TIFF
const WORLD_FILE_EXT: [&str; 4] = ["tfw", "tifw", "wld", "TFW"];
/// Weiß für Bildpunkte ohne Bilddaten beim Speichern
const FILL_WHITE: u8 = 255;
/// Volle Deckkraft
const OPAQUE: u8 = 255;
/// Bits, um die 16-Bit-Kanäle auf 8 Bit verschoben werden
const SHIFT_16_TO_8: u32 = 8;

/// GeoKeys der Quelldatei, die beim Speichern übernommen werden (Bezugssystem)
#[derive(Clone, Debug, Default)]
pub struct GeoKeys {
    pub directory: Vec<u16>,
    pub doubles: Option<Vec<f64>>,
    pub ascii: Option<String>,
}

/// Zusammengesetztes, nordorientiertes Bild mit Lage in Metern.
#[derive(Clone)]
pub struct Raster {
    pub width: usize,
    pub height: usize,
    /// RGBA, zeilenweise von oben (Norden) nach unten; Alpha 0 = keine Bilddaten
    pub rgba: Vec<u8>,
    /// Außenkanten [Rechtswert links, Hochwert unten, Rechtswert rechts, Hochwert oben] in Metern
    pub bounds: [f64; 4],
    /// Bildpunktgröße in Rechts- und Hochwertrichtung (m)
    pub px: f64,
    pub py: f64,
    /// Faktor der Koordinateneinheit der Quelle in Meter (für das Zurückschreiben)
    pub unit_to_meters: f64,
    pub keys: Option<GeoKeys>,
    /// gegenüber der Quelle gröber abgetastet (Faktor > 1), weil das Bild sonst zu groß würde
    pub coarsen: f64,
}

/// Lage und Größe einer TIFF-Datei
#[derive(Clone, Copy, Debug)]
struct Georef {
    width: usize,
    height: usize,
    /// linke obere Ecke des Bildes (Außenkante) in Metern
    left: f64,
    top: f64,
    px: f64,
    py: f64,
    unit_to_meters: f64,
}

impl Georef {
    fn bounds(&self) -> [f64; 4] {
        [round_coord(self.left), round_coord(self.top - self.height as f64 * self.py), round_coord(self.left + self.width as f64 * self.px), round_coord(self.top)]
    }
}

/// Koordinate auf Mikrometer runden
fn round_coord(v: f64) -> f64 {
    (v * COORD_ROUND).round() / COORD_ROUND
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn open_decoder(path: &Path) -> io::Result<Decoder<BufReader<File>>> {
    let file = File::open(path)?;
    Ok(Decoder::new(BufReader::new(file)).map_err(|e| invalid(format!("{}: {}", path.display(), e)))?.with_limits(Limits::unlimited()))
}

/// Weltdatei neben dem TIFF lesen: sechs Zahlen A, D, B, E, C, F (C/F = Mitte des linken oberen Bildpunkts).
fn read_world_file(tif: &Path) -> Option<[f64; 6]> {
    for ext in WORLD_FILE_EXT {
        let p = tif.with_extension(ext);
        let Ok(f) = File::open(&p) else { continue };
        let vals: Vec<f64> = BufReader::new(f).lines().map_while(Result::ok).filter_map(|l| l.trim().replace(',', ".").parse().ok()).collect();
        if vals.len() >= 6 {
            return Some([vals[0], vals[1], vals[2], vals[3], vals[4], vals[5]]);
        }
    }
    None
}

/// Georeferenz einer TIFF-Datei: GeoTIFF-Kennungen, ersatzweise die Weltdatei.
fn georef<R: io::Read + io::Seek>(decoder: &mut Decoder<R>, path: &Path) -> io::Result<Georef> {
    let (w, h) = decoder.dimensions().map_err(|e| invalid(e.to_string()))?;
    let (width, height) = (w as usize, h as usize);
    match GeoTransform::from_decoder(decoder) {
        Ok(t) => {
            if t.xy.abs() > ROTATION_TOL * t.xx.abs() || t.yx.abs() > ROTATION_TOL * t.yy.abs() {
                return Err(invalid("Gedrehte Bilder werden nicht unterstützt (nur nordorientierte GeoTIFFs)."));
            }
            let point = geo_keys(decoder).and_then(|k| geo_key_value(&k, KEY_RASTER_TYPE)) == Some(RASTER_PIXEL_IS_POINT);
            // bei „Pixel ist Punkt“ bezeichnet der Bezugspunkt die Mitte des Bildpunkts
            let shift = if point { -0.5 } else { 0.0 };
            let (left, top) = ((t.xx * shift + t.x0) * t.unit_to_meters, (t.yy * shift + t.y0) * t.unit_to_meters);
            let (px, py) = (t.xx * t.unit_to_meters, -t.yy * t.unit_to_meters);
            if px <= 0.0 || py <= 0.0 {
                return Err(invalid("Gespiegelte Bilder werden nicht unterstützt."));
            }
            Ok(Georef { width, height, left, top, px, py, unit_to_meters: t.unit_to_meters })
        }
        Err(e) => {
            let Some([a, d, b, ey, c, f]) = read_world_file(path) else {
                return Err(invalid(format!("{} ist nicht georeferenziert ({}), und es gibt keine Weltdatei (.tfw/.wld).", path.display(), e)));
            };
            if d.abs() > ROTATION_TOL * a.abs() || b.abs() > ROTATION_TOL * ey.abs() {
                return Err(invalid("Gedrehte Bilder werden nicht unterstützt (Weltdatei mit Drehung)."));
            }
            if a <= 0.0 || ey >= 0.0 {
                return Err(invalid("Gespiegelte Bilder werden nicht unterstützt."));
            }
            Ok(Georef { width, height, left: c - a / 2.0, top: f - ey / 2.0, px: a, py: -ey, unit_to_meters: 1.0 })
        }
    }
}

/// GeoKeys der Datei; der Rastertyp wird auf „Pixel ist Fläche“ gesetzt, weil das Ergebnis so geschrieben wird.
fn read_keys<R: io::Read + io::Seek>(decoder: &mut Decoder<R>) -> Option<GeoKeys> {
    let mut directory = geo_keys(decoder)?;
    if directory.len() < GEOKEY_HEADER {
        return None;
    }
    let count = directory[3] as usize;
    for i in 0..count {
        let at = GEOKEY_HEADER + i * GEOKEY_HEADER;
        if at + 3 < directory.len() && directory[at] == KEY_RASTER_TYPE && directory[at + 1] == 0 {
            directory[at + 3] = RASTER_PIXEL_IS_AREA;
        }
    }
    let doubles = decoder.get_tag_f64_vec(Tag::GeoDoubleParamsTag).ok();
    let ascii = decoder.get_tag_ascii_string(Tag::GeoAsciiParamsTag).ok();
    Some(GeoKeys { directory, doubles, ascii })
}

/// Lage einer Datei ohne die Bilddaten zu lesen: Außenkanten [x0, y0, x1, y1] und Bildpunktgröße.
pub fn bounds_of(path: &Path) -> io::Result<([f64; 4], f64)> {
    let mut d = open_decoder(path)?;
    let g = georef(&mut d, path)?;
    Ok((g.bounds(), g.px))
}

/// Schnitt zweier Rechtecke [x0, y0, x1, y1]; `None`, wenn sie sich nicht überdecken.
fn intersect(a: [f64; 4], b: [f64; 4]) -> Option<[f64; 4]> {
    let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    (r[2] > r[0] && r[3] > r[1]).then_some(r)
}

fn union(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// Bildpunkte je Kanal und Umrechnung eines Kanalwertes auf 8 Bit
fn samples_per_pixel(ct: ColorType) -> io::Result<usize> {
    match ct {
        ColorType::Gray(8 | 16) => Ok(1),
        ColorType::GrayA(8 | 16) => Ok(2),
        ColorType::RGB(8 | 16) => Ok(3),
        ColorType::RGBA(8 | 16) => Ok(4),
        other => Err(invalid(format!("Farbmodell {:?} wird nicht unterstützt (nur Grau oder RGB mit 8/16 Bit).", other))),
    }
}

/// Kanalwerte eines gelesenen Streifens/einer Kachel als 8 Bit
fn to_u8(data: DecodingResult) -> io::Result<Vec<u8>> {
    match data {
        DecodingResult::U8(v) => Ok(v),
        DecodingResult::U16(v) => Ok(v.into_iter().map(|x| (x >> SHIFT_16_TO_8) as u8).collect()),
        _ => Err(invalid("Nur Bilder mit 8 oder 16 Bit je Kanal werden unterstützt.")),
    }
}

/// RGBA eines Bildpunkts aus `spp` Kanälen
fn rgba_of(s: &[u8], spp: usize) -> [u8; 4] {
    match spp {
        1 => [s[0], s[0], s[0], OPAQUE],
        2 => [s[0], s[0], s[0], s[1]],
        3 => [s[0], s[1], s[2], OPAQUE],
        _ => [s[0], s[1], s[2], s[3]],
    }
}

/// Raster einer Datei in das Zielbild übertragen (nächster Bildpunkt). Gelesen werden nur die
/// Streifen/Kacheln, die den Zielbereich berühren.
fn paint_one(path: &Path, out: &mut Raster, progress: &mut dyn FnMut(f32)) -> io::Result<bool> {
    let mut d = open_decoder(path)?;
    let g = georef(&mut d, path)?;
    if d.find_tag(Tag::PlanarConfiguration).ok().flatten().and_then(|v| v.into_u16().ok()).is_some_and(|p| p != 1) {
        return Err(invalid("TIFF mit getrennten Farbebenen wird nicht unterstützt."));
    }
    let spp = samples_per_pixel(d.colortype().map_err(|e| invalid(e.to_string()))?)?;
    let Some(area) = intersect(g.bounds(), out.bounds) else { return Ok(false) };
    // Zielbildpunkte im Überdeckungsbereich
    let ox0 = ((area[0] - out.bounds[0]) / out.px).floor().max(0.0) as usize;
    let ox1 = (((area[2] - out.bounds[0]) / out.px).ceil() as usize).min(out.width);
    let oy0 = ((out.bounds[3] - area[3]) / out.py).floor().max(0.0) as usize;
    let oy1 = (((out.bounds[3] - area[1]) / out.py).ceil() as usize).min(out.height);
    // Quellbildpunkt zu einer Zielspalte/-zeile (Mitte des Zielbildpunkts)
    let src_col = |ox: usize| -> Option<usize> {
        let x = out.bounds[0] + (ox as f64 + 0.5) * out.px;
        let c = ((x - g.left) / g.px).floor();
        (c >= 0.0 && (c as usize) < g.width).then_some(c as usize)
    };
    let src_row = |oy: usize| -> Option<usize> {
        let y = out.bounds[3] - (oy as f64 + 0.5) * out.py;
        let r = ((g.top - y) / g.py).floor();
        (r >= 0.0 && (r as usize) < g.height).then_some(r as usize)
    };
    let cols: Vec<Option<usize>> = (ox0..ox1).map(src_col).collect();
    let rows: Vec<Option<usize>> = (oy0..oy1).map(src_row).collect();
    let (Some(c0), Some(c1)) = (cols.iter().flatten().min().copied(), cols.iter().flatten().max().copied()) else { return Ok(false) };
    let (Some(r0), Some(r1)) = (rows.iter().flatten().min().copied(), rows.iter().flatten().max().copied()) else { return Ok(false) };
    // benötigte Quellbildpunkte [c0..=c1] × [r0..=r1] lesen
    let (cw, ch) = d.chunk_dimensions();
    let (cw, ch) = (cw.max(1) as usize, ch.max(1) as usize);
    let across = g.width.div_ceil(cw);
    let crop_w = c1 - c0 + 1;
    let mut crop = vec![0u8; crop_w * (r1 - r0 + 1) * spp];
    let (cy0, cy1, cx0, cx1) = (r0 / ch, r1 / ch, c0 / cw, c1 / cw);
    let total = ((cy1 - cy0 + 1) * (cx1 - cx0 + 1)) as f32;
    let mut done = 0.0f32;
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            let idx = (cy * across + cx) as u32;
            let (_, dh) = d.chunk_data_dimensions(idx);
            let data = to_u8(d.read_chunk(idx).map_err(|e| invalid(format!("{}: {}", path.display(), e)))?)?;
            let dh = (dh as usize).max(1);
            // Zeilenlänge aus der Datenmenge (Kacheln am Rand können aufgefüllt sein)
            let stride = data.len() / (dh * spp);
            for ry in 0..dh {
                let r = cy * ch + ry;
                if r < r0 || r > r1 {
                    continue;
                }
                for rx in 0..stride {
                    let c = cx * cw + rx;
                    if c < c0 || c > c1 || c >= g.width {
                        continue;
                    }
                    let s = (ry * stride + rx) * spp;
                    let t = ((r - r0) * crop_w + (c - c0)) * spp;
                    crop[t..t + spp].copy_from_slice(&data[s..s + spp]);
                }
            }
            done += 1.0;
            progress(done / total);
        }
    }
    // Zielbild füllen
    for (j, row) in rows.iter().enumerate() {
        let Some(r) = row else { continue };
        let oy = oy0 + j;
        for (i, col) in cols.iter().enumerate() {
            let Some(c) = col else { continue };
            let s = ((r - r0) * crop_w + (c - c0)) * spp;
            let o = (oy * out.width + ox0 + i) * 4;
            out.rgba[o..o + 4].copy_from_slice(&rgba_of(&crop[s..s + spp], spp));
        }
    }
    Ok(true)
}

/// Bild aus einer oder mehreren Dateien zusammensetzen, wahlweise nur den Ausschnitt `window`
/// [x0, y0, x1, y1]. Der Ausschnitt wird auf das Bildpunktraster der ersten Datei gerundet.
pub fn load(inputs: &[PathBuf], window: Option<[f64; 4]>, progress: ProgressFn) -> io::Result<Raster> {
    if inputs.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "Es wurde keine TIFF-Datei ausgewählt."));
    }
    // Lage aller Dateien
    let mut refs = Vec::new();
    let mut keys = None;
    for p in inputs {
        let mut d = open_decoder(p)?;
        let g = georef(&mut d, p)?;
        if keys.is_none() {
            keys = read_keys(&mut d);
        }
        refs.push(g);
    }
    let first = refs[0];
    let all = refs.iter().skip(1).fold(first.bounds(), |a, g| union(a, g.bounds()));
    let area = match window {
        Some(w) => intersect(all, w).ok_or_else(|| invalid("Der Ausschnitt liegt außerhalb der gewählten Bilder."))?,
        None => all,
    };
    // feinste Bildpunktgröße, Ausschnitt auf das Raster der ersten Datei runden
    let px0 = refs.iter().map(|g| g.px).fold(f64::INFINITY, f64::min);
    let py0 = refs.iter().map(|g| g.py).fold(f64::INFINITY, f64::min);
    let snap = |v: f64, origin: f64, step: f64, up: bool| {
        let k = (v - origin) / step;
        // Rundungsreste (z. B. 2,999999) nicht als ganzen Bildpunkt werten
        let k = (k * COORD_ROUND).round() / COORD_ROUND;
        round_coord(origin + if up { k.ceil() } else { k.floor() } * step)
    };
    let x0 = snap(area[0], first.left, px0, false);
    let x1 = snap(area[2], first.left, px0, true);
    let y1 = snap(area[3], first.top, py0, true);
    let y0 = snap(area[1], first.top, py0, false);
    let (w0, h0) = (((x1 - x0) / px0).round().max(1.0), ((y1 - y0) / py0).round().max(1.0));
    let coarsen = ((w0 * h0) / MAX_PIXELS as f64).sqrt().ceil().max(1.0);
    let (px, py) = (px0 * coarsen, py0 * coarsen);
    let (width, height) = ((w0 / coarsen).ceil() as usize, (h0 / coarsen).ceil() as usize);
    let mut out = Raster {
        width,
        height,
        rgba: vec![0; width * height * 4],
        bounds: [x0, round_coord(y1 - height as f64 * py), round_coord(x0 + width as f64 * px), y1],
        px,
        py,
        unit_to_meters: first.unit_to_meters,
        keys,
        coarsen,
    };
    let n = inputs.len() as f32;
    let mut any = false;
    for (i, p) in inputs.iter().enumerate() {
        let stage = format!("Bild {} von {} lesen", i + 1, inputs.len());
        any |= paint_one(p, &mut out, &mut |f| progress((i as f32 + f) / n, &stage))?;
    }
    if !any {
        return Err(invalid("Der Ausschnitt liegt außerhalb der gewählten Bilder."));
    }
    Ok(out)
}

/// Verkleinerte Vorschau (Mittel über Blöcke) mit höchstens `max_side` Bildpunkten Seitenlänge.
pub fn preview(r: &Raster, max_side: usize) -> egui::ColorImage {
    let k = r.width.max(r.height).div_ceil(max_side.max(1)).max(1);
    let (w, h) = (r.width.div_ceil(k), r.height.div_ceil(k));
    let mut px = Vec::with_capacity(w * h);
    for by in 0..h {
        for bx in 0..w {
            let mut sum = [0u32; 4];
            let mut n = 0u32;
            for y in by * k..((by + 1) * k).min(r.height) {
                for x in bx * k..((bx + 1) * k).min(r.width) {
                    let o = (y * r.width + x) * 4;
                    for c in 0..4 {
                        sum[c] += r.rgba[o + c] as u32;
                    }
                    n += 1;
                }
            }
            let n = n.max(1);
            px.push(egui::Color32::from_rgba_unmultiplied((sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, (sum[3] / n) as u8));
        }
    }
    egui::ColorImage::new([w, h], px)
}

/// Ausschnitt als GeoTIFF (RGB, Deflate) mit Weltdatei speichern. Bildpunkte ohne Bilddaten werden weiß.
pub fn save_geotiff(r: &Raster, path: &Path) -> io::Result<()> {
    let tmp = path.with_extension("tif.tmp");
    {
        let file = BufWriter::new(File::create(&tmp)?);
        let mut enc = TiffEncoder::new(file).map_err(|e| invalid(e.to_string()))?.with_compression(Compression::Deflate(DeflateLevel::Balanced));
        let mut img = enc.new_image::<colortype::RGB8>(r.width as u32, r.height as u32).map_err(|e| invalid(e.to_string()))?;
        let u = r.unit_to_meters;
        let e = img.encoder();
        e.write_tag(Tag::ModelPixelScaleTag, &[r.px / u, r.py / u, 0.0][..]).map_err(|e| invalid(e.to_string()))?;
        e.write_tag(Tag::ModelTiepointTag, &[0.0, 0.0, 0.0, r.bounds[0] / u, r.bounds[3] / u, 0.0][..]).map_err(|e| invalid(e.to_string()))?;
        let keys = r.keys.clone().unwrap_or_else(|| GeoKeys { directory: vec![1, 1, 0, 1, KEY_RASTER_TYPE, 0, 1, RASTER_PIXEL_IS_AREA], ..Default::default() });
        e.write_tag(Tag::GeoKeyDirectoryTag, &keys.directory[..]).map_err(|e| invalid(e.to_string()))?;
        if let Some(d) = &keys.doubles {
            e.write_tag(Tag::GeoDoubleParamsTag, &d[..]).map_err(|e| invalid(e.to_string()))?;
        }
        if let Some(a) = &keys.ascii {
            e.write_tag(Tag::GeoAsciiParamsTag, a.as_str()).map_err(|e| invalid(e.to_string()))?;
        }
        let mut rgb = Vec::with_capacity(r.width * r.height * 3);
        for p in r.rgba.chunks_exact(4) {
            if p[3] == 0 {
                rgb.extend_from_slice(&[FILL_WHITE; 3]);
            } else {
                rgb.extend_from_slice(&p[..3]);
            }
        }
        img.write_data(&rgb).map_err(|e| invalid(e.to_string()))?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })?;
    // Weltdatei: Mitte des linken oberen Bildpunkts
    let world = format!(
        "{:.10}\r\n0.0\r\n0.0\r\n{:.10}\r\n{:.6}\r\n{:.6}\r\n",
        r.px,
        -r.py,
        r.bounds[0] + r.px / 2.0,
        r.bounds[3] - r.py / 2.0
    );
    std::fs::write(path.with_extension("tfw"), world)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Testbild 10 × 8 Bildpunkte zu 0,5 m, linke obere Ecke (1000, 2004); Rot = Spalte, Grün = Zeile.
    fn write_test_tif(path: &Path, with_keys: bool) {
        let mut data = Vec::new();
        for r in 0..8u8 {
            for c in 0..10u8 {
                data.extend_from_slice(&[c * 10, r * 10, 7]);
            }
        }
        let file = BufWriter::new(File::create(path).unwrap());
        let mut enc = TiffEncoder::new(file).unwrap();
        let mut img = enc.new_image::<colortype::RGB8>(10, 8).unwrap();
        img.rows_per_strip(3).unwrap();
        if with_keys {
            img.encoder().write_tag(Tag::ModelPixelScaleTag, &[0.5, 0.5, 0.0][..]).unwrap();
            img.encoder().write_tag(Tag::ModelTiepointTag, &[0.0, 0.0, 0.0, 1000.0, 2004.0, 0.0][..]).unwrap();
            img.encoder().write_tag(Tag::GeoKeyDirectoryTag, &[1u16, 1, 0, 2, 1024, 0, 1, 1, 3072, 0, 1, 25832][..]).unwrap();
        }
        img.write_data(&data).unwrap();
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dgmnt_ortho_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn window_is_cut_on_the_pixel_grid_and_reads_the_right_pixels() {
        let d = dir("cut");
        let p = d.join("a.tif");
        write_test_tif(&p, true);
        let (b, px) = bounds_of(&p).unwrap();
        assert_eq!(b, [1000.0, 2000.0, 1005.0, 2004.0]);
        assert_eq!(px, 0.5);
        // Ausschnitt R 1001,2…1002,2, H 2001,1…2002,6 → Spalten 2..4, Zeilen 2..5 (von oben)
        let r = load(&[p.clone()], Some([1001.2, 2001.1, 1002.2, 2002.6]), &mut |_, _| {}).unwrap();
        assert_eq!((r.width, r.height), (3, 4));
        assert_eq!(r.bounds, [1001.0, 2001.0, 1002.5, 2003.0]);
        assert_eq!(&r.rgba[..4], &[20, 20, 7, 255]);
        let last = (r.width * r.height - 1) * 4;
        assert_eq!(&r.rgba[last..last + 4], &[40, 50, 7, 255]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn world_file_is_used_and_saved_geotiff_reads_back() {
        let d = dir("tfw");
        let p = d.join("b.tif");
        write_test_tif(&p, false);
        std::fs::write(d.join("b.tfw"), "0.5\n0\n0\n-0.5\n1000.25\n2003.75\n").unwrap();
        let r = load(&[p.clone()], None, &mut |_, _| {}).unwrap();
        assert_eq!(r.bounds, [1000.0, 2000.0, 1005.0, 2004.0]);
        let out = d.join("c.tif");
        let cut = load(&[p], Some([1001.0, 2001.0, 1003.0, 2003.0]), &mut |_, _| {}).unwrap();
        save_geotiff(&cut, &out).unwrap();
        let back = load(&[out.clone()], None, &mut |_, _| {}).unwrap();
        assert_eq!(back.bounds, cut.bounds);
        assert_eq!(back.rgba, cut.rgba);
        assert!(out.with_extension("tfw").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn several_tiles_are_put_side_by_side_and_gaps_stay_transparent() {
        let d = dir("tiles");
        let a = d.join("a.tif");
        write_test_tif(&a, true);
        // zweite Kachel 5 m weiter östlich über die Weltdatei
        let b = d.join("b.tif");
        write_test_tif(&b, false);
        std::fs::write(d.join("b.tfw"), "0.5\n0\n0\n-0.5\n1010.25\n2003.75\n").unwrap();
        let r = load(&[a, b], None, &mut |_, _| {}).unwrap();
        assert_eq!(r.bounds, [1000.0, 2000.0, 1015.0, 2004.0]);
        assert_eq!(r.width, 30);
        // Lücke zwischen 1005 und 1010 ohne Bilddaten
        assert_eq!(r.rgba[(12) * 4 + 3], 0);
        assert_eq!(r.rgba[(25) * 4 + 3], 255);
        let prev = preview(&r, 10);
        assert_eq!(prev.size, [10, 3]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
