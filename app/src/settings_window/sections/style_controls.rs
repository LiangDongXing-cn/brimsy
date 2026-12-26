//! Los ajustes del estilo elegido en Apariencia, debajo de las miniaturas:
//! unas combinaciones hechas y, plegado en "Avanzado", todo lo demás (D133).
//! Cada estilo guarda lo suyo; los deslizadores mueven el notch en directo
//! mientras se arrastran.

use super::{switch_row, Panel, LINK_W, SEGMENTED_W, SLIDER_W};
use crate::gfx::TextStyle;
use crate::settings_window::controls::{link_button, row, segmented, slider_live, Ctl, Own};
use crate::ui::{wid, Ui};
use notchi_core::geom::{Color, Rect};
use notchi_core::glass_prefs::{
    BlurQuality, Fluency, GlassMode, GlassPrefs, Range, BLUR, DISPERSION, LENS, RIM, SATURATION, SEE_THROUGH, SHADOW,
};
use notchi_core::i18n::Text;
use notchi_core::settings::{Settings, Style};
use notchi_core::settings_layout::RowKind;
use notchi_core::style_presets::{
    glass_presets, same_glass, shown_percent, solid_presets, with_glass_look, SolidPrefs, EDGE, GREY, OPACITY,
};
use notchi_core::t;

/// Un deslizador: su título, su rango y qué campo mueve.
struct Knob<P: 'static> {
    key: &'static str,
    title: Text,
    /// Qué cambia al moverlo.
    help: Text,
    range: Range,
    field: fn(&mut P) -> &mut f32,
}

const GLASS: [Knob<GlassPrefs>; 7] = [
    Knob {
        key: "set.glass.blur",
        help: Text::new(
            "Cuánto se difumina lo que hay detrás del notch. Con más, el texto se lee mejor.",
            "How much what is behind the notch blurs. With more, the text is easier to read.",
        ),
        title: Text::new("Desenfoque", "Blur"),
        range: BLUR,
        field: |p| &mut p.blur,
    },
    Knob {
        key: "set.glass.see_through",
        help: Text::new(
            "Cuánto se ve lo de detrás. Con menos, el cristal es más oscuro y el texto destaca más.",
            "How much of what is behind shows. With less, the glass is darker and the text stands out more.",
        ),
        title: Text::new("Transparencia", "Transparency"),
        range: SEE_THROUGH,
        field: |p| &mut p.see_through,
    },
    Knob {
        key: "set.glass.lens",
        help: Text::new(
            "El borde dobla lo que hay detrás, como el canto de una lupa.",
            "The edge bends what is behind it, like the rim of a magnifying glass.",
        ),
        title: Text::new("Lupa del borde", "Edge lens"),
        range: LENS,
        field: |p| &mut p.lens,
    },
    Knob {
        key: "set.glass.rim",
        help: Text::new(
            "La línea de luz que recorre el borde.",
            "The line of light that runs along the edge.",
        ),
        title: Text::new("Brillo del borde", "Edge highlight"),
        range: RIM,
        field: |p| &mut p.rim,
    },
    Knob {
        key: "set.glass.dispersion",
        help: Text::new(
            "Separa un poco los colores en el borde, como un prisma.",
            "Splits the colors a little at the edge, like a prism.",
        ),
        title: Text::new("Arcoíris del borde", "Edge rainbow"),
        range: DISPERSION,
        field: |p| &mut p.dispersion,
    },
    Knob {
        key: "set.glass.saturation",
        help: Text::new(
            "Lo vivos que se ven a través del cristal los colores de detrás.",
            "How vivid the colors behind look through the glass.",
        ),
        title: Text::new("Color", "Color"),
        range: SATURATION,
        field: |p| &mut p.saturation,
    },
    Knob {
        key: "set.glass.shadow",
        help: Text::new(
            "La sombra que deja el notch sobre lo de detrás.",
            "The shadow the notch casts on what is behind it.",
        ),
        title: Text::new("Sombra", "Shadow"),
        range: SHADOW,
        field: |p| &mut p.shadow,
    },
];

const SOLID: [Knob<SolidPrefs>; 3] = [
    Knob {
        key: "set.solid.opacity",
        help: Text::new(
            "Cuánto tapa el notch lo que tiene detrás.",
            "How much the notch covers what is behind it.",
        ),
        title: Text::new("Opacidad", "Opacity"),
        range: OPACITY,
        field: |p| &mut p.opacity,
    },
    Knob {
        key: "set.solid.grey",
        help: Text::new(
            "Acerca el fondo al gris, para que no sea tan negro o tan blanco.",
            "Moves the background towards grey, so it is less black or less white.",
        ),
        title: Text::new("Gris", "Grey"),
        range: GREY,
        field: |p| &mut p.grey,
    },
    Knob {
        key: "set.solid.edge",
        help: Text::new("La línea fina que recorre el borde.", "The thin line that runs along the edge."),
        title: Text::new("Línea del borde", "Edge line"),
        range: EDGE,
        field: |p| &mut p.edge,
    },
];

const MODES: [GlassMode; 3] = [GlassMode::Auto, GlassMode::Dark, GlassMode::Light];
const FLUENCIES: [Fluency; 4] = [Fluency::Saver, Fluency::Normal, Fluency::High, Fluency::Max];
const QUALITIES: [BlurQuality; 3] = [BlurQuality::Fast, BlurQuality::Balanced, BlurQuality::Best];

/// Alto de cada deslizador y de la explicación del señalado, al pie.
const KNOB_H: f32 = 44.0;
const HELP_H: f32 = 40.0;
/// Lo que ocupa el porcentaje, a la izquierda del deslizador.
const PERCENT_W: f32 = 48.0;

/// Las combinaciones y lo avanzado del estilo elegido.
pub(super) fn draw(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let paused = s.glass_paused();
    if paused {
        let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
        let slot = row(
            ui,
            rows[0],
            None,
            t!("El cristal está apagado", "The glass is off"),
            Some(t!(
                "El notch sale en las capturas, y el cristal no puede",
                "The notch shows in screenshots, and glass can't do that"
            )),
            LINK_W,
            ctl.c(),
        );
        if link_button(ui, ctl, wid("set.glass.on"), slot, t!("Encender", "Turn on")) {
            s.hide_in_capture = true;
        }
    }
    // Sin cristal nada de esto se vería: tenue, hasta que se encienda.
    ctl.enable(ui, !paused);
    if s.style.is_glass() {
        glass(ui, ctl, p, s);
    } else {
        solid(ui, ctl, p, s);
    }
    ctl.enable(ui, true);
}

fn glass(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let style = s.style;
    let Some(mut prefs) = s.glass_prefs(style).copied() else { return };
    let mut preview = None;
    let presets = glass_presets(style);
    let own = match ctl.own.get(&style) {
        Some(Own::Glass(g)) => Some(*g),
        _ => None,
    };
    let at = presets.iter().position(|(_, g)| same_glass(g, &prefs));
    let picked = tiles(ui, ctl, p, presets.map(|(n, _)| n), at, own.is_some(), |ui, i, r| {
        let g = match i {
            Some(i) => presets[i].1,
            None if at.is_none() => prefs,
            None => own.unwrap_or(prefs),
        };
        let fill = if style == Style::Frost { 0.2 } else { 0.1 };
        let tint = Color::rgba(fill, fill * 0.9, fill * 1.4, ((1.0 - g.see_through) * 1.5).clamp(0.1, 0.92));
        sample(ui, r, tint, Color::white((0.3 * g.rim).min(0.9)), Color::white(1.0), g.saturation);
    });
    if let Some(i) = picked {
        if at.is_none() {
            ctl.own.insert(style, Own::Glass(prefs));
        }
        let look = i.map(|i| presets[i].1).or(own);
        prefs = look.map_or(prefs, |l| with_glass_look(&prefs, &l));
    }

    let rows = p.card(ui, ctl, &[RowKind::TwoLine]);
    let sub = t!("Automático mira lo que hay detrás", "Automatic looks at what is behind it");
    let slot = row(ui, rows[0], None, t!("Modo", "Mode"), Some(sub), SEGMENTED_W, ctl.c());
    let mode = MODES.iter().position(|m| *m == prefs.mode).unwrap_or(0);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.glass.mode"),
        slot,
        &[t!("Automático", "Automatic"), t!("Oscuro", "Dark"), t!("Claro", "Light")],
        mode,
    ) {
        prefs.mode = MODES[i];
    }

    advanced(ui, ctl, p, |ui, ctl, p| {
        preview = knobs(ui, ctl, p, &GLASS, &mut prefs);
        performance(ui, ctl, p, &mut prefs);
    });

    if let Some(target) = s.glass_prefs_mut(style) {
        *target = prefs;
    }
    if let Some(live) = preview {
        let mut shown = s.clone();
        if let Some(target) = shown.glass_prefs_mut(style) {
            *target = live;
        }
        ctl.preview = Some(shown);
    }
}

fn solid(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, s: &mut Settings) {
    let style = s.style;
    let Some(mut prefs) = s.solid_prefs(style).copied() else { return };
    let mut preview = None;
    let presets = solid_presets(style);
    let own = match ctl.own.get(&style) {
        Some(Own::Solid(o)) => Some(*o),
        _ => None,
    };
    let at = presets.iter().position(|(_, o)| o.same_look(&prefs));
    let picked = tiles(ui, ctl, p, presets.map(|(n, _)| n), at, own.is_some(), |ui, i, r| {
        let o = match i {
            Some(i) => presets[i].1,
            None if at.is_none() => prefs,
            None => own.unwrap_or(prefs),
        };
        let l = o.look(style);
        // En pequeño, la línea del borde se ve algo más de lo que es.
        let line = l.paint(l.border);
        sample(ui, r, l.ground, line.with_alpha((line.a * 1.6).min(1.0)), l.ink, 1.0);
    });
    if let Some(i) = picked {
        if at.is_none() {
            ctl.own.insert(style, Own::Solid(prefs));
        }
        prefs = i.map(|i| presets[i].1).or(own).unwrap_or(prefs);
    }
    advanced(ui, ctl, p, |ui, ctl, p| preview = knobs(ui, ctl, p, &SOLID, &mut prefs));

    if let Some(target) = s.solid_prefs_mut(style) {
        *target = prefs;
    }
    if let Some(live) = preview {
        let mut shown = s.clone();
        if let Some(target) = shown.solid_prefs_mut(style) {
            *target = live;
        }
        ctl.preview = Some(shown);
    }
}

/// Las combinaciones de un estilo. Con algo movido a mano sale una más, "A su
/// gusto", que vuelve a lo suyo tras probar otra. Devuelve la que se elige
/// (`Some(None)`, la suya).
fn tiles(
    ui: &mut Ui,
    ctl: &mut Ctl,
    p: &mut Panel,
    names: [Text; 4],
    at: Option<usize>,
    has_own: bool,
    mut paint: impl FnMut(&mut Ui, Option<usize>, Rect),
) -> Option<Option<usize>> {
    let title = t!("Combinación", "Preset");
    p.header(ui, ctl, title);
    let mut shown: Vec<&str> = names.iter().map(|n| n.get()).collect();
    if at.is_none() || has_own {
        shown.push(t!("Personalizado", "Custom"));
    }
    let preset = |i: usize| (i < names.len()).then_some(i);
    let chosen = at.unwrap_or(names.len());
    p.tiles(ui, ctl, ("set.style.preset", title), &shown, chosen, |ui, i, r| {
        paint(ui, preset(i), r)
    })
    .map(preset)
}

/// Una muestra: el notch abierto con ese fondo, sobre un fondo de colores.
fn sample(ui: &mut Ui, r: Rect, ground: Color, edge: Color, ink: Color, vivid: f32) {
    let c = |hex: u32| {
        let c = Color::hex(hex);
        let l = c.luminance();
        let v = |x: f32| (l + (x - l) * (0.6 + 0.4 * vivid)).clamp(0.0, 1.0);
        Color::rgba(v(c.r), v(c.g), v(c.b), 1.0)
    };
    ui.c.clip(r);
    ui.c.fill_rrect(r, 8.0, c(0x4A3F7A));
    let dot = |x: f32, y: f32| notchi_core::geom::Point::new(r.x + r.w * x, r.y + r.h * y);
    ui.c.fill_circle(dot(0.2, 0.45), r.h * 0.6, c(0xFF8A3D).with_alpha(0.9));
    ui.c.fill_circle(dot(0.85, 0.35), r.h * 0.6, c(0x2FD3C0).with_alpha(0.8));
    let n = Rect::new(r.x + r.w * 0.16, r.y - 6.0, r.w * 0.68, r.h * 0.62 + 6.0);
    ui.c.fill_rrect(n, 9.0, ground);
    ui.c.stroke_rrect(n.inset(0.5, 0.5), 8.5, edge, 1.0);
    for (y, w, a) in [(9.0, 0.5, 0.95), (15.0, 0.3, 0.55)] {
        ui.c.fill_rrect(Rect::new(n.x + 9.0, r.y + y, n.w * w, 3.0), 1.5, ink.with_alpha(a));
    }
    ui.c.unclip();
}

/// Lo que casi nadie necesita tocar, plegado.
fn advanced(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, body: impl FnOnce(&mut Ui, &mut Ctl, &mut Panel)) {
    p.fold(
        ui,
        ctl,
        "set.style.advanced",
        t!("Avanzado", "Advanced"),
        t!("Ajuste cada detalle a su gusto", "Fine-tune every detail yourself"),
        body,
    );
}

/// Los deslizadores, juntos en una tarjeta, con la explicación del que se
/// señala al pie. Devuelve los ajustes provisionales mientras se arrastra uno.
fn knobs<P: Copy>(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, all: &[Knob<P>], prefs: &mut P) -> Option<P> {
    let c = ctl.c();
    let card = p.free_card(ui, ctl, KNOB_H * all.len() as f32 + HELP_H + 8.0);
    let mut preview = None;
    let mut told = None;
    for (i, k) in all.iter().enumerate() {
        let r = Rect::new(card.x, card.y + 4.0 + i as f32 * KNOB_H, card.w, KNOB_H);
        crate::settings_window::search::note(&k.title, Some(&k.help), r);
        if ui.input.mouse.is_some_and(|m| r.contains(m)) {
            told = Some(k.help);
        }
        let value = *(k.field)(prefs);
        let slider = Rect::new(r.right() - 18.0 - SLIDER_W, r.y, SLIDER_W, r.h);
        let out = slider_live(ui, ctl, wid(k.key), slider, value, (k.range.min, k.range.max, k.range.step));
        if let Some(v) = out.done {
            *(k.field)(prefs) = v;
        }
        if let Some(v) = out.held {
            let mut live = *prefs;
            *(k.field)(&mut live) = v;
            preview = Some(live);
            told = Some(k.help);
        }
        let percent = Rect::new(slider.x - PERCENT_W, r.y, PERCENT_W - 6.0, r.h);
        let title = Rect::new(r.x + 18.0, r.y, percent.x - r.x - 22.0, r.h);
        ui.c.text(&k.title, title, &TextStyle::new(14.0).color(c.text));
        let shown = notchi_core::i18n::percent(shown_percent(out.held.or(out.done).unwrap_or(value), k.range));
        ui.c.text(&shown, percent, &TextStyle::new(12.0).color(c.text2).tabular().right());
    }
    let foot = Rect::new(card.x, card.bottom() - HELP_H, card.w, HELP_H);
    ui.c.fill_rect(Rect::new(foot.x + 1.0, foot.y, foot.w - 2.0, 1.0), c.border);
    let help = told.map_or(
        t!(
            "Señale un ajuste para ver qué cambia.",
            "Point at a setting to see what it changes."
        ),
        |h| h.get(),
    );
    let st = TextStyle::new(12.0).color(c.text2);
    ui.c.text(help, Rect::new(foot.x + 18.0, foot.y, foot.w - 36.0, foot.h), &st);
    preview
}

/// Cada cuánto copia lo de detrás, y con qué finura.
fn performance(ui: &mut Ui, ctl: &mut Ctl, p: &mut Panel, prefs: &mut GlassPrefs) {
    p.header(ui, ctl, t!("Rendimiento del cristal", "Glass performance"));
    let more = [t!("El cristal copia lo que hay detrás una y otra vez. Más a menudo se ve mejor cuando algo se mueve ahí, como un vídeo, pero la tarjeta gráfica trabaja más. En un portátil con batería, «Ahorro» alarga la carga.", "The glass copies what is behind it over and over. More often looks better when something moves there, like a video, but the graphics card works harder. On a laptop on battery, Saver makes the charge last longer.")];
    let rows = p.card_told(ui, ctl, &[RowKind::TwoLine; 3], &more);
    let sub = t!("Cada cuánto sigue a lo que hay detrás", "How often it follows what is behind it");
    let slot = row(ui, rows[0], None, t!("Fluidez", "Smoothness"), Some(sub), SEGMENTED_W, ctl.c());
    let at = FLUENCIES.iter().position(|f| *f == prefs.fluency).unwrap_or(1);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.glass.fluency"),
        slot,
        &[
            t!("Ahorro", "Saver"),
            t!("Normal", "Normal"),
            t!("Alta", "High"),
            t!("Máxima", "Maximum"),
        ],
        at,
    ) {
        prefs.fluency = FLUENCIES[i];
    }
    let slot = row(
        ui,
        rows[1],
        None,
        t!("Calidad del desenfoque", "Blur quality"),
        Some(t!(
            "Más fina, más trabajo para la gráfica",
            "Finer means more work for the graphics card"
        )),
        SEGMENTED_W,
        ctl.c(),
    );
    let at = QUALITIES.iter().position(|q| *q == prefs.blur_quality).unwrap_or(1);
    if let Some(i) = segmented(
        ui,
        ctl,
        wid("set.glass.quality"),
        slot,
        &[t!("Rápida", "Fast"), t!("Equilibrada", "Balanced"), t!("Máxima", "Best")],
        at,
    ) {
        prefs.blur_quality = QUALITIES[i];
    }
    switch_row(
        ui,
        ctl,
        rows[2],
        "set.glass.freeze",
        None,
        t!("Congelar en reposo", "Freeze when idle"),
        Some(t!(
            "Con la mascota dormida, el cristal se queda quieto y gasta casi nada",
            "While the mascot sleeps, the glass stays still and uses almost nothing"
        )),
        &mut prefs.freeze_in_rest,
    );
}
