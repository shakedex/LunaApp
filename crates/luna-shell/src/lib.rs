//! Luna's entry in the system's right-click menu: "Create Luna report" on
//! folders and drives in Explorer (Windows) and Finder (macOS).
//!
//! The entry is per user and can be added and removed at any time; nothing
//! here needs admin rights. Choosing it hands the selected folders to Luna in
//! one go, by the platform's own route:
//!
//! - Windows: a `DropTarget` verb. Explorer passes the whole selection as one
//!   data object to Luna's COM class. A running Luna has registered that class
//!   ([`listen`]), so COM reaches it; otherwise COM starts `Luna.exe -Embedding`.
//! - macOS: Luna's Finder extension puts the entry in Finder's own menu and
//!   opens Luna with the folders; macOS delivers them to the running Luna as
//!   one "open documents" event, or starts it. Adding and removing the entry
//!   turns the extension on and off.

use std::io;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// The entry's label in the menu.
pub const LABEL: &str = "Create Luna report";

/// The bundle identifier of Luna's Finder extension (macOS), under Luna's own.
pub const FINDER_EXTENSION: &str = "co.shaked.luna.finder";

/// Whether the entry is in this user's right-click menu.
pub fn installed() -> bool {
    #[cfg(windows)]
    return windows::installed();
    #[cfg(target_os = "macos")]
    return macos::installed();
    #[allow(unreachable_code)]
    false
}

/// Adds the entry to this user's right-click menu, pointing at the running
/// executable. Adding it again rewrites it (Luna moved, or an older Luna's).
pub fn install() -> io::Result<()> {
    #[cfg(windows)]
    return windows::install();
    #[cfg(target_os = "macos")]
    return macos::install();
    #[allow(unreachable_code)]
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Removes the entry. Removing an entry that isn't there succeeds.
pub fn remove() -> io::Result<()> {
    #[cfg(windows)]
    return windows::remove();
    #[cfg(target_os = "macos")]
    return macos::remove();
    #[allow(unreachable_code)]
    Ok(())
}

/// Receives the folders chosen with the entry for as long as the returned
/// [`Listener`] lives. `on_folders` runs on a system thread, once per use of
/// the entry, with every selected folder.
///
/// Call it once, early: on Windows, a Luna started by the entry has about two
/// minutes to register before Explorer gives up.
pub fn listen(on_folders: impl Fn(Vec<PathBuf>) + Send + Sync + 'static) -> Listener {
    #[cfg(windows)]
    {
        Listener(windows::listen(Box::new(on_folders)))
    }
    #[cfg(target_os = "macos")]
    {
        macos::listen(Box::new(on_folders));
        Listener(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        drop(on_folders);
        Listener(())
    }
}

/// Keeps [`listen`] receiving. Dropping it stops.
#[must_use = "folders are received only while the Listener lives"]
pub struct Listener(
    #[cfg(windows)]
    #[allow(dead_code)]
    Option<windows::Registration>,
    #[cfg(not(windows))]
    #[allow(dead_code)]
    (),
);

/// Whether this process was started by the system to receive folders from the
/// entry (Windows: COM's `-Embedding` argument). Such a launch opens the
/// window as usual; the folders follow through [`listen`].
pub fn started_by_menu(first_arg: Option<&str>) -> bool {
    matches!(first_arg, Some(a) if a.eq_ignore_ascii_case("-Embedding") || a.eq_ignore_ascii_case("/Embedding"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn com_launch_argument_is_recognised() {
        assert!(started_by_menu(Some("-Embedding")));
        assert!(started_by_menu(Some("/Embedding")));
        assert!(!started_by_menu(Some("report")));
        assert!(!started_by_menu(None));
    }
}
