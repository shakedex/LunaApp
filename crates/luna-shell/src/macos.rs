//! macOS: Luna's Finder extension (`finder/`, which `cargo xtask package`
//! builds into `Luna.app/Contents/PlugIns`) puts the entry in Finder's own
//! right-click menu on folders and drives, and opens Luna with the folders
//! chosen. The shim in `shim/luna_shell.m` takes the "open documents" event
//! they arrive in. Adding and removing the entry turns the extension on and
//! off for this user (`pluginkit`); it's off until then.

use std::ffi::{CStr, CString, OsStr, c_char};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

pub(crate) type OnFolders = Box<dyn Fn(Vec<PathBuf>) + Send + Sync>;

unsafe extern "C" {
    fn luna_shell_listen(cb: extern "C" fn(*const *const c_char, usize));
    fn luna_shell_register_app(path: *const c_char) -> i32;
    fn luna_shell_refresh_services();
}

/// The extension inside `Luna.app`.
const EXTENSION: &str = "Contents/PlugIns/LunaFinder.appex";

/// Luna 2026.12.0's entry: a Quick Action in `~/Library/Services`, which
/// Finder lists under Quick Actions.
const QUICK_ACTION: &str = "Library/Services/Create Luna report.workflow";

pub(crate) fn installed() -> bool {
    pluginkit(&["-m", "-i", crate::FINDER_EXTENSION].map(OsStr::new))
        .is_ok_and(|listing| turned_on(&listing))
}

/// `pluginkit -m` starts the extension's line with `+` when it's on, `-` when
/// it's off, and a space when nobody has chosen, which is off. It prints the
/// list on stderr.
fn turned_on(listing: &str) -> bool {
    listing.lines().any(|l| l.starts_with('+'))
}

pub(crate) fn install() -> io::Result<()> {
    let app = app_bundle()?;
    let extension = app.join(EXTENSION);
    if !extension.is_dir() {
        return Err(io::Error::other("this Luna has no Finder extension"));
    }
    // The system takes in an extension only from an app LaunchServices knows,
    // which a copy never opened from Finder may not be.
    let path = CString::new(app.as_os_str().as_bytes())?;
    // SAFETY: `path` is a valid C string for the call.
    let status = unsafe { luna_shell_register_app(path.as_ptr()) };
    if status != 0 {
        return Err(io::Error::other(format!(
            "LaunchServices couldn't take in Luna (error {status})"
        )));
    }
    // Registers this copy of the extension, then turns it on. Turning on an
    // extension the system hasn't taken in yet succeeds silently, so check,
    // and ask again for a few seconds.
    pluginkit(&[OsStr::new("-a"), extension.as_os_str()])?;
    for _ in 0..20 {
        pluginkit(&["-e", "use", "-i", crate::FINDER_EXTENSION].map(OsStr::new))?;
        if installed() {
            return remove_quick_action();
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    Err(io::Error::other(
        "macOS didn't turn on Luna's Finder extension",
    ))
}

pub(crate) fn remove() -> io::Result<()> {
    pluginkit(&["-e", "ignore", "-i", crate::FINDER_EXTENSION].map(OsStr::new))?;
    remove_quick_action()
}

/// Runs pluginkit; all it printed, or its complaint when it fails.
fn pluginkit(args: &[&OsStr]) -> io::Result<String> {
    let out = Command::new("/usr/bin/pluginkit").args(args).output()?;
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    if out.status.success() {
        return Ok(said.into_owned());
    }
    Err(io::Error::other(format!(
        "pluginkit: {}",
        if said.trim().is_empty() {
            out.status.to_string()
        } else {
            said.trim().to_owned()
        }
    )))
}

fn quick_action() -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or_else(|| io::Error::other("HOME isn't set"))?;
    Ok(PathBuf::from(home).join(QUICK_ACTION))
}

fn remove_quick_action() -> io::Result<()> {
    match std::fs::remove_dir_all(quick_action()?) {
        // SAFETY: no arguments; AppKit rescans the Services folders.
        Ok(()) => unsafe { luna_shell_refresh_services() },
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Someone who turned on Luna 2026.12.0's Quick Action gets the Finder
/// extension in its place.
fn replace_quick_action() {
    if !quick_action().is_ok_and(|q| q.exists()) {
        return;
    }
    match install() {
        Ok(()) => {
            tracing::info!("right-click menu: the Finder extension replaced the Quick Action")
        }
        Err(e) => tracing::warn!("right-click menu: couldn't replace the Quick Action: {e}"),
    }
}

/// `<…>/Luna.app`, from `Luna.app/Contents/MacOS/Luna`.
fn app_bundle() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("Luna isn't running from an app bundle"))
}

static ON_FOLDERS: OnceLock<OnFolders> = OnceLock::new();

extern "C" fn opened(paths: *const *const c_char, count: usize) {
    let Some(on_folders) = ON_FOLDERS.get() else {
        return;
    };
    // SAFETY: the shim passes `count` valid C strings for this call.
    let folders = (0..count)
        .map(|i| unsafe { CStr::from_ptr(*paths.add(i)) })
        .map(|c| PathBuf::from(OsStr::from_bytes(c.to_bytes())))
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
    replace_quick_action();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_whether_the_extension_is_on() {
        let line = |mark: &str| format!("{mark}    co.shaked.luna.finder(2026.12.0)\n");
        assert!(turned_on(&line("+")));
        assert!(!turned_on(&line("-")));
        assert!(!turned_on(&line(" ")));
        assert!(!turned_on("  (no matches)\n"));
    }
}
