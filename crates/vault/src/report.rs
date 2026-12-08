//! What `vault` tells the user, as text from plain data.

use crate::instance::Instance;

/// `check`'s line for a credential that resolved: its shape, never its value.
#[must_use]
pub fn resolved(instance: &Instance, token_chars: usize) -> String {
    let subject = match instance {
        Instance::Single => String::new(),
        Instance::Named(id) => format!(" for '{id}'"),
    };
    format!("credentials resolved{subject} (address set, token {token_chars} chars)\n")
}

/// `status`'s lines: the current instance first, warm or not, then each other
/// instance with a cache, from the expiry each claims.
#[must_use]
pub fn status(
    current: &Instance,
    current_expiry: u64,
    others: &[(Instance, u64)],
    now: u64,
) -> String {
    std::iter::once(line(current, " (current)", current_expiry, now))
        .chain(
            others
                .iter()
                .filter(|(instance, _)| instance != current)
                .map(|(instance, expiry)| line(instance, "", *expiry, now)),
        )
        .collect()
}

fn line(instance: &Instance, suffix: &str, expiry: u64, now: u64) -> String {
    let label = match instance {
        Instance::Single => String::new(),
        Instance::Named(id) => format!("{id}{suffix}: "),
    };
    let state = if expiry > now {
        format!("cached credentials valid for {}s", expiry - now)
    } else if expiry > 0 {
        "cached credentials expired; the next use will resolve them again".into()
    } else {
        "no cached credentials; the next use will resolve them".into()
    };
    format!("{label}{state}\n")
}

#[cfg(test)]
mod tests {
    use super::{resolved, status};
    use crate::instance::Instance;

    const NOW: u64 = 1000;

    fn named(id: &str) -> Instance {
        Instance::Named(id.into())
    }

    #[test]
    fn names_the_instance_a_credential_resolved_for() {
        assert_eq!(
            resolved(&named("home"), 11),
            "credentials resolved for 'home' (address set, token 11 chars)\n"
        );
    }

    #[test]
    fn names_no_instance_for_a_single_instance_profile() {
        assert_eq!(
            resolved(&Instance::Single, 11),
            "credentials resolved (address set, token 11 chars)\n"
        );
    }

    #[test]
    fn reports_nothing_cached() {
        assert_eq!(
            status(&named("home"), 0, &[], NOW),
            "home (current): no cached credentials; the next use will resolve them\n"
        );
    }

    #[test]
    fn reports_how_long_a_cache_has_left() {
        assert_eq!(
            status(&named("home"), NOW + 900, &[], NOW),
            "home (current): cached credentials valid for 900s\n"
        );
    }

    #[test]
    fn reports_a_lapsed_cache() {
        assert_eq!(
            status(&named("home"), NOW, &[], NOW),
            "home (current): cached credentials expired; the next use will resolve them again\n"
        );
    }

    #[test]
    fn lists_the_other_instances_after_the_current_one() {
        let others = [
            (named("cabin"), NOW + 5),
            (named("home"), NOW + 9),
            (named("parents"), 0),
        ];
        assert_eq!(
            status(&named("home"), NOW + 9, &others, NOW),
            "home (current): cached credentials valid for 9s\n\
             cabin: cached credentials valid for 5s\n\
             parents: no cached credentials; the next use will resolve them\n"
        );
    }

    #[test]
    fn labels_nothing_for_a_single_instance_profile() {
        assert_eq!(
            status(
                &Instance::Single,
                NOW + 9,
                &[(Instance::Single, NOW + 9)],
                NOW
            ),
            "cached credentials valid for 9s\n"
        );
    }
}
