//! What Termux's `gh stack` reads from gh's config.

/// The hosts gh-stack reaches for the servers gh is logged in to, from gh's
/// `hosts.yml`, whose top-level keys are those servers.
#[must_use]
pub fn hosts(hosts_yml: &str) -> Vec<String> {
    let Ok(config) = serde_norway::from_str::<serde_norway::Mapping>(hosts_yml) else {
        return Vec::new();
    };
    config
        .keys()
        .filter_map(serde_norway::Value::as_str)
        .flat_map(|server| {
            /* GitHub serves its API from a host of its own; Enterprise
             * serves it under the server's. */
            let api = (server == "github.com").then(|| format!("api.{server}"));
            std::iter::once(server.to_owned()).chain(api)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::hosts;

    #[test]
    fn reads_each_server() {
        let config = "ghe.example:\n    user: me\n    oauth_token: x\n";
        assert_eq!(hosts(config), ["ghe.example"]);
    }

    #[test]
    fn adds_the_api_host_for_github() {
        let config = "github.com:\n    users:\n        me:\n            oauth_token: x\n";
        assert_eq!(hosts(config), ["github.com", "api.github.com"]);
    }

    #[test]
    fn reads_nothing_from_an_empty_config() {
        assert_eq!(hosts(""), Vec::<String>::new());
    }

    #[test]
    fn reads_a_quoted_server() {
        let config = "\"ghe.example\":\n    user: me\n";
        assert_eq!(hosts(config), ["ghe.example"]);
    }

    #[test]
    fn reads_a_server_whose_line_ends_in_a_comment() {
        let config = "ghe.example: # work\n    user: me\n";
        assert_eq!(hosts(config), ["ghe.example"]);
    }
}
