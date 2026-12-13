//! `vault <profile> check|status|refresh|reset [--instance <id>]`: diagnoses
//! the credential a profile resolves from the vault, without printing it.

use dotfiles_vault::app::{World, run};
use dotfiles_vault::system;

fn main() {
    let (vault, state) = match (system::vault(), system::state()) {
        (Ok(vault), Ok(state)) => (vault, state),
        (Err(problem), _) | (_, Err(problem)) => {
            eprintln!("vault: {problem}");
            std::process::exit(1);
        }
    };
    let world = World {
        var: &system::var,
        store: &system::store,
        vault: &vault,
        state,
        idle: system::IDLE,
        now: system::now(),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = run(
        &args,
        &world,
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    );
    std::process::exit(code);
}
