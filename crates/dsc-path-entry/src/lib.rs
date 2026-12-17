//! The decisions behind the `Dotfiles.Windows/PathEntry` DSC resource, which
//! owns one entry of a PATH-like variable. It asserts only that the entry is
//! present and, given an anchor, that it comes before that anchor, so several
//! instances on one variable never contend for a position. The registry is
//! the caller's concern; everything here works on the list of entries.

/// What one resource instance asks of a PATH-like variable.
pub struct Desired<'a> {
    /// The entry, written to the variable as given.
    pub entry: &'a str,
    /// The entries this one must precede, each when both are present.
    pub before: &'a [String],
    /// Whether the entry should be present at all.
    pub exist: bool,
}

/// The entries of a `;`-separated variable, without empty ones.
#[must_use]
pub fn split(value: &str) -> Vec<String> {
    value
        .split(';')
        .filter(|entry| !entry.is_empty())
        .map(String::from)
        .collect()
}

/// The form two entries are compared in: expanded, without a trailing `\`,
/// and in lowercase, since Windows paths ignore case.
fn key(entry: &str, expand: &impl Fn(&str) -> String) -> String {
    expand(entry).trim_end_matches('\\').to_lowercase()
}

/// The indexes of `entries` that are `entry`.
fn positions(entries: &[String], entry: &str, expand: &impl Fn(&str) -> String) -> Vec<usize> {
    let wanted = key(entry, expand);
    entries
        .iter()
        .enumerate()
        .filter(|(_, candidate)| key(candidate, expand) == wanted)
        .map(|(index, _)| index)
        .collect()
}

/// Whether `entries` holds `entry`, compared after `expand` has expanded
/// their variables, ignoring case and a trailing `\`.
#[must_use]
pub fn present(entries: &[String], entry: &str, expand: impl Fn(&str) -> String) -> bool {
    !positions(entries, entry, &expand).is_empty()
}

/// The index in `entries` of the anchor `before` names that comes first, if
/// any of them is present.
fn anchor(
    entries: &[String],
    before: &[String],
    expand: &impl Fn(&str) -> String,
) -> Option<usize> {
    before
        .iter()
        .filter_map(|before| positions(entries, before, expand).first().copied())
        .min()
}

/// Whether `entry` comes before every anchor in `before` that `entries`
/// holds: true unless the entry is present and its first copy is behind one.
#[must_use]
pub fn in_order(
    entries: &[String],
    entry: &str,
    before: &[String],
    expand: impl Fn(&str) -> String,
) -> bool {
    match (
        positions(entries, entry, &expand).first().copied(),
        anchor(entries, before, &expand),
    ) {
        (Some(index), Some(anchor)) => index < anchor,
        _ => true,
    }
}

/// Whether `entries` already satisfies `desired`: present exactly once, and
/// ahead of each of its anchors that is present too; or absent, when it
/// shouldn't exist.
#[must_use]
pub fn in_desired_state(
    entries: &[String],
    desired: &Desired,
    expand: impl Fn(&str) -> String,
) -> bool {
    let found = positions(entries, desired.entry, &expand);
    if !desired.exist {
        return found.is_empty();
    }
    found.len() == 1 && in_order(entries, desired.entry, desired.before, &expand)
}

/// `entries` with `desired` applied, every other entry left as it was. A
/// present entry ahead of its anchors keeps its place and the text it is
/// stored as, losing only later copies of itself. One behind any anchor, or
/// missing, goes in just before the first anchor present, or last without one.
#[must_use]
pub fn applied(
    entries: &[String],
    desired: &Desired,
    expand: impl Fn(&str) -> String,
) -> Vec<String> {
    let found = positions(entries, desired.entry, &expand);
    let without = |entries: &[String], skip: &[usize]| -> Vec<String> {
        entries
            .iter()
            .enumerate()
            .filter(|(index, _)| !skip.contains(index))
            .map(|(_, entry)| entry.clone())
            .collect()
    };
    if !desired.exist {
        return without(entries, &found);
    }
    if let Some(&first) = found.first()
        && anchor(entries, desired.before, &expand).is_none_or(|anchor| first < anchor)
    {
        return without(entries, &found[1..]);
    }
    let mut rest = without(entries, &found);
    let at = anchor(&rest, desired.before, &expand).unwrap_or(rest.len());
    rest.insert(at, desired.entry.to_owned());
    rest
}

#[cfg(test)]
mod tests {
    use super::{Desired, applied, in_desired_state, in_order, present, split};

    /// Expands the one variable the tests use, as Windows would.
    fn expand(entry: &str) -> String {
        entry.replace("%PROGRAMFILES%", r"C:\Program Files")
    }

    fn entries(value: &str) -> Vec<String> {
        split(value)
    }

    fn present_entry(entry: &str) -> Desired<'_> {
        Desired {
            entry,
            before: &[],
            exist: true,
        }
    }

    fn entry_before<'a>(entry: &'a str, before: &'a [String]) -> Desired<'a> {
        Desired {
            entry,
            before,
            exist: true,
        }
    }

    fn anchors(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.to_owned()).collect()
    }

    #[test]
    fn a_present_entry_is_in_its_desired_state() {
        assert!(in_desired_state(
            &entries(r"C:\a;C:\vim;C:\b"),
            &present_entry(r"C:\vim"),
            expand
        ));
    }

    #[test]
    fn a_missing_entry_is_appended() {
        assert_eq!(
            applied(&entries(r"C:\a;C:\b"), &present_entry(r"C:\vim"), expand),
            entries(r"C:\a;C:\b;C:\vim")
        );
    }

    #[test]
    fn a_missing_entry_goes_just_before_its_anchor() {
        assert_eq!(
            applied(
                &entries(r"C:\a;C:\shims;C:\b"),
                &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims"])),
                expand
            ),
            entries(r"C:\a;C:\wrappers;C:\shims;C:\b")
        );
    }

    #[test]
    fn an_entry_after_its_anchor_is_not_in_its_desired_state() {
        assert!(!in_desired_state(
            &entries(r"C:\shims;C:\wrappers"),
            &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims"])),
            expand
        ));
    }

    #[test]
    fn an_entry_after_its_anchor_moves_just_before_it() {
        assert_eq!(
            applied(
                &entries(r"C:\a;C:\shims;C:\b;C:\wrappers"),
                &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims"])),
                expand
            ),
            entries(r"C:\a;C:\wrappers;C:\shims;C:\b")
        );
    }

    #[test]
    fn an_entry_anywhere_before_its_anchor_is_in_its_desired_state() {
        assert!(in_desired_state(
            &entries(r"C:\wrappers;C:\a;C:\shims"),
            &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims"])),
            expand
        ));
    }

    #[test]
    fn an_absent_anchor_asks_only_for_presence() {
        assert!(in_desired_state(
            &entries(r"C:\a;C:\wrappers"),
            &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims"])),
            expand
        ));
    }

    #[test]
    fn entries_match_through_variables_case_and_a_trailing_backslash() {
        assert!(present(
            &entries(r"c:\program files\VIM\"),
            r"%PROGRAMFILES%\Vim",
            expand
        ));
    }

    #[test]
    fn a_present_entry_keeps_the_text_it_is_stored_as() {
        assert_eq!(
            applied(
                &entries(r"C:\Program Files\Vim;C:\a"),
                &present_entry(r"%PROGRAMFILES%\Vim"),
                expand
            ),
            entries(r"C:\Program Files\Vim;C:\a")
        );
    }

    #[test]
    fn a_repeated_entry_is_not_in_its_desired_state() {
        assert!(!in_desired_state(
            &entries(r"C:\vim;C:\a;C:\vim"),
            &present_entry(r"C:\vim"),
            expand
        ));
    }

    #[test]
    fn a_repeated_entry_keeps_only_its_first_copy() {
        assert_eq!(
            applied(
                &entries(r"C:\vim;C:\a;C:\vim;C:\a"),
                &present_entry(r"C:\vim"),
                expand
            ),
            entries(r"C:\vim;C:\a;C:\a")
        );
    }

    #[test]
    fn an_absent_entry_is_removed_with_every_copy() {
        let desired = Desired {
            entry: r"C:\vim",
            before: &[],
            exist: false,
        };

        assert_eq!(
            applied(&entries(r"C:\vim;C:\a;c:\VIM\"), &desired, expand),
            entries(r"C:\a")
        );
    }

    #[test]
    fn an_entry_behind_its_anchor_is_out_of_order() {
        assert!(!in_order(
            &entries(r"C:\shims;C:\wrappers"),
            r"C:\wrappers",
            &anchors(&[r"C:\shims"]),
            expand
        ));
    }

    #[test]
    fn an_entry_behind_a_later_named_anchor_is_out_of_order() {
        assert!(!in_order(
            &entries(r"C:\pnpm;C:\wrappers;C:\shims"),
            r"C:\wrappers",
            &anchors(&[r"C:\shims", r"C:\pnpm"]),
            expand
        ));
    }

    #[test]
    fn an_entry_behind_an_anchor_moves_just_before_the_first_anchor() {
        assert_eq!(
            applied(
                &entries(r"C:\a;C:\pnpm;C:\b;C:\wrappers;C:\shims"),
                &entry_before(r"C:\wrappers", &anchors(&[r"C:\shims", r"C:\pnpm"])),
                expand
            ),
            entries(r"C:\a;C:\wrappers;C:\pnpm;C:\b;C:\shims")
        );
    }

    #[test]
    fn a_missing_entry_skips_an_absent_anchor() {
        assert_eq!(
            applied(
                &entries(r"C:\a;C:\shims"),
                &entry_before(r"C:\wrappers", &anchors(&[r"C:\pnpm", r"C:\shims"])),
                expand
            ),
            entries(r"C:\a;C:\wrappers;C:\shims")
        );
    }

    #[test]
    fn an_entry_ahead_of_its_anchor_is_in_order() {
        assert!(in_order(
            &entries(r"C:\wrappers;C:\shims"),
            r"C:\wrappers",
            &anchors(&[r"C:\shims"]),
            expand
        ));
    }
}
