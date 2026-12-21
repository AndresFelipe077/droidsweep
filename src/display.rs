//! Screen refresh rate: smooth (e.g. 90 Hz) or battery saving (60 Hz).

use crate::shell::Shell;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshRate {
    /// The rate the user chose, in Hz.
    pub current: u32,
    /// Rates the panel offers (60 and up), ascending.
    pub supported: Vec<u32>,
}

/// Reads the chosen and supported refresh rates.
pub fn refresh_rate(sh: &impl Shell) -> RefreshRate {
    let out = sh.run(
        "settings get secure user_refresh_rate; settings get system peak_refresh_rate; \
         dumpsys display | grep -m1 -o 'supportedRefreshRates \\[[^]]*\\]'",
    );
    let mut lines = out.lines().map(str::trim);
    let parse = |s: Option<&str>| s.and_then(|v| v.parse::<f32>().ok()).map(|v| v.round() as u32);
    let user = parse(lines.next());
    let peak = parse(lines.next());
    let mut supported: Vec<u32> = lines
        .next()
        .and_then(|l| l.split_once('['))
        .map(|(_, rest)| {
            rest.trim_end_matches(']')
                .split(',')
                .filter_map(|v| v.trim().parse::<f32>().ok())
                .map(|v| v.round() as u32)
                .filter(|v| *v >= 60)
                .collect()
        })
        .unwrap_or_default();
    // Some panels report modes the settings never use (e.g. 120 on a 90 Hz screen): cap at the peak.
    let max = peak.or(user).unwrap_or(60).max(60);
    supported.retain(|v| *v <= max);
    if !supported.contains(&60) {
        supported.push(60);
    }
    supported.sort_unstable();
    supported.dedup();
    RefreshRate {
        current: user.or(peak).unwrap_or(60),
        supported,
    }
}

/// Sets the refresh rate (must be one of [`RefreshRate::supported`]).
pub fn set_refresh_rate(sh: &impl Shell, hz: u32) -> Result<()> {
    let info = refresh_rate(sh);
    if !info.supported.contains(&hz) {
        return Err(Error::CommandFailed(format!(
            "{hz} Hz no está disponible en esta pantalla"
        )));
    }
    // HyperOS/MIUI reads `user_refresh_rate`; AOSP reads `peak_refresh_rate`/`min_refresh_rate`.
    let out = sh.run(&format!(
        "settings put secure user_refresh_rate {hz}; settings put secure miui_refresh_rate {hz}; \
         settings put system peak_refresh_rate {hz}.0; settings put system min_refresh_rate {hz}.0"
    ));
    if out.contains("Exception") {
        return Err(Error::PermissionDenied(
            "activa \"Depuración USB (ajustes de seguridad)\" en Opciones de desarrollador".into(),
        ));
    }
    if refresh_rate(sh).current == hz {
        Ok(())
    } else {
        Err(Error::CommandFailed("la pantalla no aplicó el cambio".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::mock::MockShell;

    #[test]
    fn reads_rates_and_caps_at_the_peak() {
        let sh = MockShell::with(&[(
            "settings get",
            "90\n90\nsupportedRefreshRates [120.00001, 90.0, 60.0]\n",
        )]);
        let r = refresh_rate(&sh);
        assert_eq!(
            r,
            RefreshRate {
                current: 90,
                supported: vec![60, 90]
            }
        );
    }

    #[test]
    fn rejects_unsupported_rates() {
        let sh = MockShell::with(&[("settings get", "60\nnull\nsupportedRefreshRates [60.0]\n")]);
        assert!(set_refresh_rate(&sh, 90).is_err());
        assert!(set_refresh_rate(&sh, 60).is_ok());
    }
}
