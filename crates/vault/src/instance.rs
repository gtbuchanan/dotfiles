//! Which of a profile's vault items a run means.

use crate::profile::Profile;

/// A profile's one item, or one of several chosen by name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Instance {
    Single,
    /// A plain lowercase label, since it also names the cache file.
    Named(String),
}

impl Instance {
    /// The instance a run of `profile` means: `flag`, else the profile's
    /// environment variable, else its default.
    ///
    /// # Errors
    ///
    /// When `flag` names an instance of a profile that has one, or the
    /// instance isn't a plain label.
    pub fn chosen(
        profile: &Profile,
        flag: Option<String>,
        var: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let Some(instances) = &profile.instances else {
            return match flag {
                None => Ok(Self::Single),
                Some(_) => Err(format!("{} has a single instance", profile.name)),
            };
        };
        /* Lowercased so `Home` and `home` can't become two caches here and
         * one file on a case-insensitive filesystem. */
        let id = flag
            .or_else(|| var(instances.env))
            .unwrap_or_else(|| instances.default.into())
            .to_lowercase();
        /* It names the cache file, so it must not reach outside the
         * profile's directory or land on a dotfile. */
        let label = id.starts_with(|c: char| c.is_ascii_alphanumeric())
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if label {
            Ok(Self::Named(id))
        } else {
            Err(format!(
                "invalid instance '{id}'; expected letters, digits, dot, underscore or dash"
            ))
        }
    }

    /// The name of this instance's cache file.
    #[must_use]
    pub fn file_name(&self) -> String {
        match self {
            Self::Single => "cache.json".into(),
            Self::Named(id) => format!("cache-{id}.json"),
        }
    }

    /// The instance whose cache file is named `name`, if it is one.
    #[must_use]
    pub fn from_file_name(name: &str) -> Option<Self> {
        if name == "cache.json" {
            return Some(Self::Single);
        }
        name.strip_prefix("cache-")?
            .strip_suffix(".json")
            .map(|id| Self::Named(id.into()))
    }

    /// What the cache's seal binds for this instance.
    #[must_use]
    pub fn bound(&self) -> &str {
        match self {
            Self::Single => "",
            Self::Named(id) => id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Instance;
    use crate::profile::named;

    fn chosen(profile: &str, flag: Option<&str>, env: Option<&str>) -> Result<Instance, String> {
        let var = |_: &str| env.map(str::to_owned);
        Instance::chosen(
            &named(profile, None).unwrap(),
            flag.map(str::to_owned),
            &var,
        )
    }

    fn named_instance(id: &str) -> Instance {
        Instance::Named(id.into())
    }

    #[test]
    fn defaults_to_the_profiles_default_instance() {
        assert_eq!(chosen("hass", None, None), Ok(named_instance("home")));
    }

    #[test]
    fn takes_the_instance_from_the_environment() {
        assert_eq!(
            chosen("hass", None, Some("parents")),
            Ok(named_instance("parents"))
        );
    }

    #[test]
    fn prefers_the_flag_to_the_environment() {
        assert_eq!(
            chosen("hass", Some("home"), Some("parents")),
            Ok(named_instance("home"))
        );
    }

    #[test]
    fn folds_the_instance_to_lowercase() {
        assert_eq!(
            chosen("hass", Some("Parents"), None),
            Ok(named_instance("parents"))
        );
    }

    #[test]
    fn refuses_an_instance_that_is_not_a_plain_label() {
        for id in ["../x", ".hidden", "my house"] {
            assert!(chosen("hass", Some(id), None).is_err(), "{id}");
        }
    }

    #[test]
    fn has_a_single_instance_for_a_profile_without_instances() {
        assert_eq!(chosen("grafana", None, None), Ok(Instance::Single));
    }

    #[test]
    fn refuses_an_instance_for_a_single_instance_profile() {
        assert!(chosen("grafana", Some("home"), None).is_err());
    }

    #[test]
    fn names_each_instances_cache_file() {
        assert_eq!(Instance::Single.file_name(), "cache.json");
        assert_eq!(
            Instance::Named("home".into()).file_name(),
            "cache-home.json"
        );
    }

    #[test]
    fn reads_the_instance_back_from_its_cache_file() {
        for instance in [Instance::Single, Instance::Named("home".into())] {
            assert_eq!(
                Instance::from_file_name(&instance.file_name()),
                Some(instance)
            );
        }
    }

    #[test]
    fn reads_no_instance_from_another_file() {
        for name in ["epoch", "cache-home.json.123.tmp", "cache.enc"] {
            assert_eq!(Instance::from_file_name(name), None, "{name}");
        }
    }
}
