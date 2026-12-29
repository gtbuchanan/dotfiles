//! The built `psmux-layout snapshot`, against a psmux stub on PATH where the
//! platform can run one. What it does with the rows is covered by the unit
//! tests; these cover how it reaches the server and takes its turn.

use gtbuchanan_test_utils::Sandbox;
use std::process::Command;

fn snapshot(sandbox: &Sandbox) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_psmux-layout"));
    command
        .args(["snapshot", "--root"])
        .arg(sandbox.root().join("panes"))
        .arg("--layout")
        .arg(sandbox.root().join("layout.json"))
        .env("PATH", sandbox.root().join("bin"))
        .env("TMUX", "/tmp/psmux-37668/default,60648,0");
    command
}

#[test]
fn refuses_an_unknown_command() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_psmux-layout")).arg("save"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn refuses_an_unknown_option() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(snapshot(&sandbox).arg("--bogus"));
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn takes_an_option_joined_to_its_value() {
    let sandbox = Sandbox::new();
    let mut layout = std::ffi::OsString::from("--layout=");
    layout.push(sandbox.root().join("layout.json"));
    let output = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_psmux-layout"))
            .args(["snapshot", "--namespace=custom"])
            .arg(layout)
            .env("PATH", sandbox.root().join("bin")),
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn lists_the_commands_for_help() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(Command::new(env!("CARGO_BIN_EXE_psmux-layout")).arg("--help"));
    let help = String::from_utf8_lossy(&output.stdout);
    assert!(
        ["snapshot", "autosave", "restore"]
            .iter()
            .all(|command| help.contains(command)),
        "{help}"
    );
}

#[test]
fn writes_nothing_without_psmux() {
    let sandbox = Sandbox::new();
    let output = sandbox.output(&mut snapshot(&sandbox));
    assert!(output.status.success());
    assert!(!sandbox.exists("layout.json"));
}

#[cfg(unix)]
mod with_a_stub {
    use super::snapshot;
    use gtbuchanan_test_utils::Sandbox;

    /// A psmux stub that prints `rows` for a `list-panes` reached through
    /// `address`, the arguments ahead of the command, and fails anything
    /// else.
    fn stub(sandbox: &Sandbox, address: &str, rows: &str) {
        sandbox.stub(
            "bin/psmux",
            &format!(
                r#"case "$*" in
"{address}list-panes"*) printf '{rows}' ;;
*) exit 1 ;;
esac
"#
            ),
        );
    }

    fn session(sandbox: &Sandbox) -> Option<String> {
        let layout: serde_json::Value = serde_json::from_str(&sandbox.read("layout.json")?).ok()?;
        layout["sessions"][0]["name"].as_str().map(str::to_owned)
    }

    #[test]
    fn reaches_the_unnamed_default_server_with_a_bare_call() {
        let sandbox = Sandbox::new();
        stub(&sandbox, "", r"%%3\tmain\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(&mut snapshot(&sandbox));
        assert_eq!(session(&sandbox).as_deref(), Some("main"));
    }

    #[test]
    fn reaches_a_named_server_with_dash_l() {
        let sandbox = Sandbox::new();
        stub(&sandbox, "-L custom ", r"%%9\twork\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(snapshot(&sandbox).env("TMUX", "/tmp/psmux-37668/custom,60648,0"));
        assert_eq!(session(&sandbox).as_deref(), Some("work"));
    }

    #[test]
    fn reaches_the_server_a_namespace_names_without_tmux() {
        let sandbox = Sandbox::new();
        stub(&sandbox, "-L custom ", r"%%9\twork\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(
            snapshot(&sandbox)
                .env_remove("TMUX")
                .args(["--namespace", "custom"]),
        );
        assert_eq!(session(&sandbox).as_deref(), Some("work"));
    }

    #[test]
    fn writes_nothing_with_neither_tmux_nor_a_namespace() {
        let sandbox = Sandbox::new();
        stub(&sandbox, "", r"%%3\tmain\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(snapshot(&sandbox).env_remove("TMUX"));
        assert!(!sandbox.exists("layout.json"));
    }

    #[test]
    fn releases_its_lock_for_the_next_snapshot() {
        let sandbox = Sandbox::new();
        stub(&sandbox, "", r"%%3\tfirst\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(&mut snapshot(&sandbox));
        stub(&sandbox, "", r"%%3\tsecond\t0\tw\t1\tL\t0\t/repo\n");
        let _ = sandbox.output(&mut snapshot(&sandbox));
        assert_eq!(session(&sandbox).as_deref(), Some("second"));
    }

    /// A `SessionEnd` and the `SessionStart` replacing it land together, so
    /// the second request often arrives while the first is reading the
    /// server. The stub makes that request from inside the first run's
    /// `list-panes`, then reports a different session to every later call,
    /// so only a rerun can leave "second" in the layout.
    #[test]
    fn takes_a_snapshot_requested_during_a_run_after_it() {
        let sandbox = Sandbox::new();
        sandbox.stub(
            "bin/psmux",
            &format!(
                r#"if [ ! -e "$SANDBOX/asked" ]; then
  : >"$SANDBOX/asked"
  "{bin}" snapshot --root "$SANDBOX/panes" --layout "$SANDBOX/layout.json"
  printf '%%3\tfirst\t0\tw\t1\tL\t0\t/repo\n'
else
  printf '%%3\tsecond\t0\tw\t1\tL\t0\t/repo\n'
fi
"#,
                bin = env!("CARGO_BIN_EXE_psmux-layout")
            ),
        );
        let _ = sandbox.output(&mut snapshot(&sandbox));
        assert_eq!(session(&sandbox).as_deref(), Some("second"));
    }
}
