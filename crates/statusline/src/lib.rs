//! The bar a coding agent renders under its prompt: the agent's session
//! payload on stdin, one line of ANSI on stdout. Each agent has an adapter
//! that reads its payload into a [`session::Session`]; the git segment, the
//! cache and the rendering are the same for all of them.
//!
//! Claude Code runs it on every update of every open session, so what a
//! render costs is paid many times a minute; on Windows under endpoint
//! protection every process start costs up to a second. A render therefore
//! starts no process but git, and git at most twice, on a cache miss.

pub mod cache;
pub mod claude;
pub mod git;
pub mod render;
pub mod session;

// cargo-target-cache probe: leaf change, warm cache
// cargo-target-cache probe: leaf change, v3.0.0 baseline
// probe seed 1797867248
// probe warm1 1797867734
// probe base1 1797868202
// probe warm2 1797868748
// probe seed2 1797868828
// probe warm3 1797869274
// probe base3 1797869688
// probe warm4 1797870136
// probe base4 1797870617
