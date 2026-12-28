//! Lo que hace la mascota dentro de un aviso o de un HUD: se come una
//! descarga, mira con sed una gota, se pone los auriculares. Cada escena es
//! una función pura del tiempo y acaba quieta: a partir de ahí el aviso no
//! pide más fotogramas.

use crate::mascot::{hops, Pose, Wear, MORPH_S};
use crate::settings::{MascotMood, Settings};

/// Lo que espera a que el aviso se abra.
pub const LEAD_S: f64 = 0.16;
/// Lo que tarda en caer una descarga.
const FALL_S: f32 = 0.6;
/// Con este brillo o más se pone las gafas de sol; con este o menos, abre
/// mucho los ojos.
pub const BRIGHT: u8 = 90;
pub const DARK: u8 = 15;

/// Qué escena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    /// Una descarga que cae al Estante: se la come.
    Catch,
    /// Con el Estante lleno se le queda en la cabeza.
    Loaded,
    /// Hora de beber: mira la gota que no alcanza.
    Thirsty,
    /// Se fue Internet, y volvió.
    Offline,
    Online,
    /// Un ayudante de IA se paró por un error.
    Oops,
    /// Llegaron los auriculares.
    Listen,
    /// Bloq Mayús: grita, y deja de gritar.
    Shout,
    Calm,
    /// El brillo pasa a ser mucho, gafas de sol; o muy poco, ojos como platos.
    Dazzled,
    Dusk,
}

/// Lo que cae sobre la mascota, o la gota que mira.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    /// Por dónde va: 0 arriba, 1 donde acaba.
    pub at: f32,
    pub size: f32,
}

impl Play {
    pub const ALL: [Play; 11] = [
        Play::Catch,
        Play::Loaded,
        Play::Thirsty,
        Play::Offline,
        Play::Online,
        Play::Oops,
        Play::Listen,
        Play::Shout,
        Play::Calm,
        Play::Dazzled,
        Play::Dusk,
    ];

    /// Lo que se mueve; después se queda como acabó.
    pub fn secs(self) -> f64 {
        match self {
            Play::Catch => 1.3,
            Play::Loaded => 1.5,
            Play::Thirsty => 2.0,
            Play::Offline => 2.1,
            Play::Online => 1.2,
            Play::Oops => 1.9,
            Play::Listen => 2.15,
            Play::Shout => 0.9,
            Play::Calm => 0.7,
            Play::Dazzled | Play::Dusk => 1.9,
        }
    }

    /// Si le toca salir: en los avisos, menos a la tranquila; en los HUDs,
    /// solo a la juguetona, que contestan a una tecla y salen a menudo. El
    /// error lo cuenta la del ayudante, tenga el carácter que tenga.
    pub fn comes(self, s: &Settings) -> bool {
        match self {
            Play::Oops => true,
            Play::Shout | Play::Calm | Play::Dazzled | Play::Dusk => plays_along(s),
            _ => around(s) && s.mascot_mood != MascotMood::Quiet,
        }
    }

    /// La cara a los `t` segundos.
    pub fn pose(self, t: f64) -> Pose {
        let end = self.secs() as f32;
        let t = (t.max(0.0) as f32).min(end);
        let morph = MORPH_S as f32;
        let (awake, happy) = (Pose::awake(), Pose::happy());
        match self {
            // Los ojos bajan con ella; luego traga y da un salto.
            Play::Catch => {
                let u = (t / FALL_S).min(1.0);
                let open = Pose {
                    wide: 0.35 * smooth(u / 0.3),
                    mouth: smooth((u - 0.1) / 0.45),
                    look_y: smooth(u / 0.2) * (-1.0 + 1.4 * u * u),
                    stretch: 0.06 * smooth(u / 0.6),
                    ..awake
                };
                let after = t - FALL_S;
                let (bob, stretch) = hops(after, 0.45, 3.0, 1);
                open.toward(Pose { bob, stretch, ..happy }, after / morph)
            }
            // Le cae encima, se hunde y se queda mirándola.
            Play::Loaded => {
                let up = smooth(t / 0.2);
                let after = (t - FALL_S).max(0.0);
                let hit = smooth(after / 0.07);
                let left = smooth((end - t) / 0.5);
                let shake = (after * 13.0).sin() * hit * left * (-3.0 * after).exp();
                Pose {
                    wide: 0.35 * up * (1.0 - 0.6 * hit),
                    look_y: -up,
                    brow: 0.7 * hit,
                    stretch: -0.05 * hit - 0.13 * hit * (-7.0 * after).exp(),
                    tilt: 7.0 * shake,
                    ..awake
                }
            }
            // Se relame, salta a por ella y se queda con las ganas.
            Play::Thirsty => {
                let on = smooth(t / 0.3);
                let lick = (std::f32::consts::PI * ((t - 0.35) / 0.5).clamp(0.0, 1.0)).sin();
                let (bob, stretch) = hops(t - 0.95, 0.5, 4.0, 1);
                let reach = smooth((t - 0.95) / 0.2) * (1.0 - smooth((t - 1.35) / 0.3));
                Pose {
                    look: 0.9 * on,
                    look_y: -0.8 * on,
                    tilt: 5.0 * on + 3.0 * reach,
                    mouth: (0.35 * on).max(0.7 * lick).max(0.9 * reach),
                    brow: 0.45 * smooth((t - 1.4) / 0.3),
                    bob,
                    stretch,
                    ..awake
                }
            }
            // Busca a un lado y a otro, y acaba cabizbaja.
            Play::Offline => {
                let on = smooth(t / 0.25);
                let hunt = on * smooth((end - t) / 0.6);
                let side = (t * 4.2).sin();
                Pose {
                    open: blink(t - 1.4),
                    brow: 0.85 * on,
                    wide: 0.35 * hunt,
                    look: 0.95 * hunt * side,
                    look_y: 0.6 * (on - hunt) - 0.3 * hunt,
                    tilt: 8.0 * hunt * side,
                    sway: hunt * side,
                    cheeks: 0.75 - 0.3 * on,
                    ..awake
                }
            }
            Play::Online => {
                let k = smooth(t / 0.12);
                let seen = Pose {
                    wide: 0.5 * k,
                    look_y: -0.4 * k,
                    ..awake
                };
                let after = t - 0.24;
                let (bob, stretch) = hops(after, 0.42, 4.0, 2);
                seen.toward(Pose { bob, stretch, ..happy }, after / morph)
            }
            // Un susto, y se encoge.
            Play::Oops => {
                let jump = smooth(t / 0.08) * (1.0 - smooth((t - 0.16) / 0.25));
                let sad = smooth((t - 0.2) / 0.35);
                let no = (t * 5.2).sin() * sad * smooth((end - t) / 0.6);
                Pose {
                    wide: 0.85 * jump,
                    bob: 1.5 * sad - 1.8 * jump,
                    stretch: 0.07 * jump - 0.08 * sad,
                    brow: 0.4 * jump + sad * (1.0 - 0.4 * jump),
                    look: 0.4 * no,
                    look_y: 0.7 * sad,
                    tilt: 4.0 * no,
                    cheeks: 0.75 - 0.35 * sad,
                    ..awake
                }
            }
            // Se los pone y sigue el ritmo un momento.
            Play::Listen => {
                let on = smooth(t / 0.38);
                let groove = smooth((t - 0.5) / 0.3) * smooth((end - t) / 0.5);
                let beat = ((t - 0.5) * 7.0).sin();
                let looking = Pose {
                    look_y: -0.8 * smooth(t / 0.12) * (1.0 - on),
                    ..awake
                };
                Pose {
                    sway: 1.6 * groove * beat,
                    tilt: 7.0 * groove * beat,
                    bob: 1.2 * groove * beat.abs(),
                    stretch: -0.1 * (std::f32::consts::PI * ((t - 0.3) / 0.22).clamp(0.0, 1.0)).sin(),
                    wear: Some((Wear::Headphones, on)),
                    ..looking.toward(happy, (t - 0.42) / morph)
                }
            }
            Play::Shout => {
                let on = smooth(t / 0.12);
                let shake = (t * 38.0).sin() * on * smooth((end - t) / 0.4);
                Pose {
                    mouth: on,
                    wide: 0.45 * on,
                    brow: -0.7 * on,
                    stretch: 0.08 * on,
                    sway: 1.3 * shake,
                    cheeks: 0.75 + 0.25 * on,
                    ..awake
                }
            }
            // Se asoma, la luz le da en los ojos, se pone las gafas y se va.
            Play::Dazzled => {
                let on = smooth((t - 0.5) / 0.22);
                let squint = smooth((t - 0.2) / 0.14) * (1.0 - on);
                Pose {
                    hidden: come_and_go(t, end),
                    open: 1.0 - 0.75 * squint,
                    look: -0.8 * (1.0 - on),
                    cheeks: 0.75 + 0.2 * on,
                    tilt: -5.5 * on,
                    wear: (on > 0.0).then_some((Wear::Shades, on)),
                    ..awake
                }
            }
            // Se asoma y mira a un lado y a otro, sin ver gran cosa.
            Play::Dusk => {
                let on = smooth((t - 0.2) / 0.16);
                let hunt = on * smooth((end - 0.35 - t) / 0.3);
                Pose {
                    hidden: come_and_go(t, end),
                    wide: 0.9 * on,
                    look: 0.8 * hunt * ((t - 0.2) * 6.5).sin(),
                    ..awake
                }
            }
            // Suelta el aire con los ojos cerrados.
            Play::Calm => {
                let out = smooth(t / 0.18) * smooth((end - t) / 0.25);
                Pose {
                    open: 1.0 - out,
                    mouth: 0.3 * out,
                    stretch: -0.07 * out,
                    ..awake
                }
            }
        }
    }

    /// Lo que la acompaña a los `t` segundos: la descarga, hasta que se la
    /// traga, o la gota, que se aparta cuando salta.
    pub fn thing(self, t: f64) -> Option<Thing> {
        let t = (t.max(0.0) as f32).min(self.secs() as f32);
        let u = (t / FALL_S).min(1.0);
        match self {
            Play::Catch => (u < 1.0).then(|| Thing {
                at: u * u,
                size: 1.0 - 0.6 * smooth((u - 0.72) / 0.28),
            }),
            Play::Loaded => Some(Thing { at: u * u, size: 1.0 }),
            Play::Thirsty => Some(Thing {
                at: 1.0 - smooth((t - 1.05) / 0.15) * (1.0 - smooth((t - 1.4) / 0.35)),
                size: smooth(t / 0.25),
            }),
            _ => None,
        }
    }
}

/// La mascota, y sin que "No molestar" la calle.
fn around(s: &Settings) -> bool {
    s.mascot && !s.hushes(crate::hush::Caller::Mascot)
}

/// Si también sale en los HUDs del brillo y de Bloq Mayús.
pub fn plays_along(s: &Settings) -> bool {
    around(s) && s.mascot_mood == MascotMood::Playful
}

/// 1 fuera de la vista: se asoma al empezar y se agacha al acabar.
fn come_and_go(t: f32, end: f32) -> f32 {
    1.0 - smooth(t / 0.24) * smooth((end - t) / 0.26)
}

/// La escena de un brillo que pasa de `from` a `to`: solo al cruzar el límite.
pub fn light_play(from: u8, to: u8) -> Option<Play> {
    match (from, to) {
        (f, t) if f < BRIGHT && t >= BRIGHT => Some(Play::Dazzled),
        (f, t) if f > DARK && t <= DARK => Some(Play::Dusk),
        _ => None,
    }
}

/// 1 abiertos; se cierran y se abren alrededor de `t` = 0.
fn blink(t: f32) -> f32 {
    ((t / (crate::mascot::BLINK_S as f32 / 2.0)).abs()).min(1.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbers(p: Pose) -> [f32; 14] {
        [
            p.look,
            p.look_y,
            p.smile,
            p.cheeks,
            p.mouth,
            p.wide,
            p.brow,
            p.asleep,
            p.stretch * 4.0,
            p.bob / 4.0,
            p.sway / 4.0,
            p.tilt / 9.0,
            p.hidden,
            p.wear.map_or(0.0, |w| w.1),
        ]
    }

    #[test]
    fn nothing_jumps_and_every_scene_ends_still() {
        const STEP: f64 = 1.0 / 120.0;
        for play in Play::ALL {
            let mut t = 0.0;
            while t < play.secs() + 0.5 {
                let (a, b) = (numbers(play.pose(t)), numbers(play.pose(t + STEP)));
                for (i, (a, b)) in a.iter().zip(b).enumerate() {
                    assert!(a.is_finite() && (a - b).abs() < 0.2, "{play:?} {i} a los {t:.2}: {a} y {b}");
                }
                t += STEP;
            }
            // Un aviso del sistema dura 2,5 s: acaba antes de que se vaya.
            assert!(LEAD_S + play.secs() < 2.4, "{play:?}");
            let end = play.pose(play.secs());
            assert_eq!(end, play.pose(1e9), "{play:?}");
            assert_eq!(play.thing(play.secs()), play.thing(1e9), "{play:?}");
            assert!(end.tilt.abs() < 6.0 && end.sway.abs() < 0.01, "{play:?} no acaba recta: {end:?}");
        }
    }

    #[test]
    fn the_download_is_eaten_only_if_it_fits() {
        assert!(Play::Catch.thing(0.3).is_some_and(|t| t.at < 0.5));
        assert!(Play::Catch.pose(0.55).mouth > 0.9, "la espera con la boca abierta");
        assert_eq!(Play::Catch.thing(0.7), None);
        assert_eq!(Play::Loaded.thing(9.0), Some(Thing { at: 1.0, size: 1.0 }));
        assert!(Play::Loaded.pose(9.0).brow > 0.5);
    }

    #[test]
    fn a_quiet_mascot_stays_out_of_the_notices_and_only_a_playful_one_joins_the_keys() {
        let mut s = Settings {
            mascot: true,
            mascot_mood: MascotMood::Quiet,
            ..Settings::default()
        };
        assert!(!Play::Catch.comes(&s) && !Play::Shout.comes(&s));
        s.mascot_mood = MascotMood::Normal;
        assert!(Play::Catch.comes(&s) && !Play::Shout.comes(&s) && !plays_along(&s));
        s.mascot_mood = MascotMood::Playful;
        assert!(Play::Thirsty.comes(&s) && Play::Shout.comes(&s) && plays_along(&s));
        s.dnd = true;
        assert!(!Play::Thirsty.comes(&s) && !Play::Calm.comes(&s), "No molestar la calla");
        s.dnd = false;
        s.mascot = false;
        assert!(!Play::Listen.comes(&s) && !plays_along(&s));
    }

    #[test]
    fn the_light_only_counts_when_it_crosses_the_line() {
        assert_eq!(light_play(80, 90), Some(Play::Dazzled));
        assert_eq!(light_play(90, 100), None, "ya había mucha");
        assert_eq!(light_play(100, 80), None, "de vuelta, nada");
        assert_eq!(light_play(20, 15), Some(Play::Dusk));
        assert_eq!(light_play(10, 0), None);
        assert_eq!(light_play(0, 100), Some(Play::Dazzled));
        for p in [Play::Dazzled, Play::Dusk] {
            assert_eq!((p.pose(0.0).hidden, p.pose(p.secs()).hidden), (1.0, 1.0), "llega y se va");
            assert_eq!(p.pose(1.0).hidden, 0.0);
        }
        assert_eq!(Play::Dazzled.pose(1.0).wear, Some((Wear::Shades, 1.0)));
        assert!(Play::Dusk.pose(1.0).wide > 0.8);
    }
}
