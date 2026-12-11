//! Choosing the vault item a profile names, out of what a search returned.

use crate::instance::Instance;
use crate::profile::{self, Profile};
use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

/* bw can print null rather than [] for an item with no custom fields, which
 * `#[serde(default)]` alone rejects: it fills in a missing key, not a null
 * one. */
fn null_as_empty<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

/* What a reader takes from an item is a secret, so Debug shows whether it is
 * there and never what it holds. */
fn redacted(value: Option<&String>) -> Option<&'static str> {
    value.map(|_| "<redacted>")
}

/// A vault item as `bw list items` prints it, reduced to what its readers use.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Item {
    pub name: Option<String>,
    pub login: Option<Login>,
    #[serde(deserialize_with = "null_as_empty")]
    pub fields: Vec<Field>,
    /// A secure note's text, or a login's notes.
    pub notes: Option<String>,
    #[serde(rename = "sshKey")]
    pub ssh_key: Option<SshKey>,
}

impl fmt::Debug for Item {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Item")
            .field("name", &self.name)
            .field("login", &self.login)
            .field("fields", &self.fields)
            .field("notes", &redacted(self.notes.as_ref()))
            .field("ssh_key", &self.ssh_key)
            .finish()
    }
}

/// An SSH key item's private key.
#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SshKey {
    pub private_key: Option<String>,
}

impl fmt::Debug for SshKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SshKey")
            .field("private_key", &redacted(self.private_key.as_ref()))
            .finish()
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Login {
    #[serde(deserialize_with = "null_as_empty")]
    pub uris: Vec<Uri>,
    pub password: Option<String>,
}

impl fmt::Debug for Login {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Login")
            .field("uris", &self.uris)
            .field("password", &redacted(self.password.as_ref()))
            .finish()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Uri {
    pub uri: Option<String>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct Field {
    pub name: Option<String>,
    pub value: Option<String>,
}

impl fmt::Debug for Field {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Field")
            .field("name", &self.name)
            .field("value", &redacted(self.value.as_ref()))
            .finish()
    }
}

/// A service's address and the token it accepts.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Credential {
    pub address: String,
    pub token: String,
}

/// Why no item could be chosen, each calling for a different fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No item the search found has a token in its token field: the search
    /// term is wrong.
    NoCandidates,
    /// Items have a token, but none names this instance.
    NoInstance {
        available: Vec<String>,
    },
    /// More than one item fits; picking one would hand over a credential the
    /// user never chose.
    Ambiguous {
        count: usize,
    },
    NoAddress {
        item: String,
    },
    /// A long-lived token over cleartext is refused rather than sent.
    NotHttps {
        item: String,
    },
}

impl Refusal {
    /// What to tell the user, naming what to fix.
    #[must_use]
    pub fn explain(&self, profile: &Profile, instance: &Instance) -> String {
        let query = &profile.query;
        match self {
            Self::NoCandidates => format!(
                "no vault item matching '{query}' has a '{}' field; set {} to search another name",
                profile.token_field,
                profile::query_env(profile.name).unwrap_or("the search override"),
            ),
            Self::NoInstance { available } => {
                let (field, env) = profile
                    .instances
                    .as_ref()
                    .map_or(("", ""), |instances| (instances.field, instances.env));
                let available = if available.is_empty() {
                    "none".into()
                } else {
                    available.join(", ")
                };
                format!(
                    "no vault item matching '{query}' has '{field}' = '{}' (available: {available}); set {env}, or add the field to the item",
                    instance.bound()
                )
            }
            Self::Ambiguous { count } => {
                format!("{count} vault items matching '{query}' fit; refusing to guess")
            }
            Self::NoAddress { item } => {
                format!("vault item '{item}' has no URI to use as the address")
            }
            Self::NotHttps { item } => format!(
                "vault item '{item}' has a non-https URI; refusing to send the token in the clear"
            ),
        }
    }
}

/// The credential in the one item that fits `profile` and `instance`.
///
/// # Errors
///
/// The [`Refusal`] saying why no single item fits.
pub fn select(
    items: &[Item],
    profile: &Profile,
    instance: &Instance,
) -> Result<Credential, Refusal> {
    let candidates: Vec<&Item> = items
        .iter()
        /* A stale item with the field left blank isn't a second answer. */
        .filter(|item| {
            field(item, profile.token_field).is_some_and(|token| !token.trim().is_empty())
        })
        .collect();
    if candidates.is_empty() {
        return Err(Refusal::NoCandidates);
    }
    let chosen: Vec<&Item> = match &profile.instances {
        None => candidates,
        Some(instances) => {
            let instance_field = instances.field;
            let matching: Vec<&Item> = candidates
                .iter()
                .copied()
                .filter(|item| {
                    field(item, instance_field).map(normalized) == Some(instance.bound().into())
                })
                .collect();
            if matching.is_empty() {
                return Err(Refusal::NoInstance {
                    available: available(&candidates, instance_field),
                });
            }
            matching
        }
    };
    let [item] = chosen[..] else {
        return Err(Refusal::Ambiguous {
            count: chosen.len(),
        });
    };
    credential(item, profile.token_field)
}

/// The pair in `item`, or why it isn't usable.
fn credential(item: &Item, token_field: &str) -> Result<Credential, Refusal> {
    let name = item.name.clone().unwrap_or_else(|| "?".into());
    let address = item
        .login
        .iter()
        .flat_map(|login| &login.uris)
        .find_map(|uri| uri.uri.as_deref())
        .ok_or_else(|| Refusal::NoAddress { item: name.clone() })?;
    let token = field(item, token_field).unwrap_or_default();
    if !address.starts_with("https://") {
        return Err(Refusal::NotHttps { item: name });
    }
    Ok(Credential {
        address: address.trim_end_matches('/').into(),
        token: token.into(),
    })
}

/// The value of `item`'s first field named `name`, when it has one.
fn field<'a>(item: &'a Item, name: &str) -> Option<&'a str> {
    item.fields
        .iter()
        .find(|field| field.name.as_deref() == Some(name))
        .map(|field| field.value.as_deref().unwrap_or_default())
}

/* Field values are typed into a vault UI by hand, where a stray space or
 * capital is a typo rather than a different instance. */
fn normalized(value: &str) -> String {
    value.trim().to_lowercase()
}

/// The instances `candidates` name, so a miss can list the alternatives.
fn available(candidates: &[&Item], instance_field: &str) -> Vec<String> {
    let mut ids: Vec<String> = candidates
        .iter()
        .filter_map(|item| field(item, instance_field))
        .map(normalized)
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::{Credential, Item, Refusal, SshKey, select};
    use crate::instance::Instance;
    use crate::profile::{Instances, Profile};

    fn grafana() -> Profile {
        Profile {
            name: "grafana",
            query: "Grafana".into(),
            token_field: "Loki Token",
            instances: None,
        }
    }

    fn hass() -> Profile {
        Profile {
            name: "hass",
            query: "Home Assistant".into(),
            token_field: "CLI Token",
            instances: Some(Instances {
                field: "CLI ID",
                env: "HASS_VAULT_INSTANCE",
                default: "home",
            }),
        }
    }

    fn items(json: &str) -> Vec<Item> {
        serde_json::from_str(json).unwrap()
    }

    fn credential(address: &str, token: &str) -> Credential {
        Credential {
            address: address.into(),
            token: token.into(),
        }
    }

    #[test]
    fn reads_an_item_whose_fields_are_null() {
        // bw can print null, not [], for an item with no custom fields.
        let found: Result<Vec<Item>, _> =
            serde_json::from_str(r#"[{"name":"Note","fields":null,"notes":"n"}]"#);
        assert!(found.is_ok(), "{found:?}");
    }

    #[test]
    fn reads_a_login_whose_uris_are_null() {
        let found: Result<Vec<Item>, _> =
            serde_json::from_str(r#"[{"name":"Login","login":{"uris":null}}]"#);
        assert!(found.is_ok(), "{found:?}");
    }

    #[test]
    fn keeps_the_notes_out_of_debug_output() {
        let found = items(r#"[{"notes":"AGE-SECRET-KEY-1SECRET"}]"#);
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn reads_the_ssh_private_key() {
        let found = items(r#"[{"sshKey":{"privateKey":"-----BEGIN KEY-----"}}]"#);
        assert_eq!(
            found[0]
                .ssh_key
                .as_ref()
                .and_then(|key| key.private_key.as_deref()),
            Some("-----BEGIN KEY-----")
        );
    }

    #[test]
    fn keeps_the_ssh_private_key_out_of_debug_output() {
        let found: Vec<Item> = vec![Item {
            ssh_key: Some(SshKey {
                private_key: Some("SECRET".into()),
            }),
            ..Item::default()
        }];
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn reads_the_login_password() {
        let found = items(r#"[{"login":{"password":"hunter2"}}]"#);
        assert_eq!(
            found[0]
                .login
                .as_ref()
                .and_then(|login| login.password.as_deref()),
            Some("hunter2")
        );
    }

    #[test]
    fn keeps_the_login_password_out_of_debug_output() {
        let found = items(r#"[{"login":{"password":"hunter2SECRET"}}]"#);
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn keeps_field_values_out_of_debug_output() {
        let found = items(r#"[{"fields":[{"name":"CLI Token","value":"t0kSECRET"}]}]"#);
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn reads_the_address_from_the_login_uri_and_the_token_from_its_field() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"https://grafana.example"}]},
                "fields":[{"name":"Loki Token","value":"t0k"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Ok(credential("https://grafana.example", "t0k"))
        );
    }

    #[test]
    fn drops_a_trailing_slash_from_the_address() {
        let found = items(
            r#"[{"login":{"uris":[{"uri":"https://grafana.example/"}]},
                "fields":[{"name":"Loki Token","value":"t"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single).map(|found| found.address),
            Ok("https://grafana.example".into())
        );
    }

    #[test]
    fn ignores_items_without_the_token_field() {
        let found = items(
            r#"[{"name":"Grafana admin","login":{"uris":[{"uri":"https://a.example"}]}},
                {"login":{"uris":[{"uri":"https://b.example"}]},
                 "fields":[{"name":"Loki Token","value":"t"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single).map(|found| found.address),
            Ok("https://b.example".into())
        );
    }

    #[test]
    fn refuses_when_no_item_has_the_token_field() {
        let found = items(r#"[{"name":"Grafana admin","fields":[{"name":"Password"}]}]"#);
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Err(Refusal::NoCandidates)
        );
    }

    #[test]
    fn refuses_to_guess_between_several_items() {
        let one = r#"{"login":{"uris":[{"uri":"https://a.example"}]},
                      "fields":[{"name":"Loki Token","value":"t"}]}"#;
        let found = items(&format!("[{one},{one}]"));
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Err(Refusal::Ambiguous { count: 2 })
        );
    }

    #[test]
    fn chooses_the_item_whose_instance_field_matches() {
        let found = items(
            r#"[{"login":{"uris":[{"uri":"https://home.example"}]},
                 "fields":[{"name":"CLI Token","value":"h"},{"name":"CLI ID","value":"home"}]},
                {"login":{"uris":[{"uri":"https://parents.example"}]},
                 "fields":[{"name":"CLI Token","value":"p"},{"name":"CLI ID","value":"parents"}]}]"#,
        );
        assert_eq!(
            select(&found, &hass(), &Instance::Named("parents".into())),
            Ok(credential("https://parents.example", "p"))
        );
    }

    #[test]
    fn matches_an_instance_typed_with_stray_space_or_capitals() {
        let found = items(
            r#"[{"login":{"uris":[{"uri":"https://parents.example"}]},
                 "fields":[{"name":"CLI Token","value":"p"},{"name":"CLI ID","value":" Parents "}]}]"#,
        );
        assert_eq!(
            select(&found, &hass(), &Instance::Named("parents".into())).map(|found| found.token),
            Ok("p".into())
        );
    }

    #[test]
    fn names_the_available_instances_when_none_matches() {
        let found = items(
            r#"[{"fields":[{"name":"CLI Token","value":"h"},{"name":"CLI ID","value":"home"}]},
                {"fields":[{"name":"CLI Token","value":"c"},{"name":"CLI ID","value":"cabin"}]},
                {"fields":[{"name":"CLI Token","value":"d"},{"name":"CLI ID","value":"Home"}]},
                {"fields":[{"name":"CLI Token","value":"b"},{"name":"CLI ID","value":" "}]},
                {"fields":[{"name":"CLI Token","value":"x"}]}]"#,
        );
        assert_eq!(
            select(&found, &hass(), &Instance::Named("parents".into())),
            Err(Refusal::NoInstance {
                available: vec!["cabin".into(), "home".into()]
            })
        );
    }

    #[test]
    fn refuses_an_item_without_an_address() {
        let found = items(r#"[{"name":"Grafana","fields":[{"name":"Loki Token","value":"t"}]}]"#);
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Err(Refusal::NoAddress {
                item: "Grafana".into()
            })
        );
    }

    #[test]
    fn ignores_an_item_whose_token_is_empty() {
        /* A stale item with the field left blank isn't a second answer. */
        let found = items(
            r#"[{"name":"Stale","login":{"uris":[{"uri":"https://a.example"}]},
                 "fields":[{"name":"Loki Token","value":""}]},
                {"name":"Grafana","login":{"uris":[{"uri":"https://b.example"}]},
                 "fields":[{"name":"Loki Token","value":"t"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Ok(credential("https://b.example", "t"))
        );
    }

    #[test]
    fn refuses_when_the_only_token_is_empty() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"https://a.example"}]},
                "fields":[{"name":"Loki Token","value":"  "}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Err(Refusal::NoCandidates)
        );
    }

    #[test]
    fn explains_a_wrong_search_term_with_its_override() {
        let explained = Refusal::NoCandidates.explain(&hass(), &Instance::Named("home".into()));
        assert!(explained.contains("set HASS_VAULT_ITEM"), "{explained}");
    }

    #[test]
    fn explains_a_missing_instance_with_the_available_ones() {
        let refusal = Refusal::NoInstance {
            available: vec!["cabin".into(), "home".into()],
        };
        let explained = refusal.explain(&hass(), &Instance::Named("lake".into()));
        assert!(
            explained.contains("'CLI ID' = 'lake' (available: cabin, home)"),
            "{explained}"
        );
    }

    #[test]
    fn explains_how_to_pick_another_instance() {
        /* The environment variable is what a wrapper reads; --instance belongs
         * to the vault CLI alone, and a wrapper hands it to the tool. */
        let refusal = Refusal::NoInstance { available: vec![] };
        let explained = refusal.explain(&hass(), &Instance::Named("lake".into()));
        assert!(
            explained.contains("; set HASS_VAULT_INSTANCE, or add the field"),
            "{explained}"
        );
    }

    #[test]
    fn explains_a_missing_instance_when_none_is_available() {
        let refusal = Refusal::NoInstance { available: vec![] };
        let explained = refusal.explain(&hass(), &Instance::Named("lake".into()));
        assert!(explained.contains("(available: none)"), "{explained}");
    }

    #[test]
    fn refuses_to_send_the_token_over_cleartext() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"http://a.example"}]},
                "fields":[{"name":"Loki Token","value":"t"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), &Instance::Single),
            Err(Refusal::NotHttps {
                item: "Grafana".into()
            })
        );
    }
}
