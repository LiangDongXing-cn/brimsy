//! La visita guiada en marcha: cuándo se ofrece sola, qué hace cada botón y
//! cuándo deja sitio a otra cosa. Los pasos, en `notchi_core::tour`; el
//! dibujo, en `pages::tour`.

use super::*;
use crate::commands::TourCmd;
use crate::pages::tour::Phase;
use notchi_core::agent_hooks::Links;
use notchi_core::tour::{Has, Step, Tour};
use std::sync::OnceLock;

static SINK: OnceLock<EventSink> = OnceLock::new();

/// Por dónde llega lo que se pide en Ajustes (una vez, al arrancar).
pub fn init(sink: EventSink) {
    let _ = SINK.set(sink);
}

/// "Ver la visita", desde Acerca de.
pub fn ask() {
    if let Some(sink) = SINK.get() {
        sink.send(AppEvent::TakeTour);
    }
}

impl App {
    /// El paso que toca enseñar en el notch abierto. Un panel, el planificador
    /// o un archivo que se arrastra van antes.
    pub(super) fn tour_step(&self) -> Option<Step> {
        let free = self.expanded && !self.planner_open && self.st.panel.is_none() && self.st.drop_zone.is_none();
        let t = &self.st.ui.tour;
        t.step().filter(|_| free && t.phase == Phase::On)
    }

    /// El saludo de una instalación nueva, cuando el notch esté libre. Solo
    /// gasta una de sus veces si llega a verse.
    pub(super) fn offer_tour(&mut self) {
        if !self.tour_due || self.held(Caller::Pc) || self.peek.is_some() || self.hud.is_some() {
            return;
        }
        self.tour_due = false;
        self.st.settings.tour_offers = self.st.settings.tour_offers.saturating_sub(1);
        self.save_settings();
        self.greet();
    }

    fn greet(&mut self) {
        pinfo!("peek: {}", system_log_name(&PeekKind::Tour));
        self.st.ui.tour.greeted = clock::mono();
        self.show_peek(PeekKind::Tour, false);
    }

    /// Algo lo tapó antes de que se contestara: vuelve a salir, y era la misma vez.
    pub(super) fn requeue_tour(&mut self) {
        self.tour_due = true;
        self.st.settings.tour_offers = (self.st.settings.tour_offers + 1).min(notchi_core::tour::OFFERS);
        self.save_settings();
    }

    /// Empieza, desde el saludo o desde Ajustes.
    pub(super) fn take_tour(&mut self) {
        let made_up = self.st.ui.tour.made_up.filter(|_| self.simulate);
        let found = made_up.unwrap_or_else(crate::agent_link::found);
        let has = self.tour_has(found);
        self.open_tour(Tour::begin(has), found);
    }

    fn tour_has(&self, found: Links) -> Has {
        Has {
            mascot: self.st.settings.mascot,
            helpers: found.any(),
            // En una prueba la clave de este PC no quita el paso.
            startup: self.simulate || self.st.autostart == Some(false),
        }
    }

    /// Solo pruebas: en el paso `n` (1, el saludo) y con estos ayudantes.
    pub(super) fn sim_tour(&mut self, n: usize, helpers: Links) {
        self.st.ui.tour.made_up = Some(helpers);
        match Step::ALL.get(n.saturating_sub(1)).copied().unwrap_or(Step::Done) {
            Step::Hello if self.expanded => pwarn!("sim: the greeting needs a closed notch"),
            Step::Hello => {
                self.dismiss_peek();
                self.greet();
            }
            step => self.open_tour(Tour::begin_at(self.tour_has(helpers), step), helpers),
        }
    }

    fn open_tour(&mut self, tour: Tour, found: Links) {
        pinfo!("tour: started");
        self.no_more_offers();
        self.close_planner(true);
        self.close_panel();
        if self.text_focus {
            self.blur_text();
        }
        self.st.ui.tour.start(tour, found, &self.st.settings, clock::mono());
        self.expand();
        // Abrir pudo pedir una página (un recorte a la vista): aquí no.
        self.st.ui.tour.phase = Phase::On;
        self.request_frame();
    }

    fn no_more_offers(&mut self) {
        self.tour_due = false;
        if self.st.settings.tour_offers != 0 {
            self.st.settings.tour_offers = 0;
            self.save_settings();
        }
    }

    /// Se pidió otra cosa: la visita espera a que el notch se cierre.
    pub(super) fn tour_gives_way(&mut self) {
        if self.st.ui.tour.phase == Phase::On {
            self.st.ui.tour.phase = Phase::Aside;
        }
    }

    /// Cerrado el notch, la próxima vez sigue donde estaba.
    pub(super) fn tour_comes_back(&mut self) {
        if self.st.ui.tour.phase == Phase::Aside {
            self.st.ui.tour.phase = Phase::On;
        }
    }

    pub(super) fn turn_tour(&mut self, forward: bool) {
        if let Some(left) = self.st.ui.tour.turn(forward, clock::mono()) {
            if forward {
                self.tour_passed(left);
            }
            self.request_frame();
        }
    }

    /// Dejar atrás una pregunta es contestarla: no se hace otra vez.
    fn tour_passed(&mut self, step: Step) {
        let s = &mut self.st.settings;
        let asked = match step {
            Step::Startup => &mut s.autostart_asked,
            Step::Helpers => &mut s.links_asked,
            _ => return,
        };
        if !std::mem::replace(asked, true) {
            self.save_settings();
        }
    }

    /// Escape vale mientras se ve: abierto, o con el puntero en el saludo (si
    /// no, el Escape de otro programa lo quitaría sin que nadie lo mirara).
    pub(super) fn tour_takes_escape(&self) -> bool {
        self.tour_step().is_some() || (self.peek == Some(PeekKind::Tour) && self.hovering)
    }

    /// Saltar, Hecho o Escape. Lo que quedara por preguntar se pregunta en el
    /// próximo arranque, como siempre.
    pub(super) fn end_tour(&mut self) {
        self.no_more_offers();
        if self.peek == Some(PeekKind::Tour) {
            pinfo!("tour: skipped");
            return self.end_peek();
        }
        let Some(step) = self.st.ui.tour.step() else { return };
        pinfo!("tour: ended at {step:?}");
        self.tour_passed(step);
        self.st.ui.tour.phase = Phase::Over;
        // Abierto desde Ajustes, sin nadie encima: se cierra solo.
        self.let_go();
    }

    pub(super) fn tour_cmd(&mut self, c: TourCmd) {
        match c {
            TourCmd::Begin => self.take_tour(),
            TourCmd::End => self.end_tour(),
            TourCmd::Turn(forward) => self.turn_tour(forward),
            TourCmd::Face(kind) => {
                let mut s = self.st.settings.clone();
                s.mascot_kind = kind;
                self.apply_settings(s);
                self.st.ui.tour.picked(clock::mono());
            }
            TourCmd::Link(h, on) => {
                self.st.ui.tour.show_link(h, on);
                // En una prueba no se conecta nada de verdad.
                if !self.simulate {
                    crate::agent_link::report(self.sink.clone(), Some((h, on)));
                }
            }
            TourCmd::Startup(on) => {
                pinfo!("autostart: answered {}", if on { "yes" } else { "no" });
                self.st.settings.autostart = on;
                self.st.settings.autostart_asked = true;
                self.save_settings();
                // Decir que no solo toca la clave si se había dicho que sí.
                if !self.simulate && self.st.autostart != Some(on) {
                    // Ya: si cambia de idea antes de que se lea la clave, cuenta
                    // lo último que dijo.
                    self.st.autostart = Some(on);
                    autostart::report(self.sink.clone(), Some(on));
                }
                self.refresh_settings_window();
                self.turn_tour(true);
            }
            TourCmd::Settings => {
                self.end_tour();
                self.collapse();
                self.open_settings();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notchi_core::settings::NotchWidth;
    use notchi_core::store::Store;

    #[test]
    fn the_greeting_is_a_quiet_reminder() {
        let k = PeekKind::Tour;
        assert!(is_reminder(&k), "un aviso del sistema no lo quita");
        assert_eq!(peek_secs(&k, notchi_core::panels::NoteTime::Long), 20.0);
        assert!(peek_chime(&k).is_none());
        assert_eq!(peek_page(&k), None);
        assert_eq!(caller_of(&k), Some(Caller::Pc));
        assert!(system_peek_allowed(&k, &Settings::default()));
    }

    #[test]
    fn steps_glide_like_pages_and_the_page_comes_in_at_the_end() {
        let pages = Settings::default().pages;
        let go = |a: Mode, b: Mode| slide_forward(&a, &b, &pages);
        assert_eq!(go(Mode::Tour(Step::Move), Mode::Tour(Step::Face)), Some(true));
        assert_eq!(go(Mode::Tour(Step::Done), Mode::Tour(Step::Startup)), Some(false));
        assert_eq!(go(Mode::Tour(Step::Done), Mode::Open(PageKind::Music)), Some(true));
        assert_eq!(go(Mode::Tour(Step::Move), Mode::Planner), None);
        assert_eq!(wheel_page(&Mode::Tour(Step::Move)), None, "la rueda no cambia la página de debajo");
    }

    #[test]
    fn it_is_as_wide_as_the_pages_and_holds_every_helper() {
        for w in [NotchWidth::Normal, NotchWidth::Wide, NotchWidth::ExtraWide] {
            let mut st = AppState::new(
                Settings {
                    notch_width: w,
                    ..Settings::default()
                },
                Store::default(),
            );
            let mut all = Links::default();
            for h in Helper::ALL {
                *all.at(h) = true;
            }
            let s = st.settings.clone();
            st.ui.tour.start(Tour::begin(Has::default()), all, &s, 0.0);
            assert_eq!(
                geom_for_mode(&Mode::Tour(Step::Move), &st, false),
                Geom::new(w.dp(), pages::PAGE_H, 32.0)
            );
            let tall = geom_for_mode(&Mode::Tour(Step::Helpers), &st, false).h;
            assert_eq!(tall, pages::PAGE_H + st.ui.tour.extra(Step::Helpers));
        }
    }
}
