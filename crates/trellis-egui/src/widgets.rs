//! Small helpers both programs had (homology#68): a long name cut in the middle, a size in bytes as
//! people write it.

/// `name` in `keep` characters: its start, … and its end, so the end that tells files apart
/// (a number, the suffix) stays.
pub fn middle_cut(name: &str, keep: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= keep {
        return name.to_string();
    }
    let tail = keep * 3 / 5;
    let head = keep.saturating_sub(tail + 1);
    chars[..head].iter().chain(std::iter::once(&'…')).chain(&chars[chars.len() - tail..]).collect()
}

/// A size for people: B, KB, MB, GB, TB (powers of 1024), one decimal past bytes.
pub fn size_text(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_write_them() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(2048), "2.0 KB");
        assert_eq!(size_text(5 * 1_048_576), "5.0 MB");
        assert_eq!(size_text(3 * 1_073_741_824 / 2), "1.5 GB");
        assert_eq!(size_text(u64::MAX), "16777216.0 TB");
    }

    #[test]
    fn a_long_name_keeps_its_start_and_its_end() {
        assert_eq!(middle_cut("short.txt", 20), "short.txt");
        assert_eq!(middle_cut("a-very-long-file-name-0042.png", 15), "a-ver…-0042.png");
        assert_eq!(middle_cut("中文文件名很长很长很长.txt", 8).chars().count(), 8);
    }
}
