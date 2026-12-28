//! Lo que hace la mascota mientras se usa el PC: un carácter ya hecho, o cosa
//! por cosa a gusto del usuario.

use crate::settings::{or_bool, MascotMood, Settings};
use crate::visit::Moment;
use serde::{Deserialize, Serialize};

/// Cada cosa, encendida o no. En un archivo a medias, lo que falta es como en
/// la Normal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Antics {
    /// Bebe con el usuario, y celebra lo que acaba él o un ayudante de IA.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub celebrates: bool,
    /// La batería: se preocupa, y se alivia con el cargador.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub worries: bool,
    /// Hace su escena en los avisos: descargas, red, auriculares, agua.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub notices: bool,
    /// Al volver el usuario, saluda y se queda un momento.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub lingers: bool,
    /// Se deja acariciar con un clic.
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub petted: bool,
    /// Se mece cuando empieza la música.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub music: bool,
    /// Contesta a Bloq Mayús, al brillo y al volumen.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub keys: bool,
    /// Se entera de que un programa empieza a usar la cámara o el micrófono.
    #[serde(deserialize_with = "or_bool::<_, false>")]
    pub calls: bool,
}

impl Default for Antics {
    fn default() -> Self {
        MascotMood::Normal.into()
    }
}

impl From<MascotMood> for Antics {
    fn from(mood: MascotMood) -> Self {
        let normal = mood != MascotMood::Quiet;
        let playful = mood == MascotMood::Playful;
        Self {
            celebrates: normal,
            worries: normal,
            notices: normal,
            lingers: normal,
            petted: normal,
            music: playful,
            keys: playful,
            calls: playful,
        }
    }
}

impl Antics {
    /// Cuántas hace, de cuántas.
    pub fn count(&self) -> (usize, usize) {
        let all = [
            self.celebrates,
            self.worries,
            self.notices,
            self.lingers,
            self.petted,
            self.music,
            self.keys,
            self.calls,
        ];
        (all.iter().filter(|on| **on).count(), all.len())
    }

    /// Una muestra de lo que se acaba de encender, si era una cosa sola y se
    /// puede ver sin más.
    pub fn sample(&self, old: &Antics) -> Option<Moment> {
        if self.count().0 != old.count().0 + 1 {
            return None;
        }
        let new = |now: bool, was: bool, m| (now && !was).then_some(m);
        new(self.celebrates, old.celebrates, Moment::Sip)
            .or(new(self.worries, old.worries, Moment::Worried))
            .or(new(self.lingers, old.lingers, Moment::Curious))
            .or(new(self.petted, old.petted, Moment::Petted))
            .or(new(self.music, old.music, Moment::Music))
            .or(new(self.calls, old.calls, Moment::OnCamera))
    }

    /// El carácter que hace justo esto, si hay uno.
    pub fn mood(&self) -> Option<MascotMood> {
        [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful]
            .into_iter()
            .find(|m| Antics::from(*m) == *self)
    }
}

impl Settings {
    /// Lo que hace la mascota: lo elegido cosa por cosa o, si no, lo de su
    /// carácter.
    pub fn antics(&self) -> Antics {
        self.mascot_own.unwrap_or(self.mascot_mood.into())
    }

    /// Lo que coincide con un carácter vuelve a ser ese carácter.
    pub fn set_antics(&mut self, a: Antics) {
        match a.mood() {
            Some(m) => (self.mascot_mood, self.mascot_own) = (m, None),
            None => self.mascot_own = Some(a),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_is_a_set_of_switches_and_the_same_switches_are_that_character() {
        for m in [MascotMood::Quiet, MascotMood::Normal, MascotMood::Playful] {
            assert_eq!(Antics::from(m).mood(), Some(m));
        }
        assert_eq!(Antics::from(MascotMood::Quiet).count(), (0, 8));
        assert_eq!(Antics::from(MascotMood::Normal).count(), (5, 8));
        assert_eq!(Antics::from(MascotMood::Playful).count(), (8, 8));
    }

    #[test]
    fn one_switch_makes_it_your_own_and_back_again() {
        let mut s = Settings {
            mascot_mood: MascotMood::Playful,
            ..Settings::default()
        };
        let mut a = s.antics();
        a.music = false;
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.antics()), (Some(a), a));
        a.music = true;
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.mascot_mood), (None, MascotMood::Playful));
        a = MascotMood::Normal.into();
        s.set_antics(a);
        assert_eq!((s.mascot_own, s.mascot_mood), (None, MascotMood::Normal));
    }

    #[test]
    fn what_is_switched_on_shows_itself() {
        let (quiet, normal) = (Antics::from(MascotMood::Quiet), Antics::from(MascotMood::Normal));
        let music = Antics { music: true, ..normal };
        assert_eq!(music.sample(&normal), Some(Moment::Music));
        assert_eq!(normal.sample(&music), None, "apagar no enseña nada");
        assert_eq!(normal.sample(&quiet), None, "un carácter entero saluda");
    }

    #[test]
    fn an_older_file_keeps_its_character() {
        let s: Settings = serde_json::from_str(r#"{"mascot_mood":"Playful"}"#).unwrap();
        assert_eq!((s.mascot_own, s.antics()), (None, MascotMood::Playful.into()));
        let s: Settings = serde_json::from_str(r#"{"mascot_own":{"petted":false,"keys":"?"}}"#).unwrap();
        let want = Antics {
            petted: false,
            ..Antics::default()
        };
        assert_eq!(s.antics(), want);
        let s: Settings = serde_json::from_str(r#"{"mascot_mood":"Quiet","mascot_own":7}"#).unwrap();
        assert_eq!(s.antics(), MascotMood::Quiet.into());
    }
}
