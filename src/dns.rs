//! System-wide ad blocking through Android's Private DNS (DNS-over-TLS).
//!
//! Setting a filtering resolver blocks ads and trackers in every app and browser,
//! saving data and some battery. It is a reversible setting: callers should keep
//! the previous [`DnsMode`] so the user can go back to it.

use crate::shell::Shell;
use crate::{Error, Result};

/// A filtering DNS provider droidsweep offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Provider {
    /// Stable identifier used by the CLI and the agent.
    pub id: &'static str,
    pub name: &'static str,
    pub hostname: &'static str,
    /// What it blocks (Spanish).
    pub blocks: &'static str,
}

pub const PROVIDERS: &[Provider] = &[
    Provider {
        id: "adguard",
        name: "AdGuard",
        hostname: "dns.adguard-dns.com",
        blocks: "anuncios y rastreadores",
    },
    Provider {
        id: "adguard-familia",
        name: "AdGuard Familiar",
        hostname: "family.adguard-dns.com",
        blocks: "anuncios, rastreadores y contenido para adultos",
    },
    Provider {
        id: "mullvad",
        name: "Mullvad",
        hostname: "adblock.dns.mullvad.net",
        blocks: "anuncios y rastreadores, sin guardar registros",
    },
];

/// Well-known resolvers that are not in [`PROVIDERS`], to describe the current setting.
const KNOWN: &[(&str, &str)] = &[
    (
        "family-filter-dns.cleanbrowsing.org",
        "CleanBrowsing Familiar (contenido para adultos)",
    ),
    (
        "adult-filter-dns.cleanbrowsing.org",
        "CleanBrowsing Adultos (contenido para adultos)",
    ),
    (
        "security-filter-dns.cleanbrowsing.org",
        "CleanBrowsing Seguridad (malware)",
    ),
    ("one.one.one.one", "Cloudflare 1.1.1.1 (sin filtro)"),
    (
        "1dot1dot1dot1.cloudflare-dns.com",
        "Cloudflare 1.1.1.1 (sin filtro)",
    ),
    (
        "family.cloudflare-dns.com",
        "Cloudflare Familiar (malware y adultos)",
    ),
    ("dns.google", "Google DNS (sin filtro)"),
    ("unfiltered.adguard-dns.com", "AdGuard sin filtro"),
    (
        "family.dns.mullvad.net",
        "Mullvad Familiar (anuncios, rastreadores y adultos)",
    ),
];

/// Android's Private DNS setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsMode {
    /// Private DNS disabled.
    Off,
    /// "Automatic": DNS-over-TLS when the network's resolver supports it (Android's default).
    Automatic,
    /// A specific DNS-over-TLS resolver.
    Hostname(String),
}

impl DnsMode {
    /// Parses `off`, `auto`/`automatic` or a hostname.
    pub fn parse(value: &str) -> Result<Self> {
        match value.trim() {
            "off" => Ok(DnsMode::Off),
            "auto" | "automatic" | "opportunistic" => Ok(DnsMode::Automatic),
            host => {
                validate_hostname(host)?;
                Ok(DnsMode::Hostname(host.to_lowercase()))
            }
        }
    }

    /// Value for the CLI/agent protocol: `off`, `auto` or the hostname.
    pub fn as_arg(&self) -> &str {
        match self {
            DnsMode::Off => "off",
            DnsMode::Automatic => "auto",
            DnsMode::Hostname(h) => h,
        }
    }

    /// The droidsweep provider in use, if any.
    pub fn provider(&self) -> Option<&'static Provider> {
        match self {
            DnsMode::Hostname(h) => PROVIDERS.iter().find(|p| p.hostname == h),
            _ => None,
        }
    }

    /// Human description (Spanish).
    pub fn describe(&self) -> String {
        match self {
            DnsMode::Off => "desactivado".to_string(),
            DnsMode::Automatic => "automático (sin bloqueo de anuncios)".to_string(),
            DnsMode::Hostname(h) => match self.provider() {
                Some(p) => format!("{}: bloquea {}", p.name, p.blocks),
                None => KNOWN
                    .iter()
                    .find(|(host, _)| host == h)
                    .map_or_else(|| h.clone(), |(_, desc)| (*desc).to_string()),
            },
        }
    }
}

/// Current Private DNS setting.
pub fn current(sh: &impl Shell) -> DnsMode {
    let out = sh.run("settings get global private_dns_mode; settings get global private_dns_specifier");
    let mut lines = out.lines().map(str::trim);
    let mode = lines.next().unwrap_or("");
    let specifier = lines.next().unwrap_or("");
    match mode {
        "off" => DnsMode::Off,
        "hostname" if !specifier.is_empty() && specifier != "null" => {
            DnsMode::Hostname(specifier.to_string())
        }
        // "opportunistic", "null" (never changed) or anything unexpected.
        _ => DnsMode::Automatic,
    }
}

/// Applies a Private DNS setting and verifies it.
pub fn apply(sh: &impl Shell, mode: &DnsMode) -> Result<()> {
    let cmd = match mode {
        DnsMode::Off => "settings put global private_dns_mode off".to_string(),
        DnsMode::Automatic => "settings put global private_dns_mode opportunistic".to_string(),
        DnsMode::Hostname(host) => {
            validate_hostname(host)?;
            format!(
                "settings put global private_dns_specifier {host} && settings put global private_dns_mode hostname"
            )
        }
    };
    let out = sh.run(&cmd);
    if out.contains("SecurityException") {
        return Err(Error::PermissionDenied(
            "activa \"Depuración USB (ajustes de seguridad)\" en Opciones de desarrollador".into(),
        ));
    }
    if &current(sh) == mode {
        Ok(())
    } else {
        Err(Error::CommandFailed(format!(
            "el teléfono no aplicó el DNS: {}",
            out.trim()
        )))
    }
}

/// Hostnames only: letters, digits, dots and hyphens (also prevents shell injection).
fn validate_hostname(host: &str) -> Result<()> {
    let valid = host.len() <= 253
        && host.contains('.')
        && !host.starts_with(['.', '-'])
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    if valid {
        Ok(())
    } else {
        Err(Error::CommandFailed(format!("nombre de DNS inválido: {host}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn reads_the_current_setting() {
        let sh = MockShell::with(&[("settings get", "hostname\nfamily-filter-dns.cleanbrowsing.org\n")]);
        let mode = current(&sh);
        assert_eq!(
            mode,
            DnsMode::Hostname("family-filter-dns.cleanbrowsing.org".into())
        );
        assert!(mode.describe().contains("CleanBrowsing Familiar"));
        assert!(mode.provider().is_none());

        let never_set = MockShell::with(&[("settings get", "null\nnull\n")]);
        assert_eq!(current(&never_set), DnsMode::Automatic);
    }

    #[test]
    fn parses_and_describes_modes() {
        assert_eq!(DnsMode::parse("auto").unwrap(), DnsMode::Automatic);
        let adguard = DnsMode::parse("dns.adguard-dns.com").unwrap();
        assert_eq!(adguard.provider().unwrap().id, "adguard");
        assert!(adguard.describe().starts_with("AdGuard"));
        assert!(DnsMode::parse("evil.com; reboot").is_err());
        assert!(DnsMode::parse("nodots").is_err());
    }

    #[test]
    fn apply_fails_when_the_setting_does_not_stick() {
        let sh = MockShell::with(&[("settings get", "opportunistic\nnull\n")]);
        assert!(apply(&sh, &DnsMode::Automatic).is_ok());
        assert!(apply(&sh, &DnsMode::Hostname("dns.adguard-dns.com".into())).is_err());
    }

    #[test]
    fn apply_reports_missing_permission() {
        let sh = MockShell::with(&[("settings put", "java.lang.SecurityException: denied")]);
        assert!(matches!(
            apply(&sh, &DnsMode::Off),
            Err(Error::PermissionDenied(_))
        ));
    }
}
