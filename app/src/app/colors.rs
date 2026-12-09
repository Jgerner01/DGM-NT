//! Farben der Oberfläche: je Arbeitsphase und je Aufgabengruppe eine feste Grundfarbe; Knöpfe
//! erscheinen als Pastellton dieser Farbe, solange sie nicht benutzt wurden, danach kräftig.
//! Hardware: keine. Autor: Johann Gerner

use egui::Color32;

/// Weißanteil eines Pastelltons (0 = Grundfarbe, 1 = weiß)
pub const PASTEL_WHITE: f32 = 0.78;
/// Weißanteil beim Überfahren mit der Maus (etwas kräftiger als der Pastellton)
pub const HOVER_WHITE: f32 = 0.62;
/// Weißanteil nicht verfügbarer Knöpfe (fast weiß)
pub const OFF_WHITE: f32 = 0.92;
/// Schwarzanteil der dunklen Variante (Schrift, Symbole und Rahmen auf Pastell)
pub const DARK_BLACK: f32 = 0.35;
/// Schrift auf Pastellflächen
pub const TEXT_ON_PASTEL: Color32 = Color32::from_gray(35);
/// Schrift und Symbole nicht verfügbarer Knöpfe
pub const TEXT_OFF: Color32 = Color32::from_gray(160);

const BLUE: Color32 = Color32::from_rgb(37, 99, 235);
const GREEN: Color32 = Color32::from_rgb(22, 163, 74);
const ORANGE: Color32 = Color32::from_rgb(234, 88, 12);
const ROSE: Color32 = Color32::from_rgb(219, 39, 119);
const VIOLET: Color32 = Color32::from_rgb(124, 58, 237);
const CYAN: Color32 = Color32::from_rgb(8, 145, 178);
const AMBER: Color32 = Color32::from_rgb(202, 138, 4);
const SLATE: Color32 = Color32::from_rgb(71, 85, 105);
const RED: Color32 = Color32::from_rgb(220, 38, 38);
const INDIGO: Color32 = Color32::from_rgb(79, 70, 229);
const LIME: Color32 = Color32::from_rgb(77, 124, 15);
const SKY: Color32 = Color32::from_rgb(2, 132, 199);
const BROWN: Color32 = Color32::from_rgb(146, 64, 14);
const TEAL: Color32 = Color32::from_rgb(13, 148, 136);
const FUCHSIA: Color32 = Color32::from_rgb(192, 38, 211);

/// Mischung zweier Farben (t = Anteil von `b`).
fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Pastellton einer Grundfarbe mit dem Weißanteil `white`.
pub fn pastel(c: Color32, white: f32) -> Color32 {
    mix(c, Color32::WHITE, white)
}

/// Dunkle Variante für Schrift, Symbole und Rahmen auf Pastell.
pub fn dark(c: Color32) -> Color32 {
    mix(c, Color32::BLACK, DARK_BLACK)
}

/// Grundfarbe einer Arbeitsphase (Reihenfolge wie `shell::PHASES`).
pub fn phase(i: usize) -> Color32 {
    match i {
        0 => BLUE,
        1 => GREEN,
        2 => ORANGE,
        3 => ROSE,
        _ => VIOLET,
    }
}

/// Grundfarbe einer Aufgabengruppe (Kategorie) im Aufgabenfeld.
pub fn group(key: &str) -> Color32 {
    match key {
        "group.data.project" => BLUE,
        "group.data.import" => CYAN,
        "group.data.check" => AMBER,
        "group.model.params" => SLATE,
        "group.model.mesh" => GREEN,
        "group.model.break" => RED,
        "group.model.points" => INDIGO,
        "group.model.tri" => LIME,
        "group.model.ring" => ORANGE,
        "group.model.water" => SKY,
        "group.model.plan" => BROWN,
        "group.model.contour" => TEAL,
        "group.ana.query" => VIOLET,
        "group.ana.profile" => FUCHSIA,
        "group.ana.volume" => ROSE,
        "group.cmp.model" => BLUE,
        "group.cmp.result" => ORANGE,
        "group.cmp.save" => GREEN,
        "group.cmp.background" => TEAL,
        "group.out.plan" => VIOLET,
        "group.out.cad" => CYAN,
        "group.out.image" => ROSE,
        "group.out.data" => SLATE,
        _ => SLATE,
    }
}

/// Farben der Knöpfe in der Kopfzeile, nach Art der Aktion.
pub const HEAD_FILE: Color32 = BLUE;
pub const HEAD_EDIT: Color32 = AMBER;
pub const HEAD_PANEL: Color32 = TEAL;
pub const HEAD_HELP: Color32 = VIOLET;
pub const HEAD_MENU: Color32 = SLATE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastel_is_lighter_and_dark_is_darker() {
        let p = pastel(BLUE, PASTEL_WHITE);
        let d = dark(BLUE);
        let sum = |c: Color32| c.r() as u32 + c.g() as u32 + c.b() as u32;
        assert!(sum(p) > sum(BLUE));
        assert!(sum(d) < sum(BLUE));
        assert_eq!(pastel(BLUE, 1.0), Color32::WHITE);
    }

    #[test]
    fn every_group_of_the_task_panel_has_its_own_colour_within_a_phase() {
        for ph in 0..super::super::shell::PHASES.len() {
            let keys: Vec<&str> = super::super::shell::group_keys(ph);
            let mut seen = std::collections::HashSet::new();
            for k in keys {
                assert!(seen.insert(group(k).to_array()), "Farbe doppelt in Phase {}: {}", ph, k);
            }
        }
    }
}
