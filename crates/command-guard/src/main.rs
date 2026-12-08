//! `deny-unsafe-commands <agent>`: reads the agent's tool-call payload on
//! stdin and refuses it on stdout when a command it carries must not run.
//! Silence lets the call through to the agent's own permission handling.

use dotfiles_command_guard::{claude, decide::decide, denial::Denial};
use std::io::{Read, Write};

/* Exit 2 for a bad invocation: under Claude Code that blocks the tool call,
 * so a misconfigured hook refuses rather than waving everything through. */
const USAGE: &str = "usage: deny-unsafe-commands <agent>\nagents: claude";

fn main() {
    if std::env::args().nth(1).as_deref() != Some("claude") {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    let denial = match claude::commands(&String::from_utf8_lossy(&input)) {
        Ok(commands) => commands.iter().find_map(|command| decide(command)),
        Err(_) => Some(Denial::UnreadablePayload),
    };
    if let Some(denial) = denial {
        /* Silence and exit 0 is an allow, so a deny that cannot be written
         * falls back to exit 2, which blocks without a reason. */
        let mut stdout = std::io::stdout();
        if writeln!(stdout, "{}", claude::deny(denial))
            .and_then(|()| stdout.flush())
            .is_err()
        {
            std::process::exit(2);
        }
    }
}
