//! What Termux's `gt` reads from Gitea CLI's config.

/// The servers gt is logged in to, from its `hosts.yml`: the keys of its
/// top-level `hosts` map, which are the servers' URLs.
#[must_use]
pub fn servers(hosts_yml: &str) -> Vec<String> {
    let Ok(config) = serde_norway::from_str::<serde_norway::Mapping>(hosts_yml) else {
        return Vec::new();
    };
    match config.get("hosts") {
        Some(serde_norway::Value::Mapping(hosts)) => hosts
            .keys()
            .filter_map(serde_norway::Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::servers;

    #[test]
    fn reads_each_server_url() {
        let config = "version: \"1\"\n\
                      hosts:\n    \
                      https://git.example:\n        \
                      ssh_host: git-ssh.example:443\n        \
                      users:\n            \
                      me:\n                \
                      token: x\n    \
                      https://gitea.com:\n        \
                      users:\n            \
                      other: {}\n";
        assert_eq!(
            servers(config),
            ["https://git.example", "https://gitea.com"]
        );
    }

    #[test]
    fn stops_at_the_next_top_level_key() {
        let config = "hosts:\n    https://git.example:\n        users: {}\n\
                      settings:\n    https://not.a.server:\n";
        assert_eq!(servers(config), ["https://git.example"]);
    }

    #[test]
    fn reads_nothing_outside_the_hosts_map() {
        let config = "settings:\n    https://not.a.server:\n        x: 1\n";
        assert_eq!(servers(config), Vec::<String>::new());
    }

    #[test]
    fn reads_a_quoted_server_url() {
        let config = "hosts:\n    \"https://git.example\":\n        users: {}\n";
        assert_eq!(servers(config), ["https://git.example"]);
    }

    #[test]
    fn reads_a_server_whose_line_ends_in_a_comment() {
        let config = "hosts:\n    https://git.example: # work\n        users: {}\n";
        assert_eq!(servers(config), ["https://git.example"]);
    }
}
