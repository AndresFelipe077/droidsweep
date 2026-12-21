//! Abstraction over the device shell.

use std::process::Command;

use crate::{Error, Result};

/// Runs shell commands on an Android device.
///
/// Implemented by [`AdbShell`] for computers and by [`LocalShell`] for code that
/// already runs on the device with shell privileges (e.g. a Shizuku user service).
pub trait Shell {
    /// Runs `cmd` in the device shell and returns stdout + stderr, without `\r`.
    fn run(&self, cmd: &str) -> String;

    /// Reads a system property.
    fn prop(&self, name: &str) -> String {
        self.run(&format!("getprop {name}")).trim().to_string()
    }
}

fn collect_output(result: std::io::Result<std::process::Output>) -> String {
    match result {
        Ok(o) => {
            let mut s = String::from_utf8_lossy(&o.stdout).into_owned();
            s.push_str(&String::from_utf8_lossy(&o.stderr));
            s.replace('\r', "")
        }
        Err(e) => format!("ERROR: {e}"),
    }
}

/// Runs commands with the local `sh`, as the current process' user.
///
/// On Android this is meant to run inside a process with the `shell` UID
/// (Shizuku user service), which has the same powers as `adb shell`.
#[derive(Debug, Clone, Default)]
pub struct LocalShell;

impl LocalShell {
    /// Standard Android binary directories, used when `PATH` is not set
    /// (processes started through `app_process` often have no `PATH`).
    const ANDROID_PATH: &'static str =
        "/product/bin:/apex/com.android.runtime/bin:/apex/com.android.art/bin:\
/system_ext/bin:/system/bin:/system/xbin:/odm/bin:/vendor/bin:/vendor/xbin";

    fn sh() -> &'static str {
        if cfg!(target_os = "android") {
            "/system/bin/sh"
        } else {
            "sh"
        }
    }
}

impl Shell for LocalShell {
    fn run(&self, cmd: &str) -> String {
        let mut command = Command::new(Self::sh());
        command.args(["-c", cmd]);
        if std::env::var_os("PATH").is_none_or(|p| p.is_empty()) {
            command.env("PATH", Self::ANDROID_PATH);
        }
        collect_output(command.output())
    }
}

/// A device reachable through `adb -s <serial> shell`.
#[derive(Debug, Clone)]
pub struct AdbShell {
    pub serial: String,
}

impl AdbShell {
    pub fn new(serial: impl Into<String>) -> Self {
        Self {
            serial: serial.into(),
        }
    }

    /// Reboots the device.
    pub fn reboot(&self) -> Result<()> {
        Command::new("adb")
            .args(["-s", &self.serial, "reboot"])
            .status()
            .map_err(|_| Error::AdbNotFound)?;
        Ok(())
    }
}

impl Shell for AdbShell {
    fn run(&self, cmd: &str) -> String {
        collect_output(
            Command::new("adb")
                .args(["-s", &self.serial, "shell", cmd])
                .output(),
        )
    }
}

/// Serials of the devices that are ready to use.
///
/// Fails with [`Error::Unauthorized`] if the only devices found are unauthorized.
pub fn list_devices() -> Result<Vec<String>> {
    let out = Command::new("adb")
        .arg("devices")
        .output()
        .map_err(|_| Error::AdbNotFound)?;
    parse_devices(&String::from_utf8_lossy(&out.stdout))
}

/// Parses the output of `adb devices`.
pub fn parse_devices(output: &str) -> Result<Vec<String>> {
    let mut ready = vec![];
    let mut unauthorized = false;
    for line in output.lines().skip(1) {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next()) {
            (Some(serial), Some("device")) => ready.push(serial.to_string()),
            (Some(_), Some("unauthorized")) => unauthorized = true,
            _ => {}
        }
    }
    match (ready.is_empty(), unauthorized) {
        (false, _) => Ok(ready),
        (true, true) => Err(Error::Unauthorized),
        (true, false) => Err(Error::NoDevice),
    }
}

#[cfg(test)]
pub(crate) mod mock {
    use super::Shell;
    use std::cell::RefCell;

    /// Test double: answers commands by prefix and records what was run.
    #[derive(Default)]
    pub struct MockShell {
        pub responses: Vec<(&'static str, String)>,
        pub log: RefCell<Vec<String>>,
    }

    impl MockShell {
        pub fn with(responses: &[(&'static str, &str)]) -> Self {
            Self {
                responses: responses.iter().map(|(k, v)| (*k, v.to_string())).collect(),
                log: RefCell::default(),
            }
        }
    }

    impl Shell for MockShell {
        fn run(&self, cmd: &str) -> String {
            self.log.borrow_mut().push(cmd.to_string());
            self.responses
                .iter()
                .find(|(k, _)| cmd.starts_with(k))
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ready_devices() {
        let out = "List of devices attached\nABC123\tdevice usb:4-2 model:X\nDEF\tdevice\n\n";
        assert_eq!(parse_devices(out).unwrap(), vec!["ABC123", "DEF"]);
    }

    #[test]
    fn local_shell_runs_commands() {
        assert_eq!(LocalShell.run("echo hola; echo err >&2"), "hola\nerr\n");
    }

    #[test]
    fn detects_unauthorized() {
        let out = "List of devices attached\nABC123\tunauthorized\n";
        assert_eq!(parse_devices(out), Err(Error::Unauthorized));
    }

    #[test]
    fn detects_no_device() {
        assert_eq!(
            parse_devices("List of devices attached\n\n"),
            Err(Error::NoDevice)
        );
    }
}
