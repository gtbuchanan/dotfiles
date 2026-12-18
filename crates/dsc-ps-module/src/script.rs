//! The pwsh script that installs modules from a directory of `.nupkg` files.

use crate::wanted::Module;
use std::fmt::Write as _;

/// A script that registers `cache` as the repository `repository`, installs
/// each of `modules` from it for the current user, then unregisters it.
#[must_use]
pub fn install(repository: &str, cache: &str, modules: &[Module]) -> String {
    let repository = quote(repository);
    let installs = modules.iter().fold(String::new(), |mut installs, module| {
        let _ = writeln!(
            installs,
            "  Install-PSResource -Name {} -Version {} -Repository {repository} -Scope CurrentUser -TrustRepository -Reinstall -Quiet",
            quote(&module.name),
            quote(&format!("[{}]", module.version)),
        );
        installs
    });
    format!(
        "$ErrorActionPreference = 'Stop'
Register-PSResourceRepository -Name {repository} -Uri {} -Trusted
try {{
{installs}}}
finally {{
  Unregister-PSResourceRepository -Name {repository}
}}
",
        quote(cache)
    )
}

/// `value` as a single-quoted PowerShell string, which takes nothing
/// literally but a doubled single quote.
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::install;
    use crate::wanted::Module;

    fn module(name: &str, version: &str) -> Module {
        Module {
            name: name.to_owned(),
            version: version.to_owned(),
        }
    }

    #[test]
    fn installs_each_module_at_its_exact_version_from_the_cache() {
        assert_eq!(
            install(
                "dsc-ps-module-42",
                r"C:\cache",
                &[module("posh-git", "1.1.0"), module("PSFzf", "2.7.12")]
            ),
            "$ErrorActionPreference = 'Stop'
Register-PSResourceRepository -Name 'dsc-ps-module-42' -Uri 'C:\\cache' -Trusted
try {
  Install-PSResource -Name 'posh-git' -Version '[1.1.0]' -Repository 'dsc-ps-module-42' -Scope CurrentUser -TrustRepository -Reinstall -Quiet
  Install-PSResource -Name 'PSFzf' -Version '[2.7.12]' -Repository 'dsc-ps-module-42' -Scope CurrentUser -TrustRepository -Reinstall -Quiet
}
finally {
  Unregister-PSResourceRepository -Name 'dsc-ps-module-42'
}
"
        );
    }

    #[test]
    fn doubles_single_quotes_in_values() {
        assert!(install("r", r"C:\it's", &[]).contains(r"-Uri 'C:\it''s'"));
    }
}
