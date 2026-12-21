//! Device information: model, storage, memory, battery and packages.

use crate::shell::Shell;

/// Storage usage of a partition, in KiB.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Storage {
    pub total_kb: u64,
    pub used_kb: u64,
    pub free_kb: u64,
}

impl Storage {
    pub fn used_percent(&self) -> u64 {
        (self.used_kb * 100).checked_div(self.total_kb).unwrap_or(0)
    }
}

/// Snapshot of the device state.
#[derive(Debug, Clone, Default)]
pub struct DeviceInfo {
    pub manufacturer: String,
    pub model: String,
    pub android: String,
    /// MIUI / HyperOS version, empty on other brands.
    pub vendor_os: String,
    pub storage: Storage,
    pub mem_total_kb: u64,
    pub mem_available_kb: u64,
    pub battery_percent: Option<u8>,
    pub packages: usize,
    pub user_packages: usize,
}

impl DeviceInfo {
    pub fn read(sh: &impl Shell) -> Self {
        let first_non_empty = |props: &[&str]| {
            props
                .iter()
                .map(|p| sh.prop(p))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
        };
        let meminfo = sh.run("cat /proc/meminfo");
        Self {
            manufacturer: sh.prop("ro.product.manufacturer"),
            model: first_non_empty(&["ro.product.marketname", "ro.product.model"]),
            android: sh.prop("ro.build.version.release"),
            vendor_os: first_non_empty(&["ro.mi.os.version.name", "ro.miui.ui.version.name"]),
            storage: storage(sh),
            mem_total_kb: parse_meminfo(&meminfo, "MemTotal:"),
            mem_available_kb: parse_meminfo(&meminfo, "MemAvailable:"),
            battery_percent: parse_battery(&sh.run("dumpsys battery")),
            packages: packages(sh).len(),
            user_packages: sh
                .run("pm list packages -3 --user 0")
                .lines()
                .filter(|l| l.starts_with("package:"))
                .count(),
        }
    }
}

/// Storage of the `/data` partition.
pub fn storage(sh: &impl Shell) -> Storage {
    parse_df(&sh.run("df -k /data"))
}

/// Free space in `/data`, in KiB.
pub fn free_kb(sh: &impl Shell) -> u64 {
    storage(sh).free_kb
}

/// All installed package names.
pub fn packages(sh: &impl Shell) -> Vec<String> {
    sh.run("pm list packages --user 0")
        .lines()
        .filter_map(|l| l.strip_prefix("package:"))
        .map(|s| s.trim().to_string())
        .collect()
}

pub fn is_xiaomi(sh: &impl Shell) -> bool {
    let m = sh.prop("ro.product.manufacturer").to_lowercase();
    ["xiaomi", "redmi", "poco"].iter().any(|b| m.contains(b))
}

/// Parses the last line of `df -k`: `fs total used available use% mount`.
pub fn parse_df(output: &str) -> Storage {
    let nums: Vec<u64> = output
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| {
            l.split_whitespace()
                .skip(1)
                .take(3)
                .filter_map(|x| x.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    match nums[..] {
        [total_kb, used_kb, free_kb] => Storage {
            total_kb,
            used_kb,
            free_kb,
        },
        _ => Storage::default(),
    }
}

fn parse_meminfo(meminfo: &str, field: &str) -> u64 {
    meminfo
        .lines()
        .find(|l| l.starts_with(field))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

fn parse_battery(dumpsys: &str) -> Option<u8> {
    dumpsys
        .lines()
        .find_map(|l| l.trim().strip_prefix("level:")?.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn parses_df() {
        let out = "Filesystem 1K-blocks Used Available Use% Mounted on\n\
                   /dev/block/dm-64 111901664 58649428 52715368 53% /data/user/0\n";
        let s = parse_df(out);
        assert_eq!(s.free_kb, 52715368);
        assert_eq!(s.used_percent(), 52);
        assert_eq!(parse_df("garbage"), Storage::default());
    }

    #[test]
    fn reads_device_info() {
        let sh = MockShell::with(&[
            ("getprop ro.product.manufacturer", "Xiaomi\n"),
            ("getprop ro.product.marketname", "Redmi 14C\n"),
            ("getprop ro.build.version.release", "16\n"),
            ("getprop ro.mi.os.version.name", "OS3.0\n"),
            (
                "cat /proc/meminfo",
                "MemTotal: 3733000 kB\nMemAvailable: 1132000 kB\n",
            ),
            ("dumpsys battery", "Current Battery Service state:\n  level: 78\n"),
            ("pm list packages -3 --user 0", "package:a\nError: user 10\n"),
            ("pm list packages --user 0", "package:a\npackage:b\n"),
        ]);
        let info = DeviceInfo::read(&sh);
        assert_eq!(info.model, "Redmi 14C");
        assert_eq!(info.vendor_os, "OS3.0");
        assert_eq!(info.mem_available_kb, 1132000);
        assert_eq!(info.battery_percent, Some(78));
        assert_eq!((info.packages, info.user_packages), (2, 1));
        assert!(is_xiaomi(&sh));
    }
}
