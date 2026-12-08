//! Runs the built statusline as an agent does: a session payload on stdin,
//! one line of ANSI on stdout.

mod agent;
// Counts git calls through a stub script, which only Unix can run.
#[cfg(unix)]
mod cache;
mod cost;
mod git;
mod support;
