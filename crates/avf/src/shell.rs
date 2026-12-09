//! Quoting for the shell commands avf sends to the VM.

/// `word` quoted for a POSIX shell, left bare when nothing in it is special.
pub fn quote(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "%+,-./:=@_".contains(c);
    if !word.is_empty() && word.chars().all(plain) {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn leaves_a_plain_word_bare() {
        assert_eq!(quote("/home/me/code"), "/home/me/code");
    }

    #[test]
    fn quotes_a_word_holding_a_space() {
        assert_eq!(quote("a b"), "'a b'");
    }

    #[test]
    fn quotes_an_empty_word() {
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn escapes_a_quote_inside_a_word() {
        assert_eq!(quote("it's"), r"'it'\''s'");
    }
}
