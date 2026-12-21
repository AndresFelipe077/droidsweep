//! Privacy review: which apps used the camera, microphone or location, and when.
//!
//! Data comes from `dumpsys appops`, which records the last access of each sensitive
//! operation and whether the app was in the foreground or background at the time.
//! Revoking uses the regular runtime permissions (`pm revoke`), so the user can grant
//! them again from the app's settings.

use crate::apps;
use crate::shell::Shell;
use crate::{Error, Result};

/// A sensitive capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sensor {
    Camera,
    Microphone,
    Location,
}

impl Sensor {
    pub const ALL: [Sensor; 3] = [Sensor::Camera, Sensor::Microphone, Sensor::Location];

    /// App-ops recorded for this capability.
    fn ops(self) -> &'static [&'static str] {
        match self {
            Sensor::Camera => &["CAMERA"],
            Sensor::Microphone => &["RECORD_AUDIO"],
            Sensor::Location => &["FINE_LOCATION", "COARSE_LOCATION"],
        }
    }

    /// Runtime permissions to revoke.
    fn permissions(self) -> &'static [&'static str] {
        match self {
            Sensor::Camera => &["android.permission.CAMERA"],
            Sensor::Microphone => &["android.permission.RECORD_AUDIO"],
            Sensor::Location => &[
                "android.permission.ACCESS_FINE_LOCATION",
                "android.permission.ACCESS_COARSE_LOCATION",
                "android.permission.ACCESS_BACKGROUND_LOCATION",
            ],
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Sensor::Camera => "camera",
            Sensor::Microphone => "microphone",
            Sensor::Location => "location",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Sensor::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Spanish name.
    pub fn label(self) -> &'static str {
        match self {
            Sensor::Camera => "cámara",
            Sensor::Microphone => "micrófono",
            Sensor::Location => "ubicación",
        }
    }
}

/// The last time an app used a sensor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    pub package: String,
    pub sensor: Sensor,
    /// Minutes since the last access.
    pub minutes_ago: u64,
    /// The last access happened while the app was in the background.
    pub background: bool,
    /// The app may still use it (permission granted).
    pub allowed: bool,
    pub protected: bool,
}

/// Sensor accesses of user-0 apps within the last `days`, most recent first.
pub fn recent_access(sh: &impl Shell, days: u32) -> Vec<Access> {
    let protected = apps::protected_packages(sh);
    let mut list: Vec<Access> = parse_appops(&sh.run("dumpsys appops"))
        .into_iter()
        .filter(|a| a.minutes_ago <= u64::from(days) * 24 * 60)
        .map(|mut a| {
            a.protected = protected.contains(&a.package) || apps::is_protected_prefix(&a.package);
            a
        })
        .collect();
    list.sort_by_key(|a| (a.minutes_ago, a.package.clone()));
    list
}

/// Revokes a sensor's runtime permissions from an app. The user can grant them again.
pub fn revoke(sh: &impl Shell, package: &str, sensor: Sensor) -> Result<()> {
    apps::guard(sh, package)?;
    let mut revoked = false;
    let mut last_error = String::new();
    for perm in sensor.permissions() {
        let out = sh.run(&format!("pm revoke --user 0 {package} {perm} 2>&1"));
        if out.trim().is_empty() {
            revoked = true;
        } else if !out.contains("has not requested permission") && !out.contains("not a changeable") {
            last_error = out.trim().to_string();
        }
    }
    if revoked {
        Ok(())
    } else if last_error.is_empty() {
        Err(Error::CommandFailed(format!(
            "{package} no tiene permiso de {}",
            sensor.label()
        )))
    } else {
        Err(Error::CommandFailed(last_error))
    }
}

/// Parses `dumpsys appops`: `Uid u0aNN:` → `Package p:` → `OP (mode):` → `Access: [state] date (-1d2h3m4s5ms)`.
fn parse_appops(dump: &str) -> Vec<Access> {
    let mut result: Vec<Access> = Vec::new();
    let mut user0 = false;
    let mut package: Option<String> = None;
    let mut current: Option<(Sensor, bool)> = None; // (sensor, allowed)

    for line in dump.lines().map(str::trim) {
        if let Some(uid) = line.strip_prefix("Uid ") {
            // Only regular apps of the main user: `u0a123`.
            user0 = uid.starts_with("u0a");
            package = None;
            current = None;
        } else if let Some(name) = line.strip_prefix("Package ") {
            package = user0.then(|| name.trim_end_matches(':').to_string());
            current = None;
        } else if let Some(rest) = line.strip_prefix("Access: ") {
            let (Some(pkg), Some((sensor, allowed))) = (&package, current) else {
                continue;
            };
            let Some(minutes) = parse_ago(rest) else { continue };
            let background =
                rest.starts_with("[bg") || rest.starts_with("[cch") || rest.starts_with("[fgsvc");
            match result
                .iter_mut()
                .find(|a| &a.package == pkg && a.sensor == sensor)
            {
                Some(existing) => {
                    existing.allowed |= allowed;
                    if minutes < existing.minutes_ago {
                        existing.minutes_ago = minutes;
                        existing.background = background;
                    }
                }
                None => result.push(Access {
                    package: pkg.clone(),
                    sensor,
                    minutes_ago: minutes,
                    background,
                    allowed,
                    protected: false,
                }),
            }
        } else if package.is_some() && line.contains(" (") && line.ends_with(':') {
            // `CAMERA (allow):` — an op header; other ops reset the current sensor.
            let op = line.split_whitespace().next().unwrap_or("");
            current = Sensor::ALL
                .into_iter()
                .find(|s| s.ops().contains(&op))
                .map(|s| (s, line.contains("(allow") || line.contains("(foreground")));
        }
    }
    result
}

/// `(-10d22h30m32s423ms)` → minutes.
fn parse_ago(text: &str) -> Option<u64> {
    let inner = text.rsplit_once("(-")?.1.split(')').next()?;
    let mut total_ms: u64 = 0;
    let mut number = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            number.push(c);
            continue;
        }
        let value: u64 = number.parse().ok()?;
        number.clear();
        let unit_ms = match c {
            'd' => 86_400_000,
            'h' => 3_600_000,
            's' => 1_000,
            'm' if chars.peek() == Some(&'s') => {
                chars.next();
                1
            }
            'm' => 60_000,
            _ => return None,
        };
        total_ms += value * unit_ms;
    }
    Some(total_ms / 60_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    const DUMP: &str = "\
  Uid u0a78:
    state=cch
    Package com.instagram.android:
      COARSE_LOCATION (allow):
        null=[
          Access: [top-s] 2026-12-10 15:37:38.738 (-10d22h30m32s423ms)
        ]
      FINE_LOCATION (allow):
        null=[
          Access: [bg-s] 2026-12-18 09:38:40.746 (-3d4h29m30s415ms)
        ]
      CAMERA (ignore):
        null=[
          Access: [top-s] 2026-12-21 09:00:00.000 (-5m2s1ms)
        ]
      WIFI_SCAN (allow):
          Access: [top-s] 2026-12-18 09:38:13.329 (-1m)
  Uid u10a5:
    Package com.work.app:
      CAMERA (allow):
          Access: [top-s] 2026-12-21 09:00:00.000 (-1m)
";

    #[test]
    fn parses_durations() {
        assert_eq!(
            parse_ago("x (-10d22h30m32s423ms)"),
            Some(10 * 1440 + 22 * 60 + 30)
        );
        assert_eq!(parse_ago("(-5m2s1ms)"), Some(5));
        assert_eq!(parse_ago("(-45s)"), Some(0));
        assert_eq!(parse_ago("no date"), None);
    }

    #[test]
    fn keeps_the_latest_access_per_sensor_for_user_0() {
        let list = parse_appops(DUMP);
        assert_eq!(list.len(), 2, "{list:?}");
        let location = list.iter().find(|a| a.sensor == Sensor::Location).unwrap();
        assert_eq!(location.minutes_ago, 3 * 1440 + 4 * 60 + 29);
        assert!(location.background && location.allowed);
        let camera = list.iter().find(|a| a.sensor == Sensor::Camera).unwrap();
        assert!(!camera.allowed && !camera.background);
    }

    #[test]
    fn filters_by_age_and_sorts() {
        let sh = MockShell::with(&[("dumpsys appops", DUMP)]);
        let list = recent_access(&sh, 1);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].sensor, Sensor::Camera);
    }

    #[test]
    fn revoke_ignores_permissions_not_requested() {
        let sh = MockShell::with(&[
            (
                "pm revoke --user 0 com.a android.permission.ACCESS_BACKGROUND",
                "Exception: has not requested permission",
            ),
            ("pm revoke", ""),
        ]);
        assert!(revoke(&sh, "com.a", Sensor::Location).is_ok());
        assert!(sh.log.borrow().iter().any(|c| c.contains("ACCESS_FINE_LOCATION")));
    }
}
