//! Runs the built `dsc-claude-mcp-server` against a Claude config in a
//! sandbox and a stub `claude` on PATH: what the binary wires together,
//! while the library's tests drive each decision through a fake Claude.

use gtbuchanan_test_utils::Sandbox;
use std::process::{Command, Output};

const INSTANCE: &str = r#"{"name":"docs","server":{"type":"http","url":"https://x"}}"#;

const HELD: &str = r#"{"mcpServers":{"docs":{"type":"http","url":"https://x"}}}"#;

/// Runs `operation` on `INSTANCE` with Claude's config dir at `config_dir`
/// under the sandbox, its home directory at `home`, and `bin` first on PATH.
fn run_with(sandbox: &Sandbox, operation: &str, config_dir: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dsc-claude-mcp-server"));
    command
        .args([operation, "--input", INSTANCE])
        .env("PATH", sandbox.path_with("bin"))
        .env("HOME", sandbox.root().join("home"))
        .env("USERPROFILE", sandbox.root().join("home"));
    match config_dir {
        Some(dir) => command.env("CLAUDE_CONFIG_DIR", sandbox.root().join(dir)),
        None => command.env_remove("CLAUDE_CONFIG_DIR"),
    };
    sandbox.output(&mut command)
}

fn run(sandbox: &Sandbox, operation: &str) -> Output {
    run_with(sandbox, operation, Some("config"))
}

/// A sandbox whose config dir holds `contents` as Claude's config.
fn holding(contents: &str) -> Sandbox {
    let sandbox = Sandbox::new();
    write(&sandbox, "config/.claude.json", contents);
    sandbox
}

fn write(sandbox: &Sandbox, relative: &str, contents: &str) {
    let path = sandbox.root().join(relative);
    std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
    std::fs::write(path, contents).expect("the config written");
}

#[test]
fn tests_a_server_held_in_claude_config_dir_as_in_state() {
    let sandbox = holding(HELD);

    let output = run(&sandbox, "test");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn reads_the_config_from_home_without_claude_config_dir() {
    let sandbox = Sandbox::new();
    write(&sandbox, "home/.claude.json", HELD);

    let output = run_with(&sandbox, "test", None);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_inDesiredState":true"#), "{stdout}");
}

#[test]
fn gets_no_server_without_a_config_file() {
    let sandbox = Sandbox::new();

    let output = run(&sandbox, "get");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(r#""_exist":false"#), "{stdout}");
}

#[test]
fn asks_claude_to_add_a_missing_server() {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/claude", "");

    let _ = run(&sandbox, "set");

    assert_eq!(
        sandbox.recorded_args("bin/claude"),
        Some(
            [
                "mcp",
                "add-json",
                "--scope",
                "user",
                "docs",
                r#"{"type":"http","url":"https://x"}"#
            ]
            .map(str::to_owned)
            .to_vec()
        )
    );
}

#[test]
fn reports_claude_failing() {
    let sandbox = Sandbox::new();
    let _ = sandbox.failing_stub("bin/claude", 1);

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some(
            r#"dsc-claude-mcp-server: claude mcp add-json --scope user docs {"type":"http","url":"https://x"} failed: "#
        ),
        "{stderr}"
    );
}

#[test]
fn reports_no_claude_on_path() {
    let sandbox = Sandbox::new();

    let output = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_dsc-claude-mcp-server"))
            .args(["set", "--input", INSTANCE])
            .env("PATH", sandbox.root().join("bin"))
            .env("CLAUDE_CONFIG_DIR", sandbox.root().join("config")),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-claude-mcp-server: couldn't find claude: "),
        "{stderr}"
    );
}

#[test]
fn reports_a_config_that_is_not_json() {
    let sandbox = holding("{");

    let output = run(&sandbox, "get");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("dsc-claude-mcp-server: couldn't read Claude's config: "),
        "{stderr}"
    );
}

/* A directory where the config file goes can't be read as one. */
#[test]
fn reports_a_config_it_cannot_read() {
    let sandbox = Sandbox::new();
    std::fs::create_dir_all(sandbox.root().join("config/.claude.json")).expect("a directory");

    let output = run(&sandbox, "get");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let last = stderr.lines().last().unwrap_or_default();
    let config = sandbox.root().join("config").join(".claude.json");
    assert!(
        last.starts_with(&format!(
            "dsc-claude-mcp-server: couldn't read {}: ",
            config.display()
        )),
        "{stderr}"
    );
}

#[test]
fn reports_a_kept_server_without_a_definition() {
    let sandbox = Sandbox::new();

    let output = sandbox.output(
        Command::new(env!("CARGO_BIN_EXE_dsc-claude-mcp-server"))
            .args(["test", "--input", r#"{"name":"docs"}"#])
            .env("CLAUDE_CONFIG_DIR", sandbox.root().join("config")),
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-claude-mcp-server: a server to keep registered needs its definition"),
        "{stderr}"
    );
}

/* The stub succeeds without touching the config, so the server is still
 * missing once `set` has run it. */
#[test]
fn reports_claude_leaving_the_server_unregistered() {
    let sandbox = Sandbox::new();
    let _ = sandbox.answering_stub("bin/claude", "");

    let output = run(&sandbox, "set");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr.lines().last(),
        Some("dsc-claude-mcp-server: Claude doesn't hold docs as declared after registering it"),
        "{stderr}"
    );
}

#[test]
fn prints_its_manifest() {
    let sandbox = Sandbox::new();
    let output =
        sandbox.output(Command::new(env!("CARGO_BIN_EXE_dsc-claude-mcp-server")).arg("manifest"));
    let manifest: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the manifest as JSON");
    // The crate's version is redacted so a release doesn't rewrite the snapshot.
    insta::assert_json_snapshot!(manifest, {".version" => "[version]"});
}
