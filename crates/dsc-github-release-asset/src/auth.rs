//! The token the releases API is called with. Unauthenticated, GitHub allows
//! an IP 60 calls an hour, which shared CI runners exhaust.

/// The token `variable` gives, looked up as gh looks it up: `GH_TOKEN`,
/// then `GITHUB_TOKEN`. An empty one counts as unset.
pub fn token(variable: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["GH_TOKEN", "GITHUB_TOKEN"]
        .into_iter()
        .find_map(|name| variable(name).filter(|token| !token.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::token;

    fn from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        move |name| {
            pairs
                .iter()
                .find(|(each, _)| each == name)
                .map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn takes_gh_token_over_github_token() {
        assert_eq!(
            token(from(&[("GH_TOKEN", "gh"), ("GITHUB_TOKEN", "actions")])),
            Some("gh".to_owned())
        );
    }

    #[test]
    fn falls_back_to_github_token() {
        assert_eq!(
            token(from(&[("GITHUB_TOKEN", "actions")])),
            Some("actions".to_owned())
        );
    }

    #[test]
    fn passes_over_an_empty_gh_token() {
        assert_eq!(
            token(from(&[("GH_TOKEN", ""), ("GITHUB_TOKEN", "actions")])),
            Some("actions".to_owned())
        );
    }
}
