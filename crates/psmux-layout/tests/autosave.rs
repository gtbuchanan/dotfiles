//! The built `psmux-layout autosave`, against a psmux stub on PATH. What
//! the loop does each tick is covered by the unit tests; these cover the one
//! instance per server and the loop's end.
#![cfg(unix)]

use gtbuchanan_test_utils::Sandbox;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// A psmux stub for a server that answers `ls` while `$SANDBOX/alive`
/// exists, and lists one pane in a session named `main` on the server
/// `address` reaches.
fn stub(sandbox: &Sandbox, address: &str) {
    sandbox.stub(
        "bin/psmux",
        &format!(
            r#"[ -e "$SANDBOX/alive" ] || exit 1
case "$*" in
"{address}ls") ;;
"{address}list-panes"*) printf '%%3\tmain\t0\tw\t1\tL\t0\t/repo\n' ;;
*) exit 1 ;;
esac
"#
        ),
    );
}

fn alive(sandbox: &Sandbox) {
    std::fs::write(sandbox.root().join("alive"), "").unwrap();
}

fn autosave(sandbox: &Sandbox) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_psmux-layout"));
    command
        .args(["autosave", "--interval", "0.05", "--root"])
        .arg(sandbox.root().join("panes"))
        .arg("--layout")
        .arg(sandbox.root().join("layout.json"))
        .env("PATH", sandbox.root().join("bin"))
        .env("SANDBOX", sandbox.root())
        .env_remove("TMUX")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// A running loop, killed when dropped so a test that fails mid-way leaves
/// nothing behind.
struct Loop(Child);

impl Loop {
    fn start(sandbox: &Sandbox, command: &mut Command) -> Self {
        Self(sandbox.spawning(|| command.spawn().unwrap()))
    }

    /// The loop's exit status, if it exits within five seconds.
    fn exits(&mut self) -> Option<ExitStatus> {
        until(|| self.0.try_wait().ok().flatten())
    }
}

impl Drop for Loop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Polls `check` for up to five seconds, so a slow host delays a test
/// rather than failing it, while a loop that never gets there still does.
fn until<T>(mut check: impl FnMut() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(found) = check() {
            return Some(found);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn session(sandbox: &Sandbox) -> Option<String> {
    let layout: serde_json::Value = serde_json::from_str(&sandbox.read("layout.json")?).ok()?;
    layout["sessions"][0]["name"].as_str().map(str::to_owned)
}

#[test]
fn snapshots_while_the_server_lives() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    alive(&sandbox);
    let _loop = Loop::start(&sandbox, &mut autosave(&sandbox));
    assert_eq!(until(|| session(&sandbox)).as_deref(), Some("main"));
}

#[test]
fn snapshots_the_server_its_namespace_names() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "-L custom ");
    alive(&sandbox);
    let _loop = Loop::start(&sandbox, autosave(&sandbox).args(["--namespace", "custom"]));
    assert_eq!(until(|| session(&sandbox)).as_deref(), Some("main"));
}

#[test]
fn exits_once_the_server_has_gone() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    let mut running = Loop::start(&sandbox, &mut autosave(&sandbox));
    assert!(running.exits().is_some_and(|status| status.success()));
}

#[test]
fn stands_down_while_another_instance_runs() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    alive(&sandbox);
    let _first = Loop::start(&sandbox, &mut autosave(&sandbox));
    until(|| session(&sandbox));
    let mut second = Loop::start(&sandbox, &mut autosave(&sandbox));
    assert!(second.exits().is_some_and(|status| status.success()));
}

#[test]
fn starts_once_the_previous_instance_has_gone() {
    let sandbox = Sandbox::new();
    stub(&sandbox, "");
    alive(&sandbox);
    let first = Loop::start(&sandbox, &mut autosave(&sandbox));
    until(|| session(&sandbox));
    drop(first);
    std::fs::remove_file(sandbox.root().join("layout.json")).unwrap();
    let _second = Loop::start(&sandbox, &mut autosave(&sandbox));
    assert_eq!(until(|| session(&sandbox)).as_deref(), Some("main"));
}
