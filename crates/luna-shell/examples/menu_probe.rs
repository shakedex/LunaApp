//! Headless check of the right-click entry, with no Luna window. Run by
//! `tests/menu_probe.ps1` (Windows):
//!
//! - `menu_probe install` / `remove`: add or remove the entry, pointing at
//!   this probe instead of Luna. `installed` exits 0 when it's there.
//! - `menu_probe serve` (or COM's `-Embedding`): receive folders for a while
//!   and append each batch to `%TEMP%\luna-menu-probe.txt` as
//!   `<pid>\t<folder>|<folder>…`.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io::Write;
use std::time::Duration;

fn main() {
    let arg = std::env::args().nth(1);
    match arg.as_deref() {
        Some("install") => luna_shell::install().expect("install"),
        Some("remove") => luna_shell::remove().expect("remove"),
        Some("installed") => std::process::exit(if luna_shell::installed() { 0 } else { 1 }),
        a if a == Some("serve") || luna_shell::started_by_menu(a) => serve(),
        _ => eprintln!("usage: menu_probe install|remove|installed|serve"),
    }
}

fn serve() {
    let out = std::env::temp_dir().join("luna-menu-probe.txt");
    let _listener = luna_shell::listen(move |folders| {
        let line: Vec<String> = folders.iter().map(|f| f.display().to_string()).collect();
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&out)
            .expect("probe output");
        writeln!(f, "{}\t{}", std::process::id(), line.join("|")).expect("write");
    });
    std::thread::sleep(Duration::from_secs(20));
}
