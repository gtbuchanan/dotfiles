//! Fakes for the unit tests: a server each test says how to answer, which
//! logs every command it was asked, and a clock that never waits.

use crate::restore::Clock;
use crate::server::Server;
use std::cell::{Cell, RefCell};
use std::time::Duration;

pub struct FakeServer<F> {
    answer: F,
    calls: RefCell<Vec<Vec<String>>>,
}

impl<F: Fn(&[&str]) -> Option<String>> FakeServer<F> {
    /// A server that answers each command with what `answer` returns for it.
    pub fn new(answer: F) -> Self {
        Self {
            answer,
            calls: RefCell::new(Vec::new()),
        }
    }

    /// Every command asked so far, in order.
    pub fn calls(&self) -> Vec<Vec<String>> {
        self.calls.borrow().clone()
    }

    /// How many commands asked were exactly `args`.
    pub fn called(&self, args: &[&str]) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|call| call.iter().map(String::as_str).eq(args.iter().copied()))
            .count()
    }

    /// How many commands asked ran `verb`.
    pub fn ran(&self, verb: &str) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|call| call.first().is_some_and(|first| first == verb))
            .count()
    }
}

impl<F: Fn(&[&str]) -> Option<String>> Server for FakeServer<F> {
    fn run(&self, args: &[&str]) -> Option<String> {
        self.calls
            .borrow_mut()
            .push(args.iter().map(|&arg| arg.to_owned()).collect());
        (self.answer)(args)
    }
}

/// A clock whose sleep only moves it forward.
#[derive(Default)]
pub struct FakeClock(Cell<Duration>);

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.0.get()
    }

    fn sleep(&self, duration: Duration) {
        self.0.set(self.0.get() + duration);
    }
}
