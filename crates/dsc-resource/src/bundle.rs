//! One binary running several resource types, each under a subcommand named
//! for it, with a manifest that bundles all of theirs.

use crate::{InstanceOperation, Resource, manifest, perform, print_manifest, respond};
use clap::{FromArgMatches, Subcommand};
use std::process::ExitCode;

/// One of the types a binary bundling several runs, with the renderer that
/// words its errors. [`run!`](crate::run!) makes one of each resource it is
/// given.
pub struct Bundled<'a> {
    member: Box<dyn Member + 'a>,
}

impl<'a> Bundled<'a> {
    /// `resource`, whose errors `render_error` words.
    #[must_use]
    pub fn new<R: Resource>(resource: &'a R, render_error: fn(&R::Error) -> String) -> Self {
        Self {
            member: Box::new(Bound {
                resource,
                render_error,
            }),
        }
    }
}

/// A resource with its renderer, behind the one interface every bundled
/// type shares whatever its instance and error types.
trait Member {
    fn type_name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn manifest(&self, executable: &str, version: &str) -> serde_json::Value;
    fn perform(&self, operation: InstanceOperation) -> Result<String, String>;
}

struct Bound<'a, R: Resource> {
    resource: &'a R,
    render_error: fn(&R::Error) -> String,
}

impl<R: Resource> Member for Bound<'_, R> {
    fn type_name(&self) -> &'static str {
        R::TYPE
    }

    fn description(&self) -> &'static str {
        R::DESCRIPTION
    }

    fn manifest(&self, executable: &str, version: &str) -> serde_json::Value {
        manifest::bundled_manifest::<R>(executable, &manifest::command(R::TYPE), version)
    }

    fn perform(&self, operation: InstanceOperation) -> Result<String, String> {
        perform(self.resource, self.render_error, operation)
    }
}

/// Runs the type of `bundled` dsc named, as a subcommand, on the operation
/// and instance it passed, as [`run`](fn@crate::run) does a binary's one
/// resource. For `manifest` it prints every type's manifest, bundled.
pub fn run_bundle(name: &'static str, version: &'static str, bundled: &[Bundled]) -> ExitCode {
    let matches = bundle_command(name, bundled).get_matches();
    respond(name, dispatch(name, version, bundled, &matches))
}

/// The command line of the binary `name`: a subcommand for each type in
/// `bundled`, holding its operations, and `manifest`.
fn bundle_command(name: &'static str, bundled: &[Bundled]) -> clap::Command {
    let manifest = clap::Command::new("manifest")
        .about("Prints the resource manifests dsc discovers the resources by");
    bundled.iter().fold(
        clap::Command::new(name)
            .subcommand_required(true)
            .subcommand(manifest),
        |command, bundled| {
            /* The type's own description goes on last: augmenting the
             * subcommand describes it by InstanceOperation's doc comment. */
            let operations = clap::Command::new(manifest::command(bundled.member.type_name()))
                .subcommand_required(true);
            command.subcommand(
                InstanceOperation::augment_subcommands(operations)
                    .about(bundled.member.description()),
            )
        },
    )
}

fn dispatch(
    name: &str,
    version: &str,
    bundled: &[Bundled],
    matches: &clap::ArgMatches,
) -> Result<String, String> {
    match matches.subcommand() {
        Some(("manifest", _)) => print_manifest(&manifest::bundle(
            bundled
                .iter()
                .map(|bundled| bundled.member.manifest(name, version))
                .collect(),
        )),
        Some((command, operation)) => {
            let bundled = bundled
                .iter()
                .find(|bundled| manifest::command(bundled.member.type_name()) == command)
                .ok_or_else(|| format!("no type runs as {command}"))?;
            let operation = InstanceOperation::from_arg_matches(operation)
                .map_err(|error| error.to_string())?;
            bundled.member.perform(operation)
        }
        None => Err("no type given".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Bundled, bundle_command, dispatch};
    use crate::{Resource, Tested};
    use serde_json::{Value, json};

    /// A mark one of the test pens makes.
    #[derive(serde::Deserialize, serde::Serialize, schemars::JsonSchema)]
    struct Mark {
        mark: String,
    }

    /// Reports a mark tagged with `tag`, or fails on the mark `blot`.
    fn draw(tag: &str, instance: &Mark) -> Result<Mark, String> {
        if instance.mark == "blot" {
            return Err(format!("{tag} blotted"));
        }
        Ok(Mark {
            mark: format!("{tag}:{}", instance.mark),
        })
    }

    struct Pen;

    impl Resource for Pen {
        type Instance = Mark;
        type Error = String;

        const TYPE: &'static str = "Test/Pen";
        const DESCRIPTION: &'static str = "One pen.";
        const HANDLES_EXIST: bool = false;
        const IMPLEMENTS_PRETEST: bool = false;

        fn get(&self, instance: &Mark) -> Result<Mark, String> {
            draw("pen", instance)
        }

        fn test(&self, _: &Mark) -> Result<Tested<Mark>, String> {
            Err("untested".to_owned())
        }

        fn set(&self, _: &Mark) -> Result<Mark, String> {
            Err("unset".to_owned())
        }
    }

    struct PenList;

    impl Resource for PenList {
        type Instance = Mark;
        type Error = String;

        const TYPE: &'static str = "Test/PenList";
        const DESCRIPTION: &'static str = "A list of pens.";
        const HANDLES_EXIST: bool = false;
        const IMPLEMENTS_PRETEST: bool = false;

        fn get(&self, instance: &Mark) -> Result<Mark, String> {
            draw("list", instance)
        }

        fn test(&self, _: &Mark) -> Result<Tested<Mark>, String> {
            Err("untested".to_owned())
        }

        fn set(&self, _: &Mark) -> Result<Mark, String> {
            Err("unset".to_owned())
        }
    }

    /// What a binary bundling both pens prints for `args`, or the error it
    /// reports; an argument clap rejects reports as its error kind.
    fn run_pens(args: &[&str]) -> Result<String, String> {
        let bundled = [
            Bundled::new(&Pen, |error: &String| format!("pen: {error}")),
            Bundled::new(&PenList, |error: &String| format!("list: {error}")),
        ];
        let matches = bundle_command("dsc-pens", &bundled)
            .try_get_matches_from(args)
            .map_err(|error| format!("{:?}", error.kind()))?;
        dispatch("dsc-pens", "1.2.3", &bundled, &matches)
    }

    #[test]
    fn runs_the_operation_of_the_type_its_subcommand_names() {
        assert_eq!(
            run_pens(&["dsc-pens", "pen-list", "get", "--input", r#"{"mark":"x"}"#]),
            Ok(r#"{"mark":"list:x"}"#.to_owned())
        );
    }

    #[test]
    fn words_a_bundled_types_error_with_its_own_renderer() {
        assert_eq!(
            run_pens(&["dsc-pens", "pen", "get", "--input", r#"{"mark":"blot"}"#]),
            Err("pen: pen blotted".to_owned())
        );
    }

    #[test]
    fn rejects_a_subcommand_no_bundled_type_runs_as() {
        assert_eq!(
            run_pens(&["dsc-pens", "pencil", "get", "--input", "{}"]),
            Err("InvalidSubcommand".to_owned())
        );
    }

    #[test]
    fn describes_each_types_subcommand_by_the_types_description() {
        let bundled = [
            Bundled::new(&Pen, String::clone),
            Bundled::new(&PenList, String::clone),
        ];
        assert_eq!(
            bundle_command("dsc-pens", &bundled)
                .find_subcommand("pen-list")
                .and_then(|command| command.get_about())
                .map(ToString::to_string),
            Some("A list of pens.".to_owned())
        );
    }

    /// The manifest a binary bundling both pens prints.
    fn pen_manifests() -> Value {
        let printed = run_pens(&["dsc-pens", "manifest"]).expect("the manifest");
        serde_json::from_str(&printed).expect("the manifest as JSON")
    }

    #[test]
    fn bundles_every_types_manifest_in_order() {
        assert_eq!(
            pen_manifests()["resources"]
                .as_array()
                .map(|resources| resources
                    .iter()
                    .map(|manifest| manifest["type"].clone())
                    .collect::<Vec<_>>()),
            Some(vec![json!("Test/Pen"), json!("Test/PenList")])
        );
    }

    #[test]
    fn runs_each_bundled_type_under_its_subcommand() {
        assert_eq!(
            pen_manifests()["resources"][1]["get"]["args"][0],
            "pen-list"
        );
    }
}
