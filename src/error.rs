//! Error type shared by the whole crate.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The `adb` binary could not be executed.
    AdbNotFound,
    /// No device is connected.
    NoDevice,
    /// A device is connected but has not authorized this computer.
    Unauthorized,
    /// The device refused the operation (e.g. Xiaomi's
    /// "USB debugging (Security settings)" is disabled).
    PermissionDenied(String),
    /// A shell command returned an unexpected result.
    CommandFailed(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::AdbNotFound => write!(f, "no se encontró el comando `adb`"),
            Error::NoDevice => write!(f, "no hay ningún teléfono conectado"),
            Error::Unauthorized => write!(f, "el teléfono no ha autorizado la depuración USB"),
            Error::PermissionDenied(m) => write!(f, "el teléfono denegó la operación: {m}"),
            Error::CommandFailed(m) => write!(f, "falló el comando: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
