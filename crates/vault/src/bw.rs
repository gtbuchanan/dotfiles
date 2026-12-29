//! Reaching the Bitwarden vault through the bw CLI.

use crate::select::Item;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The programs that reach the vault.
pub struct Vault {
    /// What prints the cached session, and may raise a fingerprint,
    /// biometric or master-password dialog to unlock it.
    pub session_program: PathBuf,
    pub session_args: Vec<OsString>,
    pub bw: PathBuf,
}

impl Vault {
    /// The vault reached through the bw wrapper at `wrapper`, whose
    /// `session key` holds the session, and the bw CLI at `bw`.
    #[must_use]
    pub fn through_wrapper(wrapper: PathBuf, bw: PathBuf) -> Self {
        Self {
            session_program: wrapper,
            session_args: vec!["session".into(), "key".into()],
            bw,
        }
    }

    /// The session key, unlocking the vault when the session cache is cold.
    /// The session program's prompts and diagnostics keep the caller's
    /// stderr.
    ///
    /// # Errors
    ///
    /// When no session comes back.
    pub fn session(&self) -> Result<String, String> {
        let output = Command::new(&self.session_program)
            .args(&self.session_args)
            .stderr(Stdio::inherit())
            .output()
            .map_err(|error| {
                format!("could not run {}: {error}", self.session_program.display())
            })?;
        let session = output.status.success().then_some(output.stdout);
        session
            .and_then(|session| String::from_utf8(session).ok())
            .map(|session| session.trim().to_owned())
            .filter(|session| !session.is_empty())
            .ok_or_else(|| "could not unlock the vault".into())
    }

    /* The session goes in bw's environment alone, never `--session`, which
     * would put it on the command line. `--nointeraction` makes a session the
     * vault has since invalidated fail instead of prompting into the output
     * this parses, and `--raw` keeps bw's chatter out of it. */
    fn bw(&self, session: &str, args: &[&str]) -> Command {
        let mut command = Command::new(&self.bw);
        command
            .args(args)
            .args(["--nointeraction", "--raw"])
            .env("BW_SESSION", session)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    /// The items `query` matches. Syncs first, every time: the CLI serves a
    /// local copy of the vault it refreshes only on an explicit sync, so a
    /// rotated token would otherwise still be found. A failed sync still
    /// searches the local copy.
    ///
    /// # Errors
    ///
    /// When the search itself fails, so a session the vault has since revoked
    /// isn't reported as a search that matched nothing.
    pub fn search(&self, session: &str, query: &str) -> Result<Vec<Item>, String> {
        self.items(session, &["--search", query])
            .map_err(|error| format!("could not search the vault; {error}"))
    }

    /// Every item in the vault, synced first as [`Vault::search`] is.
    ///
    /// # Errors
    ///
    /// When the listing fails, so a revoked session isn't reported as an
    /// empty vault.
    pub fn list(&self, session: &str) -> Result<Vec<Item>, String> {
        self.items(session, &[])
            .map_err(|error| format!("could not list the vault; {error}"))
    }

    fn items(&self, session: &str, filter: &[&str]) -> Result<Vec<Item>, String> {
        let _ = self.bw(session, &["sync"]).stdout(Stdio::null()).status();
        let args: Vec<&str> = ["list", "items"].iter().chain(filter).copied().collect();
        let output = self
            .bw(session, &args)
            .output()
            .map_err(|error| format!("could not run bw: {error}"))?;
        if !output.status.success() {
            return Err("is the session still valid?".into());
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|error| format!("could not read bw's output: {error}"))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::Vault;
    use gtbuchanan_test_utils::Sandbox;

    /* Stubs for the session wrapper and bw that record their arguments and
     * the session each saw, with the sandbox's path written in, since the
     * vault runs them outside the sandbox's environment. The session wrapper
     * prints `session` and exits `session_exit`; bw's `list` prints `items`
     * and exits `list_exit`. */
    fn vault(
        sandbox: &Sandbox,
        session: &str,
        session_exit: u8,
        items: &str,
        list_exit: u8,
    ) -> Vault {
        let root = sandbox.root().display();
        sandbox.stub(
            "bin/session",
            &format!(
                "printf '%s\\n' \"$*\" >>'{root}/session.calls'\nprintf '%s' '{session}'\nexit {session_exit}\n"
            ),
        );
        sandbox.stub(
            "bin/bw",
            &format!(
                r#"printf '%s|%s\n' "$*" "${{BW_SESSION-<unset>}}" >>'{root}/bw.calls'
[ "$1" = list ] || exit 0
printf '%s' '{items}'
exit {list_exit}
"#
            ),
        );
        Vault::through_wrapper(
            sandbox.root().join("bin/session"),
            sandbox.root().join("bin/bw"),
        )
    }

    fn bw_calls(sandbox: &Sandbox) -> Vec<String> {
        sandbox
            .read("bw.calls")
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn takes_the_session_from_the_wrapper() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "s3ss", 0, "[]", 0);
        assert_eq!(sandbox.spawning(|| vault.session()), Ok("s3ss".into()));
    }

    #[test]
    fn asks_the_wrapper_for_the_session_key() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "s3ss", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.session());

        assert_eq!(
            sandbox.read("session.calls").as_deref(),
            Some("session key\n")
        );
    }

    #[test]
    fn fails_without_a_session() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);
        assert!(sandbox.spawning(|| vault.session()).is_err());
    }

    #[test]
    fn fails_when_the_wrapper_fails_whatever_it_printed() {
        /* Text a failing wrapper left on stdout would otherwise become the
         * session every bw call carries. */
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "half a diagnostic", 1, "[]", 0);
        assert!(sandbox.spawning(|| vault.session()).is_err());
    }

    #[test]
    fn syncs_before_searching() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.search("s3ss", "Home Assistant"));

        let calls = bw_calls(&sandbox);
        let commands: Vec<&str> = calls
            .iter()
            .filter_map(|call| call.split([' ', '|']).next())
            .collect();
        assert_eq!(commands, ["sync", "list"]);
    }

    #[test]
    fn searches_for_the_query_without_prompting() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.search("s3ss", "Home Assistant"));

        assert!(
            bw_calls(&sandbox).iter().any(|call| call
                .starts_with("list items --search Home Assistant --nointeraction --raw|")),
            "{:?}",
            bw_calls(&sandbox)
        );
    }

    #[test]
    fn hands_bw_the_session_through_its_environment() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.search("s3ss", "Home Assistant"));

        let calls = bw_calls(&sandbox);
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!(
            calls.iter().all(|call| call.ends_with("|s3ss")),
            "{calls:?}"
        );
    }

    #[test]
    fn returns_the_items_found() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, r#"[{"name":"Grafana"}]"#, 0);

        let found = sandbox.spawning(|| vault.search("s", "Grafana")).unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name.as_deref(), Some("Grafana"));
    }

    #[test]
    fn finds_nothing_when_nothing_matches() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);
        assert_eq!(
            sandbox
                .spawning(|| vault.search("s", "Grafana"))
                .map(|found| found.len()),
            Ok(0)
        );
    }

    #[test]
    fn fails_when_the_search_fails_whatever_it_printed() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 1);
        assert!(sandbox.spawning(|| vault.search("s", "Grafana")).is_err());
    }

    #[test]
    fn syncs_before_listing() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.list("s3ss"));

        let calls = bw_calls(&sandbox);
        let commands: Vec<&str> = calls
            .iter()
            .filter_map(|call| call.split([' ', '|']).next())
            .collect();
        assert_eq!(commands, ["sync", "list"]);
    }

    #[test]
    fn lists_every_item_without_prompting() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 0);

        let _ = sandbox.spawning(|| vault.list("s3ss"));

        let calls = bw_calls(&sandbox);
        assert!(
            calls
                .iter()
                .any(|call| call.starts_with("list items --nointeraction --raw|s3ss")),
            "{calls:?}"
        );
    }

    #[test]
    fn returns_the_items_listed() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, r#"[{"name":"a"},{"name":"b"}]"#, 0);
        assert_eq!(
            sandbox
                .spawning(|| vault.list("s"))
                .map(|found| found.len()),
            Ok(2)
        );
    }

    #[test]
    fn fails_when_the_listing_fails_whatever_it_printed() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "[]", 1);
        assert!(sandbox.spawning(|| vault.list("s")).is_err());
    }

    #[test]
    fn fails_when_the_search_prints_no_json() {
        let sandbox = Sandbox::new();
        let vault = vault(&sandbox, "", 0, "oops", 0);
        assert!(sandbox.spawning(|| vault.search("s", "Grafana")).is_err());
    }
}
