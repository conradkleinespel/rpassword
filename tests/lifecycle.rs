//! Inject output failures at known stages while native backends own a terminal.

use crate::{Config, prompt_password_into};
use rtoolbox::safe_string::SafeString;
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Failure { None, PromptWrite, PromptFlush, FinishWrite, FinishFlush, Panic }

pub(crate) struct Output {
    ready: Box<dyn FnMut()>,
    failure: Failure,
    writes: usize,
}

impl Output {
    pub(crate) fn new(ready: impl FnMut() + 'static, failure: Failure) -> Self {
        Self { ready: Box::new(ready), failure, writes: 0 }
    }
}

impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.writes == 1 { (self.ready)(); }
        match (self.failure, self.writes) {
            (Failure::PromptWrite, 1) | (Failure::FinishWrite, 2) => {
                Err(io::ErrorKind::PermissionDenied.into())
            }
            (Failure::Panic, 2) => panic!("intentional output panic"),
            _ => Ok(bytes.len()),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match (self.failure, self.writes) {
            (Failure::PromptFlush, 1) | (Failure::FinishFlush, 2) => {
                Err(io::ErrorKind::PermissionDenied.into())
            }
            _ => Ok(()),
        }
    }
}

pub(crate) fn check(config: Config, failure: Failure, expected: Result<&str, io::ErrorKind>) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        prompt_password_into("Password: ", config, SafeString::new())
    }));
    if failure == Failure::Panic {
        assert!(result.is_err(), "output panic must unwind through terminal cleanup");
    } else {
        let result = result.unwrap().map(SafeString::into_inner).map_err(|error| error.kind());
        let expected = if failure == Failure::None { expected } else { Err(io::ErrorKind::PermissionDenied) };
        assert_eq!(result.as_deref(), expected.as_ref().copied());
    }
}
