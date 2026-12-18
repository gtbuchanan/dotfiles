//! `dsc-ps-module`: the `Dotfiles/PSModule` DSC resource, which keeps a list
//! of PowerShell modules installed at pinned versions from a `NuGet` v2 feed.
//! dsc runs it per instance as `get`, `test` or `set`, passing the instance as
//! JSON; see dsc-ps-module.dsc.resource.json beside this crate's manifest.

use dotfiles_dsc_install::fetch;
use dotfiles_dsc_ps_module::instance::Instance;
use dotfiles_dsc_ps_module::wanted::{Module, missing, record_path, require_dependencies};
use dotfiles_dsc_ps_module::{gallery, record, script};
use dotfiles_dsc_resource::Resource;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

mod root;

/// Whether the record under `root` says `module` came from the instance's
/// repository.
fn installed(instance: &Instance, root: &Path, module: &Module) -> bool {
    fs::read_to_string(record_path(root, module))
        .is_ok_and(|text| record::repository(&text).as_deref() == Ok(&instance.repository))
}

/// The modules of `instance` not installed as it asks.
fn observe(instance: &Instance, root: &Path) -> Vec<Module> {
    missing(&instance.modules, |module| {
        installed(instance, root, module)
    })
}

/// What the feed publishes about `module`: its digest and dependencies.
fn package(instance: &Instance, module: &Module) -> Result<gallery::Package, String> {
    let metadata = fetch::text(
        &gallery::metadata_url(&instance.repository_uri, &module.name, &module.version),
        &[],
    )?;
    gallery::package(&metadata)
}

/// Downloads `module` into `cache`, checked against the digest in
/// `package`, under the name `PSResourceGet` looks for in a local
/// repository.
fn download(
    instance: &Instance,
    module: &Module,
    package: &gallery::Package,
    cache: &Path,
) -> Result<(), String> {
    fetch::download(
        &gallery::package_url(&instance.repository_uri, &module.name, &module.version),
        &cache.join(format!("{}.{}.nupkg", module.name, module.version)),
        &package.digest,
    )
    .map_err(|error| format!("{} {}: {error}", module.name, module.version))
}

/// Installs `modules` from the `.nupkg` files in `cache` through pwsh,
/// keeping its output off this process's stdout, which dsc reads as the
/// result.
fn install(cache: &Path, repository: &str, modules: &[Module]) -> Result<(), String> {
    let pwsh = which::which("pwsh").map_err(|error| format!("couldn't find pwsh: {error}"))?;
    let script = script::install(repository, &cache.to_string_lossy(), modules);
    let output = Command::new(pwsh)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|error| format!("couldn't run pwsh: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Install-PSResource failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The resource: a list of PowerShell modules at pinned versions, as
/// `Instance` describes.
struct PSModule;

impl Resource for PSModule {
    type Instance = Instance;

    fn get(&self, instance: &Instance) -> Result<Instance, String> {
        Ok(instance.report(observe(instance, &root::find()?), None))
    }

    fn test(&self, instance: &Instance) -> Result<Instance, String> {
        let missing = observe(instance, &root::find()?);
        let settled = missing.is_empty();
        Ok(instance.report(missing, Some(settled)))
    }

    fn set(&self, instance: &Instance) -> Result<Instance, String> {
        let root = root::find()?;
        let before = observe(instance, &root);
        if before.is_empty() {
            return Ok(instance.report(before, None));
        }
        let packages = before
            .iter()
            .map(|module| package(instance, module))
            .collect::<Result<Vec<_>, _>>()?;
        for (module, package) in before.iter().zip(&packages) {
            require_dependencies(module, &package.dependencies, &before)?;
        }
        let cache = tempfile::Builder::new()
            .prefix("dsc-ps-module-")
            .tempdir()
            .map_err(|error| format!("couldn't make a cache: {error}"))?;
        for (module, package) in before.iter().zip(&packages) {
            download(instance, module, package, cache.path())?;
        }
        /* The cache's unique name keeps this run's repository apart from any
         * other run's, including one a killed run left registered. */
        let repository = cache
            .path()
            .file_name()
            .ok_or("the cache has no name")?
            .to_string_lossy()
            .into_owned();
        install(cache.path(), &repository, &before)?;
        for module in &before {
            let path = record_path(&root, module);
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
            let rewritten = record::rewrite(&text, &instance.repository, &instance.repository_uri)?;
            fs::write(&path, rewritten)
                .map_err(|error| format!("couldn't write {}: {error}", path.display()))?;
        }
        let after = observe(instance, &root);
        if !after.is_empty() {
            let names: Vec<String> = after
                .iter()
                .map(|module| format!("{} {}", module.name, module.version))
                .collect();
            return Err(format!(
                "Install-PSResource left {} uninstalled",
                names.join(", ")
            ));
        }
        Ok(instance.report(after, None))
    }
}

fn main() -> ExitCode {
    dotfiles_dsc_resource::run("dsc-ps-module", &PSModule)
}
