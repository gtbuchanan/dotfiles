//! Taking a snapshot every few minutes for as long as the server lives.
//!
//! psmux fires no hook for `kill-pane` or `kill-window`, so only a clock sees
//! every change between two agent sessions.

use crate::server::Server;
use std::time::Duration;

/// How often the loop takes a snapshot when nothing says otherwise.
pub const INTERVAL: Duration = Duration::from_mins(15);

/// Sleeps `interval`, then takes a snapshot with `tick`, for as long as
/// `server` still answers. It sleeps first because the boot that starts it
/// has just taken a snapshot of its own, or is about to when the first agent
/// session starts.
pub fn watch(
    server: &impl Server,
    interval: Duration,
    mut sleep: impl FnMut(Duration),
    mut tick: impl FnMut(),
) {
    loop {
        sleep(interval);
        if server.run(&["ls"]).is_none() {
            return;
        }
        tick();
    }
}

#[cfg(test)]
mod tests {
    use super::watch;
    use crate::fake::FakeServer;
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    /// A server that answers `calls` commands, then has gone.
    fn alive_for(calls: usize) -> FakeServer<impl Fn(&[&str]) -> Option<String>> {
        let left = Cell::new(calls);
        FakeServer::new(move |_: &[&str]| {
            let alive = left.get();
            left.set(alive.saturating_sub(1));
            (alive > 0).then(String::new)
        })
    }

    const INTERVAL: Duration = Duration::from_secs(7);

    #[test]
    fn snapshots_on_every_tick_while_the_server_lives() {
        let mut ticks = 0;
        watch(&alive_for(3), INTERVAL, |_| (), || ticks += 1);
        assert_eq!(ticks, 3);
    }

    #[test]
    fn takes_no_snapshot_once_the_server_has_gone() {
        let mut ticks = 0;
        watch(&alive_for(0), INTERVAL, |_| (), || ticks += 1);
        assert_eq!(ticks, 0);
    }

    #[test]
    fn asks_whether_the_server_lives_with_ls() {
        let server = alive_for(0);
        watch(&server, INTERVAL, |_| (), || ());
        assert_eq!(server.calls(), [["ls"]]);
    }

    #[test]
    fn sleeps_before_each_snapshot() {
        let events = RefCell::new(Vec::new());
        watch(
            &alive_for(2),
            INTERVAL,
            |_| events.borrow_mut().push("sleep"),
            || events.borrow_mut().push("snapshot"),
        );
        assert_eq!(
            *events.borrow(),
            ["sleep", "snapshot", "sleep", "snapshot", "sleep"]
        );
    }

    #[test]
    fn sleeps_the_interval_it_was_given() {
        let mut slept = Vec::new();
        watch(
            &alive_for(1),
            INTERVAL,
            |interval| slept.push(interval),
            || (),
        );
        assert_eq!(slept, [INTERVAL, INTERVAL]);
    }
}
