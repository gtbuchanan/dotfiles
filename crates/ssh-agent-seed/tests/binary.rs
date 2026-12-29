//! Runs the built binary against stubs for bw, the bw wrapper's `session
//! key` and ssh-add, so no vault or agent is reached and no fingerprint is
//! asked for. Choosing the keys is tested in the library; these cover what
//! crosses the process boundary: what ssh-add is handed, and the exit status.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

/* The wrapper prints a session unless `LOCKED` is set. bw prints `items` for
 * a listing. ssh-add appends its arguments, the session it saw and the key
 * it read, one record per call, refuses a key containing `REFUSE`, and
 * reports a key it took on stdout. */
fn sandbox(items: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    sandbox.stub(
        "home/.local/bin/wrappers/bw",
        "[ -z \"${LOCKED-}\" ] || exit 1\nprintf s3ss\n",
    );
    sandbox.stub(
        "bin/bw",
        &format!("[ \"$1\" = list ] || exit 0\nprintf '%s' '{items}'\n"),
    );
    sandbox.stub(
        "bin/ssh-add",
        r#"key=$(cat; printf .)
printf '%s|%s|%s\n' "$*" "${BW_SESSION-<unset>}" "${key%.}" >>"$SANDBOX/ssh-add.calls"
case "$key" in *REFUSE*) exit 1 ;; esac
echo 'Identity added: (stdin)'
"#,
    );
    sandbox
}

fn key_items(keys: &[&str]) -> String {
    let items: Vec<String> = keys
        .iter()
        .map(|key| format!(r#"{{"type":5,"sshKey":{{"privateKey":"{key}"}}}}"#))
        .collect();
    format!("[{}]", items.join(","))
}

fn run(sandbox: &Sandbox, envs: &[(&str, &str)]) -> Output {
    sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_ssh-agent-seed"))
            .env("HOME", sandbox.root().join("home"))
            .env("PATH", sandbox.path_with("bin"))
            .env_remove("BW_SESSION")
            .envs(envs.iter().copied()),
    )
}

fn ssh_add_calls(sandbox: &Sandbox) -> Vec<String> {
    sandbox
        .read("ssh-add.calls")
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn streams_each_key_to_ssh_add_on_stdin() {
    let sandbox = sandbox(&key_items(&["KEY1", "KEY2"]));
    let _ = run(&sandbox, &[]);
    assert_eq!(
        ssh_add_calls(&sandbox),
        ["-|<unset>|KEY1", "", "-|<unset>|KEY2", ""]
    );
}

#[test]
fn ends_a_key_with_the_newline_ssh_add_needs() {
    /* OpenSSH rejects a key file whose last line isn't terminated, and the
     * vault keeps the key as typed or pasted. */
    let sandbox = sandbox(&key_items(&["KEY"]));
    let _ = run(&sandbox, &[]);
    assert_eq!(
        sandbox.read("ssh-add.calls").as_deref(),
        Some("-|<unset>|KEY\n\n")
    );
}

#[test]
fn keeps_the_newline_a_key_already_ends_with() {
    let sandbox = sandbox(&key_items(&["KEY\\n"]));
    let _ = run(&sandbox, &[]);
    assert_eq!(
        sandbox.read("ssh-add.calls").as_deref(),
        Some("-|<unset>|KEY\n\n")
    );
}

#[test]
fn succeeds_when_a_key_loads() {
    let sandbox = sandbox(&key_items(&["KEY"]));
    let output = run(&sandbox, &[]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn succeeds_when_a_key_loads_after_one_is_refused() {
    let sandbox = sandbox(&key_items(&["REFUSE", "KEY"]));
    let output = run(&sandbox, &[]);
    assert!(output.status.success(), "{output:?}");
}

#[test]
fn fails_when_every_key_is_refused() {
    let sandbox = sandbox(&key_items(&["REFUSE"]));
    let output = run(&sandbox, &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn says_why_a_key_did_not_load() {
    let sandbox = sandbox(&key_items(&["REFUSE", "KEY"]));
    let output = run(&sandbox, &[]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("ssh-agent-seed: ssh-add refused a key"),
        "{output:?}"
    );
}

#[test]
fn fails_when_no_item_holds_a_key() {
    let sandbox = sandbox(r#"[{"type":1,"name":"login"}]"#);
    let output = run(&sandbox, &[]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn says_why_when_no_item_holds_a_key() {
    let sandbox = sandbox("[]");
    let output = run(&sandbox, &[]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("no vault item holds an SSH private key"),
        "{output:?}"
    );
}

#[test]
fn fails_when_the_vault_does_not_unlock() {
    let sandbox = sandbox(&key_items(&["KEY"]));
    let output = run(&sandbox, &[("LOCKED", "1")]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn runs_no_ssh_add_when_the_vault_does_not_unlock() {
    let sandbox = sandbox(&key_items(&["KEY"]));
    let _ = run(&sandbox, &[("LOCKED", "1")]);
    assert_eq!(sandbox.read("ssh-add.calls"), None);
}

#[test]
fn writes_nothing_to_stdout() {
    /* start_agent() runs in the shell of every ssh wrapper, whose stdout may
     * be a pipe the caller parses. */
    let sandbox = sandbox(&key_items(&["KEY"]));
    let output = run(&sandbox, &[]);
    assert!(output.stdout.is_empty(), "{output:?}");
}
