//! What the `hass-cli` wrapper hands the tool: hass-cli reads its server and
//! token from the environment on every run and has no config file.

use std::path::PathBuf;

/// The installed hass-cli that `mise which hass-cli` printed, or `None` when
/// it printed nothing.
///
/// Windows runs this rather than mise's shim. The shim dispatches through
/// `mise x`, which finds hass-cli by name on a PATH that mise's own config
/// leads with `~/.local/bin/wrappers`, so it would start this wrapper again.
#[must_use]
pub fn installed(which: &[u8]) -> Option<PathBuf> {
    let path = String::from_utf8_lossy(which).trim().to_owned();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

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
    fn takes_the_path_mise_printed_without_its_line_ending() {
        assert_eq!(
            super::installed(b"C:\\mise\\installs\\hass-cli.exe\r\n"),
            Some(std::path::PathBuf::from(r"C:\mise\installs\hass-cli.exe"))
        );
    }

    #[test]
    fn has_no_path_when_mise_printed_none() {
        assert_eq!(super::installed(b"\n"), None);
    }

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
