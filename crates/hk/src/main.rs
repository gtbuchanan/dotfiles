//! Termux's `hk`: runs the static musl hk a chezmoi external fetches, since
//! mise can't install hk on Termux. hk evaluates `hk.pkl` with its embedded
//! pklr, which finds no CA roots on Android, so it gets Termux's bundle.
//!
//! pklr fetches each `package://` import the first time a config needs it,
//! and the musl build can't resolve names through Android. So when hk fails
//! and `hk validate` names a package pklr couldn't fetch, this validates once
//! more under proot, with the package's host and each host it redirects to
//! in a hosts file, then reruns hk against the warm cache. A config that
//! fails to load runs no steps, so the rerun repeats nothing. proot slows
//! every process it runs, so only that validation pays for it.

/// How many packages one run fetches: pklr names one missing package per
/// evaluation, and one a package depends on only once its parent is cached.
#[cfg(unix)]
const ROUNDS: usize = 5;

/// How long one fetch may take before it fails rather than hanging a commit
/// or an apply; a cold fetch takes seconds.
#[cfg(unix)]
const FETCH_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);

#[cfg(unix)]
fn main() {
    use dotfiles_termux::{exec, exit_code, prefix, ssl_cert_file};
    use std::process::Command;

    let prefix = prefix();
    let Some(home) = std::env::home_dir() else {
        eprintln!("hk: can't find the home directory hk is installed under");
        std::process::exit(127);
    };
    let program = home.join(".local/share/hk/hk");
    let cert = ssl_cert_file(std::env::var_os("SSL_CERT_FILE"), &prefix);
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let hk = || {
        let mut hk = Command::new(&program);
        hk.env("SSL_CERT_FILE", &cert);
        hk
    };

    /* In the foreground, so hk keeps its terminal for progress. */
    let status = match hk().args(&args).status() {
        Ok(status) if status.success() => std::process::exit(0),
        Ok(status) => exit_code(status),
        Err(error) => {
            eprintln!("hk: {}: {error}", program.display());
            std::process::exit(127);
        }
    };

    let Some(tree) = dotfiles_hk::cd(&args).or_else(|| std::env::current_dir().ok()) else {
        std::process::exit(status);
    };
    let missing = || {
        let output = hk().arg("--cd").arg(&tree).arg("validate").output();
        let output = output.map_or_else(
            |_| String::new(),
            |output| String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned(),
        );
        dotfiles_hk::missing_package(&output).map(str::to_owned)
    };

    let mut fetched = false;
    for url in std::iter::from_fn(missing).take(ROUNDS) {
        eprintln!("hk: hk.pkl imports a package pklr hasn't cached; fetching {url}");
        if !fetch(&prefix, &program, &cert, &tree, &url) {
            std::process::exit(status);
        }
        fetched = true;
    }
    if !fetched {
        std::process::exit(status);
    }

    exec(hk().args(&args), "hk");
}

/// Validates `tree` under proot with `url`'s host, and each host it
/// redirects to, resolved through Android into a hosts file; Termux's
/// resolv.conf stays bound for anything else. Whether it succeeded in time.
#[cfg(unix)]
fn fetch(
    prefix: &std::path::Path,
    program: &std::path::Path,
    cert: &std::ffi::OsStr,
    tree: &std::path::Path,
    url: &str,
) -> bool {
    use dotfiles_termux::hosts::{host_of, hosts_or_resolv_bound};
    use std::process::{Command, Stdio};

    /* curl resolves through bionic, so it can follow the redirects pklr
     * will. */
    let headers = Command::new(dotfiles_termux::bin(prefix, "curl"))
        .args(["-sSIL", "--max-time", "30", url])
        .stderr(Stdio::null())
        .output()
        .map_or_else(
            |_| String::new(),
            |output| String::from_utf8_lossy(&output.stdout).into_owned(),
        );
    let hosts: Vec<&str> = std::iter::once(url)
        .chain(dotfiles_hk::locations(&headers))
        .filter_map(host_of)
        .collect();

    let mut validate = hosts_or_resolv_bound(prefix, program, "hk", &hosts);
    validate
        .arg("--cd")
        .arg(tree)
        .arg("validate")
        .env("SSL_CERT_FILE", cert)
        .stdout(Stdio::null());
    validate.spawn().is_ok_and(|mut child| {
        dotfiles_hk::wait_with_deadline(&mut child, FETCH_LIMIT)
            .is_ok_and(|status| status.is_some_and(|status| status.success()))
    })
}

#[cfg(not(unix))]
fn main() {
    eprintln!("hk: this launcher runs on Termux only");
    std::process::exit(1);
}
