//! What Termux's `hass-cli` hands the tool: hass-cli reads its server and
//! token from the environment on every run and has no config file.

/// The environment that points hass-cli at the server at `address`, with
/// `token`.
#[must_use]
pub fn environment(address: &str, token: &str) -> [(&'static str, String); 2] {
    [
        ("HASS_SERVER", address.to_owned()),
        ("HASS_TOKEN", token.to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::environment;

    #[test]
    fn hands_hass_cli_the_server_and_the_token() {
        assert_eq!(
            environment("https://home.example", "t0k"),
            [
                ("HASS_SERVER", "https://home.example".to_owned()),
                ("HASS_TOKEN", "t0k".to_owned()),
            ]
        );
    }
}
