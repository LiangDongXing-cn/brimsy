//! Lo que se pone la mascota: unas gafas de sol o unos auriculares. Cada una
//! tiene los ojos y la cabeza en su sitio, y de ahí salen sus medidas.

use super::*;
use notchi_core::mascot::Wear;

/// Dónde tiene cada una lo que hace falta, desde el centro de la cara (dp).
pub struct Frame {
    /// Los ojos: a qué distancia del centro, a qué altura y lo que se mueven
    /// al mirar a un lado y abajo.
    eye: (f32, f32),
    turn: (f32, f32),
    /// Media lente, de ancho y de alto.
    lens: (f32, f32),
    /// Las orejas: a qué distancia y a qué altura.
    ear: (f32, f32),
    /// Lo más alto de la cabeza, y la boca.
    pub top: f32,
    pub mouth: f32,
}

pub fn frame_of(kind: MascotKind) -> Frame {
    let f = |eye, turn, lens, ear, top, mouth| Frame {
        eye,
        turn,
        lens,
        ear,
        top,
        mouth,
    };
    match kind {
        MascotKind::Bolitas => f((12.0, -1.0), (0.0, 0.0), (7.2, 5.2), (23.4, 1.0), -9.4, 6.5),
        MascotKind::Michi => f((9.8, 2.8), (0.0, 0.0), (6.4, 4.8), (17.5, 2.6), -8.4, 9.0),
        MascotKind::Pixel => f((9.0, 0.8), (2.4, 1.6), (6.2, 4.6), (22.6, 1.6), -8.0, 7.5),
        MascotKind::Buh => f((4.7, -2.0), (2.6, 1.8), (4.3, 3.4), (12.6, -1.0), -11.4, 3.4),
        MascotKind::Kero => f((10.2, -2.8), (0.0, 0.0), (6.4, 4.8), (17.0, 4.0), -9.0, 5.7),
        MascotKind::Ollie => f((6.2, 1.2), (2.1, 1.1), (5.6, 4.6), (14.6, 2.4), -7.4, 6.4),
        MascotKind::Nimbi => f((5.8, 2.4), (2.4, 1.2), (5.0, 3.8), (18.2, 2.8), -9.8, 6.2),
        MascotKind::Puas => f((5.0, 3.4), (1.8, 1.0), (4.5, 3.6), (13.4, 3.6), -10.6, 8.8),
        MascotKind::Pinza => f((6.6, -4.2), (1.4, 0.0), (5.4, 4.0), (13.2, 4.0), -8.4, 6.0),
        MascotKind::Bibi => f((5.0, -0.1), (2.0, 1.2), (4.5, 3.6), (13.2, 0.8), -7.4, 3.3),
    }
}

/// Las que tienen algo en lo alto de la cabeza (orejas, antenas, ojos): la
/// diadema les pasa por detrás.
fn band_behind(kind: MascotKind) -> bool {
    use MascotKind::*;
    matches!(kind, Michi | Pixel | Kero | Pinza | Bibi)
}

/// Dónde está a medio poner: baja desde encima de la cabeza (`k` 0) a su sitio
/// (`k` 1). Y cuánto se ve.
fn coming(c: Point, k: f32) -> (Point, f32) {
    let k = k.clamp(0.0, 1.0);
    (Point::new(c.x, c.y - 12.0 * (1.0 - k)), (k * 2.5).min(1.0))
}

/// Lo que va por detrás de la cara; antes que ella.
pub fn draw_behind(ui: &mut Ui, c: Point, kind: MascotKind, wear: Wear, k: f32) {
    if wear == Wear::Headphones && band_behind(kind) {
        let (c, shown) = coming(c, k);
        draw_band(ui, c, &frame_of(kind), shown);
    }
}

/// Y lo de delante. `c` es el centro de la cara, con lo que se mueva.
/// `light`: el notch es claro.
pub fn draw(ui: &mut Ui, c: Point, pose: &Pose, kind: MascotKind, (wear, k): (Wear, f32), light: bool) {
    let f = frame_of(kind);
    let (c, shown) = coming(c, k);
    match wear {
        Wear::Shades => {
            let c = Point::new(c.x + pose.look * f.turn.0, c.y + pose.look_y * f.turn.1);
            draw_shades(ui, c, &f, shown, light);
        }
        Wear::Headphones => {
            if !band_behind(kind) {
                draw_band(ui, c, &f, shown);
            }
            draw_cups(ui, c, &f, shown);
        }
    }
}

fn draw_shades(ui: &mut Ui, c: Point, f: &Frame, shown: f32, light: bool) {
    let dark = Color::hex(0x17171A).with_alpha(shown);
    // Una montura clara no se vería sobre un notch claro.
    let rim = if light { dark } else { Color::hex(0xF2F2F7).with_alpha(shown) };
    let (w, h) = f.lens;
    let y = c.y + f.eye.1;
    // El puente, de un ojo a otro.
    let in_x = f.eye.0 - w;
    ui.c.line(
        Point::new(c.x - in_x - 0.6, y - 0.55 * h),
        Point::new(c.x + in_x + 0.6, y - 0.55 * h),
        rim,
        1.6,
    );
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * f.eye.0;
        // Recta por arriba y redonda por abajo.
        let lens = [
            Seg::MoveTo(x - w, y - 0.8 * h),
            Seg::LineTo(x + w, y - 0.8 * h),
            Seg::QuadTo(x + w, y + h, x, y + h),
            Seg::QuadTo(x - w, y + h, x - w, y - 0.8 * h),
            Seg::Close,
        ];
        ui.c.path(&lens, Some(dark), Some((rim, 1.1)));
        // El brillo, el mismo en las dos.
        ui.c.line(
            Point::new(x - 0.5 * w, y + 0.1 * h),
            Point::new(x - 0.1 * w, y - 0.45 * h),
            Color::white(0.75 * shown),
            1.2,
        );
    }
}

/// Blanco roto, y un borde oscuro que lo separa de la cara.
const SHELL: Color = Color::hex(0xE5E5EA);

/// La diadema, por encima de lo más alto.
fn draw_band(ui: &mut Ui, c: Point, f: &Frame, shown: f32) {
    let (x, y) = (f.ear.0, c.y + f.ear.1);
    let rise = y - (c.y + f.top - 1.6);
    let band = [Seg::MoveTo(c.x - x, y), Seg::ArcTo(x, rise, 0.0, false, true, c.x + x, y)];
    ui.c.path(&band, None, Some((Color::black(shown), 4.6)));
    ui.c.path(&band, None, Some((SHELL.with_alpha(shown), 2.4)));
}

fn draw_cups(ui: &mut Ui, c: Point, f: &Frame, shown: f32) {
    const CUP: (f32, f32) = (5.6, 10.5);
    let (x, y) = (f.ear.0, c.y + f.ear.1);
    for side in [-1.0f32, 1.0] {
        let cup = Rect::from_center(Point::new(c.x + side * x, y), CUP.0, CUP.1);
        ui.c.fill_rrect(cup.inset(-1.1, -1.1), 3.7, Color::black(shown));
        ui.c.fill_rrect(cup, 2.7, SHELL.with_alpha(shown));
        let pad = Rect::from_center(Point::new(c.x + side * (x + 0.9), y), 1.8, 5.4);
        ui.c.fill_rrect(pad, 0.9, palette::BLUE.with_alpha(shown));
    }
}
