//! Persistent list of packages removed by droidsweep, so they can be restored.

use std::fs;
use std::path::{Path, PathBuf};

/// Packages removed from a device, stored one per line in a text file.
#[derive(Debug)]
pub struct Registry {
    path: PathBuf,
    packages: Vec<String>,
}

impl Registry {
    /// Default location: `$XDG_DATA_HOME/droidsweep/removed-apps.txt`.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("droidsweep").join("removed-apps.txt")
    }

    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let packages = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect();
        Self { path, packages }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn packages(&self) -> &[String] {
        &self.packages
    }

    pub fn add(&mut self, package: &str) {
        if !self.packages.iter().any(|p| p == package) {
            self.packages.push(package.to_string());
        }
    }

    pub fn remove(&mut self, package: &str) {
        self.packages.retain(|p| p != package);
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut body = self.packages.join("\n");
        if !body.is_empty() {
            body.push('\n');
        }
        fs::write(&self.path, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_without_duplicates() {
        let dir = std::env::temp_dir().join(format!("droidsweep-test-{}", std::process::id()));
        let path = dir.join("removed.txt");
        let mut reg = Registry::load(&path);
        reg.add("a.b");
        reg.add("c.d");
        reg.add("a.b");
        reg.save().unwrap();

        let mut reg = Registry::load(&path);
        assert_eq!(reg.packages(), ["a.b", "c.d"]);
        reg.remove("a.b");
        reg.save().unwrap();
        assert_eq!(Registry::load(&path).packages(), ["c.d"]);
        fs::remove_dir_all(dir).ok();
    }
}
