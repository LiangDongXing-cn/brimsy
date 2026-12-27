//! Relojes: segundos monotónicos para animación y temporizadores, hora local para mostrar.

use notchi_core::datetime::LocalDateTime;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::System::SystemInformation::GetLocalTime;

static START: OnceLock<Instant> = OnceLock::new();

/// Segundos monotónicos desde el arranque del proceso.
pub fn mono() -> f64 {
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

#[allow(dead_code)] // usado por planes posteriores
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Tics de 100 ns desde 1601-01-01 UTC (FILETIME de Windows / DateTime de WinRT).
pub fn filetime_now() -> i64 {
    let unix_100ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64 / 100)
        .unwrap_or(0);
    unix_100ns + 116_444_736_000_000_000
}

/// Segundos (con fracción) desde 1970-01-01 UTC: el reloj de pared, que sigue
/// contando mientras el PC duerme (el Pomodoro lo usa, D44).
pub fn wall() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Cuándo se inició esta sesión de Windows, en hora local.
pub fn signed_in() -> Option<LocalDateTime> {
    use windows::Win32::System::RemoteDesktop::{
        WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfo, WTSINFOW, WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
    };
    let (mut data, mut size) = (windows::core::PWSTR::null(), 0);
    // SAFETY: Windows reserva `data`; se lee solo si cabe un WTSINFOW y se suelta aquí.
    let logon = unsafe {
        WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSSessionInfo, &mut data, &mut size).ok()?;
        let whole = size as usize >= std::mem::size_of::<WTSINFOW>();
        let logon = whole.then(|| (*data.0.cast::<WTSINFOW>()).LogonTime);
        WTSFreeMemory(data.0.cast());
        logon?
    };
    let ago = (filetime_now() - logon) / 600_000_000;
    (logon > 0 && ago >= 0).then(|| local_now().add_minutes(-ago))
}

pub fn local_now() -> LocalDateTime {
    let st = unsafe { GetLocalTime() };
    LocalDateTime {
        year: st.wYear as i32,
        month: st.wMonth as u8,
        day: st.wDay as u8,
        hour: st.wHour as u8,
        minute: st.wMinute as u8,
        second: st.wSecond as u8,
    }
}

#[cfg(test)]
mod tests {
    /// `cargo test -p brimsy signed_in -- --nocapture` enseña la hora.
    #[test]
    fn signed_in_is_in_the_past() {
        // En un servicio (el CI) puede no haberla.
        if let Some(t) = super::signed_in() {
            println!("signed in {} {:02}:{:02}", t.day_key(), t.hour, t.minute);
            let now = super::local_now();
            assert!(t.is_valid() && (t.day_key(), t.minute_of_day()) <= (now.day_key(), now.minute_of_day()));
        }
    }
}
