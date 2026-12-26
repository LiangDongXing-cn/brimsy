//! Vigila la carpeta Descargas mientras "Descargas en el Estante" está
//! encendido y avisa (`AppEvent::Downloaded`) de cada descarga terminada. Un
//! hilo que espera a que Windows cuente algo de la carpeta: quieto no gasta
//! nada. Qué es una descarga lo decide `notchi_core::downloads`. No abre
//! ningún archivo (solo su marca de Internet) y el log no lleva nombres.

use crate::events::{AppEvent, EventSink};
use notchi_core::downloads::{zone_is_web, Arrivals, Change, Look, FRESH_S};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use windows::core::{Owned, Result as WinResult, HSTRING};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects, INFINITE};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// Cada cuánto se miran los que acaban de llegar.
const LOOK_MS: u32 = 500;

/// La vigilancia en marcha: al soltarla, el hilo termina.
pub struct Watch {
    stop: Owned<HANDLE>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            let _ = SetEvent(*self.stop);
        }
    }
}

/// `None` si la carpeta no se puede vigilar.
pub fn start(dir: PathBuf, sink: EventSink) -> Option<Watch> {
    let begin = || -> WinResult<(Watch, Owned<HANDLE>)> {
        unsafe {
            let stop = Owned::new(CreateEventW(None, true, false, None)?);
            // El hilo lleva su propio tirador del mismo evento.
            let theirs = duplicate(*stop)?;
            Ok((Watch { stop }, theirs))
        }
    };
    let (watch, stop) = match begin() {
        Ok(w) => w,
        Err(e) => {
            crate::pwarn!("downloads: not watched ({e})");
            return None;
        }
    };
    let stop = Sendable(stop);
    let spawned = std::thread::Builder::new().name("notchi-downloads".into()).spawn(move || {
        let stop = stop;
        crate::services::background_thread();
        if let Err(e) = follow(&dir, *stop.0, &sink) {
            crate::pwarn!("downloads: no longer watched ({e})");
        }
    });
    match spawned {
        Ok(_) => Some(watch),
        Err(e) => {
            crate::pwarn!("downloads: no thread to watch them on ({e})");
            None
        }
    }
}

struct Sendable(Owned<HANDLE>);
// SAFETY: un tirador del núcleo vale en cualquier hilo.
unsafe impl Send for Sendable {}

fn duplicate(h: HANDLE) -> WinResult<Owned<HANDLE>> {
    use windows::Win32::Foundation::{DuplicateHandle, DUPLICATE_SAME_ACCESS};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut out = HANDLE::default();
    unsafe {
        let me = GetCurrentProcess();
        DuplicateHandle(me, h, me, &mut out, 0, false, DUPLICATE_SAME_ACCESS)?;
        Ok(Owned::new(out))
    }
}

fn follow(dir: &Path, stop: HANDLE, sink: &EventSink) -> WinResult<()> {
    let folder = unsafe {
        Owned::new(CreateFileW(
            &HSTRING::from(dir),
            FILE_LIST_DIRECTORY.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            None,
        )?)
    };
    let news = unsafe { Owned::new(CreateEventW(None, true, false, None)?) };
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // De u32 para que esté alineado como lo pide Windows.
    let mut buf = vec![0u32; 8 * 1024];
    let mut known = None;
    let mut from = None;
    loop {
        let mut ov = OVERLAPPED {
            hEvent: *news,
            ..Default::default()
        };
        // SAFETY: `buf` y `ov` viven hasta que la operación acaba: o se espera
        // su resultado, o se cancela y se espera igual.
        unsafe {
            let size = (buf.len() * 4) as u32;
            ReadDirectoryChangesW(*folder, buf.as_mut_ptr().cast(), size, false, what, None, Some(&mut ov), None)?;
        }
        // Lo que había, ya con la vigilancia puesta: no se escapa nada.
        let arrivals = known.get_or_insert_with(|| {
            let there = std::fs::read_dir(dir).into_iter().flatten().flatten();
            Arrivals::new(there.map(|f| f.file_name().to_string_lossy().into_owned()))
        });
        let read = loop {
            let wait = if arrivals.busy() { LOOK_MS } else { INFINITE };
            let woke = unsafe { WaitForMultipleObjects(&[stop, *news], false, wait) };
            if woke == WAIT_TIMEOUT {
                let done = arrivals.ready(crate::clock::mono(), |n| look(&dir.join(n)));
                if !done.is_empty() {
                    let paths = done.iter().map(|n| dir.join(n).to_string_lossy().into_owned());
                    sink.send(AppEvent::Downloaded(paths.collect()));
                }
                continue;
            }
            let ours = woke.0 == WAIT_OBJECT_0.0 + 1;
            let mut n = 0u32;
            let got = unsafe {
                if !ours {
                    let _ = CancelIoEx(*folder, Some(&ov));
                }
                GetOverlappedResult(*folder, &ov, &mut n, true)
            };
            if !ours {
                return Ok(());
            }
            got?;
            break n as usize;
        };
        // 0: hubo más de lo que cabe, y no se sabe qué.
        // SAFETY: Windows escribió `read` bytes en `buf`.
        let bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), read.min(buf.len() * 4)) };
        for c in changes(bytes, &mut from) {
            arrivals.feed(c, crate::clock::mono());
        }
    }
}

/// Los `FILE_NOTIFY_INFORMATION` de `bytes`. `from`: el nombre viejo de un
/// cambio de nombre, que llega justo antes que el nuevo.
fn changes(bytes: &[u8], from: &mut Option<String>) -> Vec<Change> {
    let u32_at = |i: usize| Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?));
    let mut out = Vec::new();
    let mut at = 0;
    while let (Some(next), Some(action), Some(len)) = (u32_at(at), u32_at(at + 4), u32_at(at + 8)) {
        let Some(raw) = bytes.get(at + 12..at + 12 + len as usize) else {
            break;
        };
        let wide: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        let name = String::from_utf16_lossy(&wide);
        match FILE_ACTION(action) {
            FILE_ACTION_ADDED => out.push(Change::Added(name)),
            FILE_ACTION_REMOVED => out.push(Change::Removed(name)),
            FILE_ACTION_MODIFIED => out.push(Change::Written(name)),
            FILE_ACTION_RENAMED_OLD_NAME => *from = Some(name),
            FILE_ACTION_RENAMED_NEW_NAME => out.push(match from.take() {
                Some(from) => Change::Renamed { from, to: name },
                None => Change::Added(name),
            }),
            _ => {}
        }
        if next == 0 {
            break;
        }
        at += next as usize;
    }
    out
}

fn look(path: &Path) -> Option<Look> {
    let m = std::fs::metadata(path).ok()?;
    let hidden = FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0;
    if !m.is_file() || m.file_attributes() & hidden != 0 {
        return None;
    }
    let mut zone = path.as_os_str().to_owned();
    zone.push(":Zone.Identifier");
    Some(Look {
        size: m.len(),
        from_web: std::fs::read(zone).is_ok_and(|b| zone_is_web(&String::from_utf8_lossy(&b))),
        // Con la hora del reloj cambiada puede quedar en el futuro.
        fresh: m.modified().is_ok_and(|t| t.elapsed().map_or(true, |e| e.as_secs_f64() < FRESH_S)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    fn record(next: u32, action: FILE_ACTION, name: &str) -> Vec<u8> {
        let wide: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut r = Vec::new();
        for v in [next, action.0, wide.len() as u32] {
            r.extend(v.to_le_bytes());
        }
        r.extend(wide);
        r
    }

    #[test]
    fn a_rename_can_come_in_two_answers() {
        let mut from = None;
        let mut first = record(20, FILE_ACTION_ADDED, "a.md");
        first.extend(record(0, FILE_ACTION_RENAMED_OLD_NAME, "b.part"));
        assert_eq!(changes(&first, &mut from), [Change::Added("a.md".into())]);
        let second = record(0, FILE_ACTION_RENAMED_NEW_NAME, "b.pdf");
        assert_eq!(
            changes(&second, &mut from),
            [Change::Renamed {
                from: "b.part".into(),
                to: "b.pdf".into()
            }]
        );
        assert!(changes(&[], &mut from).is_empty());
        assert!(changes(&second[..14], &mut from).is_empty(), "cortado");
    }

    #[test]
    fn a_real_folder_tells_its_downloads() {
        let dir = std::env::temp_dir().join(format!("brimsy-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.txt"), "x").unwrap();
        let (tx, rx) = channel();
        let sink = EventSink::new(tx, crate::events::SendHwnd::new(Default::default()));
        let watch = start(dir.clone(), sink).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(dir.join("mine.txt"), "x").unwrap();
        std::fs::write(dir.join("Unconfirmed 1.crdownload"), "pdf").unwrap();
        std::fs::rename(dir.join("Unconfirmed 1.crdownload"), dir.join("report.pdf")).unwrap();
        std::fs::write(dir.join("mail.zip"), "zip").unwrap();
        std::fs::write(dir.join("mail.zip:Zone.Identifier"), "[ZoneTransfer]\r\nZoneId=3\r\n").unwrap();
        let mut got = Vec::new();
        while got.len() < 2 {
            match rx.recv_timeout(Duration::from_secs(8)) {
                Ok(AppEvent::Downloaded(p)) => got.extend(p),
                Ok(_) => {}
                Err(e) => panic!("{e}: {got:?}"),
            }
        }
        got.sort();
        let want = ["mail.zip", "report.pdf"].map(|n| dir.join(n).to_string_lossy().into_owned());
        assert_eq!(got, want);
        // Al soltarla, el hilo acaba y suelta su extremo del canal.
        drop(watch);
        assert!(matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
