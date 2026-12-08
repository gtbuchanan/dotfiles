//! What the bar shows about an agent session, whichever agent's payload it
//! came from.

/// The agent whose payload a session came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Agent {
    #[default]
    Claude,
}

impl Agent {
    /// The agent a statusline subcommand names.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "claude" => Some(Self::Claude),
            _ => None,
        }
    }

    /// A branch as the bar shows it, undoing what the agent does to the
    /// branches of worktrees it makes.
    #[must_use]
    pub fn display_branch(self, branch: &str) -> String {
        match self {
            Self::Claude => crate::claude::display_branch(branch),
        }
    }
}

/// What the bar shows from a session. Every field has a default, so a
/// payload missing one, or one that isn't JSON, still renders a bar.
#[derive(Debug, Default, PartialEq)]
pub struct Session {
    pub agent: Agent,
    pub model: String,
    pub project: String,
    pub context_percent: u32,
    pub worktree_name: String,
    pub cwd: String,
    pub cost: f64,
}

/// The project a path belongs to: the directory holding a `.worktrees`
/// directory when the path runs through one, else the path's last component.
#[must_use]
pub fn project_name(path: &str) -> String {
    let parts: Vec<&str> = path
        .split(['/', '\\'])
        .filter(|part| !part.is_empty())
        .collect();
    parts
        .iter()
        .find_map(|part| part.strip_suffix(".worktrees"))
        .or_else(|| parts.last().copied())
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_project_by_the_last_path_component() {
        assert_eq!(project_name("/home/me/code/repo"), "repo");
    }

    #[test]
    fn names_the_project_holding_a_worktrees_directory() {
        assert_eq!(project_name("/code/repo.worktrees/feature"), "repo");
    }

    #[test]
    fn names_the_project_in_a_windows_path() {
        assert_eq!(project_name(r"C:\Users\me\Code\repo"), "repo");
    }
}
