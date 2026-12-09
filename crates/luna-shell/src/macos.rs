//! macOS: a Quick Action in `~/Library/Services` that runs
//! `open -a <Luna.app> <folders>`, and the shim in `shim/luna_shell.m` that
//! takes the "open documents" event those folders arrive in. Finder lists the
//! Quick Action on folders and drives; it is this user's alone.

use std::ffi::{CStr, c_char};
use std::io;
use std::path::PathBuf;
use std::sync::OnceLock;

pub(crate) type OnFolders = Box<dyn Fn(Vec<PathBuf>) + Send + Sync>;

unsafe extern "C" {
    fn luna_shell_listen(cb: extern "C" fn(*const *const c_char, usize));
    fn luna_shell_refresh_services();
}

const INFO_PLIST: &str = include_str!("macos/Info.plist");
const DOCUMENT_WFLOW: &str = include_str!("macos/document.wflow");

fn bundle() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME isn't set"))?;
    Ok(PathBuf::from(home)
        .join("Library/Services")
        .join(format!("{}.workflow", crate::LABEL)))
}

pub(crate) fn installed() -> bool {
    bundle().is_ok_and(|b| b.join("Contents/document.wflow").is_file())
}

pub(crate) fn install() -> io::Result<()> {
    let app = app_bundle()?;
    let contents = bundle()?.join("Contents");
    std::fs::create_dir_all(&contents)?;
    std::fs::write(
        contents.join("Info.plist"),
        INFO_PLIST.replace("{{LABEL}}", &xml(crate::LABEL)),
    )?;
    std::fs::write(
        contents.join("document.wflow"),
        DOCUMENT_WFLOW.replace("{{COMMAND}}", &xml(&command(&app))),
    )?;
    // SAFETY: no arguments; AppKit rescans the Services folders.
    unsafe { luna_shell_refresh_services() };
    Ok(())
}

pub(crate) fn remove() -> io::Result<()> {
    match std::fs::remove_dir_all(bundle()?) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    // SAFETY: as in `install`.
    unsafe { luna_shell_refresh_services() };
    Ok(())
}

/// `<…>/Luna.app`, from `Luna.app/Contents/MacOS/Luna`.
fn app_bundle() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Luna isn't running from an app bundle"))
}

/// The Quick Action's script: the selected folders arrive as arguments.
fn command(app: &std::path::Path) -> String {
    format!("open -a {} \"$@\"", shell_quote(&app.to_string_lossy()))
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

static ON_FOLDERS: OnceLock<OnFolders> = OnceLock::new();

extern "C" fn opened(paths: *const *const c_char, count: usize) {
    let Some(on_folders) = ON_FOLDERS.get() else {
        return;
    };
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: the shim passes `count` valid C strings for this call.
    let folders = (0..count)
        .map(|i| unsafe { CStr::from_ptr(*paths.add(i)) })
        .map(|c| PathBuf::from(std::ffi::OsStr::from_bytes(c.to_bytes())))
        .collect();
    on_folders(folders);
}

/// Must run on the main thread, before the event loop starts.
pub(crate) fn listen(on_folders: OnFolders) {
    if ON_FOLDERS.set(on_folders).is_err() {
        tracing::warn!("right-click menu: already listening");
        return;
    }
    // SAFETY: `opened` lives for the process.
    unsafe { luna_shell_listen(opened) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_script_quotes_the_app_path() {
        assert_eq!(
            command(std::path::Path::new("/Applications/Dana's Luna.app")),
            r#"open -a '/Applications/Dana'\''s Luna.app' "$@""#
        );
    }

    #[test]
    fn templates_have_their_placeholders() {
        assert!(INFO_PLIST.contains("{{LABEL}}"));
        assert!(DOCUMENT_WFLOW.contains("{{COMMAND}}"));
        assert!(xml(&command(std::path::Path::new("/A&B.app"))).contains("&amp;"));
    }
}
