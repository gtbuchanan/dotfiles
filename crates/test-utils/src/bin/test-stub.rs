//! The program behind `Sandbox`'s native stubs, which the library builds and
//! each stub copies into its sandbox. A test sets its behavior through files
//! beside the copy, named after it without `.exe`: `.answer` holds what it
//! prints and `.exit` the code it exits with. It records its arguments to
//! `.args`, one per line, its working directory to `.cwd`, and adds a line
//! to `.runs` each time it runs. A directory under `.cases` whose `args`
//! lists exactly the arguments it ran with overrides `.answer` and `.exit`,
//! with an `answer` and an `exit` of its own. When
//! `.record-env` names environment variables, one per line, it records the
//! ones set to `.env`, as `NAME=value`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// The copy's path without `.exe`, which the sidecar files extend. Only the
/// suffix Windows needs is stripped, so a stub named `bin/tool.sh` keeps its
/// own extension.
fn base() -> PathBuf {
    let exe = std::env::current_exe().expect("the stub's own path");
    let suffix = std::env::consts::EXE_SUFFIX;
    let name = exe.to_string_lossy();
    PathBuf::from(name.strip_suffix(suffix).unwrap_or(&name).to_owned())
}

/// `base` with `extension` added after any it already has.
fn sidecar(base: &std::path::Path, extension: &str) -> PathBuf {
    let mut path = base.as_os_str().to_owned();
    path.push(".");
    path.push(extension);
    PathBuf::from(path)
}

/// The first directory under `.cases`, in name order, whose `args` is `list`.
fn case(base: &std::path::Path, list: &str) -> Option<PathBuf> {
    let mut cases: Vec<PathBuf> = fs::read_dir(sidecar(base, "cases"))
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    cases.sort();
    cases
        .into_iter()
        .find(|case| fs::read_to_string(case.join("args")).is_ok_and(|args| args == list))
}

fn main() {
    let base = base();

    /* Renamed into place, so a test polling for a stub run in the
     * background never reads the list half written. */
    let list: String = std::env::args_os()
        .skip(1)
        .flat_map(|arg| [arg.to_string_lossy().into_owned(), "\n".to_owned()])
        .collect();
    let partial = sidecar(&base, "args.partial");
    fs::write(&partial, &list).expect("the argument list written");
    fs::rename(&partial, sidecar(&base, "args")).expect("the argument list renamed into place");

    let cwd = std::env::current_dir().expect("the working directory");
    fs::write(sidecar(&base, "cwd"), cwd.as_os_str().as_encoded_bytes())
        .expect("the working directory written");

    /* One line per run, appended, so a run that never happened shows where
     * the overwritten argument list can't. */
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(sidecar(&base, "runs"))
        .and_then(|mut runs| runs.write_all(b"ran\n"))
        .expect("the run counted");

    /* Each variable `.record-env` names, as `NAME=value`, when the run has it
     * set. Rewritten whole each run, as the argument list is, so it describes
     * the last one. */
    if let Ok(names) = fs::read_to_string(sidecar(&base, "record-env")) {
        let recorded: String = names
            .lines()
            .filter_map(|name| {
                std::env::var_os(name).map(|value| format!("{name}={}\n", value.to_string_lossy()))
            })
            .collect();
        let partial = sidecar(&base, "env.partial");
        fs::write(&partial, recorded).expect("the environment written");
        fs::rename(&partial, sidecar(&base, "env")).expect("the environment renamed into place");
    }

    let (answer, exit) = case(&base, &list).map_or_else(
        || (sidecar(&base, "answer"), sidecar(&base, "exit")),
        |case| (case.join("answer"), case.join("exit")),
    );

    if let Ok(answer) = fs::read(answer) {
        std::io::stdout()
            .write_all(&answer)
            .expect("the answer printed");
    }

    let code = fs::read_to_string(exit)
        .ok()
        .and_then(|code| code.trim().parse().ok())
        .unwrap_or(0);
    std::process::exit(code);
}
