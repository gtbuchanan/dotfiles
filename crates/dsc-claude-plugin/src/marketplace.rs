//! A plugin marketplace, as `claude plugin marketplace list --json` reports
//! it.

use serde::Deserialize;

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
pub fn held(listing: &str, name: &str) -> Result<Option<Held>, String> {
    let listed: Vec<Listed> = serde_json::from_str(listing)
        .map_err(|error| format!("couldn't read Claude's marketplaces: {error}"))?;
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
) -> Result<Vec<Vec<String>>, String> {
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
        (Desired::Present { repo }, Some(Held { repo: from })) => Err(format!(
            "the {name} marketplace is added from {}, not {repo}; remove it to add it \
             from {repo}, and reinstall its plugins",
            from.as_deref().unwrap_or("a source other than GitHub")
        )),
        (Desired::Absent, _) => Ok(vec![user("remove", name)]),
    }
}

#[cfg(test)]
mod tests {
    use super::{Desired, Held, commands, held, settled};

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
        assert_eq!(held(LISTING, "other"), Ok(None));
    }

    #[test]
    fn finds_a_github_marketplace_with_its_repo() {
        assert_eq!(held(LISTING, "lsps"), Ok(Some(from("Owner/lsps"))));
    }

    #[test]
    fn finds_a_marketplace_from_another_source_without_a_repo() {
        assert_eq!(held(LISTING, "local"), Ok(Some(Held { repo: None })));
    }

    #[test]
    fn refuses_a_listing_that_is_not_json() {
        assert!(held("[", "lsps").is_err());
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
            commands("lsps", &present("Owner/lsps"), Some(&from("Owner/lsps"))),
            Ok(Vec::<Vec<String>>::new())
        );
    }

    #[test]
    fn adds_a_marketplace_not_added() {
        assert_eq!(
            commands("lsps", &present("Owner/lsps"), None),
            Ok(vec![strings(&[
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
        assert!(commands("lsps", &present("Owner/lsps"), Some(&from("Fork/lsps"))).is_err());
    }

    #[test]
    fn refuses_to_replace_a_marketplace_from_another_kind_of_source() {
        assert!(commands("lsps", &present("Owner/lsps"), Some(&Held { repo: None })).is_err());
    }

    #[test]
    fn names_the_repo_it_is_added_from_when_refusing_to_replace() {
        let refusal = commands("lsps", &present("Owner/lsps"), Some(&from("Fork/lsps")));
        assert!(refusal.is_err_and(|error| error.contains("Fork/lsps")));
    }

    #[test]
    fn removes_an_absent_marketplace_added_from_another_repo() {
        assert_eq!(
            commands("lsps", &Desired::Absent, Some(&from("Fork/lsps"))),
            Ok(vec![strings(&[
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
            commands("lsps", &Desired::Absent, Some(&from("Owner/lsps"))),
            Ok(vec![strings(&[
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
