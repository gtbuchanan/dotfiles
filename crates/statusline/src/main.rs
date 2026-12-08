//! `statusline <agent> [--cost]`: renders the bar for the agent whose session
//! payload arrives on stdin. `--cost` adds a session-spend segment, which
//! settings.json.tmpl passes on hosts billed by usage: under a subscription
//! the figure is a notional price that would read as spend that never happens.

use dotfiles_statusline::session::Agent;
use dotfiles_statusline::{cache, claude, git, render};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/* Writes `contents` to a fresh file beside `path`, then renames it into
 * place. The cache sits at a predictable path, so on a shared /tmp another
 * user can plant a symlink there: a rename replaces the link, where writing
 * through it would overwrite its target. `create_new` refuses a planted
 * temporary file the same way. */
fn replace(path: &Path, contents: &str) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .and_then(|mut file| file.write_all(contents.as_bytes()))
        .and_then(|()| std::fs::rename(&temporary, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

const USAGE: &str = "usage: statusline <agent> [--cost]\nagents: claude";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let show_cost = args.iter().any(|arg| arg == "--cost");
    let Some(agent) = args
        .iter()
        .find(|arg| !arg.starts_with("--"))
        .and_then(|name| Agent::from_name(name))
    else {
        eprintln!("{USAGE}");
        std::process::exit(2);
    };

    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let session = match agent {
        Agent::Claude => claude::parse(&input),
    };

    /* The payload's cwd names both the cache entry and the directory git
     * reads, so an entry always holds the status of the directory it names. */
    let cwd = if session.cwd.is_empty() {
        std::env::current_dir().unwrap_or_default()
    } else {
        PathBuf::from(&session.cwd)
    };
    let cache_file = std::env::temp_dir().join(cache::file_name(&cwd.display().to_string()));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let status = std::fs::read_to_string(&cache_file)
        .ok()
        .and_then(|entry| cache::decode(&entry, now))
        .unwrap_or_else(|| {
            let status = git::collect(&cwd);
            let _ = replace(&cache_file, &cache::encode(now, status.as_ref()));
            status
        });

    let line = render::render(&session, status.as_ref(), show_cost);
    let _ = std::io::stdout().write_all(line.as_bytes());
}
