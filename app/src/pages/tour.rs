//! La visita guiada (`notchi_core::tour`): el saludo en un aviso y, con el
//! notch abierto, un paso por página, con la mascota de guía. Los puntos, las
//! flechas y los botones se quedan quietos; lo que se desliza es el paso.

use super::header::{arrow, arrow_rects, dot_lefts, DOT, DOT_ACTIVE, DOT_H, LOW_S};
use super::{PAGE_H, PAGE_W};
use crate::commands::{Command, TourCmd};
use crate::gfx::{TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::draw_look;
use crate::state::AppState;
use crate::ui::{wid, wid_n, PillStyle, Ui};
use notchi_core::agent::Act;
use notchi_core::agent_hooks::{Helper, Links};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::mascot::{hops, Pose, MORPH_S};
use notchi_core::settings::{MascotKind, Settings};
use notchi_core::step_aside::Trigger;
use notchi_core::tour::{faces, Step, Tour, FACES};
use notchi_core::visit::{Moment, Visit};
use notchi_core::wave::Wave;
use notchi_core::{t, tf};

/// El aviso del saludo: sus dos botones dicen lo que hacen, y ocupan más que
/// un No y un Sí.
pub const HELLO_W: f32 = 416.0;
/// El centro de la cara y dónde empieza el texto: en el saludo, como en los
/// avisos con mascota.
const HELLO_FACE: Point = Point::new(42.0, 31.0);
const HELLO_X: f32 = 80.0;
const HELLO_RIGHT: f32 = 14.0;
/// Lo que ocupa la cara a su tamaño, y lo que crece la del guía.
const ROOM: (f32, f32) = (60.0, 30.0);
const GUIDE: Point = Point::new(65.0, 56.0);
const GUIDE_GROW: f32 = 1.12;
/// La columna del texto (dp desde la página de 420).
const TEXT_X: f32 = 122.0;
const TEXT_W: f32 = 270.0;
const TITLE_Y: f32 = 13.0;
const SAY_Y: f32 = 34.0;
/// Dos líneas: más taparían lo que se elige debajo.
const SAY_H: f32 = 34.0;
/// Lo que se elige en cada paso.
const PICK_Y: f32 = 73.0;
const PILL_H: f32 = 22.0;
const PILL_GAP: f32 = 8.0;
/// Los botones de abajo, a los lados de los puntos.
const FOOT_Y: f32 = 110.0;
const FOOT_X: f32 = 30.0;
const DOTS_Y: f32 = 133.0;
const TILE: (f32, f32) = (48.0, 32.0);
const TILE_GAP: f32 = 7.0;
/// Los ayudantes, en dos columnas; cada fila de más alarga la página.
const HELPER_ROW: f32 = 26.0;
const HELPER_GAP: f32 = 14.0;
const SWITCH: (f32, f32) = (30.0, 18.0);
const FPS: f64 = 60.0;

/// Si la visita está en marcha.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Over,
    On,
    /// Se pidió otra cosa (una página con su tecla, soltar un archivo): deja
    /// sitio hasta que el notch se cierre.
    Aside,
}

#[derive(Debug, Default)]
pub struct TourUi {
    /// Se queda al acabar: el último paso aún se ve mientras sale.
    tour: Option<Tour>,
    pub phase: Phase,
    /// Los ayudantes de este PC, y cuáles se ven encendidos.
    found: Links,
    on: Links,
    /// Solo pruebas: los que se fingen, en vez de los de este PC.
    pub made_up: Option<Links>,
    faces: [MascotKind; FACES],
    /// El último que se encendió, si hay que aprobarlo también allí.
    approve: Option<Helper>,
    /// Lo que hace el guía y desde cuándo.
    act: Option<(Moment, f64)>,
    /// Cuándo salió el saludo.
    pub greeted: f64,
    arrows: [Wave; 2],
}

impl TourUi {
    pub fn start(&mut self, tour: Tour, found: Links, s: &Settings, now: f64) {
        *self = Self {
            tour: Some(tour),
            phase: Phase::On,
            found,
            on: s.agent_links,
            made_up: self.made_up,
            faces: faces(s.mascot_kind),
            greeted: self.greeted,
            ..Self::default()
        };
        self.arrive(now);
    }

    /// El paso en el que va, si no ha acabado.
    pub fn step(&self) -> Option<Step> {
        self.tour.filter(|_| self.phase != Phase::Over).map(|t| t.step())
    }

    /// El paso siguiente o el anterior; devuelve el que deja, si se movió.
    pub fn turn(&mut self, forward: bool, now: f64) -> Option<Step> {
        let left = self.tour.as_mut().filter(|_| self.phase == Phase::On)?.turn(forward)?;
        self.arrive(now);
        Some(left)
    }

    fn arrive(&mut self, now: f64) {
        let moment = match self.tour.map(|t| t.step()) {
            Some(Step::Helpers) => Moment::Work(Act::Web),
            Some(Step::Done) => Moment::Proud,
            Some(Step::Face) => Moment::Petted,
            _ => Moment::Curious,
        };
        self.act = Some((moment, now));
    }

    /// Le gusta que la elijan.
    pub fn picked(&mut self, now: f64) {
        self.act = Some((Moment::Petted, now));
    }

    /// Se pulsó el interruptor de un ayudante.
    pub fn show_link(&mut self, h: Helper, on: bool) {
        self.link_is(h, on);
        if on && approval(h).is_some() {
            self.approve = Some(h);
        }
    }

    /// Cómo quedó de verdad, según su archivo. No pide aprobarlo: puede que
    /// ya lo estuviera de antes.
    pub fn link_is(&mut self, h: Helper, on: bool) {
        *self.on.at(h) = on;
        if !on && self.approve == Some(h) {
            self.approve = None;
        }
    }

    fn helpers(&self) -> Vec<Helper> {
        Helper::ALL.into_iter().filter(|h| self.found.get(*h)).collect()
    }

    /// Lo que se alarga la página en un paso.
    pub fn extra(&self, step: Step) -> f32 {
        match step {
            Step::Helpers => helpers_extra(self.helpers().len()),
            _ => 0.0,
        }
    }

    /// Lo que se alarga ahora.
    pub fn extra_now(&self) -> f32 {
        self.step().map_or(0.0, |s| self.extra(s))
    }
}

fn helpers_extra(n: usize) -> f32 {
    n.div_ceil(2).saturating_sub(1) as f32 * HELPER_ROW
}

/// Estos no lanzan un hook nuevo hasta que se aprueba allí.
fn approval(h: Helper) -> Option<&'static str> {
    match h {
        Helper::Codex => Some(t!(
            "Apruébelo una vez en Codex, con /hooks",
            "Approve it once in Codex, with /hooks"
        )),
        Helper::Hermes => Some(t!(
            "Abra Hermes una vez en un terminal y acéptelo",
            "Open Hermes once in a terminal and accept it"
        )),
        _ => None,
    }
}

/// Lo que se mantiene pulsado para apartar el notch.
fn aside_key(s: &Settings) -> Option<&'static str> {
    [s.aside.first, s.aside.second].into_iter().find_map(|k| match k {
        Trigger::Off => None,
        Trigger::Shift => Some(t!("Mayús", "Shift")),
        Trigger::Ctrl => Some("Ctrl"),
        Trigger::Alt => Some("Alt"),
        Trigger::Back => Some(t!("Ratón: atrás", "Mouse back")),
        Trigger::Forward => Some(t!("Ratón: adelante", "Mouse forward")),
    })
}

/// El título de un paso y lo que dice la mascota.
fn words(step: Step, s: &Settings, approve: Option<Helper>) -> (&'static str, String) {
    match step {
        Step::Hello | Step::Move => (
            t!("Así se mueve por aquí", "Getting around"),
            t!(
                "Señale el notch para abrirlo. Ahora deslice, gire la rueda o pulse la flecha: así se pasa de página.",
                "Point at the notch to open it. Now swipe, scroll or click the arrow: that turns the page."
            )
            .to_string(),
        ),
        Step::Face => (
            t!("Elija su mascota", "Choose your mascot"),
            t!(
                "Le enseña qué pasa en su PC. En Configuración hay más, con colores y nombre.",
                "It shows you what your PC is up to. Settings has more of them, with colors and a name."
            )
            .to_string(),
        ),
        Step::Helpers => (
            t!("Sus ayudantes de IA", "Your AI helpers"),
            match approve.and_then(approval) {
                Some(how) => how.to_string(),
                None => t!(
                    "Encienda los que quiera: el notch le avisa cuando acaban o le necesitan.",
                    "Switch on the ones you want: the notch tells you when they are done or need you."
                )
                .to_string(),
            },
        ),
        Step::Startup => (
            t!("¿Iniciar con Windows?", "Start with Windows?"),
            t!(
                "Así el notch ya está ahí al iniciar sesión. Se cambia en Configuración.",
                "Then the notch is there as soon as you sign in. You can change it in Settings."
            )
            .to_string(),
        ),
        Step::Done => (
            t!("¡Eso es todo!", "That's it!"),
            match aside_key(s) {
                Some(key) => tf!(
                    "Mantenga {} y me aparto. Bajo las páginas, el engranaje abre Configuración.",
                    "Hold {} and I step aside. The gear under the pages opens Settings.",
                    key
                ),
                None => t!(
                    "Bajo las páginas, el engranaje abre Configuración.",
                    "The gear under the pages opens Settings."
                )
                .to_string(),
            },
        ),
    }
}

/// El saludo: título y lo que propone.
fn greeting(s: &Settings) -> (String, &'static str) {
    let title = if s.mascot {
        let name = s.mascot_name.trim();
        let name = if name.is_empty() {
            crate::settings_window::kind_name(s.mascot_kind)
        } else {
            name
        };
        tf!("Hola, soy {}", "Hi, I'm {}", name)
    } else {
        t!("Esto es Brimsy", "This is Brimsy").to_string()
    };
    (title, t!("¿Damos una vuelta?", "A quick look around?"))
}

fn show_me() -> &'static str {
    t!("Enséñemelo", "Show me around")
}

fn skip() -> &'static str {
    t!("Saltar", "Skip")
}

fn title_style() -> TextStyle {
    TextStyle::new(14.5).weight(Weight::Semibold)
}

fn say_style() -> TextStyle {
    TextStyle::new(12.0).color(palette::TEXT_DIM).wrap().top()
}

/// El saludo, sobre un cuerpo de `HELLO_W`×60.
pub fn draw_hello(ui: &mut Ui, st: &mut AppState, body: Rect) {
    // En cualquier otro sitio del aviso también se empieza: quien pulsa el
    // notch quiere saber qué es.
    let anywhere = crate::activities::whole_click(ui, body);
    let face = Point::new(body.x + HELLO_FACE.x, body.y + HELLO_FACE.y);
    if st.settings.mascot {
        let t = (ui.now - st.ui.tour.greeted) as f32;
        let (bob, stretch) = if ui.input.calm { (0.0, 0.0) } else { hops(t, 0.45, 4.0, 2) };
        if !ui.input.calm && t < 1.4 {
            ui.request_live_fps(FPS);
        }
        let pose = Pose {
            bob,
            stretch,
            ..Pose::happy()
        };
        let s = &st.settings;
        draw_look(ui, Rect::from_center(face, ROOM.0, ROOM.1), pose, s.mascot_kind, s.mascot_tint);
    } else {
        ui.c.icon(Icon::Sparkle, Rect::from_center(face, 22.0, 22.0), palette::TEXT);
    }
    let cy = body.y + 30.0;
    let mut right = body.right() - HELLO_RIGHT;
    let mut pill = |ui: &mut Ui, id: &str, label: &str, style: PillStyle| {
        let w = ui.pill_width(label, false, true);
        right -= w;
        let r = Rect::new(right, cy - PILL_H / 2.0, w, PILL_H);
        right -= PILL_GAP;
        ui.pill(wid(id), r, label, None, style).clicked
    };
    let yes = pill(ui, "tour.yes", show_me(), PillStyle::Primary(palette::BLUE));
    let no = pill(ui, "tour.no", skip(), PillStyle::Neutral);
    let (title, sub) = greeting(&st.settings);
    let line = |y: f32, h: f32| Rect::new(body.x + HELLO_X, body.y + y, (right - body.x - HELLO_X).max(0.0), h);
    ui.c.text(&title, line(14.0, 18.0), &TextStyle::new(13.0).weight(Weight::Semibold));
    ui.c.text(sub, line(32.0, 14.0), &TextStyle::new(11.5).color(palette::TEXT_DIM));
    if no {
        st.cmd(Command::Tour(TourCmd::End));
    } else if yes || anywhere {
        st.cmd(Command::Tour(TourCmd::Begin));
    }
}

/// Un paso entero, con lo que se queda quieto encima.
pub fn draw_open(ui: &mut Ui, st: &mut AppState, body: Rect, step: Step) {
    draw_step(ui, st, body, step);
    draw_frame(ui, st, body);
}

/// La página de 420, centrada en un notch más ancho.
fn page(body: Rect) -> Rect {
    Rect::new(body.center().x - PAGE_W / 2.0, body.y, PAGE_W, body.h)
}

/// Lo que se desliza: el guía, lo que dice y lo que se elige.
pub fn draw_step(ui: &mut Ui, st: &mut AppState, body: Rect, step: Step) {
    let body = page(body);
    guide(ui, st, Point::new(body.x + GUIDE.x, body.y + GUIDE.y));
    let (title, say) = words(step, &st.settings, st.ui.tour.approve);
    let x = body.x + TEXT_X;
    ui.c.text(title, Rect::new(x, body.y + TITLE_Y, TEXT_W, 20.0), &title_style());
    ui.c.text(&say, Rect::new(x, body.y + SAY_Y, TEXT_W, SAY_H), &say_style());
    let at = Point::new(x, body.y + PICK_Y);
    match step {
        Step::Face => pick_face(ui, st, at),
        Step::Helpers => pick_helpers(ui, st, at),
        Step::Startup => {
            let yes = pick(ui, at, "tour.startup", t!("Sí", "Yes"), None, PillStyle::Primary(palette::BLUE));
            let at = Point::new(yes.1 + PILL_GAP, at.y);
            let no = pick(ui, at, "tour.startup_no", t!("Ahora no", "Not now"), None, PillStyle::Neutral);
            if yes.0 || no.0 {
                st.cmd(Command::Tour(TourCmd::Startup(yes.0)));
            }
        }
        Step::Done => {
            let label = t!("Configuración", "Settings");
            if pick(ui, at, "tour.settings", label, Some(Icon::Gear), PillStyle::Neutral).0 {
                st.cmd(Command::Tour(TourCmd::Settings));
            }
        }
        Step::Hello | Step::Move => {}
    }
}

/// Un botón en `at`: si se pulsó, y dónde acaba.
fn pick(ui: &mut Ui, at: Point, id: &str, label: &str, icon: Option<Icon>, style: PillStyle) -> (bool, f32) {
    let w = ui.pill_width(label, icon.is_some(), true);
    let r = Rect::new(at.x, at.y + 4.0, w, PILL_H);
    (ui.pill(wid(id), r, label, icon, style).clicked, r.right())
}

/// La mascota, que hace lo suyo al llegar y luego se queda quieta.
fn guide(ui: &mut Ui, st: &AppState, c: Point) {
    let s = &st.settings;
    if !s.mascot {
        return ui.c.icon(Icon::Sparkle, Rect::from_center(c, 34.0, 34.0), palette::TEXT);
    }
    let (moment, t0) = st.ui.tour.act.unwrap_or((Moment::Curious, f64::NEG_INFINITY));
    let rest = match moment {
        Moment::Proud | Moment::Petted => Pose::happy(),
        _ => Pose::awake(),
    };
    let end = t0 + moment.secs();
    let pose = if ui.input.calm || ui.now >= end + MORPH_S {
        rest
    } else {
        ui.request_live_fps(FPS);
        // Mira hacia lo que cuenta, a su derecha.
        let pose = Visit::new(moment, t0, true).pose(ui.now.min(end), (0.8, 0.2));
        pose.toward(rest, ((ui.now - end) / MORPH_S) as f32)
    };
    let outer = ui.c.save_transform();
    ui.c.scale_about(c, GUIDE_GROW);
    draw_look(ui, Rect::from_center(c, ROOM.0, ROOM.1), pose, s.mascot_kind, s.mascot_tint);
    ui.c.restore_transform(outer);
}

fn pick_face(ui: &mut Ui, st: &mut AppState, at: Point) {
    let (now, tint) = (st.settings.mascot_kind, st.settings.mascot_tint);
    for (i, kind) in st.ui.tour.faces.into_iter().enumerate() {
        let r = Rect::new(at.x + i as f32 * (TILE.0 + TILE_GAP), at.y, TILE.0, TILE.1);
        let chosen = ui.ease(wid_n("tour.face.on", i as u64), 0.0, if kind == now { 1.0 } else { 0.0 }, 0.16);
        let tile = ui.tile(wid_n("tour.face", i as u64), r, 10.0, palette::SURFACE, |ui, hover| {
            let pose = Pose::awake().toward(Pose::happy(), hover.max(chosen));
            let outer = ui.c.save_transform();
            ui.c.scale_about(r.center(), 0.78);
            draw_look(ui, Rect::from_center(r.center(), ROOM.0, ROOM.1), pose, kind, tint);
            ui.c.restore_transform(outer);
        });
        if chosen > 0.0 {
            ui.c.stroke_rrect(r, 10.0, palette::BLUE.mul_alpha(chosen), 1.5);
        }
        if tile.clicked && kind != now {
            st.cmd(Command::Tour(TourCmd::Face(kind)));
        }
    }
}

fn pick_helpers(ui: &mut Ui, st: &mut AppState, at: Point) {
    let w = (TEXT_W - HELPER_GAP) / 2.0;
    let name = TextStyle::new(12.0).weight(Weight::Medium);
    for (i, h) in st.ui.tour.helpers().into_iter().enumerate() {
        let x = at.x + (i % 2) as f32 * (w + HELPER_GAP);
        let y = at.y + (i / 2) as f32 * HELPER_ROW;
        let on = st.ui.tour.on.get(h);
        ui.c.text(h.name(), Rect::new(x, y, w - SWITCH.0 - 6.0, HELPER_ROW), &name);
        let r = Rect::new(x + w - SWITCH.0, y + (HELPER_ROW - SWITCH.1) / 2.0, SWITCH.0, SWITCH.1);
        if ui.switch(wid_n("tour.helper", h as u64), r, on, palette::BLUE) {
            st.cmd(Command::Tour(TourCmd::Link(h, !on)));
        }
    }
}

/// Lo que se queda quieto: flechas, puntos, Saltar y Siguiente.
pub fn draw_frame(ui: &mut Ui, st: &mut AppState, whole: Rect) {
    let Some(tour) = st.ui.tour.tour else { return };
    let extra = st.ui.tour.extra(tour.step());
    let [left, right] = arrow_rects(Rect::new(whole.x, whole.y, whole.w, PAGE_H));
    let waves = &mut st.ui.tour.arrows;
    let mut turn = None;
    if !tour.is_first() && arrow(ui, "tour.prev", left, left.center(), Icon::ChevronLeft, &mut waves[0]) {
        turn = Some(false);
    }
    if !tour.is_last() && arrow(ui, "tour.next", right, right.center(), Icon::ChevronRight, &mut waves[1]) {
        turn = Some(true);
    }
    // Siguen al borde de abajo, como los puntos de las páginas.
    let low = ui.ease(wid("tour.low"), 0.0, extra, LOW_S);
    let body = page(whole).offset(0.0, low);
    let widths: Vec<f32> = tour
        .steps()
        .map(|s| {
            let to = if s == tour.step() { DOT_ACTIVE } else { DOT };
            ui.ease(wid_n("tour.dot", s as u64), DOT, to, LOW_S)
        })
        .collect();
    let lefts = dot_lefts(body.center().x, &widths);
    for (x, w) in lefts.iter().zip(&widths) {
        let lit = (w - DOT) / (DOT_ACTIVE - DOT);
        let r = Rect::new(*x, body.y + DOTS_Y - DOT_H / 2.0, *w, DOT_H);
        ui.c.fill_rrect(r, DOT_H / 2.0, Color::white(0.45 + 0.55 * lit));
    }
    let y = body.y + FOOT_Y;
    if !tour.is_last() {
        let r = Rect::new(body.x + FOOT_X, y, ui.pill_width(skip(), false, true), PILL_H);
        if ui.pill(wid("tour.skip"), r, skip(), None, PillStyle::Utility).clicked {
            st.cmd(Command::Tour(TourCmd::End));
        }
    }
    // En la pregunta, seguir es contestarla.
    if tour.step() != Step::Startup {
        let label = if tour.is_last() {
            t!("Hecho", "Done")
        } else {
            t!("Siguiente", "Next")
        };
        let style = if tour.is_first() {
            // Lo que se pide es el gesto; el botón está por si no sale.
            PillStyle::Neutral
        } else {
            PillStyle::Primary(palette::BLUE)
        };
        let w = ui.pill_width(label, false, true);
        let r = Rect::new(body.right() - FOOT_X - w, y, w, PILL_H);
        if ui.pill(wid("tour.go"), r, label, None, style).clicked {
            if tour.is_last() {
                st.cmd(Command::Tour(TourCmd::End));
            } else {
                turn = Some(true);
            }
        }
    }
    if let Some(forward) = turn {
        st.cmd(Command::Tour(TourCmd::Turn(forward)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::Input;
    use notchi_core::i18n::{scoped, Lang};
    use windows::Win32::Foundation::{HWND, RECT};

    /// Mide con las letras de verdad, sin ventana.
    fn with_ui(f: impl FnOnce(&mut Ui)) {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(600, 240).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let (mut input, mut hits) = (Input::default(), Vec::new());
        f(&mut Ui::new(&mut canvas, &mut input, &mut hits, 1.0));
    }

    fn in_every_language(ui: &mut Ui, f: impl Fn(&mut Ui, Lang)) {
        for l in Lang::ALL {
            let _l = scoped(l);
            f(ui, l);
        }
    }

    #[test]
    fn every_sentence_fits_in_its_two_lines() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let mut s = Settings::default();
                let mut long = Vec::new();
                let mut check = |step: Step, s: &Settings, approve: Option<Helper>| {
                    let (title, say) = words(step, s, approve);
                    let (w, _) = ui.c.measure(title, &title_style(), 1000.0);
                    let (_, h) = ui.c.measure(&say, &say_style(), TEXT_W);
                    if w > TEXT_W || h > SAY_H {
                        long.push(format!("{title}: {say}"));
                    }
                };
                for step in &Step::ALL[1..] {
                    check(*step, &s, None);
                }
                for h in Helper::ALL {
                    check(Step::Helpers, &s, Some(h));
                }
                for k in Trigger::ALL {
                    s.aside.first = k;
                    s.aside.second = Trigger::Off;
                    check(Step::Done, &s, None);
                }
                assert!(long.is_empty(), "{l:?}: {long:#?}");
            });
        });
    }

    #[test]
    fn the_buttons_leave_room_for_each_other_and_the_dots() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let all = DOT_ACTIVE + 4.0 * (DOT + super::super::header::DOT_GAP);
                let room = PAGE_W / 2.0 - all / 2.0 - FOOT_X - 6.0;
                for label in [skip(), t!("Siguiente", "Next"), t!("Hecho", "Done")] {
                    let w = ui.pill_width(label, false, true);
                    assert!(w <= room, "{l:?} {label}: {w} > {room}");
                }
                let two = ui.pill_width(t!("Sí", "Yes"), false, true) + ui.pill_width(t!("Ahora no", "Not now"), false, true);
                assert!(two + PILL_GAP <= TEXT_W, "{l:?}: {two}");
                assert!(ui.pill_width(t!("Configuración", "Settings"), true, true) <= TEXT_W);
            });
            let room = (TEXT_W - HELPER_GAP) / 2.0 - SWITCH.0 - 6.0;
            for h in Helper::ALL {
                let w = ui.c.measure(h.name(), &TextStyle::new(12.0).weight(Weight::Medium), 1000.0).0;
                assert!(w <= room, "{}: {w} > {room}", h.name());
            }
        });
    }

    #[test]
    fn the_greeting_fits_beside_its_buttons() {
        with_ui(|ui| {
            in_every_language(ui, |ui, l| {
                let buttons = ui.pill_width(show_me(), false, true) + ui.pill_width(skip(), false, true);
                let room = HELLO_W - HELLO_X - HELLO_RIGHT - buttons - 2.0 * PILL_GAP;
                for (mascot, mascot_kind) in MascotKind::ALL.map(|k| (true, k)).into_iter().chain([(false, MascotKind::Bolitas)]) {
                    let s = Settings {
                        mascot,
                        mascot_kind,
                        ..Settings::default()
                    };
                    let (title, sub) = greeting(&s);
                    let w = ui.c.measure(&title, &TextStyle::new(13.0).weight(Weight::Semibold), 1000.0).0;
                    assert!(w <= room, "{l:?} {title}: {w} > {room}");
                    let w = ui.c.measure(sub, &TextStyle::new(11.5), 1000.0).0;
                    assert!(w <= room, "{l:?} {sub}: {w} > {room}");
                }
            });
        });
    }

    #[test]
    fn only_a_long_list_of_helpers_makes_the_page_taller() {
        assert_eq!([0, 1, 2].map(helpers_extra), [0.0; 3]);
        assert_eq!(helpers_extra(3), HELPER_ROW);
        assert_eq!(helpers_extra(Helper::ALL.len()), 4.0 * HELPER_ROW);
        // La última fila acaba antes de los botones.
        assert!(PICK_Y + HELPER_ROW <= FOOT_Y);
    }

    #[test]
    fn it_leaves_when_told_and_stays_put_meanwhile() {
        let mut t = TourUi::default();
        assert_eq!(t.step(), None);
        let has = notchi_core::tour::Has::default();
        t.start(Tour::begin(has), Links::default(), &Settings::default(), 0.0);
        assert_eq!(t.step(), Some(Step::Move));
        t.phase = Phase::Aside;
        assert_eq!(t.turn(true, 1.0), None, "apartada no se mueve");
        assert_eq!(t.step(), Some(Step::Move));
        t.phase = Phase::On;
        assert_eq!(t.turn(true, 1.0), Some(Step::Move));
        t.phase = Phase::Over;
        assert_eq!(t.step(), None);
        assert_eq!(t.extra_now(), 0.0);
    }

    #[test]
    fn a_helper_that_needs_approval_says_so_until_it_is_off() {
        let mut t = TourUi::default();
        t.show_link(Helper::Claude, true);
        assert_eq!(t.approve, None);
        t.link_is(Helper::Codex, true);
        assert_eq!(t.approve, None, "ya lo estaba");
        t.show_link(Helper::Codex, true);
        assert_eq!(t.approve, Some(Helper::Codex));
        t.show_link(Helper::Codex, false);
        assert_eq!(t.approve, None);
    }
}
