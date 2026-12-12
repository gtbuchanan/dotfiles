//! `wt-hooks pre-start|post-start`: worktrunk's hooks for a fresh worktree.
//! Each subcommand's module documents what it does.

mod cli;

use std::ffi::OsString;
use std::path::Path;

const USAGE: &str = "usage: wt-hooks pre-start <worktree> <primary>
       wt-hooks post-start <worktree>";

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (command, rest) = args
        .split_first()
        .map_or((None, &[][..]), |(command, rest)| (command.to_str(), rest));
    let code = match (command, rest) {
        (Some("pre-start"), [worktree, primary]) => {
            cli::pre_start::run(Path::new(worktree), Path::new(primary));
            0
        }
        (Some("post-start"), [worktree]) => cli::post_start::run(Path::new(worktree)),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}
