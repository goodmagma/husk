//! The engine of Husk: it finds the folders and files left behind by uninstalled programs. It
//! only reads: nothing is ever deleted.
//!
//! - [`dictionary`]: the known programs, built in and from the user's files;
//! - [`platform`]: the folders to scan and the installed programs, per system;
//! - [`matcher`]: folder names compared with the installed programs;
//! - [`scanner`]: the scan and the classification;
//! - [`report`]: HTML, CSV and text output.

pub mod dictionary;
pub mod matcher;
pub mod model;
pub mod pathutil;
pub mod platform;
pub mod report;
pub mod scanner;
pub mod wildcard;

/// The version of Husk, from the workspace Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
