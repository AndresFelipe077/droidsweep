//! Mobile data usage per app, and blocking background mobile data.
//!
//! Usage comes from `dumpsys netstats --full --uid` (about 3 months of history).
//! Blocking uses Android's "background data" restriction (`cmd netpolicy`): the app
//! keeps full access on Wi-Fi and while you use it, but cannot use mobile data in
//! the background — saving data and battery.

use std::collections::{HashMap, HashSet};

use crate::apps;
use crate::battery::parse_package_uids;
use crate::shell::Shell;
use crate::{Error, Result};

/// System components whose network access must never be cut: connectivity checks,
/// captive portals, Find my device, power management and Google Play services.
const NETWORK_PROTECTED_PREFIXES: &[&str] = &[
    "com.google.android.networkstack",
    "com.android.networkstack",
    "com.google.android.captiveportallogin",
    "com.android.captiveportallogin",
    "com.google.android.gms",
    "com.xiaomi.finddevice",
    "com.miui.powerkeeper",
    "com.android.phone",
    "com.android.providers.",
];

fn is_network_protected(package: &str) -> bool {
    NETWORK_PROTECTED_PREFIXES.iter().any(|p| package.starts_with(p))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppData {
    pub package: String,
    /// Mobile data (received + sent) in the period, in bytes.
    pub mobile_bytes: u64,
    /// Part of [`Self::mobile_bytes`] used in the background.
    pub mobile_background_bytes: u64,
    /// Wi-Fi data in the period, in bytes.
    pub wifi_bytes: u64,
    /// Background mobile data blocked.
    pub background_blocked: bool,
    /// Essential app: droidsweep refuses to block it.
    pub protected: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Totals {
    mobile: u64,
    mobile_background: u64,
    wifi: u64,
}

/// Data used by each app (user 0) in the last `days` days, most mobile data first.
pub fn usage(sh: &impl Shell, days: u32) -> Vec<AppData> {
    let uids = parse_package_uids(&sh.run("pm list packages -U --user 0"));
    let now: u64 = sh.run("date +%s").trim().parse().unwrap_or(0);
    let since = now.saturating_sub(u64::from(days) * 86_400);
    let totals = parse_netstats(&sh.run("dumpsys netstats --full --uid"), since);
    let blocked = parse_blocked(&sh.run("cmd netpolicy list restrict-background-blacklist"));
    let protected = apps::protected_packages(sh);

    let mut list: Vec<AppData> = totals
        .into_iter()
        .filter_map(|(uid, t)| {
            let package = uids.get(&uid)?.first()?.clone();
            Some(AppData {
                mobile_bytes: t.mobile,
                mobile_background_bytes: t.mobile_background,
                wifi_bytes: t.wifi,
                background_blocked: blocked.contains(&uid),
                protected: protected.contains(&package)
                    || apps::is_protected_prefix(&package)
                    || is_network_protected(&package),
                package,
            })
        })
        .filter(|a| a.mobile_bytes + a.wifi_bytes > 0)
        .collect();
    list.sort_by(|a, b| {
        b.mobile_bytes
            .cmp(&a.mobile_bytes)
            .then(b.wifi_bytes.cmp(&a.wifi_bytes))
            .then(a.package.cmp(&b.package))
    });
    list
}

/// Blocks (`true`) or allows (`false`) background mobile data for an app.
pub fn set_background_data_blocked(sh: &impl Shell, package: &str, blocked: bool) -> Result<()> {
    if is_network_protected(package) {
        return Err(Error::CommandFailed(format!(
            "{package} es un componente del sistema: bloquearle los datos puede romper la conexión"
        )));
    }
    apps::guard(sh, package)?;
    let uids = parse_package_uids(&sh.run("pm list packages -U --user 0"));
    let uid = uids
        .iter()
        .find(|(_, pkgs)| pkgs.iter().any(|p| p == package))
        .map(|(uid, _)| *uid)
        .ok_or_else(|| Error::CommandFailed(format!("no encontré la app {package}")))?;
    let action = if blocked { "add" } else { "remove" };
    let out = sh.run(&format!(
        "cmd netpolicy {action} restrict-background-blacklist {uid}"
    ));
    if out.contains("Exception") || out.contains("Error") {
        return Err(Error::CommandFailed(out.trim().to_string()));
    }
    let now_blocked =
        parse_blocked(&sh.run("cmd netpolicy list restrict-background-blacklist")).contains(&uid);
    if now_blocked == blocked {
        Ok(())
    } else {
        Err(Error::CommandFailed("el teléfono no aplicó el cambio".into()))
    }
}

/// `Restrict background blacklisted UIDs: 10331 10305` (or `none`).
fn parse_blocked(out: &str) -> HashSet<u32> {
    out.split_once(':')
        .map(|(_, rest)| rest.split_whitespace().filter_map(|t| t.parse().ok()).collect())
        .unwrap_or_default()
}

/// Sums untagged (`tag=0x0`) buckets that start at or after `since` (Unix seconds), per uid.
fn parse_netstats(dump: &str, since: u64) -> HashMap<u32, Totals> {
    let section = dump.split_once("UID stats:").map(|(_, s)| s).unwrap_or("");
    let mut totals: HashMap<u32, Totals> = HashMap::new();
    // Current ident: (uid, is_mobile, is_background), or None if it must be skipped.
    let mut current: Option<(u32, bool, bool)> = None;
    for line in section.lines() {
        let line = line.trim();
        if line.starts_with("ident=") {
            current = parse_ident(line);
        } else if let (Some((uid, mobile, background)), true) = (current, line.starts_with("st=")) {
            let field = |name: &str| -> u64 {
                line.split_whitespace()
                    .find_map(|t| t.strip_prefix(name))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0)
            };
            if field("st=") < since {
                continue;
            }
            let bytes = field("rb=") + field("tb=");
            let t = totals.entry(uid).or_default();
            if mobile {
                t.mobile += bytes;
                if background {
                    t.mobile_background += bytes;
                }
            } else {
                t.wifi += bytes;
            }
        }
    }
    totals
}

/// `ident=[{type=0, …}] uid=10331 set=FOREGROUND tag=0x0` → (uid, mobile?, background?).
fn parse_ident(line: &str) -> Option<(u32, bool, bool)> {
    let value = |name: &str| line.split_whitespace().find_map(|t| t.strip_prefix(name));
    if value("tag=")? != "0x0" {
        return None; // tagged traffic is already included in the untagged totals
    }
    let uid = value("uid=")?.parse().ok()?;
    let network_type = line.split_once("type=")?.1.split([',', '}']).next()?.trim();
    let mobile = match network_type {
        "0" => true,  // TYPE_MOBILE
        "1" => false, // TYPE_WIFI
        _ => return None,
    };
    let background = value("set=")? != "FOREGROUND";
    Some((uid, mobile, background))
}

/// Formats bytes as `KB`, `MB` or `GB`.
pub fn human_bytes(bytes: u64) -> String {
    crate::format::human_kb(bytes / 1024)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    const DUMP: &str = "Dev stats:\n  ident=[{type=0}] uid=-1 set=ALL tag=0x0\n      st=100 rb=999 tb=999\n\
UID stats:\n  Complete history:\n\
  ident=[{type=0, ratType=3, metered=true}] uid=10331 set=FOREGROUND tag=0x0\n    NetworkStatsHistory: bucketDuration=7200\n\
      st=1000 rb=100 rp=1 tb=50 tp=1 op=0\n      st=50 rb=7777 rp=1 tb=0 tp=0 op=0\n\
  ident=[{type=0, ratType=3, metered=true}] uid=10331 set=DEFAULT tag=0x0\n      st=2000 rb=30 rp=1 tb=20 tp=1 op=0\n\
  ident=[{type=0, ratType=3, metered=true}] uid=10331 set=DEFAULT tag=0x5\n      st=2000 rb=30 rp=1 tb=20 tp=1 op=0\n\
  ident=[{type=1, metered=false}] uid=10331 set=DEFAULT tag=0x0\n      st=2000 rb=4000 rp=1 tb=1000 tp=1 op=0\n\
  ident=[{type=0, ratType=3}] uid=10305 set=DEFAULT tag=0x0\n      st=3000 rb=10 rp=1 tb=0 tp=0 op=0\n";

    #[test]
    fn sums_untagged_recent_buckets() {
        let t = parse_netstats(DUMP, 100);
        assert_eq!(
            t[&10331],
            Totals {
                mobile: 200,
                mobile_background: 50,
                wifi: 5000
            }
        );
        assert_eq!(t[&10305].mobile_background, 10);
    }

    #[test]
    fn parses_blocked_uids() {
        assert!(parse_blocked("Restrict background blacklisted UIDs: none").is_empty());
        assert_eq!(
            parse_blocked("Restrict background blacklisted UIDs: 10331 10305").len(),
            2
        );
    }

    #[test]
    fn lists_apps_by_mobile_data() {
        let sh = MockShell::with(&[
            (
                "pm list packages -U --user 0",
                "package:com.a uid:10331\npackage:com.b uid:10305\n",
            ),
            ("date +%s", "1100\n"),
            ("dumpsys netstats", DUMP),
            (
                "cmd netpolicy list",
                "Restrict background blacklisted UIDs: 10305\n",
            ),
        ]);
        let list = usage(&sh, 0);
        assert_eq!(
            list.iter().map(|a| a.package.as_str()).collect::<Vec<_>>(),
            ["com.a", "com.b"]
        );
        assert!(list[1].background_blocked);
        assert_eq!(list[0].wifi_bytes, 5000);
    }

    #[test]
    fn blocking_checks_protection_and_result() {
        let sh = MockShell::with(&[
            ("cmd package resolve-activity", "com.miui.home/.Launcher\n"),
            ("pm list packages -U --user 0", "package:com.a uid:10331\n"),
            (
                "cmd netpolicy list",
                "Restrict background blacklisted UIDs: 10331\n",
            ),
        ]);
        assert!(set_background_data_blocked(&sh, "com.miui.home", true).is_err());
        assert!(set_background_data_blocked(&sh, "com.google.android.networkstack", true).is_err());
        assert!(set_background_data_blocked(&sh, "com.a", true).is_ok());
        assert!(
            set_background_data_blocked(&sh, "com.a", false).is_err(),
            "still blocked → error"
        );
        assert!(sh
            .log
            .borrow()
            .iter()
            .any(|c| c == "cmd netpolicy add restrict-background-blacklist 10331"));
    }
}
