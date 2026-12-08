//! The bar's segments, in the palette the starship config uses.

use crate::git::{Operation, Status};
use crate::session::Session;
use std::fmt::Write;

const ENV_BG: &str = "\x1b[48;2;58;58;58m";
const DIR_BG: &str = "\x1b[46m";
const WT_BG: &str = "\x1b[48;2;249;108;42m";
const GIT_BG: &str = "\x1b[48;2;111;66;193m";
const CTX_BG_GREEN: &str = "\x1b[42m";
const CTX_BG_YELLOW: &str = "\x1b[43m";
const CTX_BG_RED: &str = "\x1b[41m";
const LIGHT_FG: &str = "\x1b[97m";
const DARK_FG: &str = "\x1b[30m";

const ENV_FG: &str = "\x1b[38;2;58;58;58m";
const DIR_FG: &str = "\x1b[36m";
const WT_FG: &str = "\x1b[38;2;249;108;42m";
const GIT_FG: &str = "\x1b[38;2;111;66;193m";
const CTX_FG_GREEN: &str = "\x1b[32m";
const CTX_FG_YELLOW: &str = "\x1b[33m";
const CTX_FG_RED: &str = "\x1b[31m";

const RESET: &str = "\x1b[0m";

const SEP: &str = "\u{e0b0}"; // powerline right arrow
const SEP_ROUND_L: &str = "\u{e0b6}"; // powerline left round
const SEP_ROUND_R: &str = "\u{e0b4}"; // powerline right round
const ICON_DIR: &str = "\u{f408}"; // nf-oct-file_directory_fill
const ICON_BRANCH: &str = "\u{f418}"; // nf-oct-git_branch
const ICON_STAGED: &str = "\u{f046}"; // nf-fa-check_square_o
const ICON_MODIFIED: &str = "\u{f044}"; // nf-fa-pencil_square_o
const ICON_ROBOT: &str = "\u{f06a9}"; // nf-md-robot
const ICON_REBASE: &str = "\u{e728}"; // nf-dev-git_merge
const ICON_MERGE: &str = "\u{e727}"; // nf-dev-git_compare
const ICON_REVERT: &str = "\u{f0e2}"; // nf-fa-undo
const ICON_CHERRY: &str = "\u{e29b}"; // nf-oct-ruby
const ICON_STASH: &str = "\u{f0c7}"; // nf-fa-floppy_o

/// A bar built segment by segment. Each segment opens with a separator in
/// the previous segment's colour on its own background, so the bar tracks
/// that colour to close with it.
struct Bar {
    line: String,
    previous_fg: &'static str,
}

impl Bar {
    fn segment(&mut self, bg: &'static str, fg: &'static str, text_fg: &str, text: &str) {
        let _ = write!(
            self.line,
            "{bg}{}{SEP}{RESET}{bg}{text_fg} {text} {RESET}",
            self.previous_fg,
        );
        self.previous_fg = fg;
    }
}

/// The worktree name with the `<repo>.` prefix worktrunk's default layout
/// gives it dropped, since the directory segment already shows the repo.
fn worktree_display<'a>(name: &'a str, dir: &str) -> &'a str {
    if dir.is_empty() {
        name
    } else {
        name.strip_prefix(&format!("{dir}.")).unwrap_or(name)
    }
}

/// Whether the worktree name only repeats the branch: Claude Code writes `/`
/// as `+` in the names of worktrees it makes, and worktrunk's layout writes
/// `/` and `\` as `-`.
fn worktree_repeats_branch(display: &str, branch: &str) -> bool {
    display.replace('/', "+") == branch.replace('/', "+")
        || display == branch.replace(['/', '\\'], "-")
}

fn git_details(status: &Status) -> String {
    let counts = &status.counts;
    let mut details = String::new();
    if counts.stash > 0 {
        let _ = write!(details, " {ICON_STASH} {}", counts.stash);
    }
    let mut unstaged = Vec::new();
    if counts.untracked > 0 {
        unstaged.push(format!("?{}", counts.untracked));
    }
    if counts.modified > 0 {
        unstaged.push(format!("~{}", counts.modified));
    }
    if !unstaged.is_empty() {
        let _ = write!(details, " {ICON_MODIFIED} {}", unstaged.join(" "));
    }
    if counts.staged > 0 {
        let _ = write!(details, " {ICON_STAGED} {}", counts.staged);
    }
    match &status.operation {
        None => {}
        Some(Operation::Rebase { step, total }) if !step.is_empty() && !total.is_empty() => {
            let _ = write!(details, " {ICON_REBASE} {step}/{total}");
        }
        Some(Operation::Rebase { .. }) => {
            let _ = write!(details, " {ICON_REBASE}");
        }
        Some(Operation::Merge) => {
            let _ = write!(details, " {ICON_MERGE}");
        }
        Some(Operation::CherryPick) => {
            let _ = write!(details, " {ICON_CHERRY}");
        }
        Some(Operation::Revert) => {
            let _ = write!(details, " {ICON_REVERT}");
        }
    }
    match (counts.ahead, counts.behind) {
        (0, 0) => {}
        (_, 0) => {
            let _ = write!(details, " ⇡{}", counts.ahead);
        }
        (0, _) => {
            let _ = write!(details, " ⇣{}", counts.behind);
        }
        _ => details.push_str(" ⇕"),
    }
    details
}

/// The rendered bar, ending in a newline.
#[must_use]
pub fn render(session: &Session, git: Option<&Status>, show_cost: bool) -> String {
    let mut bar = Bar {
        line: format!(
            "{ENV_FG}{SEP_ROUND_L}{RESET}{ENV_BG}{LIGHT_FG} {ICON_ROBOT} {} {RESET}",
            session.model,
        ),
        previous_fg: ENV_FG,
    };
    bar.segment(
        DIR_BG,
        DIR_FG,
        DARK_FG,
        &format!("{ICON_DIR} {}", session.project),
    );

    if let Some(status) = git {
        let shown_branch = session.agent.display_branch(&status.counts.branch);
        /* An agent names only the worktrees it makes, so any other linked
         * worktree takes its name from the branch. */
        let worktree_name = if session.worktree_name.is_empty() && status.is_linked_worktree {
            shown_branch.as_str()
        } else {
            session.worktree_name.as_str()
        };
        let display = worktree_display(worktree_name, &session.project);
        let repeats = !worktree_name.is_empty() && worktree_repeats_branch(display, &shown_branch);
        if !worktree_name.is_empty() && !repeats {
            bar.segment(WT_BG, WT_FG, LIGHT_FG, &format!("🌳{display}"));
        }
        let icon = if repeats {
            "🌳"
        } else {
            &format!("{ICON_BRANCH} ")
        };
        bar.segment(
            GIT_BG,
            GIT_FG,
            LIGHT_FG,
            &format!("{icon}{shown_branch}{}", git_details(status)),
        );
    }

    let (background, foreground) = match session.context_percent {
        90.. => (CTX_BG_RED, CTX_FG_RED),
        70.. => (CTX_BG_YELLOW, CTX_FG_YELLOW),
        _ => (CTX_BG_GREEN, CTX_FG_GREEN),
    };
    bar.segment(
        background,
        foreground,
        DARK_FG,
        &format!("{}%", session.context_percent),
    );

    /* Last and in the model's grey, so the bar is bookended by it, and since
     * it is the one segment that only grows, it shifts nothing else as the
     * session runs on. Cents rather than the raw float, so its width holds
     * steady between renders. */
    if show_cost {
        bar.segment(ENV_BG, ENV_FG, LIGHT_FG, &format!("${:.2}", session.cost));
    }

    let _ = writeln!(bar.line, "{}{SEP_ROUND_R}{RESET}", bar.previous_fg);
    bar.line
}
