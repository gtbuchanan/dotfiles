//! The `vault` command, with the platform's store, the vault and the clock
//! passed in, so `main` holds only the wiring.
//!
//! No command prints the token: `check` reports its shape, and the wrappers
//! that need the value resolve it in their own process.

use crate::bw::Vault;
use crate::cache::{self, Cache, expiry_of};
use crate::cli::{self, Command};
use crate::profile::Profile;
use crate::store::Store;
use crate::{report, resolve};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What a run reaches outside itself.
pub struct World<'a> {
    /// The environment variable `name`, when it's set and not empty.
    pub var: &'a dyn Fn(&str) -> Option<String>,
    /// The store holding `profile`'s key.
    pub store: &'a dyn Fn(&Profile) -> Box<dyn Store>,
    pub vault: &'a Vault,
    /// Where each profile keeps its caches, one directory per profile.
    pub state: PathBuf,
    /// The sliding idle window, in seconds.
    pub idle: u64,
    /// Seconds since the Unix epoch.
    pub now: u64,
}

/// Runs `vault` with `args`, the program name excluded, and returns its exit
/// code: 2 for a bad invocation, 1 for a failure.
pub fn run(args: &[String], world: &World, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let invocation = match cli::parse(args, world.var) {
        Ok(invocation) => invocation,
        Err(error) => return report(&error, out, err),
    };
    let profile = &invocation.profile;
    let store = (world.store)(profile);
    let dir = world.state.join(profile.name);
    if invocation.command == Command::Reset {
        return reset(&dir, store.as_ref(), out, err);
    }
    let instance = match invocation.instance(world.var) {
        Ok(instance) => instance,
        Err(problem) => return report(&cli::error(&problem), out, err),
    };
    let cache = Cache::for_instance(store.as_ref(), &world.state, profile, &instance, world.idle);
    if invocation.command == Command::Status {
        /* From the unauthenticated expiries alone, so it needs neither the
         * store nor the vault. */
        let others: Vec<_> = cache::files(&dir)
            .into_iter()
            .map(|(instance, path)| (instance, expiry_of(&path)))
            .collect();
        let report = report::status(&instance, expiry_of(&cache.file), &others, world.now);
        let _ = out.write_all(report.as_bytes());
        return 0;
    }
    if invocation.command == Command::Refresh {
        if let Err(problem) = cache.bump_epoch(world.now) {
            let _ = writeln!(err, "vault: {problem}");
            return 1;
        }
        /* The bumped epoch is sealed into every cache, so none of the
         * profile's caches opens any more; dropping them keeps status from
         * reporting them valid. */
        for (_, path) in cache::files(&dir) {
            let _ = std::fs::remove_file(path);
        }
    }
    match resolve::credential(profile, &instance, &cache, world.vault, world.now, err) {
        Ok(credential) => {
            let line = report::resolved(&instance, credential.token.chars().count());
            let _ = out.write_all(line.as_bytes());
            0
        }
        Err(problem) => {
            let _ = writeln!(err, "vault: {problem}");
            let _ = writeln!(out, "credentials did not resolve");
            1
        }
    }
}

/// A bad invocation on stderr, or the help it asked for on stdout, and the
/// code to exit with.
fn report(error: &clap::Error, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let stream: &mut dyn Write = if error.use_stderr() { err } else { out };
    let _ = write!(stream, "{}", error.render());
    error.exit_code()
}

/// Every instance's cache, since the key they share is about to go: leaving
/// their files would only make that state look recoverable.
fn reset(dir: &Path, store: &dyn Store, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let mut failures: Vec<String> = cache::files(dir)
        .into_iter()
        .filter_map(|(_, path)| {
            std::fs::remove_file(&path)
                .err()
                .map(|error| format!("could not remove {}: {error}", path.display()))
        })
        .collect();
    failures.extend(store.delete_key().err());
    if failures.is_empty() {
        let _ = writeln!(out, "caches and hardware key removed");
        return 0;
    }
    for failure in failures {
        let _ = writeln!(err, "vault: {failure}");
    }
    1
}

#[cfg(all(test, unix))]
mod tests {
    use super::{World, run};
    use crate::bw::Vault;
    use crate::profile::Profile;
    use crate::store::Store;
    use crate::store::fake::{FakeStore, store};
    use dotfiles_test_utils::Sandbox;
    use std::collections::HashMap;

    const ITEMS: &str = r#"[{"name":"Home","login":{"uris":[{"uri":"https://home.example"}]},
        "fields":[{"name":"CLI Token","value":"s3cr3t-home"},{"name":"CLI ID","value":"home"}]},
        {"name":"Parents","login":{"uris":[{"uri":"https://parents.example"}]},
        "fields":[{"name":"CLI Token","value":"s3cr3t-parents"},{"name":"CLI ID","value":"parents"}]},
        {"name":"Grafana","login":{"uris":[{"uri":"https://grafana.example"}]},
        "fields":[{"name":"Loki Token","value":"s3cr3t-loki"}]}]"#;

    struct Run {
        code: i32,
        out: String,
        err: String,
    }

    /* Stub vault programs that record their calls, and a store whose clones
     * share what they record, so one test can watch a cache warm. */
    struct Fixture {
        sandbox: Sandbox,
        vault: Vault,
        store: FakeStore,
        env: HashMap<String, String>,
    }

    fn fixture() -> Fixture {
        let sandbox = Sandbox::new();
        let root = sandbox.root().display().to_string();
        sandbox.stub(
            "bin/session",
            &format!("echo call >>'{root}/session.calls'\nprintf s3ss\n"),
        );
        sandbox.stub(
            "bin/bw",
            &format!("[ \"$1\" = list ] && printf '%s' '{ITEMS}'\nexit 0\n"),
        );
        let vault = Vault {
            session_program: sandbox.root().join("bin/session"),
            bw: sandbox.root().join("bin/bw"),
        };
        Fixture {
            sandbox,
            vault,
            store: store(Some([3; 32])),
            env: HashMap::new(),
        }
    }

    impl Fixture {
        fn run(&self, args: &[&str]) -> Run {
            let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
            let var = |name: &str| self.env.get(name).cloned();
            let store = |_: &Profile| -> Box<dyn Store> { Box::new(self.store.clone()) };
            let world = World {
                var: &var,
                store: &store,
                vault: &self.vault,
                state: self.sandbox.root().join("state"),
                idle: 1000,
                now: 1_900_000_000,
            };
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = self
                .sandbox
                .spawning(|| run(&args, &world, &mut out, &mut err));
            Run {
                code,
                out: String::from_utf8(out).unwrap(),
                err: String::from_utf8(err).unwrap(),
            }
        }

        fn sessions(&self) -> usize {
            self.sandbox
                .read("session.calls")
                .map_or(0, |calls| calls.lines().count())
        }

        fn cached(&self, instance: &str) -> bool {
            self.sandbox
                .exists(&format!("state/hass/cache-{instance}.json"))
        }
    }

    #[test]
    fn exits_two_on_a_bad_invocation() {
        let run = fixture().run(&[]);
        assert_eq!(run.code, 2);
        assert!(run.err.contains("Usage: vault"), "{}", run.err);
    }

    #[test]
    fn answers_help_on_standard_output() {
        let run = fixture().run(&["--help"]);
        assert_eq!(
            (run.code, run.out.contains("Usage: vault")),
            (0, true),
            "{}",
            run.out
        );
    }

    #[test]
    fn exits_two_on_an_invalid_instance() {
        assert_eq!(
            fixture().run(&["hass", "check", "--instance", "../x"]).code,
            2
        );
    }

    #[test]
    fn check_reports_the_credentials_shape() {
        let run = fixture().run(&["hass", "check"]);
        assert_eq!(
            (run.code, run.out.as_str()),
            (
                0,
                "credentials resolved for 'home' (address set, token 11 chars)\n"
            )
        );
    }

    #[test]
    fn never_prints_the_token() {
        let fixture = fixture();
        for args in [["hass", "check"], ["hass", "refresh"], ["grafana", "check"]] {
            let run = fixture.run(&args);
            assert!(
                !run.out.contains("s3cr3t") && !run.err.contains("s3cr3t"),
                "{args:?}"
            );
        }
    }

    #[test]
    fn check_answers_from_the_cache_once_warm() {
        let fixture = fixture();
        fixture.run(&["hass", "check"]);

        fixture.run(&["hass", "check"]);

        assert_eq!(fixture.sessions(), 1);
    }

    #[test]
    fn check_does_not_answer_another_search_from_the_cache() {
        let mut fixture = fixture();
        fixture.run(&["hass", "check"]);
        fixture.env.insert("HASS_VAULT_ITEM".into(), "Home".into());

        fixture.run(&["hass", "check"]);

        assert_eq!(fixture.sessions(), 2);
    }

    #[test]
    fn check_does_not_open_one_instances_cache_as_another() {
        let fixture = fixture();
        fixture.run(&["hass", "check"]);
        let state = fixture.sandbox.root().join("state/hass");
        std::fs::copy(
            state.join("cache-home.json"),
            state.join("cache-parents.json"),
        )
        .unwrap();

        fixture.run(&["hass", "check", "--instance", "parents"]);

        assert_eq!(fixture.sessions(), 2);
    }

    #[test]
    fn check_explains_a_refusal() {
        let run = fixture().run(&["hass", "check", "--instance", "lake"]);
        assert_eq!(
            (run.code, run.out.as_str()),
            (1, "credentials did not resolve\n")
        );
        assert!(
            run.err.contains("(available: home, parents)"),
            "{}",
            run.err
        );
    }

    #[test]
    fn status_reports_every_cached_instance() {
        let fixture = fixture();
        fixture.run(&["hass", "check"]);
        fixture.run(&["hass", "check", "--instance", "parents"]);

        let run = fixture.run(&["hass", "status"]);

        assert_eq!(
            run.out,
            "home (current): cached credentials valid for 1000s\n\
             parents: cached credentials valid for 1000s\n"
        );
    }

    #[test]
    fn status_touches_neither_the_store_nor_the_vault() {
        let fixture = fixture();
        fixture.run(&["hass", "status"]);
        assert_eq!((fixture.sessions(), fixture.store.ensured.get()), (0, 0));
    }

    #[test]
    fn refresh_resolves_again_from_the_vault() {
        let fixture = fixture();
        fixture.run(&["hass", "check"]);

        fixture.run(&["hass", "refresh"]);

        assert_eq!(fixture.sessions(), 2);
    }

    #[test]
    fn refresh_leaves_a_cache_sealed_before_it_unreadable() {
        /* As a resolve already in flight when the refresh lands would write
         * one back. */
        let fixture = fixture();
        fixture.run(&["hass", "check"]);
        let cache = fixture.sandbox.root().join("state/hass/cache-home.json");
        let sealed_before = std::fs::read(&cache).unwrap();
        fixture.run(&["hass", "refresh"]);
        std::fs::write(&cache, sealed_before).unwrap();

        fixture.run(&["hass", "check"]);

        assert_eq!(fixture.sessions(), 3);
    }

    #[test]
    fn refresh_drops_the_other_instances_caches() {
        /* The bumped epoch leaves them unable to open, so keeping them would
         * only make status report them valid. */
        let fixture = fixture();
        fixture.run(&["hass", "check", "--instance", "parents"]);

        fixture.run(&["hass", "refresh"]);

        assert!(!fixture.cached("parents"));
    }

    #[test]
    fn reset_removes_every_cache_and_the_key() {
        let fixture = fixture();
        fixture.run(&["hass", "check"]);
        fixture.run(&["hass", "check", "--instance", "parents"]);

        let run = fixture.run(&["hass", "reset"]);

        assert_eq!(run.out, "caches and hardware key removed\n");
        assert!(fixture.store.deleted.get());
        assert!(!fixture.cached("home") && !fixture.cached("parents"));
    }

    #[test]
    fn reset_reports_a_key_it_could_not_delete() {
        let mut fixture = fixture();
        fixture.store.deletable = false;

        let run = fixture.run(&["hass", "reset"]);

        assert_eq!((run.code, run.out.as_str()), (1, ""));
        assert!(run.err.contains("could not delete the key"), "{}", run.err);
    }

    #[test]
    fn reset_ignores_an_invalid_instance_in_the_environment() {
        /* It acts on every instance, so a bad current one mustn't keep the
         * user from clearing them. */
        let mut fixture = fixture();
        fixture
            .env
            .insert("HASS_VAULT_INSTANCE".into(), "My House".into());

        assert_eq!(fixture.run(&["hass", "reset"]).code, 0);
    }
}
