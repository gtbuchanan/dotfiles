//! Embeds a Windows manifest in the askpass: the host-key question is a task
//! dialog, which exists only in Common Controls v6, and the manifest is how
//! a program asks for v6. It also declares per-monitor DPI awareness, so the
//! dialogs aren't drawn blurry on a scaled display. Other targets embed
//! nothing.

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("Dotfiles.SshAskpass"))
            .expect("the manifest embedded");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
