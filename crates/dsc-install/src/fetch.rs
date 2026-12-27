//! The side effects: the fetches, the download, and the extraction. curl
//! and tar do the network and the archive. Both ship with Windows, and its tar
//! is bsdtar, which reads zip files as well as tarballs.

use crate::digest::Digest;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The body of `url`, sent with each of `headers`.
///
/// # Errors
///
/// When curl can't fetch it or it isn't UTF-8.
pub fn text(url: &str, headers: &[&str]) -> Result<String, String> {
    text_with_secret(url, headers, None)
}

/// As [`text`], with `secret` as one more header, which curl reads from its
/// standard input so that it stays out of every process's arguments.
///
/// # Errors
///
/// When curl can't fetch it or it isn't UTF-8.
pub fn text_with_secret(
    url: &str,
    headers: &[&str],
    secret: Option<&str>,
) -> Result<String, String> {
    let mut command = tool("curl");
    command.arg("-fsSL");
    for header in headers {
        command.args(["-H", header]);
    }
    if secret.is_some() {
        command.args(["-H", "@-"]);
    }
    let mut child = command
        .arg(url)
        .stdin(if secret.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("couldn't run curl: {error}"))?;
    if let (Some(secret), Some(mut stdin)) = (secret, child.stdin.take()) {
        writeln!(stdin, "{secret}").map_err(|error| format!("couldn't run curl: {error}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| format!("couldn't run curl: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "couldn't fetch {url}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("{url} isn't UTF-8: {error}"))
}

/// Downloads `url` to `file` and checks it against `digest`.
///
/// # Errors
///
/// When the download fails or doesn't hash to `digest`.
pub fn download(url: &str, file: &Path, digest: &Digest) -> Result<(), String> {
    run(
        tool("curl").args(["-fsSL", "-o"]).arg(file).arg(url),
        "curl",
    )?;
    let bytes = fs::read(file).map_err(|error| format!("couldn't read the download: {error}"))?;
    digest.check(&bytes)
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
