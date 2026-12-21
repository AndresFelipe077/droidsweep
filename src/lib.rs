//! # droidsweep
//!
//! Core library to clean and speed up Android devices.
//!
//! Every device operation goes through the [`shell::Shell`] trait, so the same
//! logic can run over ADB from a computer ([`shell::AdbShell`]) or, in the future,
//! on the device itself through a privileged shell such as Shizuku.
//!
//! All operations are safe or reversible:
//! - bloatware is removed only for user 0 (`pm uninstall -k --user 0`) and can be
//!   restored with `cmd package install-existing`;
//! - only caches and temporary files are deleted, never photos, downloads,
//!   the trash folder or app data.

pub mod actions;
pub mod apps;
pub mod battery;
pub mod bloat;
pub mod connectivity;
pub mod device;
pub mod display;
pub mod dns;
pub mod error;
pub mod format;
pub mod network;
pub mod privacy;
pub mod registry;
pub mod selection;
pub mod shell;
pub mod shizuku;
pub mod storage;

pub use error::{Error, Result};
