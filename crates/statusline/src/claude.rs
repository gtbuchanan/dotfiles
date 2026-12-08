//! Claude Code: its session payload, and what it does to the branches of the
//! worktrees it makes.

use crate::session::{Agent, Session, project_name};
use serde_json::Value;

/// Reads Claude Code's session payload, defaulting any field it lacks.
#[must_use]
pub fn parse(input: &str) -> Session {
    let value: Value = serde_json::from_str(input).unwrap_or_default();
    let text = |pointer: &str| {
        value
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let number = |pointer: &str| {
        value
            .pointer(pointer)
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    let project = [
        text("/worktree/original_cwd"),
        text("/workspace/project_dir"),
    ]
    .into_iter()
    .find(|path| !path.is_empty())
    .unwrap_or_default();
    Session {
        agent: Agent::Claude,
        model: text("/model/display_name"),
        project: project_name(&project),
        context_percent: percent(number("/context_window/used_percentage")),
        worktree_name: text("/worktree/name"),
        cwd: text("/cwd"),
        cost: number("/cost/total_cost_usd"),
    }
}

/// A percentage truncated to a whole number, as the bar shows it.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped into u32's range first, and truncation is the intent"
)]
fn percent(value: f64) -> u32 {
    value.clamp(0.0, f64::from(u32::MAX)) as u32
}

/// A branch as the bar shows it: Claude Code prefixes the branches of the
/// worktrees it makes with `worktree-` and writes their `/` as `+`.
#[must_use]
pub fn display_branch(branch: &str) -> String {
    branch
        .strip_prefix("worktree-")
        .map_or_else(|| branch.to_owned(), |rest| rest.replace('+', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_field_the_bar_shows() {
        let parsed = parse(
            r#"{"model":{"display_name":"Opus 5"},"cwd":"/w/r","workspace":{"project_dir":"/w/r"},
            "context_window":{"used_percentage":42.9},"worktree":{"name":"wt"},
            "cost":{"total_cost_usd":1.5}}"#,
        );

        assert_eq!(
            parsed,
            Session {
                agent: Agent::Claude,
                model: "Opus 5".into(),
                project: "r".into(),
                context_percent: 42,
                worktree_name: "wt".into(),
                cwd: "/w/r".into(),
                cost: 1.5,
            },
        );
    }

    #[test]
    fn names_the_project_by_the_original_cwd_of_a_worktree() {
        let parsed = parse(
            r#"{"worktree":{"original_cwd":"/w/main"},"workspace":{"project_dir":"/w/other"}}"#,
        );

        assert_eq!(parsed.project, "main");
    }

    #[test]
    fn restores_a_claude_worktree_branch() {
        assert_eq!(display_branch("worktree-feature+x"), "feature/x");
    }

    #[test]
    fn leaves_any_other_branch_alone() {
        assert_eq!(display_branch("feature+x"), "feature+x");
    }
}
