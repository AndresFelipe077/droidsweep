//! JNI bindings for the droidsweep Android app.
//!
//! These functions are loaded by the Shizuku user service, a process that runs
//! with the `shell` UID, so [`LocalShell`] has the same powers as `adb shell`.
//!
//! Conventions, kept deliberately simple so the Kotlin side stays thin:
//! - structured results are returned as JSON strings;
//! - operations that can fail return `""` on success or an error message;
//! - a Rust panic never crosses the FFI boundary: it becomes an error string.

use std::panic::{catch_unwind, AssertUnwindSafe};

use droidsweep::actions;
use droidsweep::bloat::{self, Category};
use droidsweep::device::{self, DeviceInfo};
use droidsweep::shell::LocalShell;
use jni::objects::{JClass, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;

// ───────────────────────── pure Rust API (testable) ─────────────────────────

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

fn category_name(c: Category) -> &'static str {
    match c {
        Category::Xiaomi => "xiaomi",
        Category::ThirdParty => "third_party",
        Category::OtherVendor => "other_vendor",
        Category::Google => "google",
    }
}

fn result_to_string(r: droidsweep::Result<()>) -> String {
    match r {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    }
}

pub fn device_info_json(sh: &LocalShell) -> String {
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

pub fn installed_bloat_json(sh: &LocalShell) -> String {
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

pub fn large_files_json(sh: &LocalShell, min_mb: u64) -> String {
    let items: Vec<String> = actions::large_files(sh, min_mb)
        .into_iter()
        .map(|f| format!("{{\"sizeKb\":{},\"path\":{}}}", f.size_kb, json_str(&f.path)))
        .collect();
    format!("[{}]", items.join(","))
}

// ───────────────────────── JNI glue ─────────────────────────

/// Runs `f`, turning a panic into `fallback`.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

fn to_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|j| j.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn from_jstring(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(String::from).unwrap_or_default()
}

/// Declares a JNI function `NativeCore.<name>(): String`.
macro_rules! jni_string {
    ($jname:ident, $body:expr) => {
        #[no_mangle]
        pub extern "system" fn $jname(mut env: JNIEnv, _class: JClass) -> jstring {
            let out = guard("ERROR: panic".to_string(), || $body(&LocalShell));
            to_jstring(&mut env, &out)
        }
    };
}

/// Declares a JNI function `NativeCore.<name>(arg: String): String`.
macro_rules! jni_string_arg {
    ($jname:ident, $body:expr) => {
        #[no_mangle]
        pub extern "system" fn $jname(mut env: JNIEnv, _class: JClass, arg: JString) -> jstring {
            let arg = from_jstring(&mut env, &arg);
            let out = guard("ERROR: panic".to_string(), || {
                $body(&LocalShell, arg.as_str())
            });
            to_jstring(&mut env, &out)
        }
    };
}

/// Declares a JNI function `NativeCore.<name>(): Long` returning KiB freed.
macro_rules! jni_freed {
    ($jname:ident, $body:path) => {
        #[no_mangle]
        pub extern "system" fn $jname(_env: JNIEnv, _class: JClass) -> jlong {
            guard(-1, || $body(&LocalShell) as jlong)
        }
    };
}

jni_string!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_deviceInfo,
    device_info_json
);
jni_string!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_installedBloat,
    installed_bloat_json
);
jni_string!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_animationScale,
    |sh| { actions::animation_scale(sh) }
);
jni_string!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_optimizeApps,
    |sh| { result_to_string(actions::optimize_apps(sh)) }
);
jni_string!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_killBackground,
    |sh| {
        actions::kill_background(sh);
        String::new()
    }
);
jni_string_arg!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_setAnimationScale,
    |sh, scale| result_to_string(actions::set_animation_scale(sh, scale))
);
jni_string_arg!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_uninstall,
    |sh, pkg| { result_to_string(actions::uninstall_for_user(sh, pkg)) }
);
jni_string_arg!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_restore,
    |sh, pkg| { result_to_string(actions::restore(sh, pkg)) }
);
jni_freed!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_clearAppCache,
    actions::clear_app_cache
);
jni_freed!(
    Java_io_github_andresfelipe077_droidsweep_core_NativeCore_cleanJunk,
    actions::clean_junk
);

#[no_mangle]
pub extern "system" fn Java_io_github_andresfelipe077_droidsweep_core_NativeCore_largeFiles(
    mut env: JNIEnv,
    _class: JClass,
    min_mb: jint,
) -> jstring {
    let out = guard("[]".to_string(), || {
        large_files_json(&LocalShell, min_mb.max(1) as u64)
    });
    to_jstring(&mut env, &out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_json() {
        assert_eq!(json_str("a\"b\\c\nd\u{1}"), "\"a\\\"b\\\\c\\nd\\u0001\"");
        assert_eq!(json_str("Música"), "\"Música\"");
    }

    #[test]
    fn errors_become_strings() {
        assert_eq!(result_to_string(Ok(())), "");
        assert!(!result_to_string(Err(droidsweep::Error::NoDevice)).is_empty());
    }

    #[test]
    fn guard_catches_panics() {
        assert_eq!(guard(7, || panic!("boom")), 7);
    }
}
