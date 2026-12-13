//! `wt-hooks pre-start|post-start`: worktrunk's hooks for a fresh worktree.
//! Each subcommand's module documents what it does.

mod cli;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "wt-hooks")]
struct Args {
    #[command(subcommand)]
    hook: Hook,
}

#[derive(Subcommand)]
enum Hook {
    /// Mirrors the primary worktree's per-checkout files into a fresh one
    PreStart {
        /// The fresh worktree
        worktree: PathBuf,
        /// The primary worktree, whose files are mirrored
        primary: PathBuf,
    },
    /// Runs a fresh worktree's project setup
    PostStart {
        /// The fresh worktree
        worktree: PathBuf,
        /// The pull request the worktree checks out, if it does
        #[arg(long, value_name = "NUMBER")]
        pr: Option<String>,
    },
}

fn main() {
    let code = match Args::parse().hook {
        Hook::PreStart { worktree, primary } => {
            cli::pre_start::run(&worktree, &primary);
            0
        }
        Hook::PostStart { worktree, pr } => cli::post_start::run(&worktree, pr.as_deref()),
    };
    std::process::exit(code);
}
