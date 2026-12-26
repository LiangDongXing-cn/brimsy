//! El color de una carátula: el que más pesa entre sus colores vivos, o
//! ninguno si es en blanco y negro.

use crate::geom::Color;

/// Los tonos se reparten en estos grupos; gana el que más pesa.
const BINS: usize = 12;
/// Por debajo de esto un píxel no tiene color que contar: es gris, o tan
/// oscuro que su tono es ruido de la compresión.
const MIN_SAT: f32 = 0.22;
const MIN_LIGHT: f32 = 0.15;
/// Lo que tiene que pesar un tono en toda la imagen para contar.
const MIN_WEIGHT: f32 = 0.004;
/// Hasta dónde se aclara: un azul marino de fondo se queda en azul, y no en
/// el gris de mezclarlo con blanco.
const LIGHT: f32 = 0.92;

/// El color de acento de una imagen, o `None` si no tiene ninguno.
pub fn accent(pixels: impl Iterator<Item = (f32, f32, f32)>) -> Option<Color> {
    let mut bins = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); BINS];
    let mut n = 0u32;
    for (r, g, b) in pixels {
        n += 1;
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let span = max - min;
        if max < MIN_LIGHT || span < MIN_SAT * max {
            continue;
        }
        let sixth = if max == r {
            ((g - b) / span).rem_euclid(6.0)
        } else if max == g {
            (b - r) / span + 2.0
        } else {
            (r - g) / span + 4.0
        };
        let sat = span / max;
        let w = sat * sat * max;
        let bin = &mut bins[(sixth / 6.0 * BINS as f32) as usize % BINS];
        *bin = (bin.0 + r * w, bin.1 + g * w, bin.2 + b * w, bin.3 + w);
    }
    let (r, g, b, w) = bins.into_iter().max_by(|a, b| a.3.total_cmp(&b.3))?;
    if n == 0 || w / (n as f32) < MIN_WEIGHT {
        return None;
    }
    let c = Color::rgba(r / w, g / w, b / w, 1.0);
    let up = (LIGHT / c.r.max(c.g).max(c.b)).max(1.0);
    Some(Color::rgba(c.r * up, c.g * up, c.b * up, 1.0).for_island_accent())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(px: &[((f32, f32, f32), usize)]) -> Option<Color> {
        accent(px.iter().flat_map(|(c, n)| std::iter::repeat_n(*c, *n)))
    }

    #[test]
    fn a_black_and_white_cover_has_no_colour() {
        assert_eq!(of(&[((0.1, 0.1, 0.1), 60), ((0.8, 0.8, 0.8), 40)]), None);
        // El ruido de la compresión no es un color.
        assert_eq!(of(&[((0.50, 0.47, 0.46), 90), ((0.10, 0.02, 0.02), 10)]), None);
        assert_eq!(of(&[]), None);
    }

    #[test]
    fn a_dark_cover_keeps_its_hue() {
        let c = of(&[((0.05, 0.08, 0.25), 100)]).unwrap();
        assert!(c.b > 0.85 && c.b > c.r + 0.3, "{c:?}");
        assert!(c.luminance() >= 0.29);
    }

    #[test]
    fn the_heaviest_hue_wins_over_one_bright_pixel() {
        let c = of(&[((0.8, 0.2, 0.1), 30), ((0.0, 1.0, 0.0), 1), ((0.5, 0.5, 0.5), 69)]).unwrap();
        assert!(c.r > c.g && c.r > c.b, "{c:?}");
    }
}
