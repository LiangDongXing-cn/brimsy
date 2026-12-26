//! El "No molestar" de Windows mientras el notch enseña los avisos: se pone, y
//! al irse queda como el usuario lo tenía. Cómo estaba se apunta en un archivo,
//! para devolverlo también si Brimsy se cayó.
//!
//! Con el "No molestar" de siempre no basta: Windows deja pasar a los programas
//! que cree importantes, y Recortes es uno (medido en Windows 11). Por eso, el
//! perfil que solo deja pasar los despertadores.

/// Lo que Windows deja salir en la esquina.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Todo: sin "No molestar".
    All,
    /// Los que Windows tiene por importantes: el "No molestar" de siempre.
    Priority,
    /// Solo despertadores.
    Alarms,
}

impl Profile {
    pub const EVERY: [Profile; 3] = [Profile::All, Profile::Priority, Profile::Alarms];

    /// Como lo llama Windows.
    pub fn id(self) -> &'static str {
        match self {
            Profile::All => "Microsoft.QuietHoursProfile.Unrestricted",
            Profile::Priority => "Microsoft.QuietHoursProfile.PriorityOnly",
            Profile::Alarms => "Microsoft.QuietHoursProfile.AlarmsOnly",
        }
    }

    /// Uno que no se conoce calla algo: vale como el de siempre.
    pub fn of(id: &str) -> Self {
        Self::EVERY.into_iter().find(|p| p.id() == id).unwrap_or(Profile::Priority)
    }

    /// Como va en el apunte. Los dos primeros son los de antes de que hubiera
    /// tres: un apunte viejo sigue valiendo.
    pub fn word(self) -> &'static str {
        match self {
            Profile::All => "off",
            Profile::Priority => "on",
            Profile::Alarms => "alarms",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|p| p.word() == text.trim())
    }
}

/// Al callar a Windows: lo que queda apuntado, y si hay que ponerlo.
///
/// Con `note` y callado, lo puso Brimsy en otra vida: vale lo de entonces. Si
/// alguien lo quitó entretanto, quien lo pone ahora es Brimsy.
pub fn hold(note: Option<Profile>, now: Option<Profile>) -> (Profile, bool) {
    match now {
        None | Some(Profile::All) => (Profile::All, true),
        Some(p) => (note.unwrap_or(p), p != Profile::Alarms),
    }
}

/// Al irse, lo que hay que poner. Nada si ya estaba así, o si entretanto el
/// usuario eligió otra cosa: solo se quita lo que puso Brimsy.
pub fn gives_back(note: Option<Profile>, now: Option<Profile>) -> Option<Profile> {
    match (note?, now) {
        (Profile::All, Some(Profile::All)) => None,
        (Profile::All, _) => Some(Profile::All),
        (Profile::Priority, Some(Profile::Alarms) | None) => Some(Profile::Priority),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Profile::*;

    #[test]
    fn what_the_user_had_on_comes_back() {
        for (before, put, back) in [(Priority, true, Some(Priority)), (Alarms, false, None)] {
            assert_eq!(hold(None, Some(before)), (before, put));
            assert_eq!(gives_back(Some(before), Some(Alarms)), back);
        }
    }

    #[test]
    fn what_brimsy_put_on_goes_off() {
        for now in [Some(All), None] {
            assert_eq!(hold(None, now), (All, true));
        }
        assert_eq!(gives_back(Some(All), Some(Alarms)), Some(All));
        assert_eq!(gives_back(Some(All), Some(All)), None);
    }

    #[test]
    fn after_a_crash_or_an_update_it_still_knows_who_put_it_on() {
        // La versión de antes ponía el otro: ahora se cambia, y se recuerda.
        assert_eq!(hold(Some(All), Some(Priority)), (All, true));
        assert_eq!(hold(Some(All), Some(Alarms)), (All, false));
        assert_eq!(hold(Some(Priority), Some(Alarms)), (Priority, false));
        // El usuario lo quitó mientras Brimsy no estaba.
        assert_eq!(hold(Some(Priority), Some(All)), (All, true));
    }

    #[test]
    fn what_the_user_chose_meanwhile_stays() {
        assert_eq!(gives_back(Some(Priority), Some(All)), None);
        assert_eq!(gives_back(Some(Alarms), Some(All)), None);
    }

    #[test]
    fn without_a_note_nothing_is_touched() {
        assert_eq!(gives_back(None, Some(Alarms)), None);
        assert_eq!(Profile::parse("off\r\n"), Some(All));
        assert_eq!(Profile::parse("on"), Some(Priority));
        assert_eq!(Profile::parse("alarms"), Some(Alarms));
        assert_eq!(Profile::parse(""), None);
        assert_eq!(Profile::of("Microsoft.QuietHoursProfile.Unrestricted"), All);
        assert_eq!(Profile::of("something new"), Priority);
    }
}
