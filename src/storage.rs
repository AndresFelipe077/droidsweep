//! Storage analysis: messaging media, forgotten APKs, duplicate files and real app sizes.
//!
//! Everything here is read-only except [`delete_old_media`] and [`delete_files`],
//! which only touch paths inside shared storage that the user chose explicitly.

use std::collections::HashMap;

use crate::shell::Shell;
use crate::{Error, Result};

/// Root of the primary shared storage as seen by the shell user.
const SDCARD: &str = "/sdcard/";

/// Messaging media folders: (app, kind, path relative to [`SDCARD`]).
const MEDIA: &[(&str, &str, &str)] = &[
    (
        "WhatsApp",
        "Videos",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video",
    ),
    (
        "WhatsApp",
        "Documentos",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Documents",
    ),
    (
        "WhatsApp",
        "Imágenes",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Images",
    ),
    (
        "WhatsApp",
        "Notas de voz",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Voice Notes",
    ),
    (
        "WhatsApp",
        "Audios",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Audio",
    ),
    (
        "WhatsApp",
        "GIFs",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Animated Gifs",
    ),
    (
        "WhatsApp",
        "Stickers",
        "Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Stickers",
    ),
    (
        "WhatsApp",
        "Estados vistos",
        "Android/media/com.whatsapp/WhatsApp/Media/.Statuses",
    ),
    ("WhatsApp", "Videos", "WhatsApp/Media/WhatsApp Video"),
    ("WhatsApp", "Documentos", "WhatsApp/Media/WhatsApp Documents"),
    ("WhatsApp", "Imágenes", "WhatsApp/Media/WhatsApp Images"),
    ("WhatsApp", "Notas de voz", "WhatsApp/Media/WhatsApp Voice Notes"),
    (
        "WhatsApp Business",
        "Videos",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media/WhatsApp Business Video",
    ),
    (
        "WhatsApp Business",
        "Documentos",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media/WhatsApp Business Documents",
    ),
    (
        "WhatsApp Business",
        "Imágenes",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media/WhatsApp Business Images",
    ),
    (
        "WhatsApp Business",
        "Notas de voz",
        "Android/media/com.whatsapp.w4b/WhatsApp Business/Media/WhatsApp Business Voice Notes",
    ),
    (
        "Telegram",
        "Videos",
        "Android/media/org.telegram.messenger/Telegram/Telegram Video",
    ),
    (
        "Telegram",
        "Imágenes",
        "Android/media/org.telegram.messenger/Telegram/Telegram Images",
    ),
    (
        "Telegram",
        "Documentos",
        "Android/media/org.telegram.messenger/Telegram/Telegram Documents",
    ),
    (
        "Telegram",
        "Audios",
        "Android/media/org.telegram.messenger/Telegram/Telegram Audio",
    ),
    ("Telegram", "Videos", "Telegram/Telegram Video"),
    ("Telegram", "Imágenes", "Telegram/Telegram Images"),
    ("Telegram", "Documentos", "Telegram/Telegram Documents"),
];

/// Directories never scanned for duplicates or APKs (app-private or huge game data).
const SKIP: &str = "-not -path '*/Android/data/*' -not -path '*/Android/obb/*' -not -name '.trashed-*'";

/// A file in shared storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFile {
    pub path: String,
    pub size_bytes: u64,
    /// Modification time, Unix seconds.
    pub modified: u64,
}

/// A messaging media folder and how much of it is older than the requested age.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaFolder {
    pub app: &'static str,
    pub kind: &'static str,
    pub path: String,
    pub size_bytes: u64,
    pub files: u64,
    pub old_bytes: u64,
    pub old_files: u64,
}

/// Identical files (same size and MD5). `files[0]` is the copy worth keeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub size_bytes: u64,
    pub files: Vec<StoredFile>,
}

impl DuplicateGroup {
    /// Space freed by deleting every copy but the first.
    pub fn wasted_bytes(&self) -> u64 {
        self.size_bytes * (self.files.len() as u64).saturating_sub(1)
    }
}

/// Real size of an installed app, from `dumpsys diskstats` (refreshed by Android periodically).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSize {
    pub package: String,
    pub app_bytes: u64,
    /// Includes the cache.
    pub data_bytes: u64,
    pub cache_bytes: u64,
}

impl AppSize {
    pub fn total_bytes(&self) -> u64 {
        self.app_bytes + self.data_bytes
    }
}

/// Messaging media folders that exist, biggest first. `old_*` count files older than `days`.
pub fn media_folders(sh: &impl Shell, days: u32) -> Vec<MediaFolder> {
    let now = now(sh);
    let cutoff = now.saturating_sub(u64::from(days) * 86_400);
    let quoted: Vec<String> = MEDIA
        .iter()
        .map(|(_, _, rel)| format!("'{SDCARD}{rel}'"))
        .collect();
    let files = list_files(sh, &format!("find {} -type f", quoted.join(" ")));

    let mut folders: Vec<MediaFolder> = MEDIA
        .iter()
        .filter_map(|&(app, kind, rel)| {
            let path = format!("{SDCARD}{rel}");
            let prefix = format!("{path}/");
            let inside: Vec<&StoredFile> = files.iter().filter(|f| f.path.starts_with(&prefix)).collect();
            if inside.is_empty() {
                return None;
            }
            let old: Vec<&&StoredFile> = inside.iter().filter(|f| f.modified < cutoff).collect();
            Some(MediaFolder {
                app,
                kind,
                size_bytes: inside.iter().map(|f| f.size_bytes).sum(),
                files: inside.len() as u64,
                old_bytes: old.iter().map(|f| f.size_bytes).sum(),
                old_files: old.len() as u64,
                path,
            })
        })
        .collect();
    folders.sort_by_key(|f| std::cmp::Reverse(f.size_bytes));
    folders
}

/// Deletes files older than `days` (0 = all) in one of the known media folders.
/// Returns the bytes freed.
pub fn delete_old_media(sh: &impl Shell, path: &str, days: u32) -> Result<u64> {
    if !MEDIA.iter().any(|(_, _, rel)| format!("{SDCARD}{rel}") == path) {
        return Err(Error::CommandFailed(format!("carpeta no permitida: {path}")));
    }
    let before = media_folders(sh, days).into_iter().find(|f| f.path == path);
    let Some(before) = before else { return Ok(0) };
    // `-mtime +N` means "more than N whole days"; N-1 matches "older than N days".
    let age = if days == 0 {
        String::new()
    } else {
        format!("-mtime +{}", days - 1)
    };
    sh.run(&format!("find '{path}' -type f {age} -delete 2>&1"));
    let after = media_folders(sh, days).into_iter().find(|f| f.path == path);
    Ok(before
        .size_bytes
        .saturating_sub(after.map_or(0, |f| f.size_bytes)))
}

/// APK files left in shared storage (downloads, shared installers), biggest first.
pub fn apk_files(sh: &impl Shell) -> Vec<StoredFile> {
    let mut files = list_files(
        sh,
        &format!("find {SDCARD} -type f {SKIP} \\( -iname '*.apk' -o -iname '*.xapk' -o -iname '*.apks' \\)"),
    );
    files.sort_by_key(|f| std::cmp::Reverse(f.size_bytes));
    files
}

/// Identical files of at least `min_kb`, most wasted space first.
pub fn duplicates(sh: &impl Shell, min_kb: u64) -> Vec<DuplicateGroup> {
    let files = list_files(sh, &format!("find {SDCARD} -type f {SKIP} -size +{min_kb}k"));
    let mut by_size: HashMap<u64, Vec<StoredFile>> = HashMap::new();
    for f in files {
        by_size.entry(f.size_bytes).or_default().push(f);
    }
    let candidates: Vec<StoredFile> = by_size.into_values().filter(|v| v.len() > 1).flatten().collect();
    if candidates.is_empty() {
        return Vec::new();
    }

    let mut hashes: HashMap<String, String> = HashMap::new();
    // Hash in chunks to keep each command line well below the shell's limit.
    for chunk in candidates.chunks(100) {
        let args: Vec<String> = chunk.iter().map(|f| format!("'{}'", f.path)).collect();
        for line in sh.run(&format!("md5sum {} 2>/dev/null", args.join(" "))).lines() {
            if let Some((hash, path)) = line.split_once(char::is_whitespace) {
                hashes.insert(path.trim().to_string(), hash.to_string());
            }
        }
    }

    let mut groups: HashMap<(u64, String), Vec<StoredFile>> = HashMap::new();
    for f in candidates {
        if let Some(hash) = hashes.get(&f.path) {
            groups.entry((f.size_bytes, hash.clone())).or_default().push(f);
        }
    }
    let mut result: Vec<DuplicateGroup> = groups
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|((size_bytes, _), mut files)| {
            files.sort_by_key(keep_rank);
            DuplicateGroup { size_bytes, files }
        })
        .collect();
    result.sort_by(|a, b| {
        b.wasted_bytes()
            .cmp(&a.wasted_bytes())
            .then(a.files[0].path.cmp(&b.files[0].path))
    });
    result
}

/// Which copy to keep: camera originals first, then app media over downloads, then the oldest.
fn keep_rank(f: &StoredFile) -> (u8, u64, usize) {
    let place = if f.path.contains("/DCIM/") {
        0
    } else if f.path.contains("/Pictures/") || f.path.contains("/Movies/") || f.path.contains("/Music/") {
        1
    } else if f.path.contains("/Download/") {
        3
    } else {
        2
    };
    (place, f.modified, f.path.len())
}

/// Deletes files in shared storage. Returns the bytes freed.
pub fn delete_files(sh: &impl Shell, paths: &[String]) -> Result<u64> {
    for p in paths {
        check_shared_path(p)?;
    }
    if paths.is_empty() {
        return Ok(0);
    }
    let quoted: Vec<String> = paths.iter().map(|p| format!("'{p}'")).collect();
    let before: u64 = list_files(sh, &format!("ls -d {} 2>/dev/null", quoted.join(" ")))
        .iter()
        .map(|f| f.size_bytes)
        .sum();
    sh.run(&format!("rm -f -- {} 2>&1", quoted.join(" ")));
    let after: u64 = list_files(sh, &format!("ls -d {} 2>/dev/null", quoted.join(" ")))
        .iter()
        .map(|f| f.size_bytes)
        .sum();
    Ok(before.saturating_sub(after))
}

/// Apps by real size (app + data), biggest first.
pub fn app_sizes(sh: &impl Shell) -> Vec<AppSize> {
    let mut list = parse_diskstats(&sh.run("dumpsys diskstats"));
    list.sort_by_key(|a| std::cmp::Reverse(a.total_bytes()));
    list
}

/// Only regular paths inside shared storage, without quotes or parent references.
fn check_shared_path(path: &str) -> Result<()> {
    let inside = path.starts_with(SDCARD) || path.starts_with("/storage/emulated/0/");
    let valid = inside && !path.contains('\'') && !path.contains("/../") && !path.ends_with('/');
    if valid {
        Ok(())
    } else {
        Err(Error::CommandFailed(format!("ruta no permitida: {path}")))
    }
}

fn now(sh: &impl Shell) -> u64 {
    sh.run("date +%s").trim().parse().unwrap_or(0)
}

/// Runs `find_cmd` (which must print paths) through `stat` and parses `size|mtime|path`.
/// Paths containing `'` are skipped, so they can be quoted safely later.
fn list_files(sh: &impl Shell, find_cmd: &str) -> Vec<StoredFile> {
    let cmd = if find_cmd.starts_with("ls ") {
        // `ls -d` lists given paths; stat them directly.
        find_cmd.replacen("ls -d", "stat -c '%s|%Y|%n'", 1)
    } else {
        format!("{find_cmd} -exec stat -c '%s|%Y|%n' {{}} + 2>/dev/null")
    };
    parse_stat(&sh.run(&cmd))
}

fn parse_stat(out: &str) -> Vec<StoredFile> {
    out.lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '|');
            let size_bytes = parts.next()?.trim().parse().ok()?;
            let modified = parts.next()?.trim().parse().ok()?;
            let path = parts.next()?.trim_end().to_string();
            (!path.contains('\'')).then_some(StoredFile {
                path,
                size_bytes,
                modified,
            })
        })
        .collect()
}

/// Parses the `Package Names`, `App Sizes`, `App Data Sizes` and `Cache Sizes` arrays.
fn parse_diskstats(out: &str) -> Vec<AppSize> {
    let array = |key: &str| -> Vec<String> {
        out.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|rest| {
                rest.trim()
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .split(',')
                    .map(|s| s.trim().trim_matches('"').to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let names = array("Package Names:");
    let numbers = |key: &str| -> Vec<u64> { array(key).iter().map(|s| s.parse().unwrap_or(0)).collect() };
    let (apps, data, cache) = (
        numbers("App Sizes:"),
        numbers("App Data Sizes:"),
        numbers("Cache Sizes:"),
    );
    if apps.len() != names.len() || data.len() != names.len() {
        return Vec::new();
    }
    names
        .into_iter()
        .enumerate()
        .map(|(i, package)| AppSize {
            package,
            app_bytes: apps[i],
            data_bytes: data[i],
            cache_bytes: cache.get(i).copied().unwrap_or(0),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    const WA_VIDEO: &str = "/sdcard/Android/media/com.whatsapp/WhatsApp/Media/WhatsApp Video";

    #[test]
    fn groups_media_by_folder_and_age() {
        let sh = MockShell::with(&[
            ("date +%s", "1000000\n"),
            (
                "find '/sdcard/",
                &format!(
                    "300|10|{WA_VIDEO}/old.mp4\n200|999999|{WA_VIDEO}/new.mp4\n\
                     50|10|/sdcard/Telegram/Telegram Images/a.jpg\n7|10|{WA_VIDEO}/it's.mp4\n"
                ),
            ),
        ]);
        let folders = media_folders(&sh, 1);
        assert_eq!(folders.len(), 2);
        let video = &folders[0];
        assert_eq!((video.app, video.kind), ("WhatsApp", "Videos"));
        assert_eq!(
            (video.size_bytes, video.files, video.old_bytes, video.old_files),
            (500, 2, 300, 1)
        );
    }

    #[test]
    fn delete_old_media_only_in_known_folders() {
        let sh = MockShell::with(&[("date +%s", "0\n"), ("find '/sdcard/", "")]);
        assert!(delete_old_media(&sh, "/sdcard/DCIM/Camera", 30).is_err());
        assert_eq!(delete_old_media(&sh, WA_VIDEO, 30).unwrap(), 0);
    }

    #[test]
    fn finds_duplicates_and_keeps_the_camera_original() {
        let sh = MockShell::with(&[
            (
                "find /sdcard/ -type f",
                "2000|50|/sdcard/Download/IMG_1.jpg\n2000|10|/sdcard/DCIM/Camera/IMG_1.jpg\n\
                 2000|20|/sdcard/Pictures/other.jpg\n999|1|/sdcard/unique.bin\n",
            ),
            (
                "md5sum",
                "aaa  /sdcard/Download/IMG_1.jpg\naaa  /sdcard/DCIM/Camera/IMG_1.jpg\nbbb  /sdcard/Pictures/other.jpg\n",
            ),
        ]);
        let groups = duplicates(&sh, 1024);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files[0].path, "/sdcard/DCIM/Camera/IMG_1.jpg");
        assert_eq!(groups[0].wasted_bytes(), 2000);
    }

    #[test]
    fn delete_files_validates_paths() {
        let sh = MockShell::with(&[("stat -c", "")]);
        for bad in [
            "/data/data/x",
            "/sdcard/../etc/hosts",
            "/sdcard/a'b",
            "/sdcard/DCIM/",
        ] {
            assert!(delete_files(&sh, &[bad.to_string()]).is_err(), "{bad}");
        }
        assert!(delete_files(&sh, &["/sdcard/Download/a.apk".to_string()]).is_ok());
        assert!(sh
            .log
            .borrow()
            .iter()
            .any(|c| c == "rm -f -- '/sdcard/Download/a.apk' 2>&1"));
    }

    #[test]
    fn parses_diskstats() {
        let out = "App Size: 1\nPackage Names: [\"com.a\",\"com.b\"]\nApp Sizes: [10,20]\n\
                   App Data Sizes: [5,100]\nCache Sizes: [1,50]\n";
        let sh = MockShell::with(&[("dumpsys diskstats", out)]);
        let list = app_sizes(&sh);
        assert_eq!(list[0].package, "com.b");
        assert_eq!((list[0].total_bytes(), list[0].cache_bytes), (120, 50));
        assert!(parse_diskstats("Package Names: [\"a\"]\nApp Sizes: []\n").is_empty());
    }
}
