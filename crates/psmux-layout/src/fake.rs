//! A fake server for the unit tests. Each test says how it answers, and the
//! fake logs every command it was asked.

use crate::server::Server;
use std::cell::RefCell;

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
}

impl<F: Fn(&[&str]) -> Option<String>> Server for FakeServer<F> {
    fn run(&self, args: &[&str]) -> Option<String> {
        self.calls
            .borrow_mut()
            .push(args.iter().map(|&arg| arg.to_owned()).collect());
        (self.answer)(args)
    }
}
