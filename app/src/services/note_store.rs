//! Donde Windows guarda sus avisos: una base de datos SQLite, que se lee con el
//! SQLite que él mismo trae y sin escribir nada. Se abre y se cierra cada vez:
//! es suya, y nada debe impedirle rehacerla. Lo que dicen no va al log ni a disco.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::PathBuf;

use windows::core::{s, w, PCSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

/// El XML del aviso `id`, si es de `app`.
pub fn payload(id: u32, app: &str) -> Option<String> {
    const ASK: &CStr = c"SELECT n.Payload FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId \
        WHERE n.Id = ?1 AND n.Type = 'toast' AND h.PrimaryId = ?2 COLLATE NOCASE";
    let (file, app) = (file()?, CString::new(app).ok()?);
    unsafe {
        let lib = Sqlite::load()?;
        let read = |row| {
            let (at, n) = ((lib.blob)(row, 0), (lib.bytes)(row, 0).max(0) as usize);
            (!at.is_null() && n <= MAX_XML).then(|| String::from_utf8_lossy(std::slice::from_raw_parts(at, n)).into_owned())
        };
        lib.rows(&file, ASK, id as i64, &app, read).into_iter().next().flatten()
    }
}

/// Los que van llegando. Windows los apunta aquí al momento; su señal y su lista
/// (`bell`) tardan hasta varios segundos más.
pub struct Arrivals {
    lib: Sqlite,
    file: CString,
    last: i64,
}

impl Arrivals {
    /// Los que ya estaban no son noticia.
    pub fn open() -> Option<Self> {
        let mut new = Self {
            lib: unsafe { Sqlite::load()? },
            file: file()?,
            last: 0,
        };
        const LAST: &CStr = c"SELECT max(Id) FROM Notification";
        new.last = new.ask(LAST).into_iter().next()?;
        Some(new)
    }

    /// Los de ahora que no estaban la última vez, el más viejo primero.
    pub fn take(&mut self) -> Vec<u32> {
        const NEW: &CStr = c"SELECT Id FROM Notification WHERE Id > ?1 AND Type = 'toast' ORDER BY Id";
        let ids = self.ask(NEW);
        if let Some(last) = ids.last() {
            self.last = *last;
        }
        ids.into_iter().filter_map(|id| id.try_into().ok()).collect()
    }

    fn ask(&self, what: &CStr) -> Vec<i64> {
        unsafe { self.lib.rows(&self.file, what, self.last, c"", |row| (self.lib.int)(row, 0)) }
    }
}

fn file() -> Option<CString> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    CString::new(
        dir.join(r"Microsoft\Windows\Notifications\wpndatabase.db")
            .to_string_lossy()
            .as_ref(),
    )
    .ok()
}

type Db = *mut c_void;
type Stmt = *mut c_void;

/// Lo justo del SQLite que trae Windows (`winsqlite3.dll`).
struct Sqlite {
    open: unsafe extern "system" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int,
    close: unsafe extern "system" fn(Db) -> c_int,
    wait: unsafe extern "system" fn(Db, c_int) -> c_int,
    prepare: unsafe extern "system" fn(Db, *const c_char, c_int, *mut Stmt, *mut *const c_char) -> c_int,
    int: unsafe extern "system" fn(Stmt, c_int) -> i64,
    bind_int: unsafe extern "system" fn(Stmt, c_int, i64) -> c_int,
    bind_text: unsafe extern "system" fn(Stmt, c_int, *const c_char, c_int, isize) -> c_int,
    step: unsafe extern "system" fn(Stmt) -> c_int,
    blob: unsafe extern "system" fn(Stmt, c_int) -> *const u8,
    bytes: unsafe extern "system" fn(Stmt, c_int) -> c_int,
    finalize: unsafe extern "system" fn(Stmt) -> c_int,
}

const READ_ONLY: c_int = 1;
const ROW: c_int = 100;
/// Más no ocupa el XML de un aviso (Windows admite 5 KB).
const MAX_XML: usize = 256 * 1024;
const MAX_ROWS: usize = 32;

impl Sqlite {
    // Cada una, con el tipo de su campo.
    #[allow(clippy::missing_transmute_annotations)]
    unsafe fn load() -> Option<Self> {
        let dll: HMODULE = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! find {
            ($name:literal) => {{
                let name: PCSTR = s!($name);
                std::mem::transmute(GetProcAddress(dll, name)?)
            }};
        }
        Some(Self {
            open: find!("sqlite3_open_v2"),
            close: find!("sqlite3_close"),
            wait: find!("sqlite3_busy_timeout"),
            prepare: find!("sqlite3_prepare_v2"),
            int: find!("sqlite3_column_int64"),
            bind_int: find!("sqlite3_bind_int64"),
            bind_text: find!("sqlite3_bind_text"),
            step: find!("sqlite3_step"),
            blob: find!("sqlite3_column_blob"),
            bytes: find!("sqlite3_column_bytes"),
            finalize: find!("sqlite3_finalize"),
        })
    }

    /// La primera columna de cada fila de `ask`, con su `?1` y su `?2`.
    unsafe fn rows<T>(&self, file: &CStr, ask: &CStr, id: i64, app: &CStr, read: impl Fn(Stmt) -> T) -> Vec<T> {
        let (mut db, mut stmt): (Db, Stmt) = (std::ptr::null_mut(), std::ptr::null_mut());
        let mut out = Vec::new();
        if (self.open)(file.as_ptr(), &mut db, READ_ONLY, std::ptr::null()) == 0 {
            // Windows puede estar escribiendo en ella.
            (self.wait)(db, 500);
            if (self.prepare)(db, ask.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) == 0 {
                (self.bind_int)(stmt, 1, id);
                // 0: el texto sigue vivo hasta el final.
                (self.bind_text)(stmt, 2, app.as_ptr(), -1, 0);
                while (self.step)(stmt) == ROW && out.len() < MAX_ROWS {
                    out.push(read(stmt));
                }
            }
            (self.finalize)(stmt);
        }
        (self.close)(db);
        out
    }
}
