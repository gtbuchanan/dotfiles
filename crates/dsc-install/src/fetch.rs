//! The side effects: the fetches, the download, and the extraction. curl
//! and tar do the network and the archive. Both ship with Windows, and its tar
//! is bsdtar, which reads zip files as well as tarballs.

use crate::digest::Digest;
use crate::error::Error;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The body of `url`, sent with each of `headers`.
///
/// # Errors
///
/// When curl can't fetch it or it isn't UTF-8.
pub fn text(url: &str, headers: &[&str]) -> Result<String, Error> {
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
) -> Result<String, Error> {
    let unrunnable = |source| Error::ToolUnrunnable {
        tool: "curl",
        source,
    };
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
        .map_err(unrunnable)?;
    /* A curl that exits before reading the header breaks the pipe; its exit
     * status and stderr say why, so the write's error gives way to them. */
    if let (Some(secret), Some(mut stdin)) = (secret, child.stdin.take()) {
        match writeln!(stdin, "{secret}") {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
                return Err(unrunnable(error));
            }
            _ => {}
        }
    }
    let output = child.wait_with_output().map_err(unrunnable)?;
    if !output.status.success() {
        return Err(Error::FetchFailed {
            url: url.to_owned(),
            printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    String::from_utf8(output.stdout).map_err(|source| Error::BodyNotUtf8 {
        url: url.to_owned(),
        source,
    })
}

/// Downloads `url` to `file` and checks it against `digest`.
///
/// # Errors
///
/// When the download fails or doesn't hash to `digest`.
pub fn download(url: &str, file: &Path, digest: &Digest) -> Result<(), Error> {
    run(
        tool("curl").args(["-fsSL", "-o"]).arg(file).arg(url),
        "curl",
    )?;
    let bytes = fs::read(file).map_err(|source| Error::DownloadUnreadable { source })?;
    digest.check(&bytes)
}

/// Extracts `archive` into `directory`, dropping the first `strip` components
/// of each path.
///
/// # Errors
///
/// When tar fails.
pub fn extract(archive: &Path, directory: &Path, strip: u32) -> Result<(), Error> {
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

fn run(command: &mut Command, tool: &'static str) -> Result<(), Error> {
    let output = command
        .output()
        .map_err(|source| Error::ToolUnrunnable { tool, source })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::ToolFailed {
            tool,
            printed: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        })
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
