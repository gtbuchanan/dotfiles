//! A plugin marketplace, as Claude's plugin store records it or `claude
//! plugin marketplace list --json` reports it.

use crate::error::Error;
use crate::store::Recorded;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;

/// One entry of `known_marketplaces.json`, which maps each marketplace's
/// name to where it was added from.
#[derive(Deserialize)]
struct Known {
    source: Source,
}

/// Where a marketplace was added from. Other kinds of source carry a URL or
/// a path in place of `repo`.
#[derive(Deserialize)]
struct Source {
    source: String,
    repo: Option<String>,
}

/// The marketplace recorded under `name`, from the contents of
/// `known_marketplaces.json` in Claude's plugin store: `Read(None)` when it
/// isn't recorded. A missing file (`None`), one that isn't a JSON object, or
/// an entry for `name` in a shape this module doesn't know is
/// `Recorded::Unreadable`; other entries don't count.
#[must_use]
pub fn recorded(contents: Option<&str>, name: &str) -> Recorded<Option<Held>> {
    let Some(Ok(mut entries)) = contents.map(serde_json::from_str::<HashMap<String, Value>>) else {
        return Recorded::Unreadable;
    };
    match entries.remove(name).map(serde_json::from_value::<Known>) {
        None => Recorded::Read(None),
        Some(Ok(entry)) => Recorded::Read(Some(Held {
            repo: entry
                .source
                .repo
                .filter(|_| entry.source.source == "github"),
        })),
        Some(Err(_)) => Recorded::Unreadable,
    }
}

/// One entry of the listing. Other kinds of source carry a URL or a path in
/// place of `repo`, which this resource doesn't declare.
#[derive(Deserialize)]
struct Listed {
    name: String,
    source: String,
    repo: Option<String>,
}

/// What an instance asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Desired {
    /// Added from this GitHub repository, as `owner/repo`.
    Present { repo: String },
    /// Not added.
    Absent,
}

/// A marketplace Claude has added.
#[derive(Debug, PartialEq, Eq)]
pub struct Held {
    /// The GitHub repository it comes from, or `None` when it comes from
    /// another kind of source, such as a URL or a path.
    pub repo: Option<String>,
}

/// The marketplace listed under `name`, from the output of `claude plugin
/// marketplace list --json`.
///
/// # Errors
///
/// When the listing isn't a JSON array of marketplaces.
pub fn held(listing: &str, name: &str) -> Result<Option<Held>, Error> {
    let listed: Vec<Listed> =
        serde_json::from_str(listing).map_err(|source| Error::MarketplacesUnparsable { source })?;
    Ok(listed
        .into_iter()
        .find(|entry| entry.name == name)
        .map(|entry| Held {
            repo: entry.repo.filter(|_| entry.source == "github"),
        }))
}

/// Whether `held` is what `desired` asks for. GitHub ignores case in a
/// repository's name, so a repo that differs only in case is the same one.
#[must_use]
pub fn settled(desired: &Desired, held: Option<&Held>) -> bool {
    match (desired, held) {
        (Desired::Present { repo }, Some(Held { repo: Some(from) })) => {
            repo.eq_ignore_ascii_case(from)
        }
        (Desired::Present { .. }, _) | (Desired::Absent, Some(_)) => false,
        (Desired::Absent, None) => true,
    }
}

/// The `claude` argument lists that bring `held` to `desired`: none when
/// it's settled, a `marketplace add` for one not added, and a `marketplace
/// remove` for one that shouldn't be.
///
/// # Errors
///
/// When the marketplace is added from another source. Replacing it would
/// mean removing it, and Claude uninstalls a marketplace's plugins with it,
/// including ones no instance declares.
pub fn commands(
    name: &str,
    desired: &Desired,
    held: Option<&Held>,
) -> Result<Vec<Vec<String>>, Error> {
    if settled(desired, held) {
        return Ok(Vec::new());
    }
    let user = |verb: &str, operand: &str| {
        ["plugin", "marketplace", verb, "--scope", "user", operand]
            .map(str::to_owned)
            .to_vec()
    };
    match (desired, held) {
        (Desired::Present { repo }, None) => Ok(vec![user("add", repo)]),
        (Desired::Present { repo }, Some(Held { repo: from })) => {
            Err(Error::MarketplaceFromElsewhere {
                name: name.to_owned(),
                from: from.clone(),
                repo: repo.clone(),
            })
        }
        (Desired::Absent, _) => Ok(vec![user("remove", name)]),
    }
}

#[cfg(test)]
mod tests {
    use super::{Desired, Held, commands, held, recorded, settled};
    use crate::error::Error;
    use crate::store::Recorded;

    const STORE: &str = r#"{
      "lsps": {
        "source": {"source": "github", "repo": "Owner/lsps"},
        "installLocation": "/m/lsps",
        "lastUpdated": "2026-12-01T00:00:00.000Z"
      },
      "local": {
        "source": {"source": "directory", "path": "/src/local"},
        "installLocation": "/m/local"
      }
    }"#;

    #[test]
    fn reads_a_recorded_github_marketplace_with_its_repo() {
        assert_eq!(
            recorded(Some(STORE), "lsps"),
            Recorded::Read(Some(from("Owner/lsps")))
        );
    }

    #[test]
    fn reads_a_recorded_marketplace_from_another_source_without_a_repo() {
        assert_eq!(
            recorded(Some(STORE), "local"),
            Recorded::Read(Some(Held { repo: None }))
        );
    }

    #[test]
    fn reads_a_marketplace_not_recorded_as_not_added() {
        assert_eq!(recorded(Some(STORE), "other"), Recorded::Read(None));
    }

    #[test]
    fn cannot_read_a_missing_store() {
        assert_eq!(recorded(None, "lsps"), Recorded::Unreadable);
    }

    #[test]
    fn cannot_read_a_store_that_is_not_json() {
        assert_eq!(recorded(Some("{"), "lsps"), Recorded::Unreadable);
    }

    /* Only the entry asked for decides: a new kind of source on another
     * marketplace would otherwise send every instance back to `claude`. */
    #[test]
    fn reads_a_recorded_marketplace_beside_an_entry_in_another_shape() {
        let store = r#"{
          "lsps": {"source": {"source": "github", "repo": "Owner/lsps"}},
          "other": {"source": "settings"}
        }"#;
        assert_eq!(
            recorded(Some(store), "lsps"),
            Recorded::Read(Some(from("Owner/lsps")))
        );
    }

    /* The file carries no format version, so an entry in a shape this
     * module doesn't know is the only sign the format moved on. */
    #[test]
    fn cannot_read_a_store_with_an_entry_in_another_shape() {
        let store = r#"{"lsps": {"source": "github", "repo": "Owner/lsps"}}"#;
        assert_eq!(recorded(Some(store), "lsps"), Recorded::Unreadable);
    }

    const LISTING: &str = r#"[
      {"name": "lsps", "source": "github", "repo": "Owner/lsps", "installLocation": "/m/lsps"},
      {"name": "local", "source": "directory", "path": "/src/local", "installLocation": "/m/local"}
    ]"#;

    fn present(repo: &str) -> Desired {
        Desired::Present {
            repo: repo.to_owned(),
        }
    }

    fn from(repo: &str) -> Held {
        Held {
            repo: Some(repo.to_owned()),
        }
    }

    fn strings(args: &[&str]) -> Vec<String> {
        args.iter().map(|&arg| arg.to_owned()).collect()
    }

    #[test]
    fn finds_no_marketplace_under_another_name() {
        assert_eq!(held(LISTING, "other").ok(), Some(None));
    }

    #[test]
    fn finds_a_github_marketplace_with_its_repo() {
        assert_eq!(held(LISTING, "lsps").ok(), Some(Some(from("Owner/lsps"))));
    }

    #[test]
    fn finds_a_marketplace_from_another_source_without_a_repo() {
        assert_eq!(held(LISTING, "local").ok(), Some(Some(Held { repo: None })));
    }

    #[test]
    fn refuses_a_listing_that_is_not_json() {
        assert!(matches!(
            held("[", "lsps"),
            Err(Error::MarketplacesUnparsable { .. })
        ));
    }

    #[test]
    fn settles_a_present_marketplace_from_its_repo() {
        assert!(settled(&present("Owner/lsps"), Some(&from("Owner/lsps"))));
    }

    #[test]
    fn settles_a_present_marketplace_whose_repo_differs_only_in_case() {
        assert!(settled(&present("owner/lsps"), Some(&from("Owner/lsps"))));
    }

    #[test]
    fn unsettles_a_present_marketplace_from_another_repo() {
        assert!(!settled(&present("Owner/lsps"), Some(&from("Fork/lsps"))));
    }

    #[test]
    fn unsettles_a_present_marketplace_from_another_kind_of_source() {
        assert!(!settled(&present("Owner/lsps"), Some(&Held { repo: None })));
    }

    #[test]
    fn unsettles_a_present_marketplace_not_added() {
        assert!(!settled(&present("Owner/lsps"), None));
    }

    #[test]
    fn settles_an_absent_marketplace_not_added() {
        assert!(settled(&Desired::Absent, None));
    }

    #[test]
    fn unsettles_an_absent_marketplace_added() {
        assert!(!settled(&Desired::Absent, Some(&from("Owner/lsps"))));
    }

    #[test]
    fn runs_nothing_for_a_settled_marketplace() {
        assert_eq!(
            commands("lsps", &present("Owner/lsps"), Some(&from("Owner/lsps"))).ok(),
            Some(Vec::<Vec<String>>::new())
        );
    }

    #[test]
    fn adds_a_marketplace_not_added() {
        assert_eq!(
            commands("lsps", &present("Owner/lsps"), None).ok(),
            Some(vec![strings(&[
                "plugin",
                "marketplace",
                "add",
                "--scope",
                "user",
                "Owner/lsps"
            ])])
        );
    }

    #[test]
    fn refuses_to_replace_a_marketplace_from_another_repo() {
        assert!(matches!(
            commands("lsps", &present("Owner/lsps"), Some(&from("Fork/lsps"))),
            Err(Error::MarketplaceFromElsewhere { .. })
        ));
    }

    #[test]
    fn refuses_to_replace_a_marketplace_from_another_kind_of_source() {
        assert!(matches!(
            commands("lsps", &present("Owner/lsps"), Some(&Held { repo: None })),
            Err(Error::MarketplaceFromElsewhere { from: None, .. })
        ));
    }

    #[test]
    fn names_the_repo_it_is_added_from_when_refusing_to_replace() {
        let refusal = commands("lsps", &present("Owner/lsps"), Some(&from("Fork/lsps")));
        assert!(matches!(
            refusal,
            Err(Error::MarketplaceFromElsewhere { from: Some(from), .. }) if from == "Fork/lsps"
        ));
    }

    #[test]
    fn removes_an_absent_marketplace_added_from_another_repo() {
        assert_eq!(
            commands("lsps", &Desired::Absent, Some(&from("Fork/lsps"))).ok(),
            Some(vec![strings(&[
                "plugin",
                "marketplace",
                "remove",
                "--scope",
                "user",
                "lsps"
            ])])
        );
    }

    #[test]
    fn removes_an_absent_marketplace_that_is_added() {
        assert_eq!(
            commands("lsps", &Desired::Absent, Some(&from("Owner/lsps"))).ok(),
            Some(vec![strings(&[
                "plugin",
                "marketplace",
                "remove",
                "--scope",
                "user",
                "lsps"
            ])])
        );
    }
}
