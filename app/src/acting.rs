//! La mascota dentro de un aviso o de un HUD (`notchi_core::acting`): qué
//! escena toca a cada uno, y cómo queda con ella. Sin mascota, o si no le
//! toca salir, el aviso es el de siempre.

use crate::activities::{peek_battery, system_peek_text};
use crate::battery;
use crate::clock;
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::{crown_and_mouth, draw_mascot};
use crate::state::{AppState, HudKind, PeekKind};
use crate::ui::Ui;
use notchi_core::acting::{light_pose, plays_along, Play, Thing, BRIGHT, DARK, LEAD_S};
use notchi_core::devices::DeviceKind;
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::Pose;
use notchi_core::settings::Settings;

/// El centro de la cara en un aviso, y dónde empieza el texto a su lado.
const FACE: Point = Point::new(42.0, 31.0);
pub const TEXT_X: f32 = 80.0;
/// El sitio de la cara.
const ROOM: (f32, f32) = (60.0, 30.0);
/// El aviso de beber: a su texto y su botón les hace falta lo que ocupa ella.
const WATER_W: f32 = 334.0;
/// Lo que crece el HUD del brillo para ella.
const LIGHT_W: f32 = 54.0;
/// Contesta a lo que acaba de pasar y dura poco.
const FPS: f64 = 60.0;

/// La escena de un aviso, si tiene una.
pub fn of_peek(k: &PeekKind) -> Option<Play> {
    use notchi_core::agent::NoticeKind;
    Some(match k {
        PeekKind::Download { kept: true, .. } => Play::Catch,
        PeekKind::Download { kept: false, .. } => Play::Loaded,
        PeekKind::Water => Play::Thirsty,
        PeekKind::Network { online: false, .. } => Play::Offline,
        PeekKind::Network { online: true, .. } => Play::Online,
        PeekKind::Gear {
            kind: DeviceKind::Headset, ..
        } => Play::Listen,
        PeekKind::Agent(n) if n.kind == NoticeKind::Fail => Play::Oops,
        _ => return None,
    })
}

pub fn of_hud(k: &HudKind) -> Option<Play> {
    match k {
        HudKind::CapsLock(true) => Some(Play::Shout),
        HudKind::CapsLock(false) => Some(Play::Calm),
        _ => None,
    }
}

/// La escena que empieza ahora. Sin efectos de animación en Windows, ninguna:
/// está ya como acaba.
pub fn starting(play: Option<Play>, calm: bool) -> Option<(Play, f64)> {
    play.filter(|_| !calm).map(|p| (p, clock::mono()))
}

pub fn peek_width(k: &PeekKind, s: &Settings) -> f32 {
    if *k == PeekKind::Water && Play::Thirsty.comes(s) {
        WATER_W
    } else if *k == PeekKind::Tour {
        crate::pages::tour::HELLO_W
    } else {
        310.0
    }
}

pub fn hud_width(k: &HudKind, s: &Settings) -> f32 {
    220.0 + if watches(k, s) { LIGHT_W } else { 0.0 }
}

fn watches(k: &HudKind, s: &Settings) -> bool {
    matches!(k, HudKind::Brightness(_)) && plays_along(s)
}

/// Por dónde va `play` (s). Un aviso que ya se va, o sin efectos de animación
/// en Windows, está como acabó.
fn since(ui: &mut Ui, st: &AppState, play: Play) -> f64 {
    let Some((_, at)) = st.scene.filter(|(p, _)| *p == play) else {
        return f64::INFINITY;
    };
    let t = clock::mono() - at - LEAD_S;
    if t < play.secs() {
        ui.request_live_fps(FPS);
    }
    t
}

/// La cara de `play` ahora mismo.
pub fn pose(ui: &mut Ui, st: &AppState, play: Play) -> Pose {
    let t = since(ui, st, play);
    play.pose(t)
}

/// La mascota de un aviso con su escena, a la izquierda. `false` si no sale.
pub fn draw_actor(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) -> bool {
    let Some(play) = of_peek(k).filter(|p| p.comes(&st.settings)) else {
        return false;
    };
    let t = since(ui, st, play);
    let pose = play.pose(t);
    let face = Point::new(body.x + FACE.x, body.y + FACE.y);
    draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose);
    if let Some(thing) = play.thing(t) {
        ui.c.clip(body);
        match play {
            Play::Thirsty => draw_drop(ui, face, thing),
            _ => draw_parcel(ui, body, face, &pose, play, thing),
        }
        ui.c.unclip();
    }
    true
}

/// La gota, arriba a la derecha de la cara: más alta cuando se le escapa.
fn draw_drop(ui: &mut Ui, face: Point, d: Thing) {
    let c = Point::new(face.x + 25.0, face.y - 12.0 - 5.0 * (1.0 - d.at));
    let side = 11.0 * (0.6 + 0.4 * d.size);
    ui.c.icon(Icon::Drop, Rect::from_center(c, side, side), palette::WATER.with_alpha(d.size));
}

/// La descarga, una hoja que cae desde el borde de arriba: a la boca o, si no
/// cabe, encima de la cabeza.
pub fn draw_parcel(ui: &mut Ui, body: Rect, face: Point, pose: &Pose, play: Play, p: Thing) {
    const SIZE: (f32, f32) = (9.0, 11.0);
    let (top, mouth) = crown_and_mouth();
    let to = if play == Play::Loaded {
        // Baja con la cabeza cuando esta se hunde.
        face.y + top - SIZE.1 / 2.0 - 0.6 - 20.0 * pose.stretch
    } else {
        face.y + mouth
    };
    let from = body.y - SIZE.1;
    let c = Point::new(face.x, from + (to - from) * p.at);
    let (w, h) = (SIZE.0 * p.size, SIZE.1 * p.size);
    let r = Rect::from_center(c, w, h);
    // Un borde oscuro la separa de la cara.
    ui.c.fill_rrect(r.inset(-1.2, -1.2), 2.8, Color::black(1.0));
    ui.c.fill_rrect(r, 1.8 * p.size, Color::hex(0xFF9F0A));
    for i in 0..3 {
        let y = r.y + h * (0.28 + 0.22 * i as f32);
        let right = if i == 2 { 0.55 } else { 0.78 };
        ui.c.line(
            Point::new(r.x + 0.22 * w, y),
            Point::new(r.x + right * w, y),
            Color::hex(0xFFF3DC),
            p.size,
        );
    }
}

/// Un aviso del sistema que da la mascota: ella, lo que pasó y, a la derecha,
/// de qué va: su icono o la batería. `false` si no sale.
pub fn draw_peek(ui: &mut Ui, st: &AppState, body: Rect, k: &PeekKind) -> bool {
    // El de un ayudante de IA lo da la suya (`agent_peek`).
    if matches!(k, PeekKind::Agent(_)) || !draw_actor(ui, st, body, k) {
        return false;
    }
    let cy = body.y + 30.0;
    let icon = match k {
        PeekKind::Network { online: true, .. } => Some((Icon::Wifi, palette::GREEN)),
        PeekKind::Network { .. } => Some((Icon::WifiOff, palette::ORANGE)),
        PeekKind::Download { .. } => Some((Icon::Tray, Color::hex(0xFF9F0A))),
        _ => None,
    };
    let mut right = body.right() - 18.0;
    if let Some((icon, color)) = icon {
        ui.c.icon(icon, Rect::from_center(Point::new(body.right() - 26.0, cy), 18.0, 18.0), color);
        right -= 26.0;
    } else if let Some(p) = peek_battery(k, &st.power) {
        let style = st.battery_style();
        let w = battery::numbered_width(style);
        battery::draw_numbered(ui, &p, style, Point::new(right - w / 2.0, cy));
        right -= w + 10.0;
    }
    let (title, sub) = system_peek_text(k);
    let line = |y: f32, h: f32| Rect::new(body.x + TEXT_X, body.y + y, right - body.x - TEXT_X, h);
    ui.c.text(&title, line(14.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.c.text(&sub, line(32.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    true
}

/// Bloq Mayús con la mascota: grita o se calma, y al lado lo que hay. `false`
/// si no sale, o si con ella no cabe el texto.
pub fn draw_keys(ui: &mut Ui, st: &AppState, body: Rect, k: &HudKind, value: &str) -> bool {
    const GAP: f32 = 8.0;
    const EDGE: f32 = 6.0;
    let Some(play) = of_hud(k).filter(|p| p.comes(&st.settings)) else {
        return false;
    };
    let style = TextStyle::new(13.0).weight(Weight::Semibold);
    let (tw, _) = ui.c.measure(value, &style, body.w);
    let w = ROOM.0 + GAP + tw;
    if w > body.w - 2.0 * EDGE {
        return false;
    }
    let x = body.x + (body.w - w) / 2.0;
    let pose = pose(ui, st, play);
    let face = Point::new(x + ROOM.0 / 2.0, body.center().y);
    draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose);
    ui.c.text(value, Rect::new(x + ROOM.0 + GAP, body.y, tw + 2.0, body.h), &style);
    true
}

/// La que mira la barra del brillo, a la derecha: gafas de sol con mucha luz,
/// ojos como platos con poca. Devuelve el sitio que queda para la barra.
pub fn watch_light(ui: &mut Ui, st: &mut AppState, body: Rect, k: &HudKind) -> Rect {
    let HudKind::Brightness(level) = *k else { return body };
    if !watches(k, &st.settings) {
        return body;
    }
    let on = |yes: bool| if yes { 1.0 } else { 0.0 };
    let (bright, dark) = (on(level >= BRIGHT), on(level <= DARK));
    // Van en el estado: al irse, el HUD se dibuja con otros controles.
    let secs = if ui.input.calm { 0.0 } else { 0.24 };
    let (shades, on_way) = st.light[0].toward(bright, secs, ui.now);
    let (dark, opening) = st.light[1].toward(dark, secs, ui.now);
    if on_way || opening {
        ui.request_anim();
    }
    let left = Rect::new(body.x, body.y, body.w - LIGHT_W, body.h);
    let face = Point::new(left.right() + LIGHT_W / 2.0 - 5.0, body.center().y);
    draw_mascot(ui, Rect::from_center(face, ROOM.0, ROOM.1), light_pose(level, shades, dark));
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::MascotMood;

    #[test]
    fn the_notice_only_grows_when_the_mascot_is_in_it() {
        let mut s = Settings {
            mascot: true,
            mascot_mood: MascotMood::Quiet,
            ..Settings::default()
        };
        assert_eq!(peek_width(&PeekKind::Water, &s), 310.0);
        assert_eq!(hud_width(&HudKind::Brightness(50), &s), 220.0);
        s.mascot_mood = MascotMood::Playful;
        assert_eq!(peek_width(&PeekKind::Water, &s), WATER_W);
        assert_eq!(hud_width(&HudKind::Brightness(50), &s), 220.0 + LIGHT_W);
        assert_eq!(hud_width(&HudKind::CapsLock(true), &s), 220.0);
    }

    #[test]
    fn only_headphones_are_worn() {
        let gear = |kind| PeekKind::Gear {
            name: "A".into(),
            kind,
            battery: None,
        };
        assert_eq!(of_peek(&gear(DeviceKind::Headset)), Some(Play::Listen));
        assert_eq!(of_peek(&gear(DeviceKind::Mouse)), None);
        assert_eq!(of_peek(&PeekKind::Move), None);
    }
}
