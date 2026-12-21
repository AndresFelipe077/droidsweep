//! Human-readable formatting helpers.

/// Formats a size in kibibytes as `KB`, `MB` or `GB`.
pub fn human_kb(kb: u64) -> String {
    let kb = kb as f64;
    if kb >= 1024.0 * 1024.0 {
        format!("{:.2} GB", kb / 1024.0 / 1024.0)
    } else if kb >= 1024.0 {
        format!("{:.1} MB", kb / 1024.0)
    } else {
        format!("{kb:.0} KB")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_units() {
        assert_eq!(human_kb(0), "0 KB");
        assert_eq!(human_kb(512), "512 KB");
        assert_eq!(human_kb(1536), "1.5 MB");
        assert_eq!(human_kb(3 * 1024 * 1024), "3.00 GB");
    }
}
