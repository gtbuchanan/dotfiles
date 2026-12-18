//! Stub commands for a [`Sandbox`]: the native stubs, which copy in this
//! crate's `test-stub` program and run on every OS, and the sh stubs, which
//! run only on Unix.

use crate::Sandbox;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The native stub program, this crate's `test-stub` binary, built once per
/// test process. Cargo builds no binary of a dependency for a dependent's
/// tests, so escargot runs the build, through Cargo and its configuration
/// like any other.
fn stub_program() -> &'static Path {
    static PROGRAM: OnceLock<PathBuf> = OnceLock::new();
    PROGRAM.get_or_init(|| {
        /* The build forks cargo, so it takes the lock every other fork here
         * does: a fork that lands while another test writes its sh stub
         * holds that stub open, and the stub's exec fails with ETXTBSY. The
         * callers take the lock only after this returns, so it isn't held
         * twice. */
        let _lock = crate::spawn_lock();
        escargot::CargoBuild::new()
            .manifest_path(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .bin("test-stub")
            .arg("--locked")
            .run()
            .expect("the test-stub binary built")
            .path()
            .to_path_buf()
    })
}

impl Sandbox {
    /// Writes an executable shell script at `relative`, creating its parent
    /// directories. Termux has no /bin/sh, so the shebang names the sh on
    /// PATH.
    ///
    /// # Panics
    ///
    /// When PATH holds no sh, or the script can't be written.
    #[cfg(unix)]
    pub fn stub(&self, relative: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;

        let sh = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
            .map(|dir| dir.join("sh"))
            .find(|candidate| candidate.is_file())
            .expect("an sh on PATH");
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let _lock = crate::spawn_lock();
        fs::write(&path, format!("#!{}\n{body}", sh.display())).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A stub at `relative` that records its arguments for
    /// [`recorded_args`](Self::recorded_args), then runs `body`. Its path,
    /// for a caller that runs it by name rather than through PATH.
    ///
    /// # Panics
    ///
    /// When the stub can't be written.
    #[cfg(unix)]
    #[must_use]
    pub fn recording_stub(&self, relative: &str, body: &str) -> PathBuf {
        /* The path is written in, since a stub may run outside the sandbox's
         * environment. The list is renamed into place, so a test polling for
         * a stub run in the background never reads it half written. */
        let path = self.root.join(relative);
        let args = path.with_added_extension("args").display().to_string();
        self.stub(
            relative,
            &format!(
                "for arg in \"$@\"; do printf '%s\\n' \"$arg\"; done >'{args}.partial'\nmv '{args}.partial' '{args}'\n{body}"
            ),
        );
        path
    }

    /// A stub at `relative` that records its arguments for
    /// [`recorded_args`](Self::recorded_args) and prints `answer` exactly,
    /// quotes and missing newline included. Its path, for a caller that runs
    /// it by name rather than through PATH.
    ///
    /// # Panics
    ///
    /// When the stub can't be written.
    #[must_use]
    pub fn answering_stub(&self, relative: &str, answer: &str) -> PathBuf {
        /* The answer is printed from a file, so no character in it needs
         * escaping. */
        self.sidecar(relative, "answer", answer);
        self.native_stub(relative)
    }

    /// A stub at `relative` that records its arguments for
    /// [`recorded_args`](Self::recorded_args), prints nothing and exits with
    /// `code`. Its path, for a caller that runs it by name rather than
    /// through PATH.
    ///
    /// # Panics
    ///
    /// When the stub can't be written.
    #[must_use]
    pub fn failing_stub(&self, relative: &str, code: u8) -> PathBuf {
        self.sidecar(relative, "exit", &code.to_string());
        self.native_stub(relative)
    }

    /// Has the native stub at `relative` print `answer` and exit 0 when run
    /// with exactly `args`, whatever it does otherwise.
    ///
    /// # Panics
    ///
    /// When the case can't be written.
    pub fn answer_when(&self, relative: &str, args: &[&str], answer: &str) {
        let case = self.case(relative, args);
        fs::write(case.join("answer"), answer).unwrap();
    }

    /// Has the native stub at `relative` print nothing and exit with `code`
    /// when run with exactly `args`, whatever it does otherwise.
    ///
    /// # Panics
    ///
    /// When the case can't be written.
    pub fn fail_when(&self, relative: &str, args: &[&str], code: u8) {
        let case = self.case(relative, args);
        fs::write(case.join("exit"), code.to_string()).unwrap();
    }

    /* A new directory under the stub's `.cases`, holding the arguments it
     * matches one per line, for the stub to fill with what it does then.
     * Numbered in the order written, which is the order the stub tries them. */
    fn case(&self, relative: &str, args: &[&str]) -> PathBuf {
        let cases = self.root.join(relative).with_added_extension("cases");
        fs::create_dir_all(&cases).unwrap();
        let case = cases.join(format!("{:04}", fs::read_dir(&cases).unwrap().count()));
        fs::create_dir(&case).unwrap();
        let list: String = args.iter().flat_map(|arg| [*arg, "\n"]).collect();
        fs::write(case.join("args"), list).unwrap();
        case
    }

    /// Writes `contents` beside the stub at `relative`, under `extension`,
    /// for the native stub program to read when it runs.
    fn sidecar(&self, relative: &str, extension: &str, contents: &str) {
        let path = self.root.join(relative).with_added_extension(extension);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    /// Copies the native stub program to `relative`, with `.exe` on Windows
    /// so it runs and is found through PATH by name. Its path.
    fn native_stub(&self, relative: &str) -> PathBuf {
        let relative = format!("{relative}{}", std::env::consts::EXE_SUFFIX);
        self.copy_executable(stub_program(), &relative);
        self.root.join(relative)
    }

    /// The arguments the `recording_stub`,
    /// [`answering_stub`](Self::answering_stub) or
    /// [`failing_stub`](Self::failing_stub) at `relative` last ran with,
    /// or `None` when it never ran.
    #[must_use]
    pub fn recorded_args(&self, relative: &str) -> Option<Vec<String>> {
        let args = fs::read_to_string(self.root.join(relative).with_added_extension("args"));
        args.ok()
            .map(|args| args.lines().map(str::to_owned).collect())
    }

    /// Has the native stub at `relative` record the environment variable
    /// `name` on each run, for [`recorded_env`](Self::recorded_env).
    ///
    /// # Panics
    ///
    /// When the list of names can't be written.
    pub fn record_env(&self, relative: &str, name: &str) {
        let path = self.root.join(relative).with_added_extension("record-env");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut names = fs::read_to_string(&path).unwrap_or_default();
        names.push_str(name);
        names.push('\n');
        fs::write(path, names).unwrap();
    }

    /// The value the native stub at `relative` last ran with for `name`, one
    /// [`record_env`](Self::record_env) asked it to record, or `None` when
    /// that run didn't have it set, or the stub never ran.
    #[must_use]
    pub fn recorded_env(&self, relative: &str, name: &str) -> Option<String> {
        let recorded = fs::read_to_string(self.root.join(relative).with_added_extension("env"));
        recorded.ok()?.lines().find_map(|line| {
            line.split_once('=')
                .filter(|(recorded, _)| *recorded == name)
                .map(|(_, value)| value.to_owned())
        })
    }

    /// The working directory the native stub at `relative` last ran in, in
    /// canonical form, since a temporary directory can sit behind a link;
    /// compare it with the canonical form of the directory expected. `None`
    /// when the stub never ran.
    #[must_use]
    pub fn recorded_cwd(&self, relative: &str) -> Option<PathBuf> {
        let cwd = fs::read_to_string(self.root.join(relative).with_added_extension("cwd")).ok()?;
        fs::canonicalize(cwd).ok()
    }

    /// How many times the [`answering_stub`](Self::answering_stub) or
    /// [`failing_stub`](Self::failing_stub) at `relative` has run, for a test
    /// that asserts a run happened or didn't, which `recorded_args` can't
    /// tell apart from an earlier run.
    #[must_use]
    pub fn runs(&self, relative: &str) -> usize {
        fs::read_to_string(self.root.join(relative).with_added_extension("runs"))
            .map_or(0, |runs| runs.lines().count())
    }
}

#[cfg(test)]
mod tests {
    use super::Sandbox;
    use std::path::Path;
    use std::process::{Command, Output};

    /// What `program` did when run with `args`, or `None` when it couldn't
    /// run at all.
    fn run(sandbox: &Sandbox, program: &Path, args: &[&str]) -> Option<Output> {
        sandbox.spawning(|| Command::new(program).args(args).output().ok())
    }

    fn stdout(output: Option<Output>) -> Option<Vec<u8>> {
        output.map(|output| output.stdout)
    }

    #[test]
    fn copies_an_executable_that_runs() {
        let sandbox = Sandbox::new();
        let from = sandbox.answering_stub("from/hello", "");
        let to = format!("to/hello{}", std::env::consts::EXE_SUFFIX);

        sandbox.copy_executable(&from, &to);

        /* The copy is a stub in its own right, recording under its own name. */
        let _ = run(&sandbox, &sandbox.root().join(to), &["ran"]);
        assert_eq!(sandbox.recorded_args("to/hello"), Some(vec!["ran".into()]));
    }

    #[test]
    fn answers_exactly_what_it_was_given() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/dialog", r#"{"text":"it's"}"#);

        assert_eq!(
            stdout(run(&sandbox, &stub, &[])).as_deref(),
            Some(&br#"{"text":"it's"}"#[..])
        );
    }

    #[test]
    fn records_each_argument_it_ran_with() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/dialog", "");

        let _ = run(&sandbox, &stub, &["text", "-i", "two words"]);

        assert_eq!(
            sandbox.recorded_args("bin/dialog"),
            Some(vec!["text".into(), "-i".into(), "two words".into()]),
        );
    }

    #[test]
    fn has_no_arguments_when_it_never_ran() {
        let sandbox = Sandbox::new();
        let _ = sandbox.answering_stub("bin/dialog", "");

        assert_eq!(sandbox.recorded_args("bin/dialog"), None);
    }

    #[test]
    fn records_a_variable_it_was_asked_for() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");
        sandbox.record_env("bin/tool", "TOOL_TOKEN");

        let _ = sandbox.spawning(|| Command::new(&stub).env("TOOL_TOKEN", "t0k").output().ok());

        assert_eq!(
            sandbox.recorded_env("bin/tool", "TOOL_TOKEN").as_deref(),
            Some("t0k")
        );
    }

    #[test]
    fn records_no_value_for_a_variable_that_was_unset() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");
        sandbox.record_env("bin/tool", "TOOL_TOKEN");

        let _ = sandbox.spawning(|| Command::new(&stub).env_remove("TOOL_TOKEN").output().ok());

        assert_eq!(sandbox.recorded_env("bin/tool", "TOOL_TOKEN"), None);
    }

    #[test]
    fn records_only_the_variables_it_was_asked_for() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");
        sandbox.record_env("bin/tool", "TOOL_TOKEN");

        let _ = sandbox.spawning(|| {
            Command::new(&stub)
                .env("TOOL_TOKEN", "t0k")
                .env("TOOL_OTHER", "x")
                .output()
                .ok()
        });

        assert_eq!(sandbox.recorded_env("bin/tool", "TOOL_OTHER"), None);
    }

    #[test]
    fn records_what_the_last_run_had() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");
        sandbox.record_env("bin/tool", "TOOL_TOKEN");

        let _ = sandbox.spawning(|| {
            Command::new(&stub).env("TOOL_TOKEN", "first").output().ok();
            Command::new(&stub).env_remove("TOOL_TOKEN").output().ok()
        });

        assert_eq!(sandbox.recorded_env("bin/tool", "TOOL_TOKEN"), None);
    }

    #[test]
    fn records_the_directory_it_ran_in() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");
        let dir = sandbox.root().join("wt");
        std::fs::create_dir(&dir).unwrap();

        let _ = sandbox.spawning(|| Command::new(&stub).current_dir(&dir).output().ok());

        assert_eq!(
            sandbox.recorded_cwd("bin/tool"),
            Some(std::fs::canonicalize(dir).unwrap())
        );
    }

    #[test]
    fn has_no_directory_when_it_never_ran() {
        let sandbox = Sandbox::new();
        let _ = sandbox.answering_stub("bin/tool", "");

        assert_eq!(sandbox.recorded_cwd("bin/tool"), None);
    }

    #[test]
    fn counts_each_run() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "");

        let _ = run(&sandbox, &stub, &[]);
        let _ = run(&sandbox, &stub, &[]);

        assert_eq!(sandbox.runs("bin/tool"), 2);
    }

    #[test]
    fn counts_no_runs_when_it_never_ran() {
        let sandbox = Sandbox::new();
        let _ = sandbox.failing_stub("bin/tool", 1);

        assert_eq!(sandbox.runs("bin/tool"), 0);
    }

    #[test]
    fn exits_with_the_code_it_was_given() {
        let sandbox = Sandbox::new();
        let stub = sandbox.failing_stub("bin/tool", 3);

        let code = run(&sandbox, &stub, &[]).and_then(|output| output.status.code());

        assert_eq!(code, Some(3));
    }

    #[test]
    fn answers_the_case_for_its_arguments() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "default");
        sandbox.answer_when("bin/tool", &["ls"], "listed");

        assert_eq!(
            stdout(run(&sandbox, &stub, &["ls"])).as_deref(),
            Some(&b"listed"[..])
        );
    }

    #[test]
    fn answers_as_usual_for_other_arguments() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "default");
        sandbox.answer_when("bin/tool", &["ls"], "listed");

        assert_eq!(
            stdout(run(&sandbox, &stub, &["ls", "-a"])).as_deref(),
            Some(&b"default"[..])
        );
    }

    #[test]
    fn succeeds_in_an_answered_case_of_a_failing_stub() {
        let sandbox = Sandbox::new();
        let stub = sandbox.failing_stub("bin/tool", 1);
        sandbox.answer_when("bin/tool", &["ls"], "listed");

        let code = run(&sandbox, &stub, &["ls"]).and_then(|output| output.status.code());

        assert_eq!(code, Some(0));
    }

    #[test]
    fn exits_with_the_code_of_a_failing_case() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "default");
        sandbox.fail_when("bin/tool", &["ls"], 3);

        let code = run(&sandbox, &stub, &["ls"]).and_then(|output| output.status.code());

        assert_eq!(code, Some(3));
    }

    #[test]
    fn prints_nothing_in_a_failing_case() {
        let sandbox = Sandbox::new();
        let stub = sandbox.answering_stub("bin/tool", "default");
        sandbox.fail_when("bin/tool", &["ls"], 3);

        assert_eq!(
            stdout(run(&sandbox, &stub, &["ls"])).as_deref(),
            Some(&b""[..])
        );
    }

    #[test]
    fn is_found_by_name_through_path() {
        let sandbox = Sandbox::new();
        let _ = sandbox.answering_stub("bin/dialog", "found");

        let output = sandbox.spawning(|| {
            Command::new("dialog")
                .env("PATH", sandbox.path_with("bin"))
                .output()
                .ok()
        });

        assert_eq!(stdout(output).as_deref(), Some(&b"found"[..]));
    }

    #[cfg(unix)]
    #[test]
    fn records_the_arguments_before_running_its_body() {
        let sandbox = Sandbox::new();
        let stub = sandbox.recording_stub("bin/tool", "exit 3\n");

        let _ = run(&sandbox, &stub, &["status"]);

        assert_eq!(
            sandbox.recorded_args("bin/tool"),
            Some(vec!["status".into()])
        );
    }

    #[cfg(unix)]
    #[test]
    fn runs_its_body_after_recording() {
        let sandbox = Sandbox::new();
        let stub = sandbox.recording_stub("bin/tool", "printf '%s' \"$#\"\n");

        assert_eq!(
            stdout(run(&sandbox, &stub, &["a", "b"])).as_deref(),
            Some(&b"2"[..])
        );
    }
}
