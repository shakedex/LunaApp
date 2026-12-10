//! Luna's updates: WinSparkle on Windows and Sparkle on macOS, loaded at run
//! time from the bundled-library folder. A development build has neither
//! library, so it never checks for updates.
//!
//! Both libraries check GitHub at every launch and then once a day, show their
//! own update window when they find a newer version, and verify its ed25519
//! signature before installing.

use std::sync::{Mutex, OnceLock};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

/// Luna's releases on GitHub, with `$tail` after them.
macro_rules! releases {
    ($tail:literal) => {
        concat!("https://github.com/shakedex/LunaApp/releases", $tail)
    };
}

/// Luna's releases on GitHub.
pub const RELEASES_URL: &str = releases!("");
/// The macOS update feed, on the latest GitHub release.
pub const MACOS_FEED_URL: &str = releases!("/latest/download/appcast-macos.xml");
/// The Windows update feed, on the latest GitHub release.
pub const WINDOWS_FEED_URL: &str = releases!("/latest/download/appcast-windows.xml");
/// This platform's update feed.
pub const FEED_URL: &str = if cfg!(target_os = "macos") {
    MACOS_FEED_URL
} else {
    WINDOWS_FEED_URL
};

/// Who publishes Luna: the installer's and the program's publisher, and
/// where WinSparkle keeps its settings in the registry.
pub const PUBLISHER: &str = "Shaked Lipszyc";

/// Seconds between automatic checks while Luna stays open.
pub const CHECK_INTERVAL: u32 = 86_400;

/// What the update library tells Luna.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// A newer version exists (its window is showing).
    Found,
    /// A check found nothing newer.
    NotFound,
    /// The user chose "Skip this version".
    Skipped,
    /// The installer is about to run: Luna must quit (Windows).
    ShutdownRequested,
}

type Handler = Box<dyn Fn(Event) + Send + Sync>;

/// The callbacks take no context, so the handler is process-wide.
static HANDLER: OnceLock<Handler> = OnceLock::new();
static UNAVAILABLE: Mutex<Option<String>> = Mutex::new(None);

fn emit(event: Event) {
    if let Some(handler) = HANDLER.get() {
        handler(event);
    }
}

/// The running updater; dropping it stops the library.
pub struct Updater {
    #[cfg(windows)]
    inner: windows::WinSparkle,
    #[cfg(target_os = "macos")]
    inner: macos::Sparkle,
}

impl Updater {
    /// A check the user asked for: the library's window shows the result.
    pub fn check_now(&self) {
        #[cfg(any(windows, target_os = "macos"))]
        self.inner.check_now();
    }
}

/// Starts automatic checks for `version` (Luna's own version), or `None` when
/// this build has no update library (see [`unavailable_reason`]). Only the
/// first call in a process can succeed.
pub fn start(version: &str, on_event: impl Fn(Event) + Send + Sync + 'static) -> Option<Updater> {
    let started = start_platform(version, Box::new(on_event));
    if let Err(reason) = &started {
        *UNAVAILABLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(reason.clone());
    }
    started.ok()
}

/// Why the last [`start`] returned `None`.
pub fn unavailable_reason() -> Option<String> {
    UNAVAILABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

#[cfg(windows)]
fn start_platform(version: &str, handler: Handler) -> Result<Updater, String> {
    let inner = windows::WinSparkle::load()?;
    HANDLER
        .set(handler)
        .map_err(|_| "the updater is already running".to_string())?;
    inner.start(&feed_url(), public_key(), version)?;
    Ok(Updater { inner })
}

/// Sparkle reads the feed, key and schedule from Info.plist, and quits Luna
/// itself to install, so there is no ShutdownRequested on macOS.
#[cfg(target_os = "macos")]
fn start_platform(_version: &str, handler: Handler) -> Result<Updater, String> {
    HANDLER
        .set(handler)
        .map_err(|_| "the updater is already running".to_string())?;
    Ok(Updater {
        inner: macos::Sparkle::start()?,
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
fn start_platform(_version: &str, _handler: Handler) -> Result<Updater, String> {
    Err("updates aren't available on this platform yet".into())
}

/// The feed to read: [`FEED_URL`], or `LUNA_UPDATE_FEED` when testing an
/// update locally (signatures are still checked).
pub fn feed_url() -> String {
    feed_url_from(std::env::var("LUNA_UPDATE_FEED").ok())
}

fn feed_url_from(over: Option<String>) -> String {
    over.filter(|s| !s.is_empty())
        .unwrap_or_else(|| FEED_URL.to_string())
}

/// The base64 ed25519 key every update must be signed with.
pub fn public_key() -> &'static str {
    include_str!("../../../packaging/update-public-key.txt").trim()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    #[test]
    fn no_library_means_no_updater() {
        // The test binary has no lib\WinSparkle.dll (or Sparkle.framework).
        assert!(start("2026.10.0", |_| {}).is_none());
        let reason = unavailable_reason().expect("a reason");
        if cfg!(windows) {
            assert!(reason.contains("WinSparkle.dll"), "{reason}");
        }
    }

    #[test]
    fn feed_url_default_and_override() {
        assert_eq!(feed_url_from(None), FEED_URL);
        assert_eq!(
            feed_url_from(Some("http://127.0.0.1:8000/appcast-windows.xml".into())),
            "http://127.0.0.1:8000/appcast-windows.xml"
        );
        assert_eq!(
            MACOS_FEED_URL,
            "https://github.com/shakedex/LunaApp/releases/latest/download/appcast-macos.xml"
        );
        assert_eq!(
            WINDOWS_FEED_URL,
            "https://github.com/shakedex/LunaApp/releases/latest/download/appcast-windows.xml"
        );
    }

    #[test]
    fn public_key_is_32_bytes() {
        let key = base64::engine::general_purpose::STANDARD
            .decode(public_key())
            .unwrap();
        assert_eq!(key.len(), 32);
    }
}
