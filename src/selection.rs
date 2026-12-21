//! Parsing of user selections such as `1,3,5-8` or `todos`.

/// Returns sorted, deduplicated zero-based indices for a 1-based selection.
///
/// Accepts numbers and ranges separated by commas or spaces, or `todos`/`all`/`*`.
/// Out-of-range entries are ignored.
pub fn parse_selection(input: &str, max: usize) -> Vec<usize> {
    let input = input.trim().to_lowercase();
    if matches!(input.as_str(), "todos" | "todas" | "t" | "all" | "*") {
        return (0..max).collect();
    }
    let in_range = |i: usize| (1..=max).contains(&i);
    let mut out = vec![];
    for part in input.split([',', ' ']).filter(|p| !p.is_empty()) {
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<usize>(), b.trim().parse::<usize>()) {
                out.extend((a..=b).filter(|&i| in_range(i)).map(|i| i - 1));
            }
        } else if let Ok(i) = part.parse::<usize>() {
            if in_range(i) {
                out.push(i - 1);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers_and_ranges() {
        assert_eq!(parse_selection("1-3,9, 13 14", 20), vec![0, 1, 2, 8, 12, 13]);
    }

    #[test]
    fn selects_all() {
        assert_eq!(parse_selection("todos", 3), vec![0, 1, 2]);
        assert_eq!(parse_selection("ALL", 2), vec![0, 1]);
    }

    #[test]
    fn ignores_invalid_and_out_of_range() {
        assert_eq!(parse_selection("0,2,99,abc,3-1,2", 5), vec![1]);
        assert!(parse_selection("", 5).is_empty());
    }
}
