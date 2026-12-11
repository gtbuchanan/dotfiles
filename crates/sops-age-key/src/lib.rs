//! Reads the SOPS age identity out of the Bitwarden vault, for sops to take
//! through `SOPS_AGE_KEY_CMD`.

use dotfiles_vault::select::Item;

/// The item name searched when `SOPS_AGE_KEY_ITEM` is unset.
pub const DEFAULT_QUERY: &str = "SOPS/AGE Key";

/// What a run was asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Print the identity, for sops.
    Identity,
    /// Report how many identities resolved, never the identity itself.
    Check,
}

/// The command `arg` names, `identity` when there is none.
///
/// # Errors
///
/// When `arg` names no command.
pub fn command(arg: Option<&str>) -> Result<Command, String> {
    match arg {
        None | Some("identity") => Ok(Command::Identity),
        Some("check") => Ok(Command::Check),
        Some(other) => Err(format!(
            "unknown command: {other} (expected identity|check)"
        )),
    }
}

/* The identity is kept as a secure note holding keys.txt verbatim, so a
 * backup and the live copy are the same item. Only the key lines are taken:
 * sops tolerates the comments, but the public key in them is no use to it. */
fn keys(item: &Item) -> Vec<String> {
    item.notes
        .as_deref()
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .filter(|line| line.starts_with("AGE-SECRET-KEY-1"))
        .map(str::to_owned)
        .collect()
}

/// The identities held by the one item among `items` whose notes carry any.
/// bw matches names loosely, so the search that found `items` is a prefilter,
/// and an ambiguous match is refused rather than guessed.
///
/// # Errors
///
/// When no item carries an identity, or more than one does.
pub fn identities(items: &[Item], query: &str) -> Result<Vec<String>, String> {
    let mut holding: Vec<Vec<String>> = items
        .iter()
        .map(keys)
        .filter(|keys| !keys.is_empty())
        .collect();
    match holding.len() {
        0 => Err(format!(
            "no vault item matching '{query}' holds an age identity in its notes; set SOPS_AGE_KEY_ITEM to search another name"
        )),
        1 => Ok(holding.swap_remove(0)),
        count => Err(format!(
            "{count} vault items matching '{query}' hold an age identity; refusing to guess"
        )),
    }
}

/// What `check` reports when `count` identities resolved.
#[must_use]
pub fn summary(count: usize) -> String {
    if count == 1 {
        "1 age identity resolved".into()
    } else {
        format!("{count} age identities resolved")
    }
}

#[cfg(test)]
mod tests {
    use super::{Command, command, identities, summary};
    use dotfiles_vault::select::Item;

    /* Shaped like what age-keygen writes, which is what a backup of keys.txt
     * holds. */
    const IDENTITY: &str =
        "AGE-SECRET-KEY-1QQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQSTUB1";
    const OTHER: &str =
        "AGE-SECRET-KEY-1ZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZZSTUB2";

    fn keys_txt(identities: &[&str]) -> String {
        let mut text =
            String::from("# created: 2026-01-01T00:00:00Z\n# public key: age1stubpublickey\n");
        for identity in identities {
            text.push_str(identity);
            text.push('\n');
        }
        text
    }

    fn note(notes: &str) -> Item {
        Item {
            name: Some("SOPS/AGE Key".into()),
            notes: Some(notes.into()),
            ..Item::default()
        }
    }

    #[test]
    fn no_argument_is_identity() {
        // sops runs SOPS_AGE_KEY_CMD with no arguments.
        assert_eq!(command(None), Ok(Command::Identity));
    }

    #[test]
    fn identity_is_a_command() {
        assert_eq!(command(Some("identity")), Ok(Command::Identity));
    }

    #[test]
    fn check_is_a_command() {
        assert_eq!(command(Some("check")), Ok(Command::Check));
    }

    #[test]
    fn an_unknown_command_names_the_known_ones() {
        assert_eq!(
            command(Some("print")),
            Err("unknown command: print (expected identity|check)".into())
        );
    }

    #[test]
    fn takes_only_the_key_lines() {
        assert_eq!(
            identities(&[note(&keys_txt(&[IDENTITY]))], "q"),
            Ok(vec![IDENTITY.to_owned()])
        );
    }

    #[test]
    fn takes_every_key_in_the_note() {
        assert_eq!(
            identities(&[note(&keys_txt(&[IDENTITY, OTHER]))], "q"),
            Ok(vec![IDENTITY.to_owned(), OTHER.to_owned()])
        );
    }

    #[test]
    fn strips_a_trailing_carriage_return() {
        /* lines() drops the \r of a CRLF, but not a bare one closing a note
         * saved from Windows without a final newline. */
        assert_eq!(
            identities(&[note(&format!("{IDENTITY}\r"))], "q"),
            Ok(vec![IDENTITY.to_owned()])
        );
    }

    #[test]
    fn passes_over_matches_without_a_key() {
        let items = [
            note("not a key"),
            Item::default(),
            note(&keys_txt(&[IDENTITY])),
        ];
        assert_eq!(identities(&items, "q"), Ok(vec![IDENTITY.to_owned()]));
    }

    #[test]
    fn refuses_two_items_carrying_keys() {
        let items = [note(&keys_txt(&[IDENTITY])), note(&keys_txt(&[OTHER]))];
        assert_eq!(
            identities(&items, "SOPS/AGE Key"),
            Err(
                "2 vault items matching 'SOPS/AGE Key' hold an age identity; refusing to guess"
                    .into()
            )
        );
    }

    #[test]
    fn refuses_when_no_item_carries_a_key() {
        assert_eq!(
            identities(&[note("not a key")], "SOPS/AGE Key"),
            Err("no vault item matching 'SOPS/AGE Key' holds an age identity in its notes; set SOPS_AGE_KEY_ITEM to search another name".into())
        );
    }

    #[test]
    fn summarizes_one_identity_in_the_singular() {
        assert_eq!(summary(1), "1 age identity resolved");
    }

    #[test]
    fn summarizes_several_identities_in_the_plural() {
        assert_eq!(summary(2), "2 age identities resolved");
    }
}
