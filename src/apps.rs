//! User-installed apps: last use, standby bucket, background restriction and freezing.
//!
//! - *Restricting* sets the `RUN_ANY_IN_BACKGROUND` app-op to `ignore` (the same as
//!   Android's "Restricted" battery setting) and moves the app to the `restricted`
//!   standby bucket. The app still works when opened, but cannot run in the background.
//! - *Freezing* disables the app for user 0 (`pm disable-user`): it disappears from
//!   the launcher, uses no RAM or battery, and keeps its data. Unfreezing restores it.
//!
//! Both are fully reversible. Only user-installed apps are listed, and a few
//! essential packages (launcher, keyboard, SMS/phone apps, Shizuku…) are protected.

use std::collections::{HashMap, HashSet};

use crate::actions::check_package_name;
use crate::battery;
use crate::shell::Shell;
use crate::{Error, Result};

/// Packages that must never be restricted or frozen.
const ALWAYS_PROTECTED: &[&str] = &[
    // droidsweep itself and the service it depends on
    "io.github.andresfelipe077.droidsweep",
    "moe.shizuku.privileged.api",
    // Alarms must always ring
    "com.android.deskclock",
    "com.google.android.deskclock",
    "com.sec.android.app.clockpackage",
    "com.coloros.alarmclock",
    // Google platform components updated through the Play Store
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.android.vending",
    "com.google.android.webview",
    "com.android.webview",
    "com.google.android.verifier",
    "com.google.android.safetycore",
    "com.google.android.contactkeys",
];

/// Prefixes of packages that must never be restricted or frozen (e.g. versioned WebView libraries).
const PROTECTED_PREFIXES: &[&str] = &["com.google.android.trichromelibrary"];

/// Android's app standby buckets, from most to least active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Exempted,
    Active,
    WorkingSet,
    Frequent,
    Rare,
    Restricted,
    Never,
    Unknown,
}

impl Bucket {
    pub fn from_code(code: u32) -> Self {
        match code {
            5 => Bucket::Exempted,
            10 => Bucket::Active,
            20 => Bucket::WorkingSet,
            30 => Bucket::Frequent,
            40 => Bucket::Rare,
            45 => Bucket::Restricted,
            50 => Bucket::Never,
            _ => Bucket::Unknown,
        }
    }

    /// Spanish label for the UI.
    pub fn label(self) -> &'static str {
        match self {
            Bucket::Exempted => "exenta",
            Bucket::Active => "activa",
            Bucket::WorkingSet => "uso frecuente",
            Bucket::Frequent => "uso regular",
            Bucket::Rare => "uso raro",
            Bucket::Restricted => "restringida",
            Bucket::Never => "nunca usada",
            Bucket::Unknown => "desconocido",
        }
    }

    /// Machine-readable name (used by the agent's JSON).
    pub fn name(self) -> &'static str {
        match self {
            Bucket::Exempted => "exempted",
            Bucket::Active => "active",
            Bucket::WorkingSet => "working_set",
            Bucket::Frequent => "frequent",
            Bucket::Rare => "rare",
            Bucket::Restricted => "restricted",
            Bucket::Never => "never",
            Bucket::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppEntry {
    pub package: String,
    /// Days since the app was last in the foreground; `None` if never recorded.
    pub days_since_use: Option<u32>,
    pub bucket: Bucket,
    /// Background activity restricted by droidsweep or by the user.
    pub restricted: bool,
    pub frozen: bool,
    /// Essential app: droidsweep refuses to restrict or freeze it.
    pub protected: bool,
    pub total_mah: f64,
    pub background_mah: f64,
}

/// All user-installed apps with their usage, state and consumption since the last charge.
///
/// Sorted by background consumption, then by days without use (most wasteful first).
pub fn list(sh: &impl Shell) -> Vec<AppEntry> {
    let installed = package_names(&sh.run("pm list packages -3 --user 0"));
    let frozen: HashSet<String> = package_names(&sh.run("pm list packages -3 -d --user 0"))
        .into_iter()
        .collect();
    let restricted: HashSet<String> =
        package_names(&sh.run("cmd appops query-op --user 0 RUN_ANY_IN_BACKGROUND ignore"))
            .into_iter()
            .collect();
    let buckets = parse_buckets(&sh.run("am get-standby-bucket"));
    let today = parse_date(sh.run("date +%Y-%m-%d").trim());
    let last_used = parse_last_used(&sh.run("dumpsys usagestats"));
    let protected = protected_packages(sh);
    let power: HashMap<String, (f64, f64)> = battery::app_power(sh)
        .into_iter()
        .map(|a| (a.package, (a.total_mah, a.background_mah)))
        .collect();

    let mut apps: Vec<AppEntry> = installed
        .into_iter()
        .map(|package| {
            let days_since_use = match (today, last_used.get(&package)) {
                (Some(today), Some(&day)) => Some(today.saturating_sub(day) as u32),
                _ => None,
            };
            let (total_mah, background_mah) = power.get(&package).copied().unwrap_or((0.0, 0.0));
            AppEntry {
                days_since_use,
                bucket: buckets
                    .get(&package)
                    .map_or(Bucket::Unknown, |&c| Bucket::from_code(c)),
                restricted: restricted.contains(&package),
                frozen: frozen.contains(&package),
                protected: protected.contains(&package) || is_protected_prefix(&package),
                total_mah,
                background_mah,
                package,
            }
        })
        .collect();
    apps.sort_by(|a, b| {
        b.background_mah
            .total_cmp(&a.background_mah)
            .then(
                b.days_since_use
                    .unwrap_or(u32::MAX)
                    .cmp(&a.days_since_use.unwrap_or(u32::MAX)),
            )
            .then(a.package.cmp(&b.package))
    });
    apps
}

/// Packages currently restricted in the background and frozen (user-installed apps only).
///
/// A cheap check, used to detect changes the system reverted.
pub fn applied_state(sh: &impl Shell) -> (Vec<String>, Vec<String>) {
    let restricted = package_names(&sh.run("cmd appops query-op --user 0 RUN_ANY_IN_BACKGROUND ignore"));
    let frozen = package_names(&sh.run("pm list packages -3 -d --user 0"));
    (restricted, frozen)
}

/// Restricts (`true`) or allows (`false`) background activity for an app.
pub fn set_background_restricted(sh: &impl Shell, package: &str, restricted: bool) -> Result<()> {
    guard(sh, package)?;
    let (mode, bucket) = if restricted {
        ("ignore", "restricted")
    } else {
        ("allow", "active")
    };
    let out = sh.run(&format!(
        "cmd appops set --user 0 {package} RUN_ANY_IN_BACKGROUND {mode} && am set-standby-bucket {package} {bucket}"
    ));
    check_output(&out)
}

/// Freezes (`true`) or unfreezes (`false`) an app for user 0.
pub fn set_frozen(sh: &impl Shell, package: &str, frozen: bool) -> Result<()> {
    guard(sh, package)?;
    let cmd = if frozen {
        "pm disable-user --user 0"
    } else {
        "pm enable --user 0"
    };
    let out = sh.run(&format!("{cmd} {package}"));
    let expected = if frozen { "disabled-user" } else { "enabled" };
    if out.contains(expected) {
        Ok(())
    } else {
        check_output(&out).and(Err(Error::CommandFailed(out.trim().to_string())))
    }
}

pub(crate) fn guard(sh: &impl Shell, package: &str) -> Result<()> {
    check_package_name(package)?;
    if protected_packages(sh).contains(package) || is_protected_prefix(package) {
        return Err(Error::CommandFailed(format!(
            "{package} es una app esencial y está protegida"
        )));
    }
    Ok(())
}

pub(crate) fn is_protected_prefix(package: &str) -> bool {
    PROTECTED_PREFIXES.iter().any(|p| package.starts_with(p))
}

fn check_output(out: &str) -> Result<()> {
    if out.contains("SecurityException") {
        Err(Error::PermissionDenied(out.trim().to_string()))
    } else if out.contains("Exception") || out.contains("Error") || out.contains("Unknown package") {
        Err(Error::CommandFailed(out.trim().to_string()))
    } else {
        Ok(())
    }
}

/// Launcher, keyboard, SMS/phone/assistant role holders and [`ALWAYS_PROTECTED`].
pub fn protected_packages(sh: &impl Shell) -> HashSet<String> {
    let out = sh.run(
        "cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME; \
         settings get secure default_input_method; \
         for r in HOME SMS DIALER ASSISTANT; do cmd role get-role-holders android.app.role.$r; done",
    );
    parse_protected(&out)
}

fn parse_protected(out: &str) -> HashSet<String> {
    let mut set: HashSet<String> = ALWAYS_PROTECTED.iter().map(|s| s.to_string()).collect();
    for token in out.split(|c: char| c.is_whitespace() || c == ';') {
        // "com.pkg/.Activity" (activity or IME) or a bare role holder package.
        let pkg = token.split('/').next().unwrap_or("");
        if pkg.contains('.') && check_package_name(pkg).is_ok() && !pkg.starts_with('.') {
            set.insert(pkg.to_string());
        }
    }
    set
}

fn package_names(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("package:").unwrap_or(l);
            let name = l.split_whitespace().next()?;
            check_package_name(name).is_ok().then(|| name.to_string())
        })
        .collect()
}

/// Parses `am get-standby-bucket`: `com.pkg: 10` per line.
pub fn parse_buckets(out: &str) -> HashMap<String, u32> {
    out.lines()
        .filter_map(|l| {
            let (pkg, code) = l.trim().rsplit_once(':')?;
            Some((pkg.trim().to_string(), code.trim().parse().ok()?))
        })
        .collect()
}

/// Days since the Unix epoch for a `YYYY-MM-DD` date (proleptic Gregorian calendar).
pub fn parse_date(s: &str) -> Option<i64> {
    let mut parts = s.get(..10)?.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Last foreground day of each package for user 0, from `dumpsys usagestats`.
pub fn parse_last_used(dump: &str) -> HashMap<String, i64> {
    // The dump has one block per user ("user=0", "user=10", …); keep user 0 only.
    let user0 = dump
        .split("\nuser=")
        .find(|block| block.starts_with("0 ") || block.starts_with("0\n") || block.starts_with("user=0"))
        .unwrap_or(dump);
    let epoch_1971 = parse_date("1971-01-01").unwrap_or(0);
    let mut last: HashMap<String, i64> = HashMap::new();
    for line in user0.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("package=") else {
            continue;
        };
        let Some(pkg) = rest.split_whitespace().next() else {
            continue;
        };
        let latest = ["lastTimeUsed=\"", "lastTimeVisible=\""]
            .iter()
            .filter_map(|key| line.split_once(key).and_then(|(_, v)| parse_date(v)))
            .filter(|&day| day > epoch_1971)
            .max();
        if let Some(day) = latest {
            let entry = last.entry(pkg.to_string()).or_insert(day);
            *entry = (*entry).max(day);
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn computes_days_between_dates() {
        let a = parse_date("2026-12-21").unwrap();
        let b = parse_date("2026-11-21").unwrap();
        assert_eq!(a - b, 30);
        assert_eq!(parse_date("1970-01-01"), Some(0));
        assert_eq!(
            parse_date("2024-03-01").unwrap() - parse_date("2024-02-28").unwrap(),
            2
        );
        assert_eq!(parse_date("garbage"), None);
    }

    #[test]
    fn parses_last_use_for_user_zero_only() {
        let dump = "user=0 \n  In-memory yearly stats\n\
            package=com.a totalTimeUsed=\"01:00\" lastTimeUsed=\"2026-12-01 10:00:00\" lastTimeVisible=\"2026-12-05 09:00:00\"\n\
            package=com.b totalTimeUsed=\"00:00\" lastTimeUsed=\"1969-12-31 19:00:00\" lastTimeVisible=\"1969-12-31 19:00:00\"\n\
            package=com.a lastTimeUsed=\"2026-11-01 10:00:00\"\n\
            \nuser=10 \n  package=com.a lastTimeUsed=\"2026-12-20 10:00:00\"\n";
        let last = parse_last_used(dump);
        assert_eq!(last.get("com.a"), parse_date("2026-12-05").as_ref());
        assert!(!last.contains_key("com.b"), "1969 means never used");
    }

    #[test]
    fn parses_buckets_and_protected() {
        let b = parse_buckets("com.miui.x: 5\ncom.facebook.lite: 40\nbad line\n");
        assert_eq!(Bucket::from_code(b["com.facebook.lite"]), Bucket::Rare);
        let p = parse_protected(
            "priority=0 preferredOrder=0\ncom.miui.home/.launcher.Launcher\n\
             com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME\ncom.google.android.apps.messaging\n",
        );
        assert!(p.contains("com.miui.home"));
        assert!(p.contains("com.google.android.inputmethod.latin"));
        assert!(p.contains("com.google.android.apps.messaging"));
        assert!(p.contains("moe.shizuku.privileged.api"));
        assert!(!p.contains("priority=0"));
    }

    #[test]
    fn refuses_protected_and_invalid_packages() {
        let sh = MockShell::with(&[("cmd package resolve-activity", "com.miui.home/.Launcher\n")]);
        assert!(set_frozen(&sh, "com.miui.home", true).is_err());
        assert!(set_background_restricted(&sh, "moe.shizuku.privileged.api", true).is_err());
        assert!(set_frozen(&sh, "a.b; reboot", true).is_err());
        assert!(
            set_background_restricted(&sh, "com.android.deskclock", true).is_err(),
            "alarms must ring"
        );
        assert!(set_frozen(&sh, "com.google.android.trichromelibrary_768011933", true).is_err());
        assert!(sh.log.borrow().iter().all(|c| !c.starts_with("pm disable-user")));
    }

    #[test]
    fn freezes_and_restricts() {
        let sh = MockShell::with(&[
            (
                "pm disable-user --user 0 com.x",
                "Package com.x new state: disabled-user\n",
            ),
            ("pm enable --user 0 com.x", "Package com.x new state: enabled\n"),
            ("cmd appops set", ""),
        ]);
        assert!(set_frozen(&sh, "com.x", true).is_ok());
        assert!(set_frozen(&sh, "com.x", false).is_ok());
        assert!(set_background_restricted(&sh, "com.x", true).is_ok());
        assert!(sh
            .log
            .borrow()
            .iter()
            .any(|c| c.contains("RUN_ANY_IN_BACKGROUND ignore")));
    }

    #[test]
    fn lists_apps_sorted_by_waste() {
        let sh = MockShell::with(&[
            ("pm list packages -3 -d --user 0", "package:com.frozen\n"),
            (
                "pm list packages -3 --user 0",
                "package:com.a\npackage:com.b\npackage:com.frozen\n",
            ),
            (
                "pm list packages -U --user 0",
                "package:com.a uid:10001\npackage:com.b uid:10002\n",
            ),
            ("cmd appops query-op", "com.b\n"),
            ("am get-standby-bucket", "com.a: 10\ncom.b: 40\n"),
            ("date", "2026-12-21\n"),
            (
                "dumpsys usagestats",
                "user=0 \npackage=com.a lastTimeUsed=\"2026-12-20 10:00:00\"\n",
            ),
            (
                "dumpsys batterystats",
                "Estimated power use (mAh):\n  UID u0a1: 50 fg: 45 bg: 5\n  UID u0a2: 30 bg: 30\n",
            ),
        ]);
        let apps = list(&sh);
        assert_eq!(
            apps.iter().map(|a| a.package.as_str()).collect::<Vec<_>>(),
            ["com.b", "com.a", "com.frozen"]
        );
        assert!(apps[0].restricted);
        assert_eq!(apps[1].days_since_use, Some(1));
        assert_eq!(apps[1].bucket, Bucket::Active);
        assert!(apps[2].frozen);
    }
}
