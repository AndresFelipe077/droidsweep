//! Battery report: health from `dumpsys battery` and per-app consumption since
//! the last full charge from `dumpsys batterystats --charged`.

use std::collections::HashMap;

use crate::shell::Shell;

/// Energy used by one app since the last charge, in mAh.
#[derive(Debug, Clone, PartialEq)]
pub struct AppPower {
    pub package: String,
    pub total_mah: f64,
    pub foreground_mah: f64,
    /// Background + cached: what background restrictions can save.
    pub background_mah: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BatteryReport {
    pub level: Option<u8>,
    pub temperature_c: Option<f32>,
    pub health: String,
    pub voltage_mv: Option<u32>,
    pub charging: bool,
    /// Design capacity reported by batterystats.
    pub capacity_mah: Option<u32>,
    /// Energy drained since the last full charge.
    pub drain_mah: Option<u32>,
    /// Time on battery since the last full charge, e.g. `7h 12m`.
    pub time_on_battery: String,
    /// Apps (user 0) sorted by total consumption, highest first.
    pub apps: Vec<AppPower>,
}

impl BatteryReport {
    pub fn read(sh: &impl Shell) -> Self {
        let mut report = parse_battery_service(&sh.run("dumpsys battery"));
        let stats = sh.run("dumpsys batterystats --charged");
        let uids = parse_package_uids(&sh.run("pm list packages -U --user 0"));
        report.capacity_mah = parse_number_after(&stats, "Capacity:").map(|v| v as u32);
        report.drain_mah = parse_number_after(&stats, "Computed drain:").map(|v| v as u32);
        report.time_on_battery = parse_time_on_battery(&stats);
        report.apps = parse_app_power(&stats, &uids);
        report
    }
}

/// Human-readable health from the `health:` code of `dumpsys battery`.
fn health_name(code: u8) -> &'static str {
    match code {
        2 => "buena",
        3 => "sobrecalentada",
        4 => "agotada",
        5 => "sobretensión",
        6 => "falla",
        7 => "fría",
        _ => "desconocida",
    }
}

fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix(name))
        .map(str::trim)
}

pub fn parse_battery_service(text: &str) -> BatteryReport {
    let num = |name: &str| field(text, name).and_then(|v| v.parse::<i64>().ok());
    BatteryReport {
        level: num("level:").map(|v| v.clamp(0, 100) as u8),
        temperature_c: num("temperature:").map(|t| t as f32 / 10.0),
        health: health_name(num("health:").unwrap_or(1) as u8).to_string(),
        voltage_mv: num("voltage:").map(|v| v as u32),
        // status 2 = charging, 5 = full (plugged in)
        charging: matches!(num("status:"), Some(2 | 5)),
        ..BatteryReport::default()
    }
}

/// `package:com.x uid:10305` → uid → packages (several packages can share a uid).
pub fn parse_package_uids(text: &str) -> HashMap<u32, Vec<String>> {
    let mut map: HashMap<u32, Vec<String>> = HashMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("package:") else {
            continue;
        };
        let Some((pkg, uid)) = rest.split_once(" uid:") else {
            continue;
        };
        let uid = uid
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|u| u.parse().ok());
        if let Some(uid) = uid {
            map.entry(uid).or_default().push(pkg.trim().to_string());
        }
    }
    map
}

/// Parses a number such as `1022` or `8,74` that follows `label`.
fn parse_number_after(text: &str, label: &str) -> Option<f64> {
    let start = text.find(label)? + label.len();
    let token: String = text[start..]
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    token.trim_end_matches([',', '.']).replace(',', ".").parse().ok()
}

fn parse_time_on_battery(stats: &str) -> String {
    field(stats, "Time on battery:")
        .map(|v| {
            v.split('(')
                .next()
                .unwrap_or("")
                .split_whitespace()
                .filter(|t| !t.ends_with("ms"))
                .take(2)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default()
}

/// Parses `UID u0a331: 619 fg: 180 (…) bg: 8.74 (…) cached: 1.42 (…)` lines of user 0 apps.
pub fn parse_app_power(stats: &str, uids: &HashMap<u32, Vec<String>>) -> Vec<AppPower> {
    let section = stats
        .split_once("Estimated power use (mAh):")
        .map(|(_, s)| s)
        .unwrap_or("");
    let mut apps: Vec<AppPower> = section
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("UID u0a")?;
            let (app_id, values) = rest.split_once(':')?;
            let uid = 10_000 + app_id.parse::<u32>().ok()?;
            let packages = uids.get(&uid)?;
            let total = parse_number_after(values, "")?;
            let fg = parse_number_after(values, "fg:").unwrap_or(0.0);
            let bg = parse_number_after(values, "bg:").unwrap_or(0.0)
                + parse_number_after(values, "cached:").unwrap_or(0.0);
            Some(AppPower {
                package: packages.first()?.clone(),
                total_mah: total,
                foreground_mah: fg,
                background_mah: bg,
            })
        })
        .collect();
    apps.sort_by(|a, b| b.total_mah.total_cmp(&a.total_mah));
    apps
}

/// Per-app consumption since the last charge, without the battery health fields.
pub fn app_power(sh: &impl Shell) -> Vec<AppPower> {
    let uids = parse_package_uids(&sh.run("pm list packages -U --user 0"));
    parse_app_power(&sh.run("dumpsys batterystats --charged"), &uids)
}

/// How often an app woke the phone from sleep with alarms (since the last boot).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wakeups {
    pub package: String,
    pub wakeups: u64,
    pub alarms: u64,
}

/// Apps that wake the phone the most, from `dumpsys alarm` (user 0 apps only).
pub fn wakeups(sh: &impl Shell) -> Vec<Wakeups> {
    let mut list = parse_alarm_stats(&sh.run("dumpsys alarm"));
    list.retain(|w| w.wakeups > 0);
    list.sort_by(|a, b| b.wakeups.cmp(&a.wakeups).then(a.package.cmp(&b.package)));
    list
}

/// `Alarm Stats:` section: `  u0a78:com.app +4m running, 159 wakeups:` then
/// `    +4m 159 wakes 159 alarms, last …` per alarm.
fn parse_alarm_stats(dump: &str) -> Vec<Wakeups> {
    let Some((_, section)) = dump.split_once("Alarm Stats:") else {
        return Vec::new();
    };
    let mut result: Vec<Wakeups> = Vec::new();
    // Whether the current owner is a user-0 app (system uids and other users are skipped).
    let mut counting = false;
    for line in section.lines().map(str::trim) {
        if line.ends_with("wakeups:") && !line.starts_with('+') {
            let (owner, rest) = line.split_once(' ').unwrap_or((line, ""));
            let Some((uid, package)) = owner.split_once(':') else {
                counting = false;
                continue;
            };
            counting = uid.starts_with("u0a");
            if !counting {
                continue;
            }
            let wakeups = rest
                .rsplit_once(", ")
                .and_then(|(_, w)| w.trim_end_matches(" wakeups:").parse().ok())
                .unwrap_or(0);
            match result.iter_mut().find(|w| w.package == package) {
                Some(w) => w.wakeups += wakeups,
                None => result.push(Wakeups {
                    package: package.to_string(),
                    wakeups,
                    alarms: 0,
                }),
            }
        } else if line.starts_with('+') && line.contains(" wakes ") {
            if !counting {
                continue;
            }
            let alarms: u64 = line
                .split(" alarms")
                .next()
                .and_then(|s| s.rsplit(' ').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            if let Some(last) = result.last_mut() {
                last.alarms += alarms;
            }
        } else if line.ends_with(':') && !line.starts_with('*') {
            break; // next section, e.g. "Alarm manager stats:"
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATTERY: &str = "Current Battery Service state:\n  AC powered: false\n  status: 2\n  health: 2\n  \
                           level: 82\n  voltage: 4196\n  temperature: 300\n";

    const STATS: &str =
        "Statistics since last charge:\n  Time on battery: 7h 12m 37s 653ms (84,3%) realtime\n\
  Estimated power use (mAh):\n    Capacity: 5160, Computed drain: 1022, actual drain: 1022\n    Global\n\
  UID u0a331: 619 fg: 180 (4h 19m) bg: 8.74 (1h 27m) cached: 1.42 (14m)\n\
  UID 1000: 247 bg: 247\n  UID u0a305: 12.5 bg: 12.5 (3h)\n  UID u0a999: 50 fg: 50 (1h)\n";

    #[test]
    fn parses_battery_service() {
        let r = parse_battery_service(BATTERY);
        assert_eq!(r.level, Some(82));
        assert_eq!(r.temperature_c, Some(30.0));
        assert_eq!(r.health, "buena");
        assert!(r.charging);
    }

    #[test]
    fn maps_uids_to_packages() {
        let uids = parse_package_uids("package:com.a uid:10331\npackage:com.b uid:10305,1010305\n");
        assert_eq!(uids[&10331], vec!["com.a"]);
        assert_eq!(uids[&10305], vec!["com.b"]);
    }

    #[test]
    fn parses_app_power_for_known_user_apps() {
        let uids = parse_package_uids("package:com.a uid:10331\npackage:com.b uid:10305\n");
        let apps = parse_app_power(STATS, &uids);
        assert_eq!(apps.len(), 2, "system uids and unknown apps are skipped");
        assert_eq!(apps[0].package, "com.a");
        assert_eq!(apps[0].total_mah, 619.0);
        assert!((apps[0].background_mah - 10.16).abs() < 1e-9);
        assert_eq!(apps[1].background_mah, 12.5);
        assert_eq!(apps[1].foreground_mah, 0.0);
    }

    #[test]
    fn parses_summary() {
        assert_eq!(parse_number_after(STATS, "Capacity:"), Some(5160.0));
        assert_eq!(parse_number_after(STATS, "Computed drain:"), Some(1022.0));
        assert_eq!(parse_number_after("x: 8,74 y", "x:"), Some(8.74));
        assert_eq!(parse_time_on_battery(STATS), "7h 12m");
    }

    #[test]
    fn parses_alarm_wakeups_per_app() {
        let dump = "Top Alarms:\n    +4m running, 159 wakeups, 159 alarms: u0a78:com.instagram.android\n\
  Alarm Stats:\n\
  1000:com.miui.powerkeeper +1m33s91ms running, 2 wakeups:\n\
    +120ms 2 wakes 2 alarms, last -20h:\n\
  u0a78:com.instagram.android +4m25s running, 159 wakeups:\n\
    +4m 150 wakes 150 alarms, last -1m:\n\
      *walarm*:action_batch_upload\n\
    +1s 9 wakes 12 alarms, last -2h:\n\
  u0a317:com.whatsapp +3m running, 0 wakeups:\n\
    +3m 0 wakes 51 alarms, last -5m:\n\
Other section:\n";
        let sh = crate::shell::mock::MockShell::with(&[("dumpsys alarm", dump)]);
        let list = wakeups(&sh);
        assert_eq!(
            list,
            vec![Wakeups {
                package: "com.instagram.android".into(),
                wakeups: 159,
                alarms: 162
            }]
        );
    }
}
