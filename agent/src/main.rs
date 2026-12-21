//! `droidsweep-agent`: runs one droidsweep action on the device and prints JSON.
//!
//! The Android app ships this binary as `libdroidsweep_agent.so` (so Android
//! extracts it with the native libraries) and executes it through Shizuku as the
//! `shell` user, which gives [`LocalShell`] the same powers as `adb shell`.
//!
//! Protocol: one invocation = one action. stdout is always a single JSON object,
//! `{"ok":true,"data":<value>}` or `{"ok":false,"error":"<message>"}`.

use std::process::ExitCode;

use droidsweep::actions;
use droidsweep::apps;
use droidsweep::battery::wakeups;
use droidsweep::battery::BatteryReport;
use droidsweep::bloat::{self, Category};
use droidsweep::connectivity;
use droidsweep::device::{self, DeviceInfo};
use droidsweep::display;
use droidsweep::dns::{self, DnsMode};
use droidsweep::network;
use droidsweep::privacy::{self, Sensor};
use droidsweep::shell::{LocalShell, Shell};
use droidsweep::storage::{self, StoredFile};

const USAGE: &str = "usage: droidsweep-agent <info|clear-cache|clean-junk|kill|optimize|anim-get|\
anim-set SCALE|bloat|uninstall PKG|restore PKG|large MIN_MB|battery|apps|restrict PKG on/off|\
freeze PKG on/off|state|dns-get|dns-set off/auto/HOST|data DAYS|data-block PKG on/off|media DAYS|media-clean PATH DAYS|apks|dups|delete PATH…|app-sizes|wakeups|privacy DAYS|revoke PKG camera/microphone/location|refresh-get|refresh-set HZ|maintenance|net|net-reset|net-lte SLOT on/off [PREV]|net-data on/off|net-test|version>";

// ───────────────────────── JSON helpers ─────────────────────────

/// Escapes a string as a JSON string literal.
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn ok(data: impl AsRef<str>) -> String {
    format!("{{\"ok\":true,\"data\":{}}}", data.as_ref())
}

fn err(message: impl AsRef<str>) -> String {
    format!("{{\"ok\":false,\"error\":{}}}", json_str(message.as_ref()))
}

fn from_result(r: droidsweep::Result<()>) -> String {
    match r {
        Ok(()) => ok("null"),
        Err(e) => err(e.to_string()),
    }
}

fn category_name(c: Category) -> &'static str {
    match c {
        Category::Xiaomi => "xiaomi",
        Category::ThirdParty => "third_party",
        Category::OtherVendor => "other_vendor",
        Category::Google => "google",
    }
}

// ───────────────────────── actions ─────────────────────────

fn device_info(sh: &impl Shell) -> String {
    let i = DeviceInfo::read(sh);
    let battery = i.battery_percent.map_or("null".to_string(), |b| b.to_string());
    format!(
        concat!(
            "{{\"manufacturer\":{},\"model\":{},\"android\":{},\"vendorOs\":{},",
            "\"storageTotalKb\":{},\"storageUsedKb\":{},\"storageFreeKb\":{},",
            "\"memTotalKb\":{},\"memAvailableKb\":{},\"batteryPercent\":{},",
            "\"packages\":{},\"userPackages\":{}}}"
        ),
        json_str(&i.manufacturer),
        json_str(&i.model),
        json_str(&i.android),
        json_str(&i.vendor_os),
        i.storage.total_kb,
        i.storage.used_kb,
        i.storage.free_kb,
        i.mem_total_kb,
        i.mem_available_kb,
        battery,
        i.packages,
        i.user_packages,
    )
}

fn installed_bloat(sh: &impl Shell) -> String {
    let items: Vec<String> = bloat::find_installed(&device::packages(sh))
        .into_iter()
        .map(|b| {
            format!(
                "{{\"package\":{},\"description\":{},\"category\":{}}}",
                json_str(b.package),
                json_str(b.description),
                json_str(category_name(b.category))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn large_files(sh: &impl Shell, min_mb: u64) -> String {
    let items: Vec<String> = actions::large_files(sh, min_mb)
        .into_iter()
        .map(|f| format!("{{\"sizeKb\":{},\"path\":{}}}", f.size_kb, json_str(&f.path)))
        .collect();
    format!("[{}]", items.join(","))
}

fn opt_num<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("null".to_string(), |v| v.to_string())
}

fn connectivity_json(sh: &impl Shell) -> String {
    let r = connectivity::diagnose(sh);
    let sims: Vec<String> = r
        .sims
        .iter()
        .map(|s| {
            format!(
                "{{\"slot\":{},\"carrier\":{},\"dataSim\":{},\"voiceRegistered\":{},\"dataRegistered\":{},\"voiceTech\":{},\"dataTech\":{},\"signalDbm\":{},\"signalTech\":{},\"lteSeen\":{},\"allowedTypes\":{},\"lteAllowed\":{},\"lteOnly\":{}}}",
                s.slot,
                json_str(&s.carrier),
                s.is_data_sim,
                s.voice_registered,
                s.data_registered,
                json_str(&connectivity::friendly(&s.voice_tech)),
                json_str(&connectivity::friendly(&s.data_tech)),
                s.signal_dbm.map_or("null".to_string(), |d| d.to_string()),
                json_str(&connectivity::friendly(&s.signal_tech)),
                s.lte_seen,
                s.allowed_types,
                s.lte_allowed(),
                s.lte_only()
            )
        })
        .collect();
    let apn = r.apn.as_ref().map_or("null".to_string(), |a| {
        format!("{{\"name\":{},\"apn\":{}}}", json_str(&a.name), json_str(&a.apn))
    });
    let findings: Vec<String> = r.findings.iter().map(|f| json_str(f)).collect();
    format!(
        "{{\"sims\":[{}],\"mobileDataOn\":{},\"airplaneMode\":{},\"apn\":{},\"findings\":[{}]}}",
        sims.join(","),
        r.mobile_data_on,
        r.airplane_mode,
        apn,
        findings.join(",")
    )
}

fn file_json(f: &StoredFile) -> String {
    format!(
        "{{\"path\":{},\"sizeBytes\":{},\"modified\":{}}}",
        json_str(&f.path),
        f.size_bytes,
        f.modified
    )
}

fn files_json(files: &[StoredFile]) -> String {
    format!("[{}]", files.iter().map(file_json).collect::<Vec<_>>().join(","))
}

fn media_json(sh: &impl Shell, days: u32) -> String {
    let items: Vec<String> = storage::media_folders(sh, days)
        .iter()
        .map(|f| {
            format!(
                "{{\"app\":{},\"kind\":{},\"path\":{},\"sizeBytes\":{},\"files\":{},\"oldBytes\":{},\"oldFiles\":{}}}",
                json_str(f.app),
                json_str(f.kind),
                json_str(&f.path),
                f.size_bytes,
                f.files,
                f.old_bytes,
                f.old_files
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn dups_json(sh: &impl Shell) -> String {
    let items: Vec<String> = storage::duplicates(sh, 1024)
        .iter()
        .take(50)
        .map(|g| {
            format!(
                "{{\"sizeBytes\":{},\"files\":{}}}",
                g.size_bytes,
                files_json(&g.files)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn app_sizes_json(sh: &impl Shell) -> String {
    let items: Vec<String> = storage::app_sizes(sh)
        .iter()
        .take(40)
        .map(|a| {
            format!(
                "{{\"package\":{},\"appBytes\":{},\"dataBytes\":{},\"cacheBytes\":{}}}",
                json_str(&a.package),
                a.app_bytes,
                a.data_bytes,
                a.cache_bytes
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn data_usage(sh: &impl Shell, days: u32) -> String {
    let items: Vec<String> = network::usage(sh, days)
        .iter()
        .take(60)
        .map(|a| {
            format!(
                "{{\"package\":{},\"mobileBytes\":{},\"mobileBackgroundBytes\":{},\"wifiBytes\":{},\"blocked\":{},\"protected\":{}}}",
                json_str(&a.package),
                a.mobile_bytes,
                a.mobile_background_bytes,
                a.wifi_bytes,
                a.background_blocked,
                a.protected
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn battery_report(sh: &impl Shell) -> String {
    let r = BatteryReport::read(sh);
    let apps: Vec<String> = r
        .apps
        .iter()
        .filter(|a| a.total_mah >= 0.1)
        .take(30)
        .map(|a| {
            format!(
                "{{\"package\":{},\"totalMah\":{:.2},\"foregroundMah\":{:.2},\"backgroundMah\":{:.2}}}",
                json_str(&a.package),
                a.total_mah,
                a.foreground_mah,
                a.background_mah
            )
        })
        .collect();
    format!(
        concat!(
            "{{\"level\":{},\"temperatureC\":{},\"health\":{},\"voltageMv\":{},\"charging\":{},",
            "\"capacityMah\":{},\"drainMah\":{},\"timeOnBattery\":{},\"apps\":[{}]}}"
        ),
        opt_num(r.level),
        opt_num(r.temperature_c),
        json_str(&r.health),
        opt_num(r.voltage_mv),
        r.charging,
        opt_num(r.capacity_mah),
        opt_num(r.drain_mah),
        json_str(&r.time_on_battery),
        apps.join(",")
    )
}

fn app_list(sh: &impl Shell) -> String {
    let items: Vec<String> = apps::list(sh)
        .into_iter()
        .map(|a| {
            format!(
                concat!(
                    "{{\"package\":{},\"daysSinceUse\":{},\"bucket\":{},\"restricted\":{},",
                    "\"frozen\":{},\"protected\":{},\"totalMah\":{:.2},\"backgroundMah\":{:.2}}}"
                ),
                json_str(&a.package),
                opt_num(a.days_since_use),
                json_str(a.bucket.name()),
                a.restricted,
                a.frozen,
                a.protected,
                a.total_mah,
                a.background_mah
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

fn on_off(value: &str) -> Option<bool> {
    match value {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

/// Runs the action named by `args` and returns the JSON response.
fn dispatch(sh: &impl Shell, args: &[&str]) -> String {
    match args {
        ["version"] => ok(json_str(env!("CARGO_PKG_VERSION"))),
        ["info"] => ok(device_info(sh)),
        ["clear-cache"] => ok(actions::clear_app_cache(sh).to_string()),
        ["clean-junk"] => ok(actions::clean_junk(sh).to_string()),
        ["kill"] => {
            actions::kill_background(sh);
            ok("null")
        }
        ["optimize"] => from_result(actions::optimize_apps(sh)),
        ["anim-get"] => ok(json_str(&actions::animation_scale(sh))),
        ["anim-set", scale] => from_result(actions::set_animation_scale(sh, scale)),
        ["bloat"] => ok(installed_bloat(sh)),
        ["uninstall", pkg] => from_result(actions::uninstall_for_user(sh, pkg)),
        ["restore", pkg] => from_result(actions::restore(sh, pkg)),
        ["large", mb] => match mb.parse::<u64>() {
            Ok(mb) if mb > 0 => ok(large_files(sh, mb)),
            _ => err(format!("invalid size: {mb}")),
        },
        ["dns-get"] => {
            let mode = dns::current(sh);
            let provider = mode.provider().map_or("null".to_string(), |p| json_str(p.id));
            ok(format!(
                "{{\"mode\":{},\"provider\":{},\"description\":{}}}",
                json_str(mode.as_arg()),
                provider,
                json_str(&mode.describe())
            ))
        }
        ["dns-set", value] => match DnsMode::parse(value) {
            Ok(mode) => from_result(dns::apply(sh, &mode)),
            Err(e) => err(e.to_string()),
        },
        ["battery"] => ok(battery_report(sh)),
        ["apps"] => ok(app_list(sh)),
        ["media", days] => match days.parse::<u32>() {
            Ok(days) => ok(media_json(sh, days)),
            Err(_) => err(USAGE),
        },
        ["media-clean", path, days] => match days.parse::<u32>() {
            Ok(days) => match storage::delete_old_media(sh, path, days) {
                Ok(freed) => ok(freed.to_string()),
                Err(e) => err(e.to_string()),
            },
            Err(_) => err(USAGE),
        },
        ["apks"] => ok(files_json(&storage::apk_files(sh))),
        ["dups"] => ok(dups_json(sh)),
        ["delete", paths @ ..] if !paths.is_empty() => {
            let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
            match storage::delete_files(sh, &paths) {
                Ok(freed) => ok(freed.to_string()),
                Err(e) => err(e.to_string()),
            }
        }
        ["app-sizes"] => ok(app_sizes_json(sh)),
        ["wakeups"] => {
            let items: Vec<String> = wakeups(sh)
                .iter()
                .take(15)
                .map(|w| {
                    format!(
                        "{{\"package\":{},\"wakeups\":{},\"alarms\":{}}}",
                        json_str(&w.package),
                        w.wakeups,
                        w.alarms
                    )
                })
                .collect();
            ok(format!("[{}]", items.join(",")))
        }
        ["privacy", days] => match days.parse::<u32>() {
            Ok(days) => {
                let items: Vec<String> = privacy::recent_access(sh, days)
                    .iter()
                    .map(|a| {
                        format!(
                            "{{\"package\":{},\"sensor\":{},\"minutesAgo\":{},\"background\":{},\"allowed\":{},\"protected\":{}}}",
                            json_str(&a.package),
                            json_str(a.sensor.id()),
                            a.minutes_ago,
                            a.background,
                            a.allowed,
                            a.protected
                        )
                    })
                    .collect();
                ok(format!("[{}]", items.join(",")))
            }
            Err(_) => err(USAGE),
        },
        ["revoke", pkg, sensor] => match Sensor::from_id(sensor) {
            Some(sensor) => from_result(privacy::revoke(sh, pkg, sensor)),
            None => err(USAGE),
        },
        ["refresh-get"] => {
            let r = display::refresh_rate(sh);
            let supported: Vec<String> = r.supported.iter().map(u32::to_string).collect();
            ok(format!(
                "{{\"current\":{},\"supported\":[{}]}}",
                r.current,
                supported.join(",")
            ))
        }
        ["refresh-set", hz] => match hz.parse::<u32>() {
            Ok(hz) => from_result(display::set_refresh_rate(sh, hz)),
            Err(_) => err(USAGE),
        },
        // Unattended cleanup for the quick settings tile and weekly maintenance:
        // caches and junk only (never closes apps or deletes user files).
        ["maintenance"] => ok((actions::clear_app_cache(sh) + actions::clean_junk(sh)).to_string()),
        ["net"] => ok(connectivity_json(sh)),
        ["net-reset"] => from_result(connectivity::reset_radio(sh)),
        ["net-lte", slot, state @ ("on" | "off"), rest @ ..] => match slot.parse::<u32>() {
            Ok(slot) => {
                let previous = rest.first().and_then(|p| p.parse().ok());
                from_result(connectivity::set_lte_only(sh, slot, *state == "on", previous))
            }
            Err(_) => err(USAGE),
        },
        ["net-data", state @ ("on" | "off")] => {
            from_result(connectivity::set_mobile_data(sh, *state == "on"))
        }
        ["net-test"] => {
            ok(connectivity::test_mobile_internet(sh).map_or("null".to_string(), |b| b.to_string()))
        }
        ["data", days] => match days.parse::<u32>() {
            Ok(days) => ok(data_usage(sh, days)),
            Err(_) => err(USAGE),
        },
        ["data-block", pkg, state @ ("on" | "off")] => {
            from_result(network::set_background_data_blocked(sh, pkg, *state == "on"))
        }
        ["state"] => {
            let (restricted, frozen) = apps::applied_state(sh);
            let list = |v: Vec<String>| v.iter().map(|p| json_str(p)).collect::<Vec<_>>().join(",");
            let installed = device::packages(sh);
            ok(format!(
                "{{\"restricted\":[{}],\"frozen\":[{}],\"installed\":[{}]}}",
                list(restricted),
                list(frozen),
                list(installed)
            ))
        }
        ["restrict", pkg, value] => match on_off(value) {
            Some(on) => from_result(apps::set_background_restricted(sh, pkg, on)),
            None => err(USAGE),
        },
        ["freeze", pkg, value] => match on_off(value) {
            Some(on) => from_result(apps::set_frozen(sh, pkg, on)),
            None => err(USAGE),
        },
        _ => err(USAGE),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let response = dispatch(&LocalShell, &args);
    println!("{response}");
    if response.starts_with("{\"ok\":true") {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Answers commands by prefix and records what ran.
    #[derive(Default)]
    struct FakeShell {
        responses: Vec<(&'static str, &'static str)>,
        log: RefCell<Vec<String>>,
    }

    impl Shell for FakeShell {
        fn run(&self, cmd: &str) -> String {
            self.log.borrow_mut().push(cmd.to_string());
            self.responses
                .iter()
                .find(|(k, _)| cmd.starts_with(k))
                .map(|(_, v)| v.to_string())
                .unwrap_or_default()
        }
    }

    #[test]
    fn restrict_and_freeze_need_on_or_off() {
        let sh = FakeShell::default();
        assert!(dispatch(&sh, &["restrict", "a.b", "maybe"]).starts_with("{\"ok\":false"));
        assert!(dispatch(&sh, &["freeze", "a.b"]).starts_with("{\"ok\":false"));
        assert!(sh.log.borrow().is_empty());
    }

    #[test]
    fn escapes_json() {
        assert_eq!(json_str("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
        assert_eq!(json_str("Música"), "\"Música\"");
    }

    #[test]
    fn unknown_command_is_an_error() {
        let sh = FakeShell::default();
        assert!(dispatch(&sh, &[]).starts_with("{\"ok\":false"));
        assert!(dispatch(&sh, &["large", "abc"]).starts_with("{\"ok\":false"));
    }

    #[test]
    fn lists_installed_bloat() {
        let sh = FakeShell {
            responses: vec![(
                "pm list packages --user 0",
                "package:com.miui.msa.global\npackage:x.y\n",
            )],
            ..Default::default()
        };
        assert_eq!(
            dispatch(&sh, &["bloat"]),
            "{\"ok\":true,\"data\":[{\"package\":\"com.miui.msa.global\",\
             \"description\":\"MSA: sistema de anuncios de MIUI\",\"category\":\"xiaomi\"}]}"
        );
    }

    #[test]
    fn uninstall_reports_success_and_rejects_injection() {
        let sh = FakeShell {
            responses: vec![("pm uninstall -k --user 0 a.b", "Success\n")],
            ..Default::default()
        };
        assert_eq!(
            dispatch(&sh, &["uninstall", "a.b"]),
            "{\"ok\":true,\"data\":null}"
        );
        assert!(dispatch(&sh, &["uninstall", "a.b;reboot"]).starts_with("{\"ok\":false"));
        assert_eq!(
            sh.log.borrow().len(),
            1,
            "the injected command must never reach the shell"
        );
    }
}
