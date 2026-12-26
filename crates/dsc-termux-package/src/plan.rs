//! What `set` decides about an instance, as pure functions of the packages
//! missing: what to ask pkg for, and whether it installed them all.

/// The pkg arguments that install `missing`, or none when nothing is.
pub(crate) fn install_args(missing: &[String]) -> Option<Vec<String>> {
    (!missing.is_empty()).then(|| {
        ["install", "-y"]
            .into_iter()
            .map(str::to_owned)
            .chain(missing.iter().cloned())
            .collect()
    })
}

/// Rejects `left`, the packages still missing once `set` ran pkg, unless
/// there are none.
///
/// # Errors
///
/// Naming each package left missing.
pub(crate) fn verify(left: &[String]) -> Result<(), String> {
    if left.is_empty() {
        Ok(())
    } else {
        Err(format!("pkg install left {} missing", left.join(" ")))
    }
}
