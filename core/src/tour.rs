//! La visita guiada para quien acaba de llegar: qué pasos tiene, por cuál va y
//! cuántas veces se ofrece sola. Lo que se ve está en `app/src/pages/tour.rs`.

use crate::settings::MascotKind;

/// Las veces que se ofrece sola, una por arranque. Sin contestar tras la
/// última, ya no vuelve: queda en Ajustes.
pub const OFFERS: u32 = 2;

/// Las mascotas que se enseñan para elegir; el resto, en Ajustes.
pub const FACES: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    /// El saludo, en un aviso pequeño: aún no hay nada abierto.
    Hello,
    /// Abrir el notch y pasar de página: el gesto mismo lleva al siguiente.
    Move,
    /// Elegir la mascota.
    Face,
    /// Los ayudantes de IA que hay en este PC.
    Helpers,
    /// Iniciar con Windows, la pregunta de siempre (D148).
    Startup,
    Done,
}

impl Step {
    pub const ALL: [Step; 6] = [Step::Hello, Step::Move, Step::Face, Step::Helpers, Step::Startup, Step::Done];
}

/// Lo que hay para enseñar: un paso sin nada que decidir no sale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Has {
    pub mascot: bool,
    pub helpers: bool,
    /// Aún no arranca con Windows.
    pub startup: bool,
}

/// Una visita con el notch abierto. Los pasos se deciden al empezar: que se
/// añada o se quite uno a medias movería los puntos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tour {
    has: Has,
    at: Step,
}

impl Tour {
    /// Tras el saludo, en el primer paso.
    pub fn begin(has: Has) -> Self {
        Self { has, at: Step::Move }
    }

    /// En `step` o, si no lo hay, en el siguiente que haya.
    pub fn begin_at(has: Has, step: Step) -> Self {
        let mut t = Self::begin(has);
        t.at = t.steps().find(|s| *s >= step).unwrap_or(Step::Done);
        t
    }

    pub fn step(&self) -> Step {
        self.at
    }

    /// Los pasos con el notch abierto, un punto por cada uno.
    pub fn steps(&self) -> impl DoubleEndedIterator<Item = Step> {
        let has = self.has;
        Step::ALL.into_iter().filter(move |s| match s {
            Step::Hello => false,
            Step::Face => has.mascot,
            Step::Helpers => has.helpers,
            Step::Startup => has.startup,
            Step::Move | Step::Done => true,
        })
    }

    pub fn is_first(&self) -> bool {
        self.at == Step::Move
    }

    pub fn is_last(&self) -> bool {
        self.at == Step::Done
    }

    /// Pasa al siguiente o vuelve al anterior; no da la vuelta, porque acabar
    /// es cosa de un botón. Devuelve el que deja, si se movió.
    pub fn turn(&mut self, forward: bool) -> Option<Step> {
        // En el primero no hay nada detrás: probar hacia el otro lado también
        // es haber aprendido a moverse.
        let to = if forward || self.is_first() {
            self.steps().find(|s| *s > self.at)
        } else {
            self.steps().rev().find(|s| *s < self.at)
        }?;
        Some(std::mem::replace(&mut self.at, to))
    }
}

/// Las veces que se ofrecerá sola en una instalación. Solo si es nueva de
/// verdad: sin ajustes ni datos de Brimsy, ni de Notchi.
pub fn offers(settings: bool, data: bool, notchi: bool) -> u32 {
    if settings || data || notchi {
        0
    } else {
        OFFERS
    }
}

/// Las que se enseñan para elegir, con la de ahora entre ellas.
pub fn faces(now: MascotKind) -> [MascotKind; FACES] {
    let mut all: [MascotKind; FACES] = std::array::from_fn(|i| MascotKind::ALL[i]);
    if !all.contains(&now) {
        all[FACES - 1] = now;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Has = Has {
        mascot: true,
        helpers: true,
        startup: true,
    };

    #[test]
    fn it_goes_through_every_step_and_stops_at_the_end() {
        let mut t = Tour::begin(ALL);
        let mut seen = vec![t.step()];
        while t.turn(true).is_some() {
            seen.push(t.step());
        }
        assert_eq!(seen, Step::ALL[1..]);
        assert!(t.is_last());
        assert_eq!(t.turn(true), None, "acabar es un botón, no un gesto de más");
        assert_eq!(t.step(), Step::Done);
    }

    #[test]
    fn it_goes_back_and_tells_which_step_it_leaves() {
        let mut t = Tour::begin_at(ALL, Step::Startup);
        assert_eq!(t.turn(false), Some(Step::Startup));
        assert_eq!(t.step(), Step::Helpers);
        assert_eq!(t.turn(true), Some(Step::Helpers));
        assert_eq!(t.step(), Step::Startup);
    }

    #[test]
    fn a_step_with_nothing_to_decide_is_left_out() {
        let mut t = Tour::begin(Has::default());
        assert_eq!(t.steps().collect::<Vec<_>>(), [Step::Move, Step::Done]);
        assert_eq!(t.turn(true), Some(Step::Move));
        assert!(t.is_last());
        let no_helpers = Has { helpers: false, ..ALL };
        assert!(!Tour::begin(no_helpers).steps().any(|s| s == Step::Helpers));
        assert_eq!(Tour::begin_at(no_helpers, Step::Helpers).step(), Step::Startup);
    }

    #[test]
    fn trying_the_other_way_on_the_first_step_counts_too() {
        let mut t = Tour::begin(ALL);
        assert_eq!(t.turn(false), Some(Step::Move));
        assert_eq!(t.step(), Step::Face);
    }

    #[test]
    fn the_greeting_is_never_inside_the_open_notch() {
        assert_eq!(Tour::begin_at(ALL, Step::Hello).step(), Step::Move);
        assert!(Tour::begin(ALL).steps().all(|s| s != Step::Hello));
    }

    #[test]
    fn only_a_new_install_is_offered_it() {
        assert_eq!(offers(false, false, false), OFFERS);
        for (settings, data, notchi) in [(true, false, false), (false, true, false), (false, false, true)] {
            assert_eq!(offers(settings, data, notchi), 0);
        }
    }

    #[test]
    fn settings_from_before_never_offer_it() {
        let read = |json: &str| {
            serde_json::from_str::<crate::settings::Settings>(json)
                .unwrap()
                .sanitized()
                .tour_offers
        };
        assert_eq!(read("{}"), 0);
        assert_eq!(read(r#"{"autostart_asked":true}"#), 0);
        assert_eq!(read(r#"{"tour_offers":"x"}"#), 0);
        assert_eq!(read(r#"{"tour_offers":1}"#), 1);
        assert_eq!(read(r#"{"tour_offers":99}"#), OFFERS);
    }

    #[test]
    fn the_mascot_of_now_is_always_among_the_ones_to_pick() {
        for k in MascotKind::ALL {
            let f = faces(k);
            assert!(f.contains(&k));
            for (i, a) in f.iter().enumerate() {
                assert!(!f[..i].contains(a), "{a:?} sale dos veces");
            }
        }
    }
}
