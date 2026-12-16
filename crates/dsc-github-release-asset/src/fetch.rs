//! The side effects: the releases API, the download, and the extraction. curl
//! and tar do the network and the archive. Both ship with Windows, and its tar
//! is bsdtar, which reads zip files as well as tarballs.

use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The releases API's JSON for `repo`'s release at `tag`.
///
/// # Errors
///
/// When curl can't fetch it.
pub fn release(repo: &str, tag: &str) -> Result<String, String> {
    let output = tool("curl")
        .args(["-fsSL", "-H", "Accept: application/vnd.github+json"])
        .arg(format!(
            "https://api.github.com/repos/{repo}/releases/tags/{tag}"
        ))
        .output()
        .map_err(|error| format!("couldn't run curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "couldn't fetch {repo}'s {tag} release: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("the release isn't UTF-8: {error}"))
}

/// Downloads `url` to `file` and checks it against `digest`.
///
/// # Errors
///
/// When the download fails or its sha256 isn't `digest`.
pub fn download(url: &str, file: &Path, digest: &str) -> Result<(), String> {
    run(
        tool("curl").args(["-fsSL", "-o"]).arg(file).arg(url),
        "curl",
    )?;
    let actual = sha256(file).map_err(|error| format!("couldn't hash the download: {error}"))?;
    if actual == digest {
        Ok(())
    } else {
        Err(format!(
            "the download's sha256 is {actual}, but GitHub reports {digest}"
        ))
    }
}

/// Extracts `archive` into `directory`, dropping the first `strip` components
/// of each path.
///
/// # Errors
///
/// When tar fails.
pub fn extract(archive: &Path, directory: &Path, strip: u32) -> Result<(), String> {
    run(
        tool("tar")
            .arg("-xf")
            .arg(archive)
            .arg("-C")
            .arg(directory)
            .arg(format!("--strip-components={strip}")),
        "tar",
    )
}

fn sha256(file: &Path) -> io::Result<String> {
    Ok(hex::encode(Sha256::digest(fs::read(file)?)))
}

fn run(command: &mut Command, name: &str) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|error| format!("couldn't run {name}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{name} failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// The system's own copy of `name`. On Windows that is the one in System32
/// by full path: PATH can hold another tar, such as Git's GNU tar, which
/// can't read a zip.
fn tool(name: &str) -> Command {
    Command::new(system_tool(name))
}

#[cfg(windows)]
fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    Path::new(&root)
        .join("System32")
        .join(format!("{name}.exe"))
}

#[cfg(not(windows))]
fn system_tool(name: &str) -> PathBuf {
    PathBuf::from(name)
}
