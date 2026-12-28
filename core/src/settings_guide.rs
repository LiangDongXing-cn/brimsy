//! La guía de la ventana de ajustes: qué se practica, cuándo está hecho y por
//! dónde va el aro que lo señala. Lo que dice y su dibujo son de la app
//! (`settings_window/guide.rs`).

use crate::fade::Fade;
use crate::geom::{lerp, Rect};

/// Lo que se queda el elogio antes de pasar solo a lo siguiente (s).
pub const NICE_S: f64 = 1.1;
/// Lo que tarda el aro en ir de una cosa a otra, en salir y en irse (s).
const GLIDE_S: f64 = 0.3;
const IN_S: f64 = 0.18;
const OUT_S: f64 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Abrir otro grupo de la lista.
    Group,
    /// Buscar algo e ir a ello.
    Search,
    /// Desplegar una fila con flecha.
    More,
    /// Cómo se deshace lo que se cambie.
    End,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Group, Step::Search, Step::More, Step::End];

    fn next(self) -> Option<Step> {
        Self::ALL.get(self as usize + 1).copied()
    }
}

/// Lo que acaba de hacer el usuario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// Está en este grupo.
    Group(usize),
    /// Fue a un resultado del buscador.
    Found,
    Unfolded,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    at: Step,
    /// El grupo en el que se estaba al empezar.
    from: usize,
    /// Desde cuándo se le está felicitando.
    nice: Option<f64>,
}

impl Guide {
    pub fn begin(from: usize) -> Self {
        Self::begin_at(Step::Group, from)
    }

    pub fn begin_at(at: Step, from: usize) -> Self {
        Self { at, from, nice: None }
    }

    pub fn step(&self) -> Step {
        self.at
    }

    pub fn praising(&self) -> bool {
        self.nice.is_some()
    }

    /// Devuelve si con eso acaba de cumplir el paso.
    pub fn did(&mut self, what: Did, now: f64) -> bool {
        let done = match (self.at, what) {
            (Step::Group, Did::Group(g)) => g != self.from,
            (Step::Search, Did::Found) | (Step::More, Did::Unfolded) => true,
            _ => false,
        };
        if !done || self.praising() {
            return false;
        }
        self.nice = Some(now);
        true
    }

    /// Lo que falta para que se acabe el elogio (s).
    pub fn wait(&self, now: f64) -> Option<f64> {
        self.nice.map(|t| (t + NICE_S - now).max(0.0))
    }

    /// Acabado el elogio pasa al siguiente; devuelve si pasó.
    pub fn tick(&mut self, now: f64) -> bool {
        self.wait(now) == Some(0.0) && self.forward()
    }

    /// Al siguiente paso; `false` si era el último.
    pub fn forward(&mut self) -> bool {
        let Some(to) = self.at.next() else { return false };
        self.at = to;
        self.nice = None;
        true
    }
}

/// Una fila con flecha de la página.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub id: u64,
    /// La sección en la que está.
    pub place: u64,
    pub at: Rect,
    pub open: bool,
}

impl Spot {
    /// Si se ve entera entre `top` y `bottom`.
    pub fn inside(&self, (top, bottom): (f32, f32)) -> bool {
        self.at.y >= top && self.at.bottom() <= bottom
    }
}

/// La fila que se señala: la de antes (`keep`) mientras se vea y siga
/// plegada, para que el aro no salte al desplazar la página; si no, la primera.
pub fn choose(rows: &[Spot], keep: Option<u64>, view: (f32, f32)) -> Option<Spot> {
    let mut fit = rows.iter().filter(|r| !r.open && r.inside(view));
    fit.clone().find(|r| Some(r.id) == keep).or_else(|| fit.next()).copied()
}

/// El aro que señala. Va de una cosa a la siguiente; si la cosa misma se mueve
/// (la página se desplaza, un grupo se abre encima) va pegado a ella.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    key: Option<u64>,
    from: Rect,
    at: Rect,
    way: Fade,
    shown: Fade,
}

impl Default for Ring {
    fn default() -> Self {
        Self {
            key: None,
            from: Rect::default(),
            at: Rect::default(),
            way: Fade::still(1.0),
            shown: Fade::still(0.0),
        }
    }
}

impl Ring {
    /// Hacia `to`, o a irse. `calm`: sin recorrido, solo aparece allí.
    /// Devuelve dónde está y cuánto se ve.
    pub fn toward(&mut self, to: Option<(u64, Rect)>, calm: bool, now: f64) -> (Rect, f32) {
        let Some((key, r)) = to else {
            self.key = None;
            self.shown.aim(0.0, OUT_S, now);
            return (self.at, self.shown.at(now));
        };
        if self.key != Some(key) {
            self.key = Some(key);
            if calm || self.shown.at(now) <= 0.0 {
                self.way = Fade::still(1.0);
                self.shown = Fade::still(0.0);
            } else {
                self.from = self.at;
                self.way = Fade::still(0.0);
                self.way.aim(1.0, GLIDE_S, now);
            }
        }
        self.shown.aim(1.0, IN_S, now);
        let (a, t) = (self.from, self.way.at(now));
        self.at = if t >= 1.0 {
            r
        } else {
            Rect::new(lerp(a.x, r.x, t), lerp(a.y, r.y, t), lerp(a.w, r.w, t), lerp(a.h, r.h, t))
        };
        (self.at, self.shown.at(now))
    }

    pub fn moving(&self, now: f64) -> bool {
        !self.way.done(now) || !self.shown.done(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_ends_with_its_own_action() {
        let mut g = Guide::begin(0);
        assert!(!g.did(Did::Group(0), 1.0), "sigue donde estaba");
        assert!(!g.did(Did::Found, 1.0) && !g.did(Did::Unfolded, 1.0));
        assert!(g.did(Did::Group(3), 1.0));
        assert!(!g.did(Did::Group(3), 1.5), "una vez basta");
        assert!(!g.tick(1.0 + NICE_S - 0.01));
        assert_eq!(g.step(), Step::Group);
        assert!(g.tick(1.0 + NICE_S));
        assert_eq!((g.step(), g.praising()), (Step::Search, false));
        assert!(!g.tick(99.0), "sin hacerlo no pasa solo");
        assert!(g.did(Did::Found, 100.0) && g.tick(102.0));
        assert!(!g.did(Did::Group(1), 102.0));
        assert!(g.did(Did::Unfolded, 103.0) && g.tick(105.0));
        assert_eq!(g.step(), Step::End);
        assert!(!g.forward(), "tras el último no hay más");
    }

    #[test]
    fn any_step_can_be_skipped_also_while_praised() {
        let mut g = Guide::begin(2);
        assert!(g.did(Did::Group(0), 1.0));
        assert!(g.wait(1.1).is_some_and(|s| s > 0.9 && s < NICE_S));
        assert!(g.forward());
        assert_eq!(g.wait(1.1), None);
        assert_eq!(g.step(), Step::Search);
        assert!(g.forward() && g.forward() && !g.forward());
    }

    fn spot(id: u64, y: f32, open: bool) -> Spot {
        Spot {
            id,
            place: 0,
            at: Rect::new(0.0, y, 100.0, 60.0),
            open,
        }
    }

    #[test]
    fn it_points_at_a_folded_row_in_view_and_stays_with_it() {
        let view = (0.0, 300.0);
        let rows = [
            spot(1, -20.0, false),
            spot(2, 50.0, true),
            spot(3, 120.0, false),
            spot(4, 200.0, false),
        ];
        assert_eq!(choose(&rows, None, view).map(|r| r.id), Some(3));
        assert_eq!(choose(&rows, Some(4), view).map(|r| r.id), Some(4));
        assert_eq!(choose(&rows, Some(2), view).map(|r| r.id), Some(3), "ya está desplegada");
        assert_eq!(choose(&rows, Some(1), view).map(|r| r.id), Some(3), "se salió por arriba");
        assert_eq!(choose(&rows, None, (0.0, 100.0)), None);
    }

    const A: Rect = Rect::new(0.0, 0.0, 100.0, 30.0);
    const B: Rect = Rect::new(400.0, 200.0, 300.0, 60.0);

    #[test]
    fn the_ring_appears_in_place_and_then_glides() {
        let mut r = Ring::default();
        assert_eq!(r.toward(Some((1, A)), false, 1.0), (A, 0.0), "sale donde toca");
        assert_eq!(r.toward(Some((1, A)), false, 2.0), (A, 1.0));
        assert!(!r.moving(2.0));
        let mut x = r.toward(Some((2, B)), false, 2.0).0.x;
        assert_eq!(x, A.x, "arranca de donde estaba");
        for i in 1..=30 {
            let at = r.toward(Some((2, B)), false, 2.0 + i as f64 / 60.0).0;
            assert!(at.x >= x && at.x - x < 400.0 * 0.2, "sin saltos: {x} -> {}", at.x);
            x = at.x;
        }
        assert_eq!(x, B.x);
        assert!(!r.moving(2.5));
    }

    #[test]
    fn it_turns_back_halfway_without_a_jump() {
        let mut r = Ring::default();
        r.toward(Some((1, A)), false, 0.0);
        r.toward(Some((1, A)), false, 1.0);
        r.toward(Some((2, B)), false, 1.0);
        let mid = r.toward(Some((2, B)), false, 1.1).0;
        assert_eq!(r.toward(Some((1, A)), false, 1.1).0, mid);
    }

    #[test]
    fn at_rest_it_follows_what_moves() {
        let mut r = Ring::default();
        r.toward(Some((1, A)), false, 0.0);
        r.toward(Some((1, A)), false, 1.0);
        let down = A.offset(0.0, 48.0);
        assert_eq!(r.toward(Some((1, down)), false, 1.0).0, down);
    }

    #[test]
    fn it_leaves_where_it_was_and_comes_to_rest() {
        let mut r = Ring::default();
        r.toward(Some((1, A)), false, 0.0);
        r.toward(Some((1, A)), false, 1.0);
        assert_eq!(r.toward(None, false, 1.0), (A, 1.0));
        assert!(r.moving(1.0));
        assert_eq!(r.toward(None, false, 1.2), (A, 0.0));
        assert!(!r.moving(1.2));
    }

    #[test]
    fn without_motion_it_only_fades() {
        let mut r = Ring::default();
        r.toward(Some((1, A)), true, 0.0);
        r.toward(Some((1, A)), true, 1.0);
        assert_eq!(r.toward(Some((2, B)), true, 1.0), (B, 0.0));
        assert_eq!(r.toward(Some((2, B)), true, 2.0), (B, 1.0));
    }
}
