use dotfiles_termux::{DEFAULT_PREFIX, bin, prefix_from};
use std::path::PathBuf;

#[test]
fn prefers_termux_prefix() {
    assert_eq!(
        prefix_from(Some("/termux".into()), Some("/plain".into())),
        PathBuf::from("/termux"),
    );
}

#[test]
fn falls_back_to_prefix() {
    assert_eq!(
        prefix_from(None, Some("/plain".into())),
        PathBuf::from("/plain")
    );
}

#[test]
fn falls_back_to_termux_default_path() {
    assert_eq!(prefix_from(None, None), PathBuf::from(DEFAULT_PREFIX));
}

#[test]
fn skips_an_empty_termux_prefix() {
    assert_eq!(
        prefix_from(Some("".into()), Some("/plain".into())),
        PathBuf::from("/plain"),
    );
}

#[test]
fn names_an_executable_in_the_prefix_bin() {
    assert_eq!(
        bin(&PathBuf::from("/termux"), "docker"),
        PathBuf::from("/termux/bin/docker"),
    );
}
