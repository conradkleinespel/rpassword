//! Exercise cleanup failures without depending on a particular terminal backend.

use crate::{Config, FeedbackState, PasswordBuffer, PasswordFeedback, RawPasswordInput};
use std::{cell::RefCell, io, rc::Rc};
use zeroize::Zeroize;

#[derive(Clone, Copy, Debug)]
enum Failure { None, Setup, Prompt, Read }

struct Input {
    characters: std::str::Chars<'static>,
    failure: Failure,
    fail_restore: bool,
    events: Rc<RefCell<Vec<&'static str>>>,
}

impl Input {
    fn new(failure: Failure, fail_restore: bool, events: Rc<RefCell<Vec<&'static str>>>) -> Self {
        Self { characters: "private-é🦀".chars(), failure, fail_restore, events }
    }
}

impl RawPasswordInput for Input {
    fn new(_: Config) -> io::Result<impl RawPasswordInput> {
        Err::<Self, _>(io::ErrorKind::Unsupported.into())
    }
    fn needs_terminal_configuration(&self) -> bool { true }
    fn apply_terminal_configuration(&mut self) -> io::Result<()> {
        if matches!(self.failure, Failure::Setup) { return Err(io::ErrorKind::InvalidInput.into()); }
        Ok(())
    }
    fn restore(&mut self) -> io::Result<()> {
        self.events.borrow_mut().push("restore");
        if self.fail_restore { return Err(io::ErrorKind::PermissionDenied.into()); }
        Ok(())
    }
    fn read_char(&mut self) -> io::Result<char> {
        self.characters.next().ok_or_else(|| {
            if matches!(self.failure, Failure::Read) { io::ErrorKind::InvalidData.into() }
            else { io::ErrorKind::UnexpectedEof.into() }
        })
    }
    fn write_output(&mut self, _: &str) -> io::Result<()> {
        if matches!(self.failure, Failure::Prompt) { return Err(io::ErrorKind::BrokenPipe.into()); }
        Ok(())
    }
    fn send_signal_sigint(&mut self) -> io::Result<()> {
        panic!("This scenario must not dispatch an interrupt")
    }
}

/// Observe the custom storage cleanup policy while the allocation is still owned.
struct Buffer {
    bytes: Vec<u8>,
    events: Rc<RefCell<Vec<&'static str>>>,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        self.bytes.as_mut_slice().zeroize();
        assert!(self.bytes.iter().all(|&byte| byte == 0));
        self.events.borrow_mut().push("wipe");
    }
}

impl PasswordBuffer for Buffer {
    fn push(&mut self, character: char) -> io::Result<()> {
        PasswordBuffer::push(&mut self.bytes, character)
    }
    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        self.bytes.with_str(operation)
    }
    fn truncate(&mut self, length: usize) -> io::Result<()> {
        if let Some(removed) = self.bytes.get_mut(length..) { removed.zeroize(); }
        PasswordBuffer::truncate(&mut self.bytes, length)
    }
    fn clear(&mut self) { self.bytes.zeroize(); }
    fn is_empty(&self) -> bool { self.bytes.is_empty() }
}

#[test]
fn successful_input_is_released_only_after_restoration_succeeds() {
    for fail_restore in [false, true] {
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut input = Input::new(Failure::None, fail_restore, events.clone());
        let buffer = Buffer { bytes: Vec::new(), events: events.clone() };
        let state = FeedbackState::with_buffer(PasswordFeedback::Hide, true, buffer);
        let result = input.read_password_into(state, Some("Password: "));
        if fail_restore {
            let error = result.err().expect("Restoration failure must not return a password");
            assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
            assert_eq!(*events.borrow(), ["restore", "wipe"]);
        } else {
            let buffer = result.expect("Successful restoration should return the buffer");
            assert_eq!(*events.borrow(), ["restore"]);
            buffer.with_str(|text| assert_eq!(text, "private-é🦀")).unwrap();
            drop(buffer);
            assert_eq!(*events.borrow(), ["restore", "wipe"]);
        }
    }
}

#[test]
fn read_prompt_and_partial_setup_errors_still_attempt_restoration() {
    for (failure, expected) in [
        (Failure::Setup, io::ErrorKind::InvalidInput),
        (Failure::Prompt, io::ErrorKind::BrokenPipe),
        (Failure::Read, io::ErrorKind::InvalidData),
    ] {
        for fail_restore in [false, true] {
            let events = Rc::new(RefCell::new(Vec::new()));
            let mut input = Input::new(failure, fail_restore, events.clone());
            let buffer = Buffer { bytes: Vec::new(), events: events.clone() };
            let state = FeedbackState::with_buffer(PasswordFeedback::Hide, true, buffer);
            let error = input.read_password_into(state, Some("Password: "))
                .err().expect("Failed reads must not return input");
            assert_eq!(error.kind(), if fail_restore { io::ErrorKind::PermissionDenied } else { expected });
            assert_eq!(*events.borrow(), ["wipe", "restore"]);
        }
    }
}

#[test]
fn legacy_string_reads_also_propagate_restoration_failure() {
    let events = Rc::new(RefCell::new(Vec::new()));
    let mut input = Input::new(Failure::None, true, events.clone());
    let error = input.read_password(PasswordFeedback::Hide).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(*events.borrow(), ["restore"]);
}
