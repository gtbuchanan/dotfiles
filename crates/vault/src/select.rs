//! Choosing the vault item a profile names, out of what a search returned.

use crate::profile::Profile;
use serde::Deserialize;

/// A vault item as `bw list items` prints it, reduced to what selection reads.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Item {
    pub name: Option<String>,
    pub login: Option<Login>,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Login {
    pub uris: Vec<Uri>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Uri {
    pub uri: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Field {
    pub name: Option<String>,
    pub value: Option<String>,
}

/// A service's address and the token it accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credential {
    pub address: String,
    pub token: String,
}

/// Why no item could be chosen, each calling for a different fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No item the search found has the token field: the search term is wrong.
    NoCandidates,
    /// Items have the token field, but none names this instance.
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
    EmptyToken {
        item: String,
    },
    /// A long-lived token over cleartext is refused rather than sent.
    NotHttps {
        item: String,
    },
}

/// The credential in the one item that fits `profile` and `instance`.
///
/// # Errors
///
/// The [`Refusal`] saying why no single item fits.
pub fn select(items: &[Item], profile: &Profile, instance: &str) -> Result<Credential, Refusal> {
    let candidates: Vec<&Item> = items
        .iter()
        .filter(|item| field(item, profile.token_field).is_some())
        .collect();
    if candidates.is_empty() {
        return Err(Refusal::NoCandidates);
    }
    let chosen: Vec<&Item> = match profile.instance_field {
        None => candidates,
        Some(instance_field) => {
            let matching: Vec<&Item> = candidates
                .iter()
                .copied()
                .filter(|item| field(item, instance_field).map(normalized) == Some(instance.into()))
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
    if token.is_empty() {
        return Err(Refusal::EmptyToken { item: name });
    }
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
    use super::{Credential, Item, Refusal, select};
    use crate::profile::Profile;

    fn grafana() -> Profile {
        Profile {
            name: "grafana",
            query: "Grafana".into(),
            token_field: "Loki Token",
            instance_field: None,
        }
    }

    fn hass() -> Profile {
        Profile {
            name: "hass",
            query: "Home Assistant".into(),
            token_field: "CLI Token",
            instance_field: Some("CLI ID"),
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
    fn reads_the_address_from_the_login_uri_and_the_token_from_its_field() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"https://grafana.example"}]},
                "fields":[{"name":"Loki Token","value":"t0k"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), ""),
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
            select(&found, &grafana(), "").map(|found| found.address),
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
            select(&found, &grafana(), "").map(|found| found.address),
            Ok("https://b.example".into())
        );
    }

    #[test]
    fn refuses_when_no_item_has_the_token_field() {
        let found = items(r#"[{"name":"Grafana admin","fields":[{"name":"Password"}]}]"#);
        assert_eq!(select(&found, &grafana(), ""), Err(Refusal::NoCandidates));
    }

    #[test]
    fn refuses_to_guess_between_several_items() {
        let one = r#"{"login":{"uris":[{"uri":"https://a.example"}]},
                      "fields":[{"name":"Loki Token","value":"t"}]}"#;
        let found = items(&format!("[{one},{one}]"));
        assert_eq!(
            select(&found, &grafana(), ""),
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
            select(&found, &hass(), "parents"),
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
            select(&found, &hass(), "parents").map(|found| found.token),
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
            select(&found, &hass(), "parents"),
            Err(Refusal::NoInstance {
                available: vec!["cabin".into(), "home".into()]
            })
        );
    }

    #[test]
    fn refuses_an_item_without_an_address() {
        let found = items(r#"[{"name":"Grafana","fields":[{"name":"Loki Token","value":"t"}]}]"#);
        assert_eq!(
            select(&found, &grafana(), ""),
            Err(Refusal::NoAddress {
                item: "Grafana".into()
            })
        );
    }

    #[test]
    fn refuses_an_empty_token() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"https://a.example"}]},
                "fields":[{"name":"Loki Token","value":""}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), ""),
            Err(Refusal::EmptyToken {
                item: "Grafana".into()
            })
        );
    }

    #[test]
    fn refuses_to_send_the_token_over_cleartext() {
        let found = items(
            r#"[{"name":"Grafana","login":{"uris":[{"uri":"http://a.example"}]},
                "fields":[{"name":"Loki Token","value":"t"}]}]"#,
        );
        assert_eq!(
            select(&found, &grafana(), ""),
            Err(Refusal::NotHttps {
                item: "Grafana".into()
            })
        );
    }
}
