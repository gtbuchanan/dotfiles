//! Runs the built launcher against a sandbox: an hk stub that fails until
//! proot has fetched `HK_STUB_NEEDS` times, printing what `HK_STUB_VALIDATE`
//! holds when asked to validate; a proot stub that counts each fetch; and a
//! curl stub that answers with the headers `CURL_STUB_HEADERS` holds. Each
//! records how it ran.
#![cfg(unix)]

use dotfiles_test_utils::Sandbox;
use std::process::{Command, Output};

const MISSING: &str = "Error: Failed to load configuration\nCaused by:\n   \
                       0: HTTP fetch failed for https://localhost/p@1/p@1.zip:\n   \
                       1: error sending request";

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "home/.local/share/hk/hk",
        r#"printf '%s\n' "$*" >>"$SANDBOX/hk.calls"
printf '%s\n' "${SSL_CERT_FILE-<unset>}" >"$SANDBOX/hk.cert"
fetched=$(wc -l <"$SANDBOX/fetches" 2>/dev/null || echo 0)
[ "$fetched" -ge "${HK_STUB_NEEDS:-1}" ] && exit 0
case " $* " in *" validate "*) printf '%s\n' "${HK_STUB_VALIDATE-}" >&2 ;; esac
exit "${HK_STUB_EXIT:-3}"
"#,
    );
    sandbox.stub(
        "prefix/bin/proot",
        r#"for arg in "$@"; do printf '%s\n' "$arg"; done >"$SANDBOX/proot.args"
[ -n "${PROOT_STUB_EXIT-}" ] && exit "$PROOT_STUB_EXIT"
echo fetched >>"$SANDBOX/fetches"
"#,
    );
    sandbox.stub(
        "prefix/bin/curl",
        r#"for arg in "$@"; do printf '%s\n' "$arg"; done >"$SANDBOX/curl.args"
printf '%s' "${CURL_STUB_HEADERS-}"
"#,
    );
    sandbox
}

fn hk(sandbox: &Sandbox, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hk"));
    command
        .args(args)
        .current_dir(sandbox.root())
        .env_remove("SSL_CERT_FILE")
        .env("HOME", sandbox.root().join("home"))
        .env("TERMUX__PREFIX", sandbox.root().join("prefix"))
        .env("TMPDIR", sandbox.root().join("tmp"));
    command
}

fn run(sandbox: &Sandbox, command: &mut Command) -> Output {
    sandbox.output(command)
}

fn calls(sandbox: &Sandbox) -> Vec<String> {
    sandbox
        .read("hk.calls")
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn runs_hk_once_when_it_succeeds() {
    let sandbox = fixture();

    let _ = run(&sandbox, hk(&sandbox, &["check"]).env("HK_STUB_EXIT", "0"));

    assert_eq!(calls(&sandbox), ["check"]);
}

#[test]
fn names_termux_ca_bundle() {
    let sandbox = fixture();

    let _ = run(&sandbox, hk(&sandbox, &["check"]).env("HK_STUB_EXIT", "0"));

    assert_eq!(
        sandbox.read("hk.cert").unwrap_or_default().trim_end(),
        sandbox
            .root()
            .join("prefix/etc/tls/cert.pem")
            .display()
            .to_string()
    );
}

#[test]
fn keeps_hks_status_when_validate_names_no_package() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        hk(&sandbox, &["check"]).env("HK_STUB_VALIDATE", "Error: hk.pkl:3: unexpected token"),
    );

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn fetches_a_missing_package_by_validating_under_proot() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["check"]).env("HK_STUB_VALIDATE", MISSING),
    );

    let args = sandbox.read("proot.args").unwrap_or_default();
    /* The launcher reads its directory back from the OS, which resolves
     * symlinks such as macOS's /var. */
    let root = std::fs::canonicalize(sandbox.root())
        .unwrap()
        .display()
        .to_string();
    assert_eq!(
        args.lines().rev().take(3).collect::<Vec<_>>(),
        ["validate", root.as_str(), "--cd"]
    );
}

#[test]
fn retries_hk_once_the_package_is_fetched() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        hk(&sandbox, &["check"]).env("HK_STUB_VALIDATE", MISSING),
    );

    assert_eq!(
        (output.status.code(), calls(&sandbox).last().cloned()),
        (Some(0), Some("check".to_owned()))
    );
}

#[test]
fn keeps_hks_status_when_the_fetch_fails() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        hk(&sandbox, &["check"])
            .env("HK_STUB_VALIDATE", MISSING)
            .env("PROOT_STUB_EXIT", "1"),
    );

    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn validates_the_tree_cd_names() {
    let sandbox = fixture();
    let tree = sandbox.root().join("tree");
    std::fs::create_dir_all(&tree).unwrap();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["--cd", &tree.display().to_string(), "check"])
            .env("HK_STUB_VALIDATE", "no package"),
    );

    assert_eq!(
        calls(&sandbox).get(1).cloned(),
        Some(format!("--cd {} validate", tree.display()))
    );
}

fn fetches(sandbox: &Sandbox) -> usize {
    sandbox.read("fetches").unwrap_or_default().lines().count()
}

#[test]
fn follows_the_packages_redirects_with_curl() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["check"]).env("HK_STUB_VALIDATE", MISSING),
    );

    assert_eq!(
        sandbox.read("curl.args").unwrap_or_default().lines().last(),
        Some("https://localhost/p@1/p@1.zip")
    );
}

#[test]
fn maps_each_host_the_package_redirects_to() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["check"])
            .env("HK_STUB_VALIDATE", MISSING)
            .env(
                "CURL_STUB_HEADERS",
                "HTTP/2 302\r\nlocation: https://127.0.0.1/p.zip\r\n\r\n",
            ),
    );

    let hosts = sandbox.read("tmp/dotfiles-hosts/hk").unwrap_or_default();
    assert!(
        hosts.lines().any(|line| line == "127.0.0.1 127.0.0.1"),
        "{hosts}"
    );
}

#[test]
fn fetches_again_while_a_package_is_still_missing() {
    let sandbox = fixture();

    let output = run(
        &sandbox,
        hk(&sandbox, &["check"])
            .env("HK_STUB_VALIDATE", MISSING)
            .env("HK_STUB_NEEDS", "2"),
    );

    assert_eq!((output.status.code(), fetches(&sandbox)), (Some(0), 2));
}

#[test]
fn stops_fetching_after_five_rounds() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["check"])
            .env("HK_STUB_VALIDATE", MISSING)
            .env("HK_STUB_NEEDS", "99"),
    );

    assert_eq!(fetches(&sandbox), 5);
}

#[test]
fn keeps_hks_status_when_its_directory_is_gone() {
    let sandbox = fixture();
    let mut command = hk(&sandbox, &[]);
    let launcher = command.get_program().to_owned();
    command
        .env("HK_STUB_VALIDATE", MISSING)
        .env("LAUNCHER", launcher);
    let mut shell = Command::new("sh");
    shell
        .args([
            "-c",
            r#"mkdir gone && cd gone && rmdir ../gone && exec "$LAUNCHER" check"#,
        ])
        .current_dir(sandbox.root())
        .envs(
            command
                .get_envs()
                .filter_map(|(key, value)| Some((key, value?))),
        );

    let output = run(&sandbox, &mut shell);

    assert_eq!(
        (output.status.code(), calls(&sandbox)),
        (Some(3), vec!["check".to_owned()])
    );
}

#[test]
fn reruns_nothing_when_validate_names_no_package() {
    let sandbox = fixture();

    let _ = run(
        &sandbox,
        hk(&sandbox, &["check"]).env("HK_STUB_VALIDATE", "Error: hk.pkl:3: unexpected token"),
    );

    assert_eq!(calls(&sandbox).len(), 2);
}
