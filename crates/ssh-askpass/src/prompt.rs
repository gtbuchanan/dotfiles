//! Reading ssh's prompt, and choosing the vault item that answers one.

use dotfiles_vault::select::Item;

/// The kinds of prompt ssh routes here, each answered differently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// A host-key question, carrying the text to show the user.
    HostKey(String),
    /// A password prompt for the named host.
    Password(String),
    /// Anything else, notably a key passphrase.
    Other,
}

/// What `prompt` asks for.
#[must_use]
pub fn classify(prompt: &str) -> Prompt {
    /* `Are you sure you want to continue connecting (yes/no/[fingerprint])?`
     * and the changed-host-key variants. Two buttons can't return ssh's third
     * answer, a pasted fingerprint, so the question stops offering it. */
    if prompt.contains("(yes/no") {
        return Prompt::HostKey(prompt.replacen("/[fingerprint])", ")", 1));
    }
    password_account(prompt).map_or(Prompt::Other, |account| {
        Prompt::Password(host(account).to_owned())
    })
}

/// The account a password prompt is for: the `user@host` of password auth's
/// `user@host's password:`, or what keyboard-interactive's `(user@host)
/// Password:` names, which may be the host alone.
#[must_use]
pub fn password_account(prompt: &str) -> Option<&str> {
    auth_account(prompt).or_else(|| interactive_account(prompt))
}

/* Password auth: `user@host's password:`. */
fn auth_account(prompt: &str) -> Option<&str> {
    let (user, rest) = prompt.split_once('@')?;
    let (host, tail) = rest.split_once('\'')?;
    (!user.is_empty() && !host.is_empty() && tail.starts_with("s password:"))
        .then(|| &prompt[..user.len() + 1 + host.len()])
}

/* Keyboard-interactive: `(user@host) Password:`, the user optional. */
fn interactive_account(prompt: &str) -> Option<&str> {
    let (inner, tail) = prompt.strip_prefix('(')?.split_once(')')?;
    (!inner.is_empty() && tail.trim_start().starts_with("Password:")).then_some(inner)
}

/* The host an account names: what follows the user, or all of it when it
 * names no user. */
fn host(account: &str) -> &str {
    match account.split_once('@') {
        Some((user, host)) if !user.is_empty() && !host.is_empty() => host,
        _ => account,
    }
}

/// The host name `ssh -G` printed, from its `hostname` line.
#[must_use]
pub fn hostname(config: &str) -> Option<String> {
    config.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some("hostname"))
            .then(|| words.next())
            .flatten()
            .map(str::to_owned)
    })
}

/// The URIs a vault item for `target` may carry, most specific first: the
/// prompt may name the host by alias while the item holds its full name, or
/// the reverse.
#[must_use]
pub fn candidates(target: &str, resolved: Option<&str>) -> Vec<String> {
    let short = target.split('.').next().unwrap_or(target);
    let mut hosts = vec![target];
    for host in [resolved.unwrap_or_default(), short] {
        if !host.is_empty() && !hosts.contains(&host) {
            hosts.push(host);
        }
    }
    hosts.iter().map(|host| format!("ssh://{host}")).collect()
}

/// What the search offered for a host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostChoice {
    /// One item matched, holding this password.
    One(String),
    /// Several items matched the same URI.
    Ambiguous(usize),
    /// No item matched with a password.
    Nothing,
}

fn carries(item: &Item, uri: &str) -> bool {
    item.login.as_ref().is_some_and(|login| {
        login.uris.iter().any(|carried| {
            carried
                .uri
                .as_deref()
                .is_some_and(|carried| carried.eq_ignore_ascii_case(uri))
        })
    })
}

/// The password of the one item carrying the first of `candidates` that any
/// item carries. URIs match whole, ignoring case as host names do, never by
/// bw's own URI matching, which
/// defaults to the base domain and would hand one host's password to
/// another. Ambiguity is refused rather than guessed: picking one of several
/// would send a credential the user never chose.
#[must_use]
pub fn choose(items: &[Item], candidates: &[String]) -> HostChoice {
    let matched = candidates.iter().find_map(|uri| {
        let matched: Vec<&Item> = items.iter().filter(|item| carries(item, uri)).collect();
        (!matched.is_empty()).then_some(matched)
    });
    match matched.as_deref() {
        Some([item]) => item
            .login
            .as_ref()
            .and_then(|login| login.password.clone())
            .filter(|password| !password.is_empty())
            .map_or(HostChoice::Nothing, HostChoice::One),
        Some(several) => HostChoice::Ambiguous(several.len()),
        None => HostChoice::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::{HostChoice, Prompt, candidates, choose, classify, hostname};
    use dotfiles_vault::select::{Item, Login, Uri};

    fn login(uri: &str, password: &str) -> Item {
        Item {
            login: Some(Login {
                uris: vec![Uri {
                    uri: Some(uri.into()),
                }],
                password: Some(password.into()),
            }),
            ..Item::default()
        }
    }

    fn owned(uris: &[&str]) -> Vec<String> {
        uris.iter().map(|uri| (*uri).to_owned()).collect()
    }

    #[test]
    fn reads_the_host_from_a_password_prompt() {
        assert_eq!(
            classify("admin@sw01.example.com's password: "),
            Prompt::Password("sw01.example.com".into())
        );
    }

    #[test]
    fn reads_the_host_from_a_keyboard_interactive_prompt() {
        assert_eq!(
            classify("(admin@sw01) Password: "),
            Prompt::Password("sw01".into())
        );
    }

    #[test]
    fn reads_the_host_from_a_keyboard_interactive_prompt_without_a_user() {
        assert_eq!(
            classify("(sw01)  Password:"),
            Prompt::Password("sw01".into())
        );
    }

    #[test]
    fn treats_a_key_passphrase_as_other() {
        assert_eq!(
            classify("Enter passphrase for key '/home/u/.ssh/id_ed25519': "),
            Prompt::Other
        );
    }

    #[test]
    fn treats_a_password_prompt_without_a_user_as_other() {
        assert_eq!(classify("@sw01's password: "), Prompt::Other);
    }

    #[test]
    fn drops_the_fingerprint_answer_from_a_host_key_question() {
        /* Two buttons can't return a pasted fingerprint, so the question
         * stops offering one. */
        assert_eq!(
            classify(
                "The authenticity of host 'sw01' can't be established.\n\
                 Are you sure you want to continue connecting (yes/no/[fingerprint])?"
            ),
            Prompt::HostKey(
                "The authenticity of host 'sw01' can't be established.\n\
                 Are you sure you want to continue connecting (yes/no)?"
                    .into()
            )
        );
    }

    #[test]
    fn classifies_a_question_without_the_fingerprint_answer_as_a_host_key() {
        assert_eq!(
            classify("Are you sure (yes/no)?"),
            Prompt::HostKey("Are you sure (yes/no)?".into())
        );
    }

    #[test]
    fn reads_the_hostname_ssh_resolved() {
        assert_eq!(
            hostname("user u\nhostname sw01.example.com\nport 22\n"),
            Some("sw01.example.com".into())
        );
    }

    #[test]
    fn has_no_hostname_when_ssh_printed_none() {
        assert_eq!(hostname("user u\nport 22\n"), None);
    }

    #[test]
    fn tries_the_target_then_the_resolved_name_then_the_short_one() {
        assert_eq!(
            candidates("sw01.lan", Some("sw01.example.com")),
            owned(&["ssh://sw01.lan", "ssh://sw01.example.com", "ssh://sw01"])
        );
    }

    #[test]
    fn tries_each_spelling_once() {
        assert_eq!(candidates("sw01", Some("sw01")), owned(&["ssh://sw01"]));
    }

    #[test]
    fn tries_the_target_alone_when_nothing_resolved() {
        assert_eq!(candidates("sw01", None), owned(&["ssh://sw01"]));
    }

    #[test]
    fn takes_the_password_of_the_item_carrying_the_uri() {
        let items = [login("ssh://sw02", "no"), login("ssh://sw01", "yes")];
        assert_eq!(
            choose(&items, &owned(&["ssh://sw01"])),
            HostChoice::One("yes".into())
        );
    }

    #[test]
    fn prefers_the_more_specific_spelling() {
        let items = [
            login("ssh://sw01", "short"),
            login("ssh://sw01.lan", "full"),
        ];
        assert_eq!(
            choose(&items, &owned(&["ssh://sw01.lan", "ssh://sw01"])),
            HostChoice::One("full".into())
        );
    }

    #[test]
    fn matches_a_uri_typed_with_other_capitals() {
        /* Host names ignore case, so a full name in capitals still wins over
         * a short name on another item. */
        let items = [
            login("ssh://SW01.example.com", "full"),
            login("ssh://sw01", "short"),
        ];
        assert_eq!(
            choose(&items, &owned(&["ssh://sw01.example.com", "ssh://sw01"])),
            HostChoice::One("full".into())
        );
    }

    #[test]
    fn matches_the_whole_uri() {
        /* bw's own URI matching defaults to the base domain, which would hand
         * one host's password to another. */
        let items = [login("ssh://sw01.example.com", "other")];
        assert_eq!(
            choose(&items, &owned(&["ssh://sw02.example.com"])),
            HostChoice::Nothing
        );
    }

    #[test]
    fn refuses_two_items_carrying_the_uri() {
        let items = [login("ssh://sw01", "a"), login("ssh://sw01", "b")];
        assert_eq!(
            choose(&items, &owned(&["ssh://sw01"])),
            HostChoice::Ambiguous(2)
        );
    }

    #[test]
    fn has_nothing_when_the_item_holds_no_password() {
        let items = [login("ssh://sw01", "")];
        assert_eq!(choose(&items, &owned(&["ssh://sw01"])), HostChoice::Nothing);
    }
}
