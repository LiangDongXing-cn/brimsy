//! La tira de la visita guiada bajo las páginas y los paneles de verdad: la
//! mascota, lo que se pide ahora, un botón para saltarlo y una cruz para
//! acabar. Lo que hay encima se usa como siempre; aquí solo se cuenta.

use super::tour::{guide, progress_line, quit};
use super::PageKind;
use crate::commands::{Command, TourCmd};
use crate::gfx::{TextStyle, Weight};
use crate::state::AppState;
use crate::ui::{wid, PillStyle, Ui};
use notchi_core::geom::{palette, Color, Point, Rect};
use notchi_core::panels::PullPick;
use notchi_core::tour::Task;
use notchi_core::{t, tf};

/// Lo que alarga el notch.
pub const H: f32 = 50.0;
/// El centro de la mascota y su tamaño, y dónde empieza el texto.
const FACE: Point = Point::new(42.0, 22.0);
const FACE_GROW: f32 = 0.74;
const TEXT_X: f32 = 78.0;
/// El texto y los botones van centrados aquí; debajo queda la línea.
const MID: f32 = 22.0;
/// Dos líneas.
const TEXT_H: f32 = 34.0;
const GAP: f32 = 8.0;
/// La cruz, desde el borde derecho.
pub const QUIT_X: f32 = 30.0;
const BUTTON_H: f32 = 22.0;
/// Lo que se tarda de una frase a otra (s), y lo que suben (dp).
const TURN_S: f64 = 0.3;
const RISE: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Dejar esto sin hacer.
    Skip,
    Next,
    Done,
    /// Que la fila se quede, o no.
    Keep,
}

/// Lo que dice la tira.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub say: String,
    pub button: Option<Button>,
    /// Las páginas vistas, de cuántas.
    pub count: Option<(u32, u32)>,
}

impl Line {
    fn new(say: impl Into<String>, button: Button) -> Self {
        Self {
            say: say.into(),
            button: Some(button),
            count: None,
        }
    }
}

/// Lo que la tira enseñaba: al irse aún se ve, y al cambiar se funden.
#[derive(Debug, Default)]
pub struct Shown {
    line: Option<Line>,
    old: Option<Line>,
    since: f64,
}

/// Para qué es una página, en una frase.
pub fn about(p: PageKind) -> &'static str {
    match p {
        PageKind::Music => t!(
            "Música y vídeo: pausa, salta y sigue la letra desde aquí.",
            "Music and video: pause, skip and follow the lyrics."
        ),
        PageKind::Pomodoro => t!(
            "Concentración, temporizador y cronómetro, con aviso al acabar.",
            "Focus, timer and stopwatch. It tells you when time is up."
        ),
        PageKind::Water => t!(
            "Apunte lo que bebe y, si quiere, se lo recuerdo.",
            "Keep track of what you drink, with reminders if you like."
        ),
        PageKind::Shelf => t!(
            "Arrastre aquí un archivo para tenerlo a mano.",
            "Drag a file here to keep it at hand."
        ),
        PageKind::Todo => t!(
            "Sus tareas, con fecha y aviso si quiere.",
            "Your tasks, with a date and a reminder if you like."
        ),
        PageKind::Devices => t!(
            "La batería de sus auriculares, ratón y mandos.",
            "The battery of your headphones, mouse and controllers."
        ),
        PageKind::Clipboard => t!(
            "Lo que ha copiado, para pegarlo otra vez.",
            "What you copied, ready to paste again."
        ),
        PageKind::Agents => t!(
            "Lo que hacen sus ayudantes de IA, y lo que gastan.",
            "What your AI helpers are doing, and what they use."
        ),
    }
}

/// Con qué se puede hacer en este PC.
#[derive(Clone, Copy, Debug)]
pub struct Ways {
    pub touchpad: bool,
    /// Deslizar hacia abajo abre un panel.
    pub pull: bool,
    /// El panel enseña la flecha que vuelve.
    pub arrow: bool,
    /// Con la fila, la tecla de Windows abre su Inicio.
    pub win_key: bool,
}

impl Ways {
    pub fn of(st: &AppState) -> Self {
        let (s, touchpad) = (&st.settings, st.touchpad.present);
        Self {
            touchpad,
            pull: touchpad && s.pull_down != PullPick::Off,
            arrow: s.back_arrow.shows(touchpad),
            win_key: s.taskbar_win_key,
        }
    }
}

/// Lo que se pide. `None` si el paso tiene página propia.
pub fn ask(task: Task, page: PageKind, w: Ways, aside: Option<&str>) -> Option<Line> {
    let skip = |say: &str| Line::new(say, Button::Skip);
    Some(match task {
        Task::Turn if w.touchpad => skip(t!(
            "Pase de página: deslice dos dedos a un lado o pulse la flecha.",
            "Turn the page: swipe sideways with two fingers, or click the arrow."
        )),
        Task::Turn => skip(t!(
            "Pase de página: gire la rueda o pulse la flecha del lado.",
            "Turn the page: scroll, or click the arrow at the side."
        )),
        Task::Look => Line::new(about(page), Button::Next),
        Task::Jump => skip(t!(
            "Señale los puntos de encima y pulse un icono.",
            "Point at the dots above and click an icon."
        )),
        Task::Open if w.pull => skip(t!(
            "Esta fila puede ser su barra de tareas. Deslice dos dedos hacia abajo.",
            "This row can be your taskbar. Swipe down with two fingers."
        )),
        Task::Open => skip(t!(
            "Esta fila puede ser su barra de tareas. Pulse un icono de arriba.",
            "This row can be your taskbar. Click an icon at the top."
        )),
        Task::Beside if w.touchpad => skip(t!(
            "Deslice a un lado, o pulse la flecha: el panel siguiente.",
            "Swipe sideways, or click the arrow, for the next panel."
        )),
        Task::Beside => skip(t!(
            "Pulse la flecha del lado: el panel siguiente.",
            "Click the arrow at the side for the next panel."
        )),
        Task::Close if w.touchpad => skip(t!("Deslice hacia arriba para volver.", "Swipe up to go back.")),
        Task::Close if w.arrow => skip(t!("Pulse la flecha de abajo para volver.", "Click the arrow below to go back.")),
        Task::Close => skip(t!("Pulse su icono otra vez para volver.", "Click its icon again to go back.")),
        Task::Keep if w.win_key => Line::new(
            t!(
                "¿Se queda la fila? La tecla de Windows abrirá su Inicio.",
                "Keep this row? The Windows key will open its Start."
            ),
            Button::Keep,
        ),
        Task::Keep => Line::new(t!("¿Se queda la fila?", "Keep this row?"), Button::Keep),
        Task::Aside => Line::new(
            tf!(
                "Mantenga {} y me aparto. Suelte, aléjese y vuelva aquí.",
                "Hold {} and I step aside. Let go, move away and come back.",
                aside.unwrap_or_default()
            ),
            Button::Skip,
        ),
        Task::Settings => skip(t!(
            "Ahora los ajustes: señale los puntos y pulse el engranaje.",
            "Now the settings: point at the dots and click the gear."
        )),
        Task::Done => Line::new(
            t!(
                "¡Eso es todo! Esta visita está en Configuración\u{a0}> Acerca de.",
                "That's it! This tour is in Settings\u{a0}> About."
            ),
            Button::Done,
        ),
        Task::Choose => return None,
    })
}

pub fn nice() -> Line {
    Line {
        say: t!("¡Bien!", "Nice!").into(),
        button: None,
        count: None,
    }
}

fn say_style() -> TextStyle {
    TextStyle::new(12.0).wrap()
}

fn quiet_style() -> TextStyle {
    TextStyle::new(11.5).weight(Weight::Semibold).center()
}

fn count_text((n, all): (u32, u32)) -> String {
    tf!("{} de {}", "{} of {}", n, all)
}

/// Lo que ocupa cada botón, de derecha a izquierda, con su texto.
fn buttons(ui: &mut Ui, b: Button) -> Vec<(&'static str, f32)> {
    let quiet = |ui: &mut Ui, s: &'static str| (s, ui.c.measure(s, &quiet_style(), 200.0).0.ceil() + 12.0);
    match b {
        Button::Skip => vec![quiet(ui, t!("Saltar", "Skip"))],
        Button::Next => vec![quiet(ui, t!("Siguiente", "Next"))],
        Button::Done => vec![quiet(ui, t!("Hecho", "Done"))],
        Button::Keep => {
            let keep = t!("Dejarla", "Keep");
            vec![quiet(ui, t!("Ahora no", "Not now")), (keep, ui.pill_width(keep, false, true))]
        }
    }
}

/// El sitio del texto en una tira de `w` de ancho.
fn text_w(ui: &mut Ui, w: f32, line: &Line) -> f32 {
    let taken: f32 = line.button.map_or(0.0, |b| buttons(ui, b).iter().map(|b| b.1 + 2.0).sum());
    let count = line.count.map_or(0.0, |c| ui.c.measure(&count_text(c), &count_style(), 100.0).0);
    w - TEXT_X - QUIT_X - 12.0 - taken.max(count) - GAP
}

fn count_style() -> TextStyle {
    TextStyle::new(10.5).color(palette::TEXT_FAINT).tabular().center()
}

/// Dibuja la tira en `r`. `live`: la visita sigue ahí; si no, es la que se va,
/// con lo último que dijo.
pub fn draw(ui: &mut Ui, st: &mut AppState, r: Rect, live: bool) {
    if live {
        let line = st.ui.tour.line(st);
        let s = &mut st.ui.tour.shown;
        if line.is_some() && s.line != line {
            // La frase nueva entra desde abajo; un número que cambia, no.
            let same = s.line.as_ref().map(|l| &l.say) == line.as_ref().map(|l| &l.say);
            if !same {
                s.old = s.line.take();
                s.since = ui.now;
            }
            s.line = line;
        }
    }
    let Some(line) = st.ui.tour.shown.line.clone() else { return };
    let k = if ui.input.calm {
        1.0
    } else {
        ((ui.now - st.ui.tour.shown.since) / TURN_S).clamp(0.0, 1.0) as f32
    };
    // Primero se va la de antes: juntas no se leería ninguna.
    let gone = (k / 0.4).min(1.0);
    let left = (1.0 - ((k - 0.4) / 0.6).max(0.0)).powi(3);
    if st.ui.tour.strip.moves {
        ui.request_anim();
    }
    if k < 1.0 {
        ui.request_anim();
    } else {
        st.ui.tour.shown.old = None;
    }
    guide(ui, st, Point::new(r.x + FACE.x, r.y + FACE.y), FACE_GROW);
    let old = st.ui.tour.shown.old.clone();
    for (line, alpha, dy) in old
        .iter()
        .map(|l| (l, 1.0 - gone, -RISE * gone * gone))
        .chain([(&line, 1.0 - left, RISE * left)])
    {
        let w = text_w(ui, r.w, line);
        let at = Rect::new(r.x + TEXT_X, r.y + MID - TEXT_H / 2.0 + dy, w, TEXT_H);
        let snap = ui.c.set_text_snap(k >= 1.0);
        ui.c.text(&line.say, at, &say_style().color(palette::TEXT.mul_alpha(alpha)));
        ui.c.set_text_snap(snap);
    }
    if quit(ui, Point::new(r.right() - QUIT_X, r.y + MID)) {
        st.cmd(Command::Tour(TourCmd::End));
    }
    if let Some(b) = line.button {
        draw_buttons(ui, st, r, b, line.count);
    }
    progress_line(ui, st, Point::new(r.center().x, r.bottom() - 7.0));
}

fn draw_buttons(ui: &mut Ui, st: &mut AppState, r: Rect, b: Button, count: Option<(u32, u32)>) {
    let mut right = r.right() - QUIT_X - 12.0;
    let y = r.y + MID - if count.is_some() { 7.0 } else { 0.0 };
    let all = buttons(ui, b);
    if let Some(c) = count {
        let at = Rect::new(right - all[0].1 - 10.0, y + 9.0, all[0].1 + 20.0, 14.0);
        ui.c.text(&count_text(c), at, &count_style());
    }
    for (i, (label, w)) in all.into_iter().enumerate() {
        let at = Rect::new(right - w, y - BUTTON_H / 2.0, w, BUTTON_H);
        right = at.x - 2.0;
        let (id, cmd) = match (b, i) {
            (Button::Skip | Button::Next, _) => ("coach.go", TourCmd::Turn(true)),
            (Button::Done, _) => ("coach.go", TourCmd::End),
            (Button::Keep, 0) => ("coach.drop", TourCmd::Keep(false)),
            (Button::Keep, _) => ("coach.keep", TourCmd::Keep(true)),
        };
        let clicked = if (b, i) == (Button::Keep, 1) {
            ui.pill(wid(id), at, label, None, PillStyle::Primary(palette::BLUE)).clicked
        } else {
            // Callado: lo que se pide es hacerlo.
            let rest = if b == Button::Skip { palette::TEXT_DIM } else { palette::BLUE };
            let rest = if b == Button::Keep { palette::TEXT_DIM } else { rest };
            ui.tile(wid(id), at, BUTTON_H / 2.0, Color::white(0.0), |ui, lit| {
                ui.c.text(label, at, &quiet_style().color(Color::lerp(rest, palette::TEXT, lit)));
            })
            .clicked
        };
        if clicked {
            st.cmd(Command::Tour(cmd));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::tour::tests::with_ui;
    use notchi_core::i18n::{scoped, Lang};
    use notchi_core::settings::{NotchWidth, Settings};
    use notchi_core::step_aside::Trigger;

    const TASKS: [Task; 11] = [
        Task::Turn,
        Task::Look,
        Task::Jump,
        Task::Open,
        Task::Beside,
        Task::Close,
        Task::Keep,
        Task::Aside,
        Task::Choose,
        Task::Settings,
        Task::Done,
    ];

    fn ways() -> impl Iterator<Item = Ways> {
        (0..16).map(|b| Ways {
            touchpad: b & 1 > 0,
            pull: b & 1 > 0 && b & 2 > 0,
            arrow: b & 4 > 0,
            win_key: b & 8 > 0,
        })
    }

    #[test]
    fn every_sentence_fits_beside_its_buttons() {
        with_ui(|ui| {
            for l in Lang::ALL {
                let _l = scoped(l);
                let mut lines = vec![nice()];
                for w in ways() {
                    for task in TASKS {
                        lines.extend(ask(task, PageKind::Music, w, Some("Shift")));
                    }
                }
                for k in Trigger::ALL {
                    let mut s = Settings::default();
                    (s.aside.first, s.aside.second) = (k, Trigger::Off);
                    let key = crate::pages::tour::aside_key(&s);
                    lines.extend(ask(Task::Aside, PageKind::Music, ways().next().unwrap(), key).filter(|_| key.is_some()));
                }
                for p in PageKind::ALL {
                    let mut line = ask(Task::Look, p, ways().next().unwrap(), None).unwrap();
                    line.count = Some((8, 8));
                    lines.push(line);
                }
                lines.dedup();
                let mut long = Vec::new();
                for w in [NotchWidth::Normal, NotchWidth::Wide, NotchWidth::ExtraWide].map(|w| w.dp()) {
                    for line in &lines {
                        let room = text_w(ui, w, line);
                        let (_, h) = ui.c.measure(&line.say, &say_style(), room);
                        if room < 100.0 || h > TEXT_H {
                            long.push(format!("{w} ({room:.0}x{h:.0}): {}", line.say));
                        }
                    }
                }
                long.dedup();
                assert!(long.is_empty(), "{l:?}: {long:#?}");
            }
        });
    }

    #[test]
    fn only_a_choice_has_its_own_page() {
        for w in ways() {
            for task in TASKS {
                assert_eq!(ask(task, PageKind::Music, w, None).is_none(), task == Task::Choose);
            }
        }
    }
}
