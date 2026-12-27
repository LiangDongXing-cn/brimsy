//! Lo que calla "No molestar", a gusto del usuario, como en un teléfono.

use crate::settings::or_bool;
use serde::{Deserialize, Serialize};

/// Quién quiere salir en el notch por su cuenta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caller {
    /// Los ayudantes de IA: sus avisos, y la mascota que trabaja con ellos.
    Helpers,
    /// La mascota: sus visitas y sus siestas.
    Mascot,
    /// Los avisos de los programas.
    Programs,
    /// El PC: batería, red, aparatos, descargas y versiones nuevas.
    Pc,
    /// Agua, tareas, Pomodoro y moverse: esperan, no se pierden.
    Reminders,
}

/// A quién calla, y si lo que sí sale lo hace sin sonar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub helpers: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub mascot: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub programs: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub pc: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub reminders: bool,
    #[serde(deserialize_with = "or_bool::<_, true>")]
    pub sounds: bool,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            helpers: true,
            mascot: true,
            programs: true,
            pc: true,
            reminders: true,
            sounds: true,
        }
    }
}

impl Quiet {
    pub fn holds(&self, who: Caller) -> bool {
        match who {
            Caller::Helpers => self.helpers,
            Caller::Mascot => self.mascot,
            Caller::Programs => self.programs,
            Caller::Pc => self.pc,
            Caller::Reminders => self.reminders,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    const ALL: [Caller; 5] = [Caller::Helpers, Caller::Mascot, Caller::Programs, Caller::Pc, Caller::Reminders];

    #[test]
    fn holds_everyone_until_the_user_lets_someone_through() {
        let mut s = Settings::default();
        assert!(ALL.iter().all(|c| !s.hushes(*c)) && !s.muted(), "apagado no calla a nadie");
        s.dnd = true;
        assert!(ALL.iter().all(|c| s.hushes(*c)) && s.muted());
        s.dnd_holds.programs = false;
        s.dnd_holds.sounds = false;
        assert!(ALL.iter().all(|c| s.hushes(*c) == (*c != Caller::Programs)) && !s.muted());
    }

    #[test]
    fn an_older_file_still_holds_everyone() {
        let s: Settings = serde_json::from_str(r#"{"dnd":true}"#).unwrap();
        assert_eq!(s.dnd_holds, Quiet::default());
        let s: Settings = serde_json::from_str(r#"{"dnd_holds":{"helpers":false,"pc":"?"}}"#).unwrap();
        assert_eq!(
            s.dnd_holds,
            Quiet {
                helpers: false,
                ..Quiet::default()
            }
        );
    }
}
