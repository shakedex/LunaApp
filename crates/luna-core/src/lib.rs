//! A run: scan → classify → clip assembly → identity → cards → worker pool →
//! report model → atomic output. Settings load/save. No UI, no decoding.

pub mod assemble;
pub mod cli;
pub mod identity;
pub mod inspect;
pub mod run;
pub mod scan;
pub mod select;
pub mod settings;

pub use luna_worker::file_name;

#[cfg(test)]
mod test_support;
