//! La guía de la ventana de ajustes: una tarjeta abajo, con la mascota, que
//! propone algo cada vez, y un aro que se desliza hasta ello. Se hace en la
//! ventana de verdad, que sigue entera a mano; la guía no cambia ningún
//! ajuste ni pide el teclado. Los pasos, en `notchi_core::settings_guide`.

use super::controls::{link_button, Ctl, CtlKey};
use super::{sidebar, Section, SettingsWindow, SIDEBAR_W};
use crate::events::{AppEvent, EventSink};
use crate::gfx::{scale_about, TextStyle, Weight};
use crate::icons::Icon;
use crate::mascot::draw_look;
use crate::ui::{wid, wid_n, CursorKind, Ui, WidgetId};
use notchi_core::fade::Fade;
use notchi_core::geom::{lerp, Color, Point, Rect};
use notchi_core::mascot::{Pose, MORPH_S};
use notchi_core::settings::Settings;
use notchi_core::settings_guide::{choose, Did, Guide, Ring, Step};
use notchi_core::settings_layout::{CARD_R, PAD, SIDEBAR_TOP};
use notchi_core::settings_theme::SettingsColors;
use notchi_core::visit::{Moment, Visit};
use notchi_core::{t, tf};
use std::sync::OnceLock;

/// La tarjeta, tan ancha como las de la página: el hueco de debajo y el de
/// encima. En una ventana estrecha es más alta, porque el texto parte antes.
const BELOW: f32 = 16.0;
const ABOVE: f32 = 12.0;
const LOW_H: f32 = 76.0;
const TALL_H: f32 = 104.0;
const NARROW: f32 = 520.0;
/// La mascota va sobre negro, como en su sección: es de ahí de donde sale.
const TILE: (f32, f32) = (64.0, 34.0);
const TILE_X: f32 = 14.0;
const TEXT_X: f32 = TILE_X + TILE.0 + 14.0;
const TEXT_PAD: f32 = 8.0;
const LINES_GAP: f32 = 2.0;
const CLOSE: f32 = 28.0;
const CLOSE_X: f32 = 8.0;
const GAP: f32 = 6.0;
/// Los puntos, bajo la mascota: por qué paso va.
const DOT: f32 = 4.0;
const DOT_ON: f32 = 14.0;
const DOT_GAP: f32 = 5.0;
/// Lo que tarda la tarjeta en salir y en irse (s), y su tamaño al salir.
const IN_S: f64 = 0.22;
const OUT_S: f64 = 0.15;
const FROM: f32 = 0.96;
/// Lo que se dice se va, y entra lo siguiente (s), que sube un poco (dp).
const SAID_OUT_S: f64 = 0.08;
const SAID_IN_S: f64 = 0.18;
const RISE: f32 = 5.0;
/// Lo que sobresale el aro de lo que señala.
const RING_OUT: f32 = 3.0;
const RING_R: f32 = 9.0;

static SINK: OnceLock<EventSink> = OnceLock::new();

/// Por dónde avisa de que acabó (una vez, al arrancar).
pub fn init(sink: EventSink) {
    let _ = SINK.set(sink);
}

/// Lo que hay en la ventana en este fotograma.
pub struct Seen<'a> {
    pub size: (f32, f32),
    pub settings: &'a Settings,
    pub section: Section,
    /// Los resultados tapan la lista de grupos, y si hay alguno.
    pub searching: bool,
    pub results: bool,
    /// Se acaba de ir a un resultado.
    pub found: bool,
}

/// A dónde hay que llevar la página para que se vea lo que se señala.
pub enum Go {
    /// Esta altura de la ventana, de esta sección, arriba del todo.
    Row(Section, f32),
    /// A General, que siempre tiene filas con flecha.
    Home,
}

/// Lo que dice la tarjeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Group,
    Search,
    Results,
    More,
    End,
    Nice,
}

impl Line {
    #[cfg(test)]
    const ALL: [Line; 6] = [Line::Group, Line::Search, Line::Results, Line::More, Line::End, Line::Nice];

    fn words(self) -> (&'static str, String) {
        match self {
            Line::Group => (
                t!("Abra otro grupo a la izquierda", "Open another group on the left"),
                t!("Los demás se recogen solos", "The others fold up by themselves").to_string(),
            ),
            Line::Search => (
                t!("¿Busca algo? Escriba una palabra", "Looking for something? Type a word"),
                // El nombre de una sección: siempre se encuentra.
                tf!("Por ejemplo, «{}»", "For example \"{}\"", Section::Mascot.title()),
            ),
            Line::Results => (
                t!("Ahora pulse un resultado", "Now click a result"),
                t!("Le lleva justo a ese ajuste", "It takes you right to that setting").to_string(),
            ),
            Line::More => (
                t!("Una flecha junto al nombre cuenta más", "A small arrow behind a name tells more"),
                t!("Pulse la fila para verlo", "Click the row to see it").to_string(),
            ),
            Line::End => (
                t!("Todo tiene vuelta atrás", "Everything can be changed back"),
                tf!(
                    "Tras un cambio, «{}» sale junto al título",
                    "After a change, \"{}\" is beside the title",
                    t!("Restablecer", "Reset section")
                ),
            ),
            Line::Nice => (t!("¡Bien!", "Nice!"), String::new()),
        }
    }
}

fn skip() -> &'static str {
    t!("Saltar", "Skip")
}

fn next() -> &'static str {
    t!("Siguiente", "Next")
}

fn done() -> &'static str {
    t!("Hecho", "Done")
}

fn title_style() -> TextStyle {
    TextStyle::new(14.0).weight(Weight::Semibold).wrap().top()
}

fn sub_style() -> TextStyle {
    TextStyle::new(12.0).wrap().top()
}

/// Lo que ocupa el botón más ancho de los tres: al cambiar de uno a otro, el
/// texto no se mueve.
fn button_w(ui: &mut Ui) -> f32 {
    let st = TextStyle::new(14.0);
    let widest = [skip(), next(), done()].map(|l| ui.c.measure(l, &st, 200.0).0);
    widest.into_iter().fold(80.0, |w, l| w.max(l + 24.0))
}

/// Dónde va la tarjeta en una ventana de `size`.
fn card_rect(size: (f32, f32)) -> Rect {
    let w = (size.0 - SIDEBAR_W - 2.0 * PAD).max(0.0);
    let h = if w < NARROW { TALL_H } else { LOW_H };
    Rect::new(SIDEBAR_W + PAD, size.1 - BELOW - h, w, h)
}

/// Lo que ocupa de la página, de lado a lado y hasta abajo.
fn taken(size: (f32, f32)) -> Rect {
    let y = card_rect(size).y;
    Rect::new(SIDEBAR_W, y, size.0 - SIDEBAR_W, size.1 - y)
}

/// El hueco del texto.
fn text_room(card: Rect, button: f32) -> Rect {
    let right = card.right() - CLOSE_X - CLOSE - GAP - button - 2.0 * GAP;
    let x = card.x + TEXT_X;
    Rect::new(x, card.y + TEXT_PAD, (right - x).max(0.0), card.h - 2.0 * TEXT_PAD)
}

/// La tarjeta, el aro y por dónde va la guía.
pub struct Coach {
    guide: Guide,
    /// Cuánto se ve la tarjeta; ya se está yendo.
    shown: Fade,
    leaving: bool,
    ring: Ring,
    /// Lo que dice, desde cuándo, y lo que decía antes.
    line: Line,
    said: f64,
    before: Option<Line>,
    /// Lo que hace la mascota, desde cuándo, la cara que tenía al empezar y
    /// la del último fotograma.
    act: (Moment, f64),
    from: Pose,
    face: Pose,
    /// La fila señalada, y si ya se buscó una a la vista.
    row: Option<WidgetId>,
    sought: bool,
    /// Windows tiene apagados los efectos de animación.
    calm: bool,
}

impl Coach {
    fn new(guide: Guide, now: f64) -> Self {
        let mut shown = Fade::still(0.0);
        shown.aim(1.0, IN_S, now);
        Self {
            line: arriving(guide.step()).0,
            act: (arriving(guide.step()).1, now),
            guide,
            shown,
            leaving: false,
            ring: Ring::default(),
            said: f64::NEG_INFINITY,
            before: None,
            from: Pose::awake(),
            face: Pose::awake(),
            row: None,
            sought: false,
            calm: !sidebar::animations(),
        }
    }

    /// Ya se fue del todo.
    pub fn gone(&self, now: f64) -> bool {
        self.leaving && self.shown.done(now)
    }

    /// Lo que falta para pasar solo al paso siguiente.
    pub fn wait(&self, now: f64) -> Option<f64> {
        self.guide.wait(now).filter(|_| !self.leaving)
    }

    /// Si algo se desliza (no la mascota, que va a su ritmo).
    pub fn moving(&self, now: f64) -> bool {
        !self.shown.done(now) || self.ring.moving(now)
    }

    /// Si el puntero está sobre la tarjeta y no arrastra nada de debajo.
    pub fn covers(&self, ui: &Ui, size: (f32, f32)) -> bool {
        !self.leaving && !ui.input.down && ui.hovered(taken(size))
    }

    /// Hasta dónde se dibuja la página: acaba detrás de la tarjeta, para que
    /// no asomen trozos de filas por debajo.
    pub fn page_end(&self, size: (f32, f32), now: f64) -> f32 {
        lerp(size.1, card_rect(size).center().y, self.shown.at(now))
    }

    /// Al empezar el fotograma: pasa de paso si toca, y dice cuánto tapa de la
    /// página, para que lo último se pueda desplazar hasta encima.
    pub fn begin(&mut self, ui: &mut Ui, size: (f32, f32)) -> f32 {
        self.calm = !sidebar::animations();
        if !self.leaving && self.guide.tick(ui.now) {
            self.arrive(ui.now);
        }
        (size.1 - card_rect(size).y + ABOVE) * self.shown.at(ui.now)
    }

    fn arrive(&mut self, now: f64) {
        self.row = None;
        self.sought = false;
        self.play(arriving(self.guide.step()).1, now);
    }

    fn play(&mut self, moment: Moment, now: f64) {
        self.act = (moment, now);
        self.from = self.face;
    }

    fn say(&mut self, line: Line, now: f64) {
        if self.line != line {
            self.before = Some(std::mem::replace(&mut self.line, line));
            self.said = now;
        }
    }

    /// Se va; avisa solo la primera vez.
    fn leave(&mut self, now: f64) {
        if !std::mem::replace(&mut self.leaving, true) {
            self.shown.aim(0.0, OUT_S, now);
            if let Some(sink) = SINK.get() {
                sink.send(AppEvent::GuideDone);
            }
        }
    }

    fn next(&mut self, now: f64) {
        if self.guide.forward() {
            self.arrive(now);
        } else {
            self.leave(now);
        }
    }

    /// Mira qué se hizo, y dibuja el aro y la tarjeta sobre la página.
    pub fn draw(&mut self, ui: &mut Ui, ctl: &mut Ctl, seen: &Seen) -> Option<Go> {
        let (now, card) = (ui.now, card_rect(seen.size));
        let view = (4.0, card.y - ABOVE);
        let mut go = None;
        if !self.leaving {
            let mut did = vec![Did::Group(sidebar::group_of(seen.section))];
            did.extend(seen.found.then_some(Did::Found));
            did.extend(ctl.unfolded.map(|_| Did::Unfolded));
            if did.into_iter().any(|d| self.guide.did(d, now)) {
                // La que desplegó, aunque no fuera la señalada.
                self.row = ctl.unfolded.or(self.row);
                self.play(Moment::Proud, now);
            }
            if self.guide.step() == Step::More && !self.guide.praising() {
                self.row = choose(&ctl.spots, self.row, view).map(|s| s.id);
                go = self.seek(ctl, seen, view);
            }
            self.say(self.line_now(seen), now);
        }
        let at = self.target(ui, ctl, seen, view).filter(|_| !self.leaving);
        self.draw_ring(ui, ctl.c(), at);
        let look = at.map_or((0.0, 0.0), |(_, r)| {
            let (to, eye) = (r.center(), Point::new(card.x + TILE_X + TILE.0 / 2.0, card.center().y));
            ((to.x - eye.x) / 200.0, (to.y - eye.y) / 200.0)
        });
        self.draw_card(ui, ctl, seen, card, (look.0.clamp(-1.0, 1.0), look.1.clamp(-1.0, 1.0)));
        go
    }

    fn line_now(&self, seen: &Seen) -> Line {
        match self.guide.step() {
            _ if self.guide.praising() => Line::Nice,
            Step::Search if seen.results => Line::Results,
            step => arriving(step).0,
        }
    }

    /// Al llegar al paso de las flechas, una a la vista: la primera de la
    /// página o, si no tiene ninguna, las de General. Una sola vez: después la
    /// página es del usuario.
    fn seek(&mut self, ctl: &Ctl, seen: &Seen, view: (f32, f32)) -> Option<Go> {
        if std::mem::replace(&mut self.sought, true) || self.row.is_some() {
            return None;
        }
        let Some(s) = ctl.spots.iter().find(|s| !s.open) else {
            let home = sidebar::group_of(Section::General);
            if sidebar::group_of(seen.section) == home {
                return None;
            }
            // Allí puede haber que bajar también.
            self.sought = false;
            return Some(Go::Home);
        };
        let section = Section::ALL.into_iter().find(|x| *x as u64 == s.place)?;
        Some(Go::Row(section, s.at.y - view.1 * 0.3))
    }

    /// Lo que se señala ahora, si está a la vista. Lo de la lista y el
    /// buscador se sabe por lo que se puede pulsar: así va siempre donde se
    /// dibujó, también a medio desplegar.
    fn target(&self, ui: &Ui, ctl: &Ctl, seen: &Seen, view: (f32, f32)) -> Option<(u64, Rect)> {
        let hit = |id: WidgetId| ui.hits.iter().find(|h| h.id == id).map(|h| (h.id, h.rect));
        let whole = |r: &(u64, Rect)| r.1.y >= view.0 && r.1.bottom() <= view.1;
        match self.guide.step() {
            Step::Group => {
                let now = sidebar::group_of(seen.section);
                // Felicitado, el que abrió; antes, uno cerrado de los primeros.
                let g = match now {
                    g if self.guide.praising() => g,
                    1 => 2,
                    _ => 1,
                };
                let r = hit(wid_n("set.group", g as u64)).filter(|_| !seen.searching);
                r.filter(|(_, r)| r.y >= SIDEBAR_TOP - 4.0 && r.bottom() <= seen.size.1)
            }
            // Lo encontrado ya lleva su marca en la página.
            Step::Search if self.guide.praising() => None,
            Step::Search if seen.results => hit(wid_n("set.search.item", 0)),
            Step::Search => hit(wid("set.search")),
            Step::More => {
                let row = ctl.spots.iter().find(|s| Some(s.id) == self.row)?;
                row.inside(view).then_some((row.id, row.at))
            }
            Step::End => sidebar::page_of(seen.section)
                .iter()
                .filter_map(|s| hit(wid_n("set.reset", *s as u64)))
                .find(whole),
        }
    }

    fn draw_ring(&mut self, ui: &mut Ui, c: &SettingsColors, at: Option<(u64, Rect)>) {
        let at = at.map(|(id, r)| (id, r.inset(-RING_OUT, -RING_OUT)));
        let (r, alpha) = self.ring.toward(at, self.calm, ui.now);
        if self.ring.moving(ui.now) {
            ui.request_anim();
        }
        if alpha > 0.0 {
            ui.c.stroke_rrect(r.inset(-1.5, -1.5), RING_R + 1.5, c.selected.with_alpha(0.22 * alpha), 4.0);
            ui.c.stroke_rrect(r, RING_R, c.selected.with_alpha(alpha), 1.6);
        }
    }

    /// La tarjeta: sale y se va creciendo desde abajo, de una pieza.
    fn draw_card(&mut self, ui: &mut Ui, ctl: &mut Ctl, seen: &Seen, card: Rect, look: (f32, f32)) {
        let shown = self.shown.at(ui.now);
        if shown >= 1.0 {
            return self.card_face(ui, ctl, seen, card, look);
        }
        ui.request_anim();
        let from = Point::new(card.center().x, card.bottom());
        let size = if self.calm { 1.0 } else { lerp(FROM, 1.0, shown) };
        let now = ui.now;
        let (input, hits) = (&mut *ui.input, &mut *ui.hits);
        ui.c.layered(card.inset(-6.0, -10.0), shown, scale_about(from, size), |canvas| {
            self.card_face(&mut Ui::new(canvas, input, hits, now), ctl, seen, card, look);
        });
    }

    fn card_face(&mut self, ui: &mut Ui, ctl: &mut Ctl, seen: &Seen, card: Rect, look: (f32, f32)) {
        let c = ctl.c();
        // Lo de debajo no se pulsa a través de ella.
        ui.interact(wid("guide.card"), taken(seen.size), CursorKind::Arrow);
        for (out, a) in [(1.0, 0.05), (3.0, 0.04), (5.0, 0.025)] {
            let r = card.offset(0.0, 1.0 + out / 2.0).inset(-out, -out);
            ui.c.fill_rrect(r, CARD_R + out, Color::black(a));
        }
        ui.c.fill_rrect(card, CARD_R, c.window);
        ui.c.fill_rrect(card, CARD_R, c.segment);
        ui.c.stroke_rrect(card.inset(0.5, 0.5), CARD_R - 0.5, c.selected.with_alpha(0.7), 1.0);

        let tile = Rect::new(card.x + TILE_X, card.center().y - TILE.1 / 2.0 - 6.0, TILE.0, TILE.1);
        self.mascot(ui, seen.settings, tile, look);
        self.dots(ui, c, Point::new(tile.center().x, tile.bottom() + 10.0));

        let button = button_w(ui);
        self.words(ui, c, text_room(card, button));

        let x = Rect::new(card.right() - CLOSE_X - CLOSE, card.center().y - CLOSE / 2.0, CLOSE, CLOSE);
        let label = match self.guide.step() {
            Step::End => done(),
            _ if self.guide.praising() || (self.guide.step() == Step::Search && seen.searching) => next(),
            _ => skip(),
        };
        let slot = Rect::new(x.x - GAP - button, card.y, button, card.h);
        let onward = link_button(ui, ctl, wid("guide.next"), slot, label);
        let stop = close_button(ui, ctl, x, c);
        if self.leaving {
            return;
        }
        if stop {
            self.leave(ui.now);
        } else if onward {
            self.next(ui.now);
        }
    }

    /// Lo que se dice: lo de antes se va en el sitio y lo nuevo sube un poco.
    fn words(&mut self, ui: &mut Ui, c: &SettingsColors, room: Rect) {
        let age = ui.now - self.said;
        let part = |from: f64, secs: f64| ((age - from) / secs).clamp(0.0, 1.0) as f32;
        let gone = if self.before.is_some() { part(0.0, SAID_OUT_S) } else { 1.0 };
        let left = 1.0 - part(SAID_OUT_S, SAID_IN_S);
        let come = 1.0 - left * left * left;
        if gone < 1.0 {
            if let Some(line) = self.before {
                text(ui, c, line, room, 1.0 - gone);
            }
        } else {
            let rise = if self.calm { 0.0 } else { RISE * (1.0 - come) };
            text(ui, c, self.line, room.offset(0.0, rise), come);
        }
        if gone < 1.0 || come < 1.0 {
            ui.request_anim();
        } else {
            self.before = None;
        }
    }

    fn dots(&self, ui: &mut Ui, c: &SettingsColors, at: Point) {
        let n = Step::ALL.len() as f32;
        let mut x = at.x - (DOT_ON + (n - 1.0) * (DOT + DOT_GAP)) / 2.0;
        for (i, step) in Step::ALL.into_iter().enumerate() {
            let to = if step == self.guide.step() { 1.0 } else { 0.0 };
            let on = if self.calm {
                to
            } else {
                ui.ease(wid_n("guide.dot", i as u64), 0.0, to, 0.2)
            };
            let w = lerp(DOT, DOT_ON, on);
            let ink = Color::lerp(c.off.mul_alpha(0.45), c.selected, on);
            ui.c.fill_rrect(Rect::new(x, at.y - DOT / 2.0, w, DOT), DOT / 2.0, ink);
            x += w + DOT_GAP;
        }
    }

    /// La mascota: hace lo suyo al llegar a un paso y al cumplirlo, y luego se
    /// queda mirando lo que señala el aro.
    fn mascot(&mut self, ui: &mut Ui, s: &Settings, tile: Rect, look: (f32, f32)) {
        ui.c.unthemed(|c| c.fill_rrect(tile, 10.0, Color::black(1.0)));
        if !s.mascot {
            return ui
                .c
                .icon(Icon::Sparkle, Rect::from_center(tile.center(), 20.0, 20.0), Color::white(0.95));
        }
        let glad = matches!(self.act.0, Moment::Proud | Moment::Petted);
        let rest = if glad { Pose::happy() } else { Pose::awake() };
        let (moment, t0) = self.act;
        let end = t0 + moment.secs();
        let mut pose = if self.calm {
            Pose {
                look: look.0,
                look_y: look.1,
                ..rest
            }
        } else {
            let rest = Pose {
                look: ui.ease(wid("guide.look.x"), 0.0, look.0, 0.2),
                look_y: ui.ease(wid("guide.look.y"), 0.0, look.1, 0.2),
                ..rest
            };
            if ui.now >= end + MORPH_S {
                rest
            } else {
                ui.request_anim();
                let act = Visit::new(moment, t0, true).pose(ui.now.min(end), look);
                act.toward(rest, ((ui.now - end) / MORPH_S) as f32)
            }
        };
        if !self.calm {
            // De lo que hacía a lo que hace, sin saltar.
            pose = self.from.toward(pose, ((ui.now - t0) / MORPH_S) as f32);
        }
        self.face = pose;
        ui.c.clip(tile);
        draw_look(ui, tile, pose, s.mascot_kind, s.mascot_tint);
        ui.c.unclip();
    }
}

/// Lo que se dice y lo que hace la mascota al llegar a un paso.
fn arriving(step: Step) -> (Line, Moment) {
    match step {
        Step::Group => (Line::Group, Moment::Curious),
        Step::Search => (Line::Search, Moment::Curious),
        Step::More => (Line::More, Moment::Curious),
        Step::End => (Line::End, Moment::Petted),
    }
}

/// Las dos frases, centradas en alto en su hueco.
fn text(ui: &mut Ui, c: &SettingsColors, line: Line, room: Rect, alpha: f32) {
    let (title, sub) = line.words();
    let h = ui.c.measure(title, &title_style(), room.w).1;
    let low = if sub.is_empty() {
        0.0
    } else {
        ui.c.measure(&sub, &sub_style(), room.w).1 + LINES_GAP
    };
    let y = room.center().y - (h + low) / 2.0;
    ui.c.with_alpha(alpha, |canvas| {
        canvas.text(title, Rect::new(room.x, y, room.w, h + 1.0), &title_style().color(c.text));
        let r = Rect::new(room.x, y + h + LINES_GAP, room.w, low + 1.0);
        canvas.text(&sub, r, &sub_style().color(c.text2));
    });
}

fn close_button(ui: &mut Ui, ctl: &mut Ctl, r: Rect, c: &SettingsColors) -> bool {
    let resp = ui.interact(wid("guide.close"), r, CursorKind::Hand);
    let (_, key) = ctl.focus(r, 4.0);
    if resp.hovered {
        ui.c.fill_rrect(r, 4.0, c.hover);
    }
    let (at, ink) = (r.center(), if resp.hovered { c.text } else { c.text2 });
    for d in [-4.0, 4.0] {
        ui.c.line(Point::new(at.x - 4.0, at.y - d), Point::new(at.x + 4.0, at.y + d), ink, 1.4);
    }
    resp.clicked || key == Some(CtlKey::Activate)
}

impl SettingsWindow {
    /// Empieza la guía, desde el principio. Al acabar, al dejarla o al cerrar
    /// la ventana llega `AppEvent::GuideDone`.
    pub fn start_guide(&mut self) {
        self.guide_from(Step::Group);
    }

    /// Solo pruebas: en el paso `n`, del 1 al 4.
    pub fn guide_at(&mut self, n: usize) {
        match Step::ALL.get(n.saturating_sub(1)) {
            None | Some(Step::Group) => self.start_guide(),
            Some(step) => self.guide_from(*step),
        }
    }

    fn guide_from(&mut self, step: Step) {
        // Los resultados de antes taparían los grupos.
        if self.search.active() {
            self.search.clear();
        }
        let guide = Guide::begin_at(step, sidebar::group_of(self.section));
        self.guide = Some(Coach::new(guide, crate::clock::mono()));
        self.invalidate();
    }

    /// La deja, si estaba en marcha; devuelve si lo estaba.
    pub(super) fn stop_guide(&mut self) -> bool {
        let Some(g) = self.guide.as_mut().filter(|g| !g.leaving) else {
            return false;
        };
        g.leave(crate::clock::mono());
        self.invalidate();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::{sections, MIN, SIZE};
    use super::*;
    use crate::gfx::Gfx;
    use crate::ui::{Hit, Input, MouseButton};
    use notchi_core::i18n::{scoped, Lang};
    use notchi_core::settings_guide::NICE_S;
    use notchi_core::settings_search::rank;
    use notchi_core::settings_theme::{DARK, LIGHT};
    use windows::Win32::Foundation::{HWND, RECT};

    /// La ventana sin la ventana: la lista, el buscador, la página de General
    /// y la guía encima, en el mismo orden que `paint`.
    struct World {
        gfx: Gfx,
        size: (f32, f32),
        colors: &'static SettingsColors,
        input: Input,
        hits: Vec<Hit>,
        ctl: Ctl,
        reset: sections::reset::Reset,
        sidebar: sidebar::Sidebar,
        search: super::super::search::Search,
        settings: Settings,
        section: Section,
        scroll: f32,
        now: f64,
        coach: Coach,
        results: bool,
        found: bool,
        go: Option<Go>,
    }

    impl World {
        fn new(step: Step, size: (f32, f32)) -> Self {
            let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
            gfx.set_surface(size.0 as i32, size.1 as i32).unwrap();
            let mut coach = Coach::new(Guide::begin_at(step, 0), 1.0);
            coach.calm = false;
            Self {
                gfx,
                size,
                colors: &LIGHT,
                input: Input::default(),
                hits: Vec::new(),
                ctl: Ctl::default(),
                reset: Default::default(),
                sidebar: Default::default(),
                search: Default::default(),
                settings: Settings::default(),
                section: Section::General,
                scroll: 0.0,
                now: 1.0,
                coach,
                results: false,
                found: false,
                go: None,
            }
        }

        fn frame(&mut self) {
            let mut canvas = self.gfx.begin(RECT::default()).unwrap();
            self.hits.clear();
            let (c, size) = (self.colors, self.size);
            let mut ui = Ui::new(&mut canvas, &mut self.input, &mut self.hits, self.now);
            self.ctl.begin(c, self.now, size);
            super::super::draw_window(&mut ui, c, size, false);
            let view = size.1 - self.coach.begin(&mut ui, size);
            let go = self.sidebar.draw(&mut ui, c, size.1, self.section, false);
            let page = super::super::search::Page {
                size,
                view,
                settings: &self.settings,
                displays: &[],
                devices: &[],
            };
            self.search.draw(&mut ui, c, &page);
            if self.section == Section::General {
                let area = Rect::new(SIDEBAR_W, 0.0, size.0 - SIDEBAR_W, size.1);
                ui.c.clip(Rect::new(area.x, 0.0, area.w, self.coach.page_end(size, self.now)));
                sections::draw(&mut ui, &mut self.ctl, area, self.scroll, self.section, &self.settings, &[], &[]);
                self.reset
                    .draw(&mut ui, &mut self.ctl, area, self.scroll, self.section, &self.settings);
                ui.c.unclip();
            }
            let seen = Seen {
                size,
                settings: &self.settings,
                section: self.section,
                searching: self.results,
                results: self.results,
                found: std::mem::take(&mut self.found),
            };
            self.go = self.coach.draw(&mut ui, &mut self.ctl, &seen);
            self.ctl.finish(&mut ui);
            drop(canvas);
            self.gfx.end().unwrap();
            self.input.end_frame();
            self.section = go.unwrap_or(self.section);
        }

        /// Deja pasar `secs`, fotograma a fotograma.
        fn wait(&mut self, secs: f64) {
            for _ in 0..(secs * 30.0) as usize {
                self.now += 1.0 / 30.0;
                self.frame();
            }
        }

        /// Un clic en lo que hay en ese punto, como lo resuelve la ventana.
        fn click(&mut self, p: Point) {
            self.input.mouse = Some(p);
            let hit = self.hits.iter().rev().find(|h| h.rect.contains(p)).unwrap().id;
            self.input.clicked = Some((hit, MouseButton::Left));
            self.frame();
            self.input.mouse = None;
        }

        fn click_on(&mut self, id: WidgetId) {
            let r = self.hits.iter().find(|h| h.id == id).unwrap().rect;
            self.click(r.center());
        }

        fn ring(&self) -> Option<Rect> {
            let mut ring = self.coach.ring;
            let (r, alpha) = ring.toward(None, false, self.now);
            (alpha >= 1.0).then(|| r.inset(RING_OUT, RING_OUT))
        }
    }

    #[test]
    fn it_is_done_by_doing_it() {
        for size in [SIZE, MIN] {
            let mut w = World::new(Step::Group, size);
            w.wait(0.7);
            let group = w.ring().expect("señala un grupo");
            assert!(group.right() < SIDEBAR_W);
            w.click(group.center());
            w.wait(0.2);
            assert_eq!((w.section, w.coach.line), (Section::Appearance, Line::Nice));
            w.wait(NICE_S + 0.5);
            assert_eq!((w.coach.guide.step(), w.coach.line), (Step::Search, Line::Search));
            assert!(w.ring().unwrap().y < SIDEBAR_TOP, "el buscador");
            assert_eq!(w.input.focused, None, "el teclado no se toca");
            w.results = true;
            w.wait(0.1);
            assert_eq!(w.coach.line, Line::Results);
            w.found = true;
            w.wait(0.1);
            assert_eq!(w.coach.line, Line::Nice);
            w.wait(NICE_S);
            assert!(w.coach.sought || matches!(w.go, Some(Go::Home)), "aquí no hay flechas dibujadas");
            w.section = Section::General;
            w.wait(0.7);
            assert!(w.go.is_none(), "ya hay una a la vista");
            let row = w.ring().expect("señala una fila");
            assert!(row.x > SIDEBAR_W && row.bottom() <= card_rect(size).y);
            w.click(Point::new(row.x + 30.0, row.center().y));
            w.wait(0.1);
            assert_eq!(w.coach.line, Line::Nice);
            assert_eq!(w.ring().map(|r| r.y), Some(row.y), "se queda en ella");
            w.wait(NICE_S + 0.5);
            assert_eq!((w.coach.guide.step(), w.ring()), (Step::End, None), "nada que restablecer");
            w.settings.lift_on_hover = !w.settings.lift_on_hover;
            w.wait(0.7);
            let reset = w.ring().expect("el botón de la sección");
            assert!(reset.y < 84.0 && reset.right() <= size.0 - PAD);
            assert!(!w.coach.leaving);
            w.click_on(wid("guide.next"));
            assert!(w.coach.leaving && w.coach.wait(w.now).is_none());
            w.wait(0.3);
            assert!(w.coach.gone(w.now));
        }
    }

    #[test]
    fn every_step_can_be_skipped_and_the_cross_stops_it() {
        let mut w = World::new(Step::Group, MIN);
        w.wait(0.3);
        for step in &Step::ALL[1..] {
            w.click_on(wid("guide.next"));
            assert_eq!(w.coach.guide.step(), *step);
            w.wait(0.1);
        }
        for step in Step::ALL {
            let mut w = World::new(step, MIN);
            w.wait(0.3);
            w.click_on(wid("guide.close"));
            assert!(w.coach.leaving, "{step:?}");
        }
    }

    #[test]
    fn it_scrolls_to_a_row_once_and_then_leaves_the_page_alone() {
        let mut w = World::new(Step::More, MIN);
        // Aquí la primera fila con flecha se salió por arriba y la segunda
        // aún no cabe.
        w.scroll = 130.0;
        w.frame();
        assert!(w.ctl.spots[0].at.y < 0.0);
        assert!(matches!(w.go, Some(Go::Row(Section::General, y)) if y < 0.0));
        w.wait(0.2);
        assert!(w.go.is_none());
        w.scroll = 0.0;
        w.wait(0.5);
        assert!(w.ring().is_some(), "vuelve a verse una");
    }

    #[test]
    fn a_click_on_the_card_does_not_reach_the_page() {
        let mut w = World::new(Step::More, MIN);
        w.scroll = 100.0;
        w.wait(0.3);
        let card = card_rect(MIN);
        w.click(Point::new(card.x + 5.0, card.y + 5.0));
        assert_eq!(w.ctl.unfolded, None);
        assert_eq!(w.coach.line, Line::More);
    }

    #[test]
    fn at_rest_it_asks_for_no_frames() {
        for step in Step::ALL {
            let mut w = World::new(step, SIZE);
            w.wait(3.2);
            assert!(!w.coach.moving(w.now) && w.coach.wait(w.now).is_none());
            let mut canvas = w.gfx.begin(RECT::default()).unwrap();
            let mut ui = Ui::new(&mut canvas, &mut w.input, &mut w.hits, w.now);
            let seen = Seen {
                size: w.size,
                settings: &w.settings,
                section: w.section,
                searching: false,
                results: false,
                found: false,
            };
            w.coach.draw(&mut ui, &mut w.ctl, &seen);
            assert!(!ui.anim_requested() && !ui.repaint_requested() && !ui.live_requested(), "{step:?}");
        }
    }

    #[test]
    fn every_sentence_fits_in_every_language_and_width() {
        let mut gfx = Gfx::software(96.0, HWND::default()).unwrap();
        gfx.set_surface(200, 200).unwrap();
        let mut canvas = gfx.begin(RECT::default()).unwrap();
        let (mut input, mut hits) = (Input::default(), Vec::new());
        let ui = &mut Ui::new(&mut canvas, &mut input, &mut hits, 1.0);
        let mut long = Vec::new();
        for l in Lang::ALL {
            let _l = scoped(l);
            // Lo que quita el marco de Windows al ancho de la ventana.
            let mut width = MIN.0 - 16.0;
            while width < 1400.0 {
                let button = button_w(ui);
                let room = text_room(card_rect((width, 480.0)), button);
                for line in Line::ALL {
                    let (title, sub) = line.words();
                    let h = ui.c.measure(title, &title_style(), room.w).1;
                    let low = ui.c.measure(&sub, &sub_style(), room.w).1 + LINES_GAP;
                    if h + low > room.h {
                        long.push(format!("{l:?} {width}: {title} / {sub}: {} > {}", h + low, room.h));
                    }
                }
                width += 20.0;
            }
        }
        assert!(long.is_empty(), "{long:#?}");
    }

    #[test]
    fn the_example_word_is_found_in_every_language() {
        for l in Lang::ALL {
            let _l = scoped(l);
            let word = Section::Mascot.title();
            assert!(rank(word, word, "", word).is_some(), "{l:?} {word}");
        }
    }

    #[test]
    fn the_card_is_seen_in_both_themes() {
        use notchi_core::settings_theme::contrast;
        for c in [LIGHT, DARK] {
            assert!(contrast(c.text, c.segment) >= 7.0 && contrast(c.text2, c.segment) >= 4.5);
            assert!(contrast(c.selected, c.window) >= 3.0, "el aro");
        }
    }
}
