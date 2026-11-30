use super::super::{get_console_mode, open_file_or_console};
use crate::{ConfigBuilder, interrupt_tests::ObservedBuffer, prompt_password_into};
use std::{
    io::{self, Write},
    os::windows::{io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::CommandExt},
    process::{Command, Stdio},
    sync::{atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering}, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HANDLE, System::Console::{
    CTRL_C_EVENT, ENABLE_ECHO_INPUT, ENABLE_EXTENDED_FLAGS, ENABLE_LINE_INPUT,
    ENABLE_PROCESSED_INPUT, GetConsoleMode, INPUT_RECORD, INPUT_RECORD_0,
    KEY_EVENT, KEY_EVENT_RECORD, KEY_EVENT_RECORD_0, LEFT_CTRL_PRESSED,
    SetConsoleCtrlHandler, SetConsoleMode, WriteConsoleInputW,
}};

static INPUT: AtomicPtr<std::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());
static CLEARED: AtomicBool = AtomicBool::new(false);
static CLEARED_AT_SIGNAL: AtomicBool = AtomicBool::new(false);
static MODE_AT_SIGNAL: AtomicU32 = AtomicU32::new(u32::MAX);
static SIGNAL_RECEIVED: AtomicBool = AtomicBool::new(false);
const COOKED_INPUT: u32 = ENABLE_ECHO_INPUT | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT;

unsafe extern "system" fn record_interrupt(event: u32) -> i32 {
    if event != CTRL_C_EVENT { return 0; }
    let mut mode = u32::MAX;
    // The main test owns this console handle until the handler has recorded its
    // observations. Avoid assertions, allocations and panicking in the handler.
    if unsafe { GetConsoleMode(INPUT.load(Ordering::SeqCst), &mut mode) } != 0 {
        MODE_AT_SIGNAL.store(mode, Ordering::SeqCst);
    }
    CLEARED_AT_SIGNAL.store(CLEARED.load(Ordering::SeqCst), Ordering::SeqCst);
    SIGNAL_RECEIVED.store(true, Ordering::SeqCst);
    1 // Keep this isolated child alive so the test can inspect the result.
}

struct Ready {
    handle: HANDLE,
    sender: mpsc::Sender<()>,
}

impl Write for Ready {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Fail immediately with the old processed-input mode, before injecting
        // Ctrl-C. This makes the regression deterministic instead of hanging.
        assert_eq!(get_console_mode(self.handle)? & COOKED_INPUT, 0);
        let _ = self.sender.send(());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

#[test]
fn ctrl_c_clears_buffer_and_restores_console() {
    const CHILD: &str = "RPASSWORD_WINDOWS_INTERRUPT_CHILD";
    if std::env::var_os(CHILD).is_none() {
        // Give the child a private console: GenerateConsoleCtrlEvent targets
        // every process sharing a console and must never reach the test runner.
        const CREATE_NEW_CONSOLE: u32 = 0x00000010;
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "windows::tests::interrupt::ctrl_c_clears_buffer_and_restores_console", "--nocapture"])
            .env(CHILD, "1").creation_flags(CREATE_NEW_CONSOLE)
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
            .spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= deadline {
                let _ = child.kill();
                let output = child.wait_with_output().unwrap();
                panic!("Windows interrupt child timed out: {}{}",
                    String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            }
            thread::sleep(Duration::from_millis(5));
        }
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success(), "{}{}",
            String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        return;
    }

    // Own a separate handle to the same input buffer for observation and key
    // injection; rpassword owns and closes its own independently opened handle.
    let raw = open_file_or_console("CONIN$").unwrap();
    // SAFETY: CreateFileW returned a valid owned handle transferred exactly once.
    let console = unsafe { OwnedHandle::from_raw_handle(raw) };
    INPUT.store(raw, Ordering::SeqCst);
    let original = COOKED_INPUT | ENABLE_EXTENDED_FLAGS;
    assert_ne!(unsafe { SetConsoleMode(raw, original) }, 0);
    let original = get_console_mode(raw).unwrap();
    // Remove a possible inherited ignore-Ctrl-C setting in this private child.
    assert_ne!(unsafe { SetConsoleCtrlHandler(None, 0) }, 0);
    assert_ne!(unsafe { SetConsoleCtrlHandler(Some(record_interrupt), 1) }, 0);

    let (sender, receiver) = mpsc::channel();
    let typing = console.try_clone().unwrap();
    let typist = thread::spawn(move || {
        if receiver.recv_timeout(Duration::from_secs(5)).is_err() { return; }
        let records: Vec<INPUT_RECORD> = "partial-é🦀\x03".encode_utf16().map(|character| INPUT_RECORD {
            EventType: KEY_EVENT as u16,
            Event: INPUT_RECORD_0 { KeyEvent: KEY_EVENT_RECORD {
                bKeyDown: 1, wRepeatCount: 1,
                wVirtualKeyCode: if character == 3 { 0x43 } else { 0 },
                wVirtualScanCode: 0,
                uChar: KEY_EVENT_RECORD_0 { UnicodeChar: character },
                dwControlKeyState: if character == 3 { LEFT_CTRL_PRESSED } else { 0 },
            } },
        }).collect();
        let mut written = 0;
        assert_ne!(unsafe { WriteConsoleInputW(typing.as_raw_handle(), records.as_ptr(), records.len() as u32, &mut written) }, 0);
        assert_eq!(written as usize, records.len());
    });
    let config = ConfigBuilder::new().output_writer(Ready { handle: raw, sender }).build();
    let error = prompt_password_into("Password: ", config, ObservedBuffer::new(&CLEARED))
        .err().expect("Ctrl-C must not return a password");
    typist.join().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !SIGNAL_RECEIVED.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "Console interrupt handler was not invoked");
        thread::sleep(Duration::from_millis(1));
    }
    assert!(CLEARED_AT_SIGNAL.load(Ordering::SeqCst));
    assert_eq!(MODE_AT_SIGNAL.load(Ordering::SeqCst), original);
    assert_eq!(get_console_mode(raw).unwrap(), original);
    assert_ne!(unsafe { SetConsoleCtrlHandler(Some(record_interrupt), 0) }, 0);
}
