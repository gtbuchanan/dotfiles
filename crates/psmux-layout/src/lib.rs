//! Saves and restores a psmux server's layout: every session, window and
//! pane, with the agent session each pane last recorded, so a reboot brings
//! the panes back and resumes each one's own conversation.

pub mod autosave;
#[cfg(test)]
mod fake;
pub mod layout;
pub mod lock;
pub mod restore;
pub mod save;
pub mod server;
pub mod snapshot;
