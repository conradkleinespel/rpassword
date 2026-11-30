use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

/// Observe the caller-owned cleanup policy without raising a real OS signal.
pub(crate) struct ObservedBuffer<'a> {
    storage: SafeString,
    cleared: &'a AtomicBool,
}

impl<'a> ObservedBuffer<'a> {
    pub(crate) fn new(cleared: &'a AtomicBool) -> Self {
        Self { storage: SafeString::new(), cleared }
    }
}

impl PasswordBuffer for ObservedBuffer<'_> {
    fn push(&mut self, character: char) -> io::Result<()> {
        PasswordBuffer::push(&mut self.storage, character)
    }
    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        self.storage.with_str(operation)
    }
    fn truncate(&mut self, length: usize) -> io::Result<()> {
        PasswordBuffer::truncate(&mut self.storage, length)
    }
    fn clear(&mut self) {
        assert!(!self.storage.is_empty(), "The regression must exercise partially populated input");
        PasswordBuffer::clear(&mut self.storage);
        self.cleared.store(true, Ordering::SeqCst);
    }
    fn is_empty(&self) -> bool { self.storage.is_empty() }
}

struct RecordingInput<'a> {
    characters: std::str::Chars<'static>,
    cleared: &'a AtomicBool,
    interrupted: bool,
    fail_signal: bool,
}

impl RawPasswordInput for RecordingInput<'_> {
    fn new(_: Config) -> io::Result<impl RawPasswordInput> {
        Err::<Self, _>(io::ErrorKind::Unsupported.into())
    }
    fn needs_terminal_configuration(&self) -> bool { false }
    fn apply_terminal_configuration(&mut self) -> io::Result<()> { Ok(()) }
    fn restore(&mut self) -> io::Result<()> { Ok(()) }
    fn read_char(&mut self) -> io::Result<char> {
        self.characters.next().ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }
    fn write_output(&mut self, _: &str) -> io::Result<()> { Ok(()) }
    fn send_signal_sigint(&mut self) -> io::Result<()> {
        assert!(self.cleared.load(Ordering::SeqCst), "Password must be cleared before interruption");
        self.interrupted = true;
        if self.fail_signal { return Err(io::ErrorKind::PermissionDenied.into()); }
        Ok(())
    }
}

#[test]
fn ctrl_c_clears_partial_input_before_interrupting() {
    for fail_signal in [false, true] {
        let cleared = AtomicBool::new(false);
        let mut input = RecordingInput {
            characters: "partial-é🦀\x03".chars(), cleared: &cleared,
            interrupted: false, fail_signal,
        };
        let state = FeedbackState::with_buffer(PasswordFeedback::Hide, false, ObservedBuffer::new(&cleared));
        let error = input.read_password_into(state, None).err().expect("Ctrl-C must not return input");
        assert_eq!(error.kind(), if fail_signal { io::ErrorKind::PermissionDenied } else { io::ErrorKind::Interrupted });
        assert!(input.interrupted);
        assert!(cleared.load(Ordering::SeqCst));
    }
}
