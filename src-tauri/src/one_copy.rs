//! Opening Downtify again brings the running window back: a second copy would
//! play over the first one. The copies meet at a socket rather than at a
//! D-Bus name, which a snap needs a permission for.

use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use tauri::AppHandle;

fn socket() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|dir| Path::new(&dir).join("downtify-desktop.sock"))
}

/// What the first copy hears the next ones on, or `Err` when another copy is
/// running: it shows its window, and this one has to stop.
pub fn claim() -> Result<Option<UnixListener>, ()> {
    let Some(path) = socket() else { return Ok(None) };
    claim_at(&path)
}

fn claim_at(path: &Path) -> Result<Option<UnixListener>, ()> {
    if UnixStream::connect(path).is_ok() {
        return Err(());
    }
    // Left behind by a copy that is gone.
    let _ = std::fs::remove_file(path);
    Ok(UnixListener::bind(path).ok())
}

pub fn listen(app: &AppHandle, listener: UnixListener) {
    let app = app.clone();
    std::thread::spawn(move || {
        for _ in listener.incoming().flatten() {
            crate::tray::show_main(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::claim_at;

    #[test]
    fn only_the_first_copy_stays() {
        let path = std::env::temp_dir().join(format!("downtify-copy-{}.sock", std::process::id()));
        let first = claim_at(&path).unwrap();
        assert!(first.is_some());
        assert!(claim_at(&path).is_err());
        drop(first);
        assert!(claim_at(&path).unwrap().is_some());
        let _ = std::fs::remove_file(&path);
    }
}
