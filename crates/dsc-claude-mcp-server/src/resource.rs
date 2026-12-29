//! The `Dotfiles/ClaudeMcpServer` resource's shell: it reads the server
//! Claude holds and runs the `claude` commands that bring it to the
//! instance, all through `Effects`.

use crate::effects::Effects;
use crate::error::Error;
use crate::instance::Instance;
use crate::{Server, commands, plan, settled, stored};
use dotfiles_dsc_resource::{Resource, Tested};

/// The resource: one user-scope MCP server, as `Instance` describes,
/// reaching Claude's config and `claude` through `effects`.
pub struct ClaudeMcpServer<E> {
    effects: E,
}

impl<E: Effects> ClaudeMcpServer<E> {
    /// The resource, acting through `effects`.
    pub fn new(effects: E) -> Self {
        Self { effects }
    }

    /// The server Claude holds under `name` now.
    ///
    /// # Errors
    ///
    /// When Claude's config can't be read, or isn't JSON.
    fn observe(&self, name: &str) -> Result<Option<Server>, Error> {
        stored(self.effects.config()?.as_deref(), name)
    }
}

impl<E: Effects> Resource for ClaudeMcpServer<E> {
    type Instance = Instance;
    type Error = Error;

    const TYPE: &'static str = "Dotfiles/ClaudeMcpServer";
    const DESCRIPTION: &'static str = "One of Claude Code's user-scope MCP servers, registered through claude mcp add-json when Claude doesn't hold it as declared, or, where _exist is false, removed through claude mcp remove when it's registered.";
    const HANDLES_EXIST: bool = true;
    const IMPLEMENTS_PRETEST: bool = true;

    fn get(&self, instance: &Instance) -> Result<Instance, Error> {
        Ok(instance.report(self.observe(&instance.name)?))
    }

    fn test(&self, instance: &Instance) -> Result<Tested<Instance>, Error> {
        let desired = instance.desired()?;
        let held = self.observe(&instance.name)?;
        let current = settled(&desired, held.as_ref());
        Ok(Tested {
            state: instance.report(held),
            in_desired_state: current,
        })
    }

    fn set(&self, instance: &Instance) -> Result<Instance, Error> {
        let desired = instance.desired()?;
        let before = self.observe(&instance.name)?;
        for args in commands(&instance.name, &desired, before.as_ref()) {
            self.effects.claude(&args)?;
        }
        let after = self.observe(&instance.name)?;
        plan::verify(&instance.name, &desired, after.as_ref())?;
        Ok(instance.report(after))
    }
}

#[cfg(test)]
mod tests {
    use super::ClaudeMcpServer;
    use crate::effects::Effects;
    use crate::error::Error;
    use crate::instance::Instance;
    use dotfiles_dsc_resource::Resource;
    use serde_json::{Value, json};
    use std::cell::RefCell;

    /// Claude as a config held in memory, which `claude mcp` commands edit
    /// the way the real one edits its file.
    #[derive(Default)]
    struct Fake {
        config: RefCell<Option<Value>>,
        /// Whether `claude` exits nonzero.
        failing: bool,
        /// Whether `claude` succeeds without changing the config.
        inert: bool,
        runs: RefCell<Vec<Vec<String>>>,
    }

    impl Fake {
        fn holding(servers: Value) -> Self {
            Self {
                config: RefCell::new(Some(Value::Object(
                    [("mcpServers".to_owned(), servers)].into_iter().collect(),
                ))),
                ..Self::default()
            }
        }

        fn runs(&self) -> Vec<Vec<String>> {
            self.runs.borrow().clone()
        }
    }

    impl Effects for &Fake {
        fn config(&self) -> Result<Option<String>, Error> {
            Ok(self.config.borrow().as_ref().map(Value::to_string))
        }

        fn claude(&self, args: &[String]) -> Result<(), Error> {
            self.runs.borrow_mut().push(args.to_vec());
            if self.failing {
                return Err(Error::ClaudeFailed {
                    args: args.to_vec(),
                    printed: "claude failed".to_owned(),
                });
            }
            if self.inert {
                return Ok(());
            }
            let mut config = self.config.borrow_mut();
            let servers = config
                .get_or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("an object")
                .entry("mcpServers")
                .or_insert_with(|| json!({}))
                .as_object_mut()
                .expect("an object");
            match args {
                [_, verb, _, _, name] if verb == "remove" => {
                    servers.remove(name);
                }
                [_, verb, _, _, name, definition] if verb == "add-json" => {
                    let mut server: Value = serde_json::from_str(definition).expect("a definition");
                    server["args"] = json!([]);
                    servers.insert(name.clone(), server);
                }
                other => panic!("unexpected claude {other:?}"),
            }
            Ok(())
        }
    }

    fn instance(value: Value) -> Instance {
        serde_json::from_value(value).expect("an instance")
    }

    fn reported(instance: Instance) -> Value {
        serde_json::to_value(instance).expect("JSON")
    }

    fn docs() -> Instance {
        instance(json!({"name": "docs", "server": {"type": "http", "url": "https://x"}}))
    }

    #[test]
    fn gets_the_server_as_claude_holds_it() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://old"}}));
        assert_eq!(
            reported(ClaudeMcpServer::new(&fake).get(&docs()).expect("get")),
            json!({"name": "docs", "server": {"type": "http", "url": "https://old"}})
        );
    }

    #[test]
    fn gets_no_server_without_a_config() {
        let fake = Fake::default();
        assert_eq!(
            reported(ClaudeMcpServer::new(&fake).get(&docs()).expect("get")),
            json!({"name": "docs", "_exist": false})
        );
    }

    #[test]
    fn fails_on_a_config_that_is_not_json() {
        struct Broken;
        impl Effects for Broken {
            fn config(&self) -> Result<Option<String>, Error> {
                Ok(Some("{".to_owned()))
            }
            fn claude(&self, _: &[String]) -> Result<(), Error> {
                Ok(())
            }
        }
        assert!(matches!(
            ClaudeMcpServer::new(Broken).get(&docs()),
            Err(Error::ConfigUnparsable { .. })
        ));
    }

    #[test]
    fn tests_a_server_held_otherwise_as_out_of_state() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://old"}}));
        let in_desired_state = ClaudeMcpServer::new(&fake)
            .test(&docs())
            .expect("test")
            .in_desired_state;
        assert!(!in_desired_state);
    }

    #[test]
    fn tests_a_server_held_as_declared_as_in_state() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://x", "args": []}}));
        let in_desired_state = ClaudeMcpServer::new(&fake)
            .test(&docs())
            .expect("test")
            .in_desired_state;
        assert!(in_desired_state);
    }

    #[test]
    fn refuses_to_test_a_kept_server_without_a_definition() {
        let fake = Fake::default();
        let result = ClaudeMcpServer::new(&fake).test(&instance(json!({"name": "docs"})));
        assert!(matches!(result, Err(Error::NoDefinition)));
    }

    #[test]
    fn sets_a_server_held_as_declared_without_running_claude() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://x"}}));
        ClaudeMcpServer::new(&fake).set(&docs()).expect("set");
        assert_eq!(fake.runs(), Vec::<Vec<String>>::new());
    }

    #[test]
    fn sets_a_missing_server_by_adding_it() {
        let fake = Fake::default();
        let result = ClaudeMcpServer::new(&fake).set(&docs()).expect("set");
        assert_eq!(
            reported(result),
            json!({"name": "docs", "server": {"type": "http", "url": "https://x", "args": []}})
        );
    }

    #[test]
    fn sets_a_server_held_otherwise_by_replacing_it() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://old"}}));
        ClaudeMcpServer::new(&fake).set(&docs()).expect("set");
        assert_eq!(
            fake.runs()
                .iter()
                .map(|args| args[1].as_str())
                .collect::<Vec<_>>(),
            ["remove", "add-json"]
        );
    }

    #[test]
    fn sets_an_unkept_server_by_removing_it() {
        let fake = Fake::holding(json!({"docs": {"type": "http", "url": "https://x"}}));
        let absent = instance(json!({"name": "docs", "_exist": false}));
        let result = ClaudeMcpServer::new(&fake).set(&absent).expect("set");
        assert_eq!(reported(result), json!({"name": "docs", "_exist": false}));
    }

    #[test]
    fn fails_to_set_when_claude_fails() {
        let fake = Fake {
            failing: true,
            ..Fake::default()
        };
        assert!(matches!(
            ClaudeMcpServer::new(&fake).set(&docs()),
            Err(Error::ClaudeFailed { printed, .. }) if printed == "claude failed"
        ));
    }

    #[test]
    fn fails_to_set_when_claude_leaves_the_server_unchanged() {
        let fake = Fake {
            inert: true,
            ..Fake::default()
        };
        assert!(matches!(
            ClaudeMcpServer::new(&fake).set(&docs()),
            Err(Error::NotHeldAsDeclared { name }) if name == "docs"
        ));
    }
}
