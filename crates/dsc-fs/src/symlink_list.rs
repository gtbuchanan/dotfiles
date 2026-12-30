//! The decisions behind the `Dotfiles/SymlinkList` DSC resource, which keeps
//! a directory holding one link per qualifying child of a source directory.
//! Reading the directories and writing the links reaches it through
//! `effects::Effects`.

pub mod effects;
mod instance;
pub mod resource;

use crate::symlink::Found;
use std::fmt;
use std::path::{Path, PathBuf};

/// What a directory of links needs, by the names of its entries, each list
/// sorted.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Linked to their child of the source already.
    pub links: Vec<String>,
    /// Children of the source with no link, or with an owned link pointing
    /// at another child.
    pub missing: Vec<String>,
    /// Owned links whose child of the source is gone.
    pub stale: Vec<String>,
    /// Children of the source whose name something unowned already holds:
    /// a file, a directory, or a link pointing outside the source.
    pub blocked: Vec<String>,
}

impl Plan {
    /// Whether the directory of links is as the instance asks. A blocked
    /// name is beyond the resource, so it doesn't hold the directory out of
    /// its desired state: otherwise every apply would rerun set for nothing.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.missing.is_empty() && self.stale.is_empty()
    }
}

/// What the resource tells dsc about without failing.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Warning {
    /// The name of `link` is held by something that isn't a link into
    /// `source`, so the resource left it alone.
    NameTaken { link: PathBuf, source: PathBuf },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::NameTaken { link, source } => write!(
                f,
                "left {} alone: it isn't a link into {}",
                link.display(),
                source.display()
            ),
        }
    }
}

/// What the directory of links needs, given the `children` of `source` that
/// qualify and the `entries` the directory holds now. A link is owned when
/// its target is inside `source`, so nothing else is ever replaced or
/// removed.
#[must_use]
pub fn plan(source: &Path, children: &[String], entries: &[(String, Found)]) -> Plan {
    let found = |name: &str| {
        entries
            .iter()
            .find(|(entry, _)| entry == name)
            .map(|(_, found)| found)
    };
    let owned =
        |found: &Found| matches!(found, Found::Symlink(target) if target.starts_with(source));
    let mut plan = Plan::default();
    for child in children {
        let list = match found(child) {
            None | Some(Found::Missing) => &mut plan.missing,
            Some(Found::Symlink(target)) if *target == source.join(child) => &mut plan.links,
            Some(link) if owned(link) => &mut plan.missing,
            Some(_) => &mut plan.blocked,
        };
        list.push(child.clone());
    }
    plan.stale = entries
        .iter()
        .filter(|(name, found)| owned(found) && !children.contains(name))
        .map(|(name, _)| name.clone())
        .collect();
    for list in [
        &mut plan.links,
        &mut plan.missing,
        &mut plan.stale,
        &mut plan.blocked,
    ] {
        list.sort();
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::{Plan, Warning, plan};
    use crate::symlink::Found;
    use std::path::{Path, PathBuf};

    const SOURCE: &str = "/home/user/code/skills/skills";

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn link_into_source(child: &str) -> Found {
        Found::Symlink(Path::new(SOURCE).join(child))
    }

    fn entry(name: &str, found: Found) -> (String, Found) {
        (name.to_owned(), found)
    }

    #[test]
    fn wants_every_child_linked_into_an_empty_directory() {
        assert_eq!(
            plan(Path::new(SOURCE), &names(&["review", "deploy"]), &[]).missing,
            names(&["deploy", "review"])
        );
    }

    #[test]
    fn counts_a_link_to_its_child_as_linked() {
        let entries = [entry("deploy", link_into_source("deploy"))];

        assert_eq!(
            plan(Path::new(SOURCE), &names(&["deploy"]), &entries),
            Plan {
                links: names(&["deploy"]),
                ..Plan::default()
            }
        );
    }

    #[test]
    fn wants_an_owned_link_to_another_child_repointed() {
        let entries = [entry("deploy", link_into_source("review"))];

        assert_eq!(
            plan(Path::new(SOURCE), &names(&["deploy"]), &entries).missing,
            names(&["deploy"])
        );
    }

    #[test]
    fn wants_an_owned_link_to_a_gone_child_removed() {
        let entries = [entry("retired", link_into_source("retired"))];

        assert_eq!(
            plan(Path::new(SOURCE), &[], &entries).stale,
            names(&["retired"])
        );
    }

    #[test]
    fn leaves_a_link_outside_the_source_alone() {
        let entries = [entry(
            "cloudflare",
            Found::Symlink(PathBuf::from(
                "/home/user/.local/share/mise/skills/cloudflare",
            )),
        )];

        assert_eq!(plan(Path::new(SOURCE), &[], &entries), Plan::default());
    }

    #[test]
    fn reports_a_child_whose_name_a_directory_holds_as_blocked() {
        let entries = [entry("deploy", Found::Other)];

        assert_eq!(
            plan(Path::new(SOURCE), &names(&["deploy"]), &entries),
            Plan {
                blocked: names(&["deploy"]),
                ..Plan::default()
            }
        );
    }

    #[test]
    fn reports_a_child_whose_name_a_foreign_link_holds_as_blocked() {
        let entries = [entry(
            "deploy",
            Found::Symlink(PathBuf::from("/elsewhere/deploy")),
        )];

        assert_eq!(
            plan(Path::new(SOURCE), &names(&["deploy"]), &entries).blocked,
            names(&["deploy"])
        );
    }

    /* A link into a sibling whose name only starts like the source's is not
     * owned: `skills-old` is not inside `skills`. */
    #[test]
    fn leaves_a_link_into_a_sibling_of_the_source_alone() {
        let entries = [entry(
            "retired",
            Found::Symlink(PathBuf::from("/home/user/code/skills/skills-old/retired")),
        )];

        assert_eq!(plan(Path::new(SOURCE), &[], &entries), Plan::default());
    }

    #[test]
    fn settles_a_plan_with_nothing_missing_or_stale() {
        let settled = Plan {
            links: names(&["deploy"]),
            blocked: names(&["review"]),
            ..Plan::default()
        };
        assert!(settled.settled());
    }

    #[test]
    fn unsettles_a_plan_with_a_child_missing() {
        let missing = Plan {
            missing: names(&["deploy"]),
            ..Plan::default()
        };
        assert!(!missing.settled());
    }

    #[test]
    fn unsettles_a_plan_with_a_stale_link() {
        let stale = Plan {
            stale: names(&["retired"]),
            ..Plan::default()
        };
        assert!(!stale.settled());
    }

    #[test]
    fn words_a_name_something_else_holds() {
        let warning = Warning::NameTaken {
            link: PathBuf::from("/agents/deploy"),
            source: PathBuf::from(SOURCE),
        };
        assert_eq!(
            warning.to_string(),
            format!("left /agents/deploy alone: it isn't a link into {SOURCE}")
        );
    }
}
