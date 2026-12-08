//! What tells one service's vault item from another's.

/// One service whose address and token live in a vault item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    /// The search term: a loose prefilter that bw matches against names and
    /// URIs, narrowed afterwards by the fields.
    pub query: String,
    /// The custom field holding the token.
    pub token_field: &'static str,
    /// How the item for one of several instances is chosen, for a service
    /// reached at more than one address.
    pub instances: Option<Instances>,
}

/// A service with one vault item per instance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Instances {
    /// The custom field naming the item's instance.
    pub field: &'static str,
    /// The environment variable that picks an instance.
    pub env: &'static str,
    pub default: &'static str,
}

/// Every profile's name, for usage.
pub const NAMES: &[&str] = &["grafana", "hass"];

/// The profile called `name`, searching for `query` when the caller overrode
/// the default search term.
#[must_use]
pub fn named(name: &str, query: Option<String>) -> Option<Profile> {
    let (name, default_query, token_field, instances) = match name {
        /* Grafana's field keeps the name it had when Loki was its only
         * reader, since renaming it means editing the vault item. */
        "grafana" => ("grafana", "Grafana", "Loki Token", None),
        "hass" => (
            "hass",
            "Home Assistant",
            "CLI Token",
            Some(Instances {
                field: "CLI ID",
                env: "HASS_VAULT_INSTANCE",
                default: "home",
            }),
        ),
        _ => return None,
    };
    Some(Profile {
        name,
        query: query.unwrap_or_else(|| default_query.into()),
        token_field,
        instances,
    })
}

/// The environment variable that overrides the search term for `name`.
#[must_use]
pub fn query_env(name: &str) -> Option<&'static str> {
    match name {
        "grafana" => Some("GRAFANA_VAULT_ITEM"),
        "hass" => Some("HASS_VAULT_ITEM"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{NAMES, named, query_env};

    #[test]
    fn hass_searches_home_assistant_items_by_cli_id() {
        let hass = named("hass", None).unwrap();
        assert_eq!(hass.query, "Home Assistant");
        assert_eq!(hass.token_field, "CLI Token");
        let instances = hass.instances.unwrap();
        assert_eq!(
            (instances.field, instances.env, instances.default),
            ("CLI ID", "HASS_VAULT_INSTANCE", "home")
        );
    }

    #[test]
    fn grafana_searches_one_grafana_item() {
        let grafana = named("grafana", None).unwrap();
        assert_eq!(grafana.query, "Grafana");
        assert_eq!(grafana.token_field, "Loki Token");
        assert_eq!(grafana.instances, None);
    }

    #[test]
    fn takes_an_overridden_search_term() {
        assert_eq!(named("hass", Some("Other".into())).unwrap().query, "Other");
    }

    #[test]
    fn has_no_profile_by_another_name() {
        assert_eq!(named("ssh", None), None);
    }

    #[test]
    fn names_each_profiles_search_override() {
        assert_eq!(query_env("hass"), Some("HASS_VAULT_ITEM"));
        assert_eq!(query_env("grafana"), Some("GRAFANA_VAULT_ITEM"));
    }

    #[test]
    fn lists_every_profile_it_can_name() {
        for name in NAMES {
            assert!(named(name, None).is_some(), "{name}");
        }
    }
}
