//! Reading a sums file, as releases publish beside their assets.

/// The lowercase sha256 that the sums file `text` publishes for `name`.
#[must_use]
pub fn lookup(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let digest = fields.next()?;
        let file = fields.next()?;
        let file = file.strip_prefix('*').unwrap_or(file);
        let file = file.strip_prefix("./").unwrap_or(file);
        (file == name).then(|| digest.to_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::lookup;

    #[test]
    fn finds_the_named_file_s_digest() {
        let text = "aa11  gt-linux-amd64\nbb22  gt-linux-arm64\n";
        assert_eq!(lookup(text, "gt-linux-arm64").as_deref(), Some("bb22"));
    }

    #[test]
    fn reads_sha256sum_s_binary_mode_marker() {
        assert_eq!(lookup("bb22 *gt\n", "gt").as_deref(), Some("bb22"));
    }

    #[test]
    fn drops_a_leading_dot_slash() {
        assert_eq!(lookup("bb22  ./gt\n", "gt").as_deref(), Some("bb22"));
    }

    #[test]
    fn lowercases_the_digest() {
        assert_eq!(lookup("BB22  gt\n", "gt").as_deref(), Some("bb22"));
    }

    #[test]
    fn reads_crlf_line_endings() {
        assert_eq!(lookup("bb22  gt\r\n", "gt").as_deref(), Some("bb22"));
    }

    #[test]
    fn ignores_a_file_whose_name_extends_the_one_asked_for() {
        assert_eq!(lookup("aa11  gt-musl\n", "gt"), None);
    }
}
