//! Helpers for Shizuku, the service the Android app uses to get shell privileges.

use crate::shell::Shell;
use crate::{Error, Result};

pub const PACKAGE: &str = "moe.shizuku.privileged.api";

/// Whether the Shizuku server process is running.
pub fn is_running(sh: &impl Shell) -> bool {
    !sh.run("pidof shizuku_server").trim().is_empty()
}

/// Starts the Shizuku server. Must run as the shell user, e.g. over ADB.
///
/// Uses the starter binary shipped inside the Shizuku APK (`lib/<abi>/libshizuku.so`),
/// the same command Shizuku shows under "Start via ADB".
pub fn start(sh: &impl Shell) -> Result<()> {
    let apk_dir =
        installed_dir(sh).ok_or_else(|| Error::CommandFailed("Shizuku no está instalado".into()))?;
    let out = sh.run(&format!(
        "for d in '{apk_dir}'/lib/*; do if [ -x \"$d/libshizuku.so\" ]; then \"$d/libshizuku.so\"; exit $?; fi; done; \
         echo 'starter not found'"
    ));
    if out.contains("starter not found") {
        return Err(Error::CommandFailed(
            "no encontré el iniciador de Shizuku en el APK".into(),
        ));
    }
    if wait_until_running(sh) {
        Ok(())
    } else {
        Err(Error::CommandFailed(
            out.lines().last().unwrap_or("").trim().to_string(),
        ))
    }
}

/// The starter exits before the server process appears: poll for up to ~5 s.
fn wait_until_running(sh: &impl Shell) -> bool {
    !sh.run("for i in 1 2 3 4 5 6 7 8 9 10; do pidof shizuku_server && exit 0; sleep 0.5; done")
        .trim()
        .is_empty()
}

/// Directory of the installed Shizuku APK, e.g. `/data/app/~~x==/moe.shizuku…-y==`.
fn installed_dir(sh: &impl Shell) -> Option<String> {
    sh.run(&format!("pm path --user 0 {PACKAGE}"))
        .lines()
        .find_map(|l| l.trim().strip_prefix("package:"))
        .and_then(|p| p.rsplit_once('/'))
        .map(|(dir, _)| dir.to_string())
        // Paths contain only safe characters; refuse anything that could break the quoting.
        .filter(|d| !d.contains('\'') && d.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn finds_the_apk_directory() {
        let sh = MockShell::with(&[(
            "pm path",
            "package:/data/app/~~a==/moe.shizuku.privileged.api-b==/base.apk\n",
        )]);
        assert_eq!(
            installed_dir(&sh).as_deref(),
            Some("/data/app/~~a==/moe.shizuku.privileged.api-b==")
        );
    }

    #[test]
    fn fails_when_not_installed() {
        assert!(start(&MockShell::default()).is_err());
    }

    #[test]
    fn starts_and_checks_the_server() {
        let sh = MockShell::with(&[
            ("pm path", "package:/data/app/x/base.apk\n"),
            ("for d in", "info: shizuku_starter exit with 0\n"),
            ("for i in", "15425\n"),
        ]);
        assert!(start(&sh).is_ok());
    }
}
