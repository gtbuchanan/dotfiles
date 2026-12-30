//! Runs the built `dsc-fs manifest`, whose output dsc discovers every bundled type by.

#[test]
fn prints_every_bundled_types_manifest() {
    dotfiles_dsc_resource::assert_manifest!(env!("CARGO_BIN_EXE_dsc-fs"));
}
