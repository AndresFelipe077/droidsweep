//! Cleaning and speed-up operations.

use crate::device;
use crate::shell::Shell;
use crate::{Error, Result};

/// Shell script that deletes caches and temporary files from shared storage.
/// Never touches photos, downloads, `.Trash` or `Android/obb`.
const JUNK_SCRIPT: &str = r#"
for d in /sdcard/Android/data/*/cache /sdcard/Android/data/*/.cache /sdcard/Android/media/*/cache; do rm -rf "$d"/* 2>/dev/null; done
rm -rf /sdcard/DCIM/.thumbnails/* /sdcard/Pictures/.thumbnails/* /sdcard/Movies/.thumbnails/* 2>/dev/null
rm -rf /sdcard/MIUI/debug_log/* /sdcard/MIUI/.cache/* /sdcard/MIUI/Gallery/cloud/.cache/* 2>/dev/null
rm -rf /sdcard/.tlocalcookieid /sdcard/.UTSystemConfig /sdcard/.DataStorage /sdcard/.backups/.cache 2>/dev/null
rm -rf /sdcard/LOST.DIR/* /sdcard/bugreports/* /sdcard/log/* /sdcard/tencent/MicroMsg/xlog/* 2>/dev/null
find /sdcard -maxdepth 4 -type f \( -name '*.tmp' -o -name 'thumbdata*' \) -not -path '*/Android/obb/*' -delete 2>/dev/null
rm -rf /data/local/tmp/* 2>/dev/null
true
"#;

const ANIMATION_KEYS: [&str; 3] = [
    "window_animation_scale",
    "transition_animation_scale",
    "animator_duration_scale",
];

/// Runs `f` and returns how many KiB of `/data` it freed.
fn measure_freed(sh: &impl Shell, f: impl FnOnce()) -> u64 {
    let before = device::free_kb(sh);
    f();
    device::free_kb(sh).saturating_sub(before)
}

/// Clears the internal cache of every app. Returns KiB freed.
pub fn clear_app_cache(sh: &impl Shell) -> u64 {
    // Asking for an impossible amount of free space makes Android trim every cache.
    measure_freed(sh, || {
        sh.run("pm trim-caches 999999999999999");
    })
}

/// Deletes thumbnails, external app caches and logs. Returns KiB freed.
pub fn clean_junk(sh: &impl Shell) -> u64 {
    measure_freed(sh, || {
        sh.run(JUNK_SCRIPT);
    })
}

/// Stops background processes.
pub fn kill_background(sh: &impl Shell) {
    sh.run("am kill-all");
}

/// Compiles apps with ART so they start faster. Can take several minutes.
pub fn optimize_apps(sh: &impl Shell) -> Result<()> {
    let out = sh.run("cmd package bg-dexopt-job").to_lowercase();
    if out.contains("failure") || out.contains("error") {
        let out = sh.run("cmd package compile -m speed-profile -a");
        if out.to_lowercase().contains("failure") {
            return Err(Error::CommandFailed(out.trim().to_string()));
        }
    }
    Ok(())
}

/// Current window animation scale.
pub fn animation_scale(sh: &impl Shell) -> String {
    sh.run("settings get global window_animation_scale")
        .trim()
        .to_string()
}

/// Sets all animation scales (`0`, `0.5`, `1`, …).
pub fn set_animation_scale(sh: &impl Shell, scale: &str) -> Result<()> {
    if scale.parse::<f32>().map_or(true, |v| !(0.0..=10.0).contains(&v)) {
        return Err(Error::CommandFailed(format!("escala inválida: {scale}")));
    }
    for key in ANIMATION_KEYS {
        let out = sh.run(&format!("settings put global {key} {scale}"));
        if out.contains("SecurityException") {
            return Err(Error::PermissionDenied(
                "activa \"Depuración USB (ajustes de seguridad)\" en Opciones de desarrollador".into(),
            ));
        }
    }
    Ok(())
}

/// Removes a package for user 0, keeping its data so it can be restored.
pub fn uninstall_for_user(sh: &impl Shell, package: &str) -> Result<()> {
    check_package_name(package)?;
    let out = sh.run(&format!("pm uninstall -k --user 0 {package}"));
    if out.contains("Success") {
        Ok(())
    } else if out.contains("SecurityException") || out.contains("DELETE_FAILED_USER_RESTRICTED") {
        Err(Error::PermissionDenied(out.trim().to_string()))
    } else {
        Err(Error::CommandFailed(out.trim().to_string()))
    }
}

/// Reinstalls a package previously removed with [`uninstall_for_user`].
pub fn restore(sh: &impl Shell, package: &str) -> Result<()> {
    check_package_name(package)?;
    let out = sh.run(&format!("cmd package install-existing {package}"));
    if out.contains("installed") || out.contains("Success") {
        Ok(())
    } else {
        Err(Error::CommandFailed(out.trim().to_string()))
    }
}

/// A file in shared storage and its size in KiB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LargeFile {
    pub size_kb: u64,
    pub path: String,
}

/// Files larger than `min_mb` in shared storage, biggest first. Read-only.
pub fn large_files(sh: &impl Shell, min_mb: u64) -> Vec<LargeFile> {
    let cmd = format!(
        "find /sdcard/ -type f -size +{}k -not -path '*/Android/obb/*' -exec du -k {{}} + 2>/dev/null",
        min_mb * 1024
    );
    let mut files: Vec<LargeFile> = sh
        .run(&cmd)
        .lines()
        .filter_map(|l| {
            let (size, path) = l.split_once(char::is_whitespace)?;
            Some(LargeFile {
                size_kb: size.parse().ok()?,
                path: path.trim().to_string(),
            })
        })
        .collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.size_kb));
    files
}

/// Guards against shell injection: package names are `[A-Za-z0-9_.]` only.
pub(crate) fn check_package_name(package: &str) -> Result<()> {
    let valid = !package.is_empty()
        && package
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(Error::CommandFailed(format!(
            "nombre de paquete inválido: {package}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn uninstall_success_and_failure() {
        let sh = MockShell::with(&[("pm uninstall -k --user 0 ok.app", "Success\n")]);
        assert!(uninstall_for_user(&sh, "ok.app").is_ok());
        assert!(matches!(
            uninstall_for_user(&sh, "missing.app"),
            Err(Error::CommandFailed(_))
        ));
    }

    #[test]
    fn rejects_injection_in_package_names() {
        let sh = MockShell::default();
        assert!(uninstall_for_user(&sh, "a.b; rm -rf /sdcard").is_err());
        assert!(restore(&sh, "$(reboot)").is_err());
        assert!(sh.log.borrow().is_empty(), "nothing must reach the shell");
    }

    #[test]
    fn animation_scale_permission_and_validation() {
        let denied = MockShell::with(&[("settings put", "java.lang.SecurityException: denied")]);
        assert!(matches!(
            set_animation_scale(&denied, "0.5"),
            Err(Error::PermissionDenied(_))
        ));

        let sh = MockShell::default();
        assert!(set_animation_scale(&sh, "abc").is_err());
        assert!(set_animation_scale(&sh, "0.5").is_ok());
        assert_eq!(sh.log.borrow().len(), 3);
    }

    #[test]
    fn parses_and_sorts_large_files() {
        let sh = MockShell::with(&[(
            "find /sdcard/",
            "200000\t/sdcard/a.mp4\n1500000\t/sdcard/b c.zip\n",
        )]);
        let files = large_files(&sh, 100);
        assert_eq!(
            files[0],
            LargeFile {
                size_kb: 1500000,
                path: "/sdcard/b c.zip".into()
            }
        );
        assert_eq!(files.len(), 2);
    }
}
