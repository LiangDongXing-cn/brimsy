//! Lo que se ajusta de cada estilo del notch y sus combinaciones hechas
//! (Ajustes > Apariencia): los de cristal, con [`GlassPrefs`]; el Clásico, el
//! Ahumado y el Claro, con [`SolidPrefs`]. Los de serie pintan lo de siempre.

use crate::geom::Color;
use crate::glass_prefs::{GlassPrefs, Range, BLUR, DISPERSION, LENS, RIM, SATURATION, SEE_THROUGH, SHADOW};
use crate::i18n::Text;
use crate::look::{look_for, Look};
use crate::settings::Style;
use serde::{Deserialize, Serialize};

/// Los ajustes de un estilo sin cristal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SolidPrefs {
    /// Lo que tapa el fondo.
    pub opacity: f32,
    /// Cuánto se acerca el fondo al gris.
    pub grey: f32,
    /// Factor sobre la línea del borde.
    pub edge: f32,
}

/// Con menos, la tinta deja de leerse sobre un fondo del color contrario.
pub const OPACITY: Range = Range {
    min: 0.62,
    max: 1.0,
    step: 0.02,
};
pub const GREY: Range = Range {
    min: 0.0,
    max: 0.12,
    step: 0.01,
};
pub const EDGE: Range = Range {
    min: 0.0,
    max: 3.0,
    step: 0.1,
};

/// Lo de un archivo a medias; cada estilo pone lo suyo en `defaults`.
impl Default for SolidPrefs {
    fn default() -> Self {
        Self::defaults(Style::Classic)
    }
}

impl SolidPrefs {
    pub fn defaults(style: Style) -> Self {
        Self {
            opacity: look_for(style).ground.a,
            grey: 0.0,
            edge: 1.0,
        }
    }

    /// Cómo pinta `style` con estos ajustes.
    pub fn look(&self, style: Style) -> Look {
        let base = *look_for(style);
        let far = if base.light { Color::black(1.0) } else { Color::white(1.0) };
        let ground = if self.grey > 0.0 {
            Color::lerp(base.ground.with_alpha(1.0), far, self.grey)
        } else {
            base.ground
        };
        Look {
            ground: ground.with_alpha(self.opacity),
            border: base.border.with_alpha((base.border.a * self.edge).min(1.0)),
            ..base
        }
    }

    /// Cada número dentro de su rango; lo que no es un número, el de serie.
    pub fn clamped(self, style: Style) -> Self {
        let d = Self::defaults(style);
        let fit = |v: f32, r: Range, serie: f32| if v.is_finite() { r.clamp(v) } else { serie };
        Self {
            opacity: fit(self.opacity, OPACITY, d.opacity),
            grey: fit(self.grey, GREY, d.grey),
            edge: fit(self.edge, EDGE, d.edge),
        }
    }

    pub fn same_look(&self, o: &Self) -> bool {
        near(self.opacity, o.opacity, OPACITY) && near(self.grey, o.grey, GREY) && near(self.edge, o.edge, EDGE)
    }
}

/// Iguales para el deslizador, que va a pasos.
fn near(a: f32, b: f32, r: Range) -> bool {
    (a - b).abs() < r.step * 0.5
}

/// Lo que cambia de un cristal su aspecto, sin el lado claro u oscuro ni el
/// rendimiento, que una combinación no toca.
pub fn same_glass(a: &GlassPrefs, b: &GlassPrefs) -> bool {
    near(a.blur, b.blur, BLUR)
        && near(a.see_through, b.see_through, SEE_THROUGH)
        && near(a.lens, b.lens, LENS)
        && near(a.rim, b.rim, RIM)
        && near(a.dispersion, b.dispersion, DISPERSION)
        && near(a.saturation, b.saturation, SATURATION)
        && near(a.shadow, b.shadow, SHADOW)
}

/// El aspecto de `look` con el lado y el rendimiento de `own`.
pub fn with_glass_look(own: &GlassPrefs, look: &GlassPrefs) -> GlassPrefs {
    GlassPrefs {
        mode: own.mode,
        fluency: own.fluency,
        blur_quality: own.blur_quality,
        freeze_in_rest: own.freeze_in_rest,
        ..*look
    }
}

const STANDARD: Text = Text::new("Estándar", "Standard");
const CLEAR: Text = Text::new("Transparente", "Clear");
const OUTLINE: Text = Text::new("Contorno", "Outline");

/// Las combinaciones de un cristal; la primera, la de serie.
pub fn glass_presets(style: Style) -> [(Text, GlassPrefs); 4] {
    let d = GlassPrefs::defaults(style);
    // Desenfoque, transparencia, lupa, borde, arcoíris, color y sombra.
    let p = |v: [f32; 7]| GlassPrefs {
        blur: v[0],
        see_through: v[1],
        lens: v[2],
        rim: v[3],
        dispersion: v[4],
        saturation: v[5],
        shadow: v[6],
        ..d
    };
    if style == Style::Frost {
        [
            (STANDARD, d),
            (Text::new("Tranquilo", "Calm"), p([1.85, 0.42, 0.0, 0.55, 0.0, 1.12, 0.65])),
            (CLEAR, p([0.6, 0.78, 0.0, 1.0, 0.0, 1.3, 1.0])),
            (Text::new("Vivo", "Vivid"), p([1.3, 0.68, 0.0, 1.5, 0.0, 1.95, 1.0])),
        ]
    } else {
        [
            (STANDARD, d),
            (Text::new("Tranquilo", "Calm"), p([1.8, 0.66, 0.6, 0.7, 0.0, 1.3, 0.8])),
            (CLEAR, p([0.5, 0.92, 1.0, 1.0, 0.015, 1.4, 0.8])),
            (Text::new("Prisma", "Prism"), p([0.8, 0.84, 1.15, 1.5, 0.07, 1.9, 1.0])),
        ]
    }
}

/// Las combinaciones de un estilo sin cristal; la primera, la de serie.
pub fn solid_presets(style: Style) -> [(Text, SolidPrefs); 4] {
    let d = SolidPrefs::defaults(style);
    let p = |opacity, grey, edge| SolidPrefs { opacity, grey, edge };
    match style {
        Style::Smoke => [
            (STANDARD, d),
            (CLEAR, p(0.62, 0.0, 1.0)),
            (Text::new("Profundo", "Deep"), p(0.86, 0.0, 0.6)),
            (OUTLINE, p(0.70, 0.0, 2.6)),
        ],
        Style::Light => [
            (STANDARD, d),
            (CLEAR, p(0.80, 0.0, 1.0)),
            (Text::new("Papel", "Paper"), p(1.0, 0.06, 1.0)),
            (OUTLINE, p(0.96, 0.0, 3.0)),
        ],
        _ => [
            (STANDARD, d),
            (Text::new("Grafito", "Graphite"), p(1.0, 0.10, 1.0)),
            (Text::new("Sin borde", "No edge"), p(1.0, 0.0, 0.0)),
            (OUTLINE, p(1.0, 0.0, 3.0)),
        ],
    }
}

/// Lo que enseña un deslizador: por dónde va de su recorrido; la opacidad ya
/// es un porcentaje.
pub fn shown_percent(value: f32, r: Range) -> u32 {
    if r == OPACITY {
        return (value * 100.0).round() as u32;
    }
    (((value - r.min) / (r.max - r.min)).clamp(0.0, 1.0) * 100.0).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::contrast;

    const SOLID: [Style; 3] = [Style::Classic, Style::Smoke, Style::Light];

    #[test]
    fn the_standard_ones_paint_as_before() {
        for s in SOLID {
            assert_eq!(SolidPrefs::defaults(s).look(s), *look_for(s), "{s:?}");
            assert_eq!(solid_presets(s)[0].1, SolidPrefs::defaults(s));
        }
        for s in [Style::Frost, Style::Liquid] {
            assert_eq!(glass_presets(s)[0].1, GlassPrefs::defaults(s));
        }
    }

    #[test]
    fn presets_differ_and_stay_in_range() {
        for s in SOLID {
            let all = solid_presets(s);
            for (i, (_, a)) in all.iter().enumerate() {
                assert_eq!(*a, a.clamped(s));
                assert_eq!(all.iter().position(|(_, b)| a.same_look(b)), Some(i), "{s:?} {i}");
            }
        }
        for s in [Style::Frost, Style::Liquid] {
            let all = glass_presets(s);
            for (i, (_, a)) in all.iter().enumerate() {
                assert_eq!(*a, a.clamped(s));
                assert_eq!(all.iter().position(|(_, b)| same_glass(a, b)), Some(i), "{s:?} {i}");
            }
        }
    }

    #[test]
    fn ink_reads_at_every_extreme() {
        for s in SOLID {
            for opacity in [OPACITY.min, OPACITY.max] {
                for grey in [GREY.min, GREY.max] {
                    let l = SolidPrefs { opacity, grey, edge: 1.0 }.look(s);
                    for back in [0.0, 1.0] {
                        let on = |v: f32| v * opacity + back * (1.0 - opacity);
                        let c = contrast([on(l.ground.r), on(l.ground.g), on(l.ground.b)], [l.ink.r, l.ink.g, l.ink.b]);
                        assert!(c >= 4.5, "{s:?} {opacity} {grey} sobre {back}: {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_preset_keeps_the_side_and_the_performance() {
        use crate::glass_prefs::{Fluency, GlassMode};
        let own = GlassPrefs {
            mode: GlassMode::Light,
            fluency: Fluency::Saver,
            freeze_in_rest: false,
            ..GlassPrefs::defaults(Style::Frost)
        };
        let look = glass_presets(Style::Frost)[2].1;
        let got = with_glass_look(&own, &look);
        assert!(same_glass(&got, &look));
        assert_eq!((got.mode, got.fluency, got.freeze_in_rest), (own.mode, own.fluency, false));
    }

    #[test]
    fn the_percentage_is_where_the_knob_is() {
        assert_eq!(shown_percent(0.62, OPACITY), 62);
        assert_eq!(shown_percent(EDGE.min, EDGE), 0);
        assert_eq!(shown_percent(EDGE.max, EDGE), 100);
        assert_eq!(shown_percent(1.5, EDGE), 50);
    }
}
