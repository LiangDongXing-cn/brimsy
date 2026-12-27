//! Dibuja la mascota (spec de avisos y HUDs, 5.3; D101) sobre el cuerpo del
//! notch cerrado, de 150×30. "Bolitas" son dos ojos redondos con pupila y
//! mofletes en el coral del Pomodoro, en arco al dormir y al saludar. Las
//! demás ponen otra cara a la misma `Pose`, así que todas saben hacer lo
//! mismo.

mod bolitas;
mod buh;
mod extras;
mod michi;
mod pixel;

use std::cell::Cell;

use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::ui::Ui;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{Extra, Pose};
use notchi_core::settings::{MascotKind, MascotLook, MascotTint};
use notchi_core::svgpath::Seg;
use windows::Foundation::Numerics::Matrix3x2;

/// Distancia de cada ojo al centro, radio del ojo y de la pupila (dp).
const EYE_DX: f32 = 12.0;
const EYE_R: f32 = 5.3;
const PUPIL_R: f32 = 2.4;
/// Desplazamiento de la pupila: el de reposo y el de mirar a un lado.
const PUPIL_DX: f32 = 0.7;
const LOOK_DX: f32 = 1.3;
/// Mofletes: distancia al centro, bajada y tamaño.
const CHEEK_DX: f32 = 23.0;
const CHEEK_DY: f32 = 6.0;
const CHEEK_W: f32 = 5.4;
const CHEEK_H: f32 = 3.0;
/// Grosor de los ojos en arco y del ojo cerrado en un parpadeo.
const ARC_W: f32 = 1.8;

/// Lo que se desplaza la pupila hacia arriba o hacia abajo.
const LOOK_DY: f32 = 1.4;
/// La boca abierta, bajo los ojos.
const MOUTH_DY: f32 = 7.5;
const MOUTH_W: f32 = 6.0;
const MOUTH_H: f32 = 7.0;
/// Lo que baja para esconderse del todo, en altos del notch; las que son más
/// altas que dos ojos, algo más.
const HIDE: f32 = 0.8;
const HIDE_TALL: f32 = 0.95;
/// Dónde va lo que la acompaña, a un lado de la cara, y su tamaño.
const EXTRA_DX: f32 = 38.0;
const EXTRA_D: f32 = 10.0;

/// Un ojo cerrado: una línea que se curva hasta ◠ (`bend` 1) o ‿ (-1). Los
/// dos arcos son de un círculo de radio 6 cuyo centro queda fuera del ojo.
/// Con `k`, todo eso a escala.
fn draw_lid(ui: &mut Ui, eye: Point, bend: f32, ink: Color, k: f32) {
    let half = 5.1 * k;
    let sag = 2.8 * k * bend.abs();
    let width = ARC_W * k.max(0.75);
    if sag < 0.15 {
        ui.c.line(Point::new(eye.x - half, eye.y), Point::new(eye.x + half, eye.y), ink, width);
        return;
    }
    let r = (half * half + sag * sag) / (2.0 * sag);
    let sweep = 2.0 * (half / r).min(1.0).asin() / std::f32::consts::TAU;
    let (from, side) = if bend > 0.0 {
        (1.0 - sweep / 2.0, 1.0)
    } else {
        (0.5 - sweep / 2.0, -1.0)
    };
    // El punto más alto (o más bajo) queda a 1,5 dp del centro del ojo.
    let center = Point::new(eye.x, eye.y + side * (r - 1.5 * k * bend.abs()));
    ui.c.arc(center, r, from, sweep, ink, width);
}

/// Un ojo mareado, a escala `k`: se abre ya en espiral.
fn draw_spiral(ui: &mut Ui, eye: Point, turns: f32, ink: Color, k: f32) {
    ui.c.arc(eye, 4.8 * k, turns.fract(), 0.7, ink, 1.4);
    ui.c.arc(eye, 2.2 * k, (turns + 0.45).fract(), 0.6, ink, 1.3);
}

/// Una ceja, más alta por dentro: preocupación. `side` es -1 o 1.
fn draw_brow(ui: &mut Ui, at: Point, side: f32, ink: Color, k: f32) {
    let (out, inside) = (at.x + side * 3.5 * k, at.x - side * 3.5 * k);
    ui.c.line(Point::new(inside, at.y - 1.5 * k), Point::new(out, at.y + 0.8 * k), ink, 1.4);
}

thread_local! {
    /// La que eligió el usuario.
    static CHOSEN: Cell<(MascotKind, MascotTint)> = const { Cell::new((MascotKind::Bolitas, MascotTint::Own)) };
}

/// Cuál es la mascota. Se dice una vez por fotograma y no a cada uno que la
/// dibuja (el notch, un aviso): no tienen por qué saber que hay varias.
pub fn choose(look: &MascotLook) {
    CHOSEN.set((look.kind, look.tint));
}

/// El color; `None`, los suyos de siempre.
pub fn tint_color(tint: MascotTint) -> Option<Color> {
    Some(match tint {
        MascotTint::Own => return None,
        MascotTint::White => Color::white(0.96),
        MascotTint::Orange => Color::hex(0xFF8A3D),
        MascotTint::Yellow => Color::hex(0xFFD24A),
        MascotTint::Green => Color::hex(0x4FD582),
        MascotTint::Blue => Color::hex(0x5AAEFF),
        MascotTint::Purple => Color::hex(0xB28DFF),
        MascotTint::Pink => Color::hex(0xFF85BC),
    })
}

/// El segundo color, para que no sea toda del mismo: los ojos de Pixel, el
/// lazo de Buh. Contrasta con el primero.
fn accent(tint: MascotTint) -> Color {
    Color::hex(match tint {
        MascotTint::Own | MascotTint::Orange => 0x64D2FF,
        MascotTint::White | MascotTint::Purple => 0x6FE8B7,
        MascotTint::Yellow => 0xB28DFF,
        MascotTint::Green | MascotTint::Blue => 0xFFD24A,
        MascotTint::Pink => 0x8FE3FF,
    })
}

/// Lo pequeño que en las de siempre es coral: con un color parecido, amarillo.
fn spark(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xFFD24A),
        _ => palette::FOCUS,
    }
}

/// Los mofletes de Buh, sobre su propio color.
fn blush(tint: MascotTint) -> Color {
    match tint {
        MascotTint::Orange | MascotTint::Pink => Color::hex(0xD63A2B),
        _ => palette::FOCUS,
    }
}

/// Dibuja a la mascota ladeada y estirada como diga `pose`. Se estira desde
/// la barbilla: lo que pesa se queda abajo.
pub fn draw_mascot(ui: &mut Ui, body: Rect, pose: Pose) {
    let (kind, tint) = CHOSEN.get();
    draw_look(ui, body, pose, kind, tint);
}

/// Como `draw_mascot`, con la que se diga (las miniaturas de los ajustes).
pub fn draw_look(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if let Some((extra, t)) = pose.extra {
        let shown = pose.extra_on * if extra.stays() { 1.0 - pose.hidden } else { 1.0 };
        extras::draw(ui, body.center(), extra, t, shown);
    }
    if pose.hidden > 0.0 {
        // Asomada al borde de abajo: lo que queda fuera del notch no se ve.
        ui.c.clip(body);
        let hide = if kind == MascotKind::Bolitas { HIDE } else { HIDE_TALL };
        let low = body.offset(0.0, hide * body.h * pose.hidden);
        draw_turned(ui, low, pose, kind, tint);
        ui.c.unclip();
    } else {
        draw_turned(ui, body, pose, kind, tint);
    }
}

fn draw_turned(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    if pose.tilt == 0.0 && pose.stretch == 0.0 {
        return draw_face(ui, body, pose, kind, tint);
    }
    let prev = ui.c.save_transform();
    let base = Point::new(body.center().x + pose.sway, body.center().y + CHEEK_DY + 2.0);
    let (sin, cos) = pose.tilt.to_radians().sin_cos();
    let (sx, sy) = (1.0 - 0.7 * pose.stretch, 1.0 + pose.stretch);
    let turn = Matrix3x2 {
        M11: sx * cos,
        M12: sx * sin,
        M21: -sy * sin,
        M22: sy * cos,
        M31: base.x - base.x * sx * cos + base.y * sy * sin,
        M32: base.y - base.x * sx * sin - base.y * sy * cos,
    };
    ui.c.restore_transform(turn * prev);
    draw_face(ui, body, pose, kind, tint);
    ui.c.restore_transform(prev);
}

fn draw_face(ui: &mut Ui, body: Rect, pose: Pose, kind: MascotKind, tint: MascotTint) {
    let c = Point::new(body.center().x + pose.sway, body.center().y + pose.bob);
    match kind {
        MascotKind::Bolitas => bolitas::draw(ui, c, pose, tint),
        MascotKind::Michi => michi::draw(ui, c, pose, tint),
        MascotKind::Pixel => pixel::draw(ui, c, pose, tint),
        MascotKind::Buh => buh::draw(ui, c, pose, tint),
    }
    if pose.asleep > 0.99 {
        let st = TextStyle::new(8.0).color(Color::white(0.6));
        ui.c.text("z", Rect::new(c.x + 28.0, body.y + 1.0, 8.0, 10.0), &st);
    }
}
