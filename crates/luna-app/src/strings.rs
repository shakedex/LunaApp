//! Every message Luna's window builds in Rust, in one place. The window's own
//! labels are in `ui/strings.slint`. Text that comes from a run (clip
//! warnings, the report itself) is written by `luna-core` and `luna-report`.

use std::fmt::Display;
use std::path::Path;

// ----- Folders offered to Luna -----

pub fn source_missing(path: &Path) -> String {
    format!("{} doesn't exist or can't be reached.", path.display())
}

pub fn source_is_file(name: &str) -> String {
    format!("{name} is a file. Pick the folder that holds the camera originals.")
}

pub fn source_unreadable(path: &Path, error: impl Display) -> String {
    format!("Luna can't read {}: {error}", path.display())
}

// ----- A run -----

/// A count that isn't known yet.
pub const NO_COUNT: &str = "–";
pub const ONE_CLIP_NO_PROBLEMS: &str = "1 clip, no problems";
pub const NO_PROBLEMS: &str = "No problems";

/// `clips` is already formatted, e.g. "1,204".
pub fn clips_no_problems(clips: &str) -> String {
    format!("{clips} clips, no problems")
}

pub fn clips_not_decoded(clips: usize) -> String {
    match clips {
        1 => "1 clip couldn't be decoded".into(),
        n => format!("{n} clips couldn't be decoded"),
    }
}

pub fn cant_write_to(folder: &Path) -> String {
    format!(
        "Luna can't write to {}. Check that the drive is connected and has free space.",
        folder.display()
    )
}

/// The report folder's name for a source folder called `source`.
pub fn report_folder(source: &str) -> String {
    format!("{source} report")
}

/// What a source with no name of its own (a drive) is called.
pub const UNNAMED_SOURCE: &str = "Source";

// ----- The finished report -----

pub fn output_gone(name: &str) -> String {
    format!("{name} isn't there any more. It may have been moved or deleted.")
}

pub fn cant_open(name: &str, error: impl Display) -> String {
    format!("Couldn't open {name}: {error}")
}

// ----- Settings -----

// What a setting that saves at once is called in `cant_save`.
pub const REPORT_THEME: &str = "report theme";
pub const SOURCE_DRIVE_COPY: &str = "source-drive copy";
pub const THUMBNAIL_COLOUR: &str = "thumbnail colour";
pub const CAMERA_LOOK: &str = "camera look";
pub const LUT: &str = "LUT";
pub const PROBLEMS_SETTING: &str = "problems setting";

pub fn cant_save(what: &str, error: impl Display) -> String {
    format!("Couldn't save the {what}: {error}")
}

pub fn settings_not_saved(error: impl Display) -> String {
    format!("Settings couldn't be saved: {error}")
}

pub const FIELD_NEEDS_LABEL: &str = "Give every custom field a label, or remove it.";

pub fn cant_change_menu(adding: bool, error: impl Display) -> String {
    let what = if adding { "add" } else { "remove" };
    format!("Couldn't {what} the right-click menu entry: {error}")
}

pub fn cant_open_logs(error: impl Display) -> String {
    format!("Couldn't open the logs folder: {error}")
}

pub const NO_DATA_FOLDER: &str = "Luna has no local data folder on this system";

// ----- The logo and the LUT -----

/// File dialog filters.
pub const LOGO_FILES: &str = "Logo (PNG, JPEG, SVG)";
pub const LUT_FILES: &str = "LUT (.cube)";

pub const LOGO_WRONG_TYPE: &str = "Use a PNG, JPEG or SVG file.";
pub const LOGO_UNREADABLE: &str = "Luna couldn't read that image. Use a PNG, JPEG or SVG file.";
pub const FILE_EMPTY: &str = "That file is empty.";

pub fn cant_read_file(error: impl Display) -> String {
    format!("Can't read that file: {error}")
}

/// An error about the file called `name`.
pub fn file_error(name: &str, error: impl Display) -> String {
    format!("{name}: {error}")
}

// ----- Launch -----

pub const USE_LUNA_CLI: &str = "Use luna-cli for inspect and mcp";
