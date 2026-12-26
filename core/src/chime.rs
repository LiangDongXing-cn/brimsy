//! Los sonidos de Brimsy: cinco juegos, cada uno con su instrumento y sus
//! melodías. Se calculan aquí en vez de llevar archivos de audio.

/// Muestras por segundo.
const RATE: u32 = 44_100;
/// Lo que tarda una nota en sonar entera: sin esto, el altavoz chasquea.
const ATTACK_S: f32 = 0.005;
/// El final se va a cero en este tiempo, por lo mismo.
const RELEASE_S: f32 = 0.04;

/// Qué se anuncia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chime {
    /// Acabó la concentración: sube, se ha conseguido.
    FocusDone,
    /// Acabó el descanso: dos notas que llaman.
    BreakDone,
    /// La hora de una tarea.
    Task,
    /// Toca beber: dos gotas.
    Water,
    /// Llegó un aviso de otro programa: un toque corto, que llegan muchos.
    Note,
}

impl Chime {
    pub const ALL: [Chime; 5] = [Chime::FocusDone, Chime::BreakDone, Chime::Task, Chime::Water, Chime::Note];
}

/// Un juego de sonidos: cada uno, su instrumento y sus propias melodías.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    /// Campanas de verdad, que bajan y se quedan sonando.
    Bells,
    /// Golpes de madera, con ritmo.
    Marimba,
    /// Un móvil de cristal movido por el aire.
    Glass,
    /// Un acorde que se enciende y se apaga, sin golpe.
    Soft,
    /// Una consola de las de antes: subidas rápidas.
    Arcade,
}

impl Voice {
    pub const ALL: [Voice; 5] = [Voice::Bells, Voice::Marimba, Voice::Glass, Voice::Soft, Voice::Arcade];

    /// Lo que tarda una nota en sonar entera (s) y hasta dónde llega lo más
    /// fuerte: lo agudo se oye más.
    fn touch(self) -> (f32, f32) {
        match self {
            Voice::Bells => (ATTACK_S, 0.36),
            Voice::Marimba => (ATTACK_S, 0.44),
            Voice::Glass => (0.008, 0.24),
            Voice::Soft => (0.09, 0.40),
            Voice::Arcade => (ATTACK_S, 0.26),
        }
    }

    /// La onda en `turn` (radianes) cuando de la nota queda `fade` (1 a 0).
    fn tone(self, turn: f32, fade: f32) -> f32 {
        let h = |n: f32| (n * turn).sin();
        match self {
            // Los parciales de una campana no son múltiplos justos; el grave se queda.
            Voice::Bells => {
                0.35 * h(0.5) * fade.powf(0.7)
                    + h(1.0) * fade
                    + 0.3 * h(1.19) * fade.powi(2)
                    + 0.35 * h(2.0) * fade.powi(2)
                    + 0.16 * h(2.74) * fade.powi(4)
            }
            // Los agudos se apagan antes: el golpe de la baqueta.
            Voice::Marimba => h(1.0) * fade + 0.3 * h(3.93) * fade.powi(4) + 0.1 * h(9.6) * fade.powi(10),
            Voice::Glass => h(1.0) * fade + 0.14 * h(2.32) * fade.powi(3),
            // Dos casi iguales, que se mueven entre sí.
            Voice::Soft => 0.6 * h(1.0) * fade + 0.5 * h(1.006) * fade + 0.12 * h(2.0) * fade.powi(2),
            // Una onda cuadrada sin sus agudos, que rascan.
            Voice::Arcade => (h(1.0) + h(3.0) / 3.0 + h(5.0) / 5.0) * fade,
        }
    }
}

/// Una nota: cuándo empieza (s), su frecuencia y a la que resbala (Hz), lo que
/// tarda en apagarse (s) y su fuerza (0 a 1).
struct Note {
    at: f32,
    hz: f32,
    to_hz: f32,
    decay: f32,
    gain: f32,
}

/// Una tecla del piano: 60 es el do central.
fn key(at: f32, key: i32, decay: f32, gain: f32) -> Note {
    let hz = 440.0 * 2f32.powf((key - 69) as f32 / 12.0);
    Note {
        at,
        hz,
        to_hz: hz,
        decay,
        gain,
    }
}

fn drop(at: f32, hz: f32, to_hz: f32, gain: f32) -> Note {
    Note {
        at,
        hz,
        to_hz,
        decay: 0.07,
        gain,
    }
}

/// Las notas de `keys` (cuándo y cuál), todas igual.
fn tune(keys: &[(f32, i32)], decay: f32) -> Vec<Note> {
    keys.iter().map(|&(at, k)| key(at, k, decay, 1.0)).collect()
}

/// Las notas y lo que dura todo (s). Cada juego dice lo mismo a su manera: que
/// se ha conseguido (sube o se abre), que toca volver (llama), una tarea, el agua
/// (gotas) y un aviso (lo más corto, que llegan muchos).
fn score(c: Chime, v: Voice) -> (Vec<Note>, f32) {
    match (v, c) {
        (Voice::Bells, Chime::FocusDone) => (tune(&[(0.0, 84), (0.2, 79), (0.4, 76), (0.64, 84)], 0.42), 2.2),
        (Voice::Bells, Chime::BreakDone) => (tune(&[(0.0, 79), (0.34, 75)], 0.45), 1.8),
        (Voice::Bells, Chime::Task) => (tune(&[(0.0, 81), (0.22, 81)], 0.35), 1.5),
        (Voice::Bells, Chime::Note) => (tune(&[(0.0, 84)], 0.3), 1.1),
        (Voice::Bells, Chime::Water) => (vec![drop(0.0, 420.0, 980.0, 1.0), drop(0.15, 560.0, 1300.0, 0.8)], 0.6),

        (Voice::Marimba, Chime::FocusDone) => (
            tune(
                &[(0.0, 60), (0.1, 67), (0.2, 64), (0.35, 72), (0.45, 67), (0.6, 76), (0.6, 60)],
                0.16,
            ),
            1.3,
        ),
        (Voice::Marimba, Chime::BreakDone) => (tune(&[(0.0, 62), (0.1, 62), (0.25, 69)], 0.15), 0.9),
        (Voice::Marimba, Chime::Task) => (tune(&[(0.0, 67), (0.12, 64), (0.3, 69)], 0.15), 0.9),
        (Voice::Marimba, Chime::Note) => (tune(&[(0.0, 67), (0.1, 60)], 0.11), 0.6),
        (Voice::Marimba, Chime::Water) => (
            vec![
                drop(0.0, 260.0, 420.0, 1.0),
                drop(0.12, 330.0, 560.0, 0.9),
                drop(0.24, 420.0, 760.0, 0.8),
            ],
            0.7,
        ),

        (Voice::Glass, Chime::FocusDone) => (
            tune(&[(0.0, 91), (0.07, 96), (0.16, 88), (0.24, 98), (0.38, 93), (0.56, 100)], 0.34),
            1.9,
        ),
        (Voice::Glass, Chime::BreakDone) => (tune(&[(0.0, 100), (0.09, 95), (0.3, 91)], 0.34), 1.5),
        (Voice::Glass, Chime::Task) => (tune(&[(0.0, 93), (0.06, 100)], 0.36), 1.3),
        (Voice::Glass, Chime::Note) => (vec![key(0.0, 98, 0.24, 1.0), key(0.05, 103, 0.2, 0.4)], 0.9),
        (Voice::Glass, Chime::Water) => (vec![drop(0.0, 900.0, 1900.0, 1.0)], 0.5),

        (Voice::Soft, Chime::FocusDone) => (tune(&[(0.0, 53), (0.08, 60), (0.16, 64), (0.24, 69), (0.4, 72)], 0.5), 2.2),
        (Voice::Soft, Chime::BreakDone) => (tune(&[(0.0, 57), (0.0, 64), (0.42, 59), (0.42, 66)], 0.34), 1.7),
        (Voice::Soft, Chime::Task) => (tune(&[(0.0, 60), (0.0, 67), (0.05, 71)], 0.4), 1.4),
        (Voice::Soft, Chime::Note) => (tune(&[(0.0, 65), (0.0, 72)], 0.2), 0.8),
        (Voice::Soft, Chime::Water) => (vec![drop(0.0, 300.0, 520.0, 1.0), drop(0.2, 300.0, 700.0, 1.0)], 0.7),

        (Voice::Arcade, Chime::FocusDone) => (
            {
                let mut up = tune(&[(0.0, 60), (0.05, 64), (0.1, 67), (0.15, 72), (0.2, 76), (0.25, 79)], 0.05);
                up.push(key(0.3, 84, 0.2, 0.9));
                up
            },
            1.0,
        ),
        (Voice::Arcade, Chime::BreakDone) => (tune(&[(0.0, 72), (0.12, 72), (0.18, 72), (0.3, 79)], 0.07), 0.7),
        (Voice::Arcade, Chime::Task) => (tune(&[(0.0, 79), (0.07, 76), (0.14, 79), (0.21, 84)], 0.07), 0.6),
        (Voice::Arcade, Chime::Note) => (vec![key(0.0, 77, 0.05, 0.9), key(0.07, 82, 0.13, 1.0)], 0.5),
        (Voice::Arcade, Chime::Water) => (vec![drop(0.0, 880.0, 220.0, 1.0), drop(0.12, 880.0, 330.0, 0.8)], 0.5),
    }
}

/// Las muestras de `c`, de -1 a 1.
fn samples(c: Chime, voice: Voice) -> Vec<f32> {
    let (attack, loud) = voice.touch();
    // Una gota sin su golpe no es una gota.
    let attack = if c == Chime::Water { attack.min(0.01) } else { attack };
    let (notes, secs) = score(c, voice);
    let n = (secs * RATE as f32) as usize;
    let mut out = vec![0.0f32; n];
    for note in notes {
        let start = (note.at * RATE as f32) as usize;
        let mut phase = 0.0f32;
        for (i, s) in out.iter_mut().skip(start).enumerate() {
            let t = i as f32 / RATE as f32;
            // Las gotas resbalan mientras se apagan.
            let slide = 1.0 - (-t / 0.03).exp();
            let hz = note.hz + (note.to_hz - note.hz) * slide;
            // Sin volver a cero: los armónicos que no son enteros saltarían.
            phase += hz / RATE as f32;
            let turn = std::f32::consts::TAU * phase;
            let fade = (-t / note.decay).exp();
            *s += voice.tone(turn, fade) * note.gain * (t / attack).min(1.0);
        }
    }
    for (i, s) in out.iter_mut().rev().enumerate() {
        *s *= (i as f32 / RATE as f32 / RELEASE_S).min(1.0);
    }
    // Todos igual de fuertes, sean una nota o un acorde.
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(f32::EPSILON);
    out.iter_mut().for_each(|s| *s *= loud / peak);
    out
}

/// `c` como archivo WAV (PCM de 16 bits, mono), para `PlaySound`.
pub fn wav(c: Chime, voice: Voice) -> Vec<u8> {
    let samples = samples(c, voice);
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    for s in samples {
        out.extend(((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn each() -> impl Iterator<Item = (Chime, Voice)> {
        Voice::ALL.into_iter().flat_map(|v| Chime::ALL.map(|c| (c, v)))
    }

    #[test]
    fn short_and_never_loud() {
        for c in each() {
            let s = samples(c.0, c.1);
            let secs = s.len() as f32 / RATE as f32;
            assert!((0.4..=2.3).contains(&secs), "{c:?}: {secs} s");
            let peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.2..0.7).contains(&peak), "{c:?}: {peak}");
        }
    }

    #[test]
    fn no_clicks() {
        for c in each() {
            let s = samples(c.0, c.1);
            assert!(
                s[0].abs() < 1e-3 && s[s.len() - 1].abs() < 1e-3,
                "{c:?}: empieza y acaba en silencio"
            );
            let jump = s.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
            assert!(jump < 0.15, "{c:?}: {jump}");
        }
    }

    #[test]
    fn a_wav_windows_can_read() {
        for c in Chime::ALL {
            let w = wav(c, Voice::Bells);
            assert_eq!((&w[0..4], &w[8..16], &w[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            let len = |at: usize| u32::from_le_bytes(w[at..at + 4].try_into().unwrap()) as usize;
            assert_eq!(len(4), w.len() - 8);
            assert_eq!(len(40), w.len() - 44);
        }
    }

    /// No basta con otro instrumento: las notas y su ritmo son otros.
    #[test]
    fn each_set_plays_its_own_tunes() {
        let beat = |c, v| {
            let (notes, _) = score(c, v);
            let first = notes[0].hz;
            notes
                .iter()
                .map(|n| {
                    (
                        (n.at * 100.0) as i32,
                        (n.hz / first * 100.0) as i32,
                        (n.to_hz / first * 100.0) as i32,
                    )
                })
                .collect::<Vec<_>>()
        };
        for c in Chime::ALL {
            for (i, a) in Voice::ALL.into_iter().enumerate() {
                assert!(Voice::ALL[i + 1..].iter().all(|b| beat(c, a) != beat(c, *b)), "{c:?} {a:?}");
            }
        }
    }

    #[test]
    fn each_one_is_its_own() {
        let all: Vec<_> = each().map(|(c, v)| wav(c, v)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[i + 1..].iter().all(|b| a != b), "{i}");
        }
    }

    /// Para escucharlos: `CHIME_OUT=<carpeta> cargo test -p notchi-core -- --ignored listen`.
    #[test]
    #[ignore]
    fn listen() {
        let dir = std::path::PathBuf::from(std::env::var("CHIME_OUT").unwrap());
        for (c, v) in each() {
            std::fs::write(dir.join(format!("{v:?}-{c:?}.wav")), wav(c, v)).unwrap();
        }
    }
}
