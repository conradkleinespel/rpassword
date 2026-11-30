use crate::{ConfigBuilder, read_password_with_config};
use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;

#[test]
fn test_read_password_with_config_errors_with_file_not_found() {
    let config = ConfigBuilder::new()
        .input_file_path("C:\\not-found.txt")
        .build();

    // This should fail because it's not a Console (GetConsoleMode fails on regular files)
    // But, it proves that read_password_with_config is using our input path.
    let result = read_password_with_config(config);
    assert!(result.is_err());

    let err = result.unwrap_err();
    assert_eq!(err.raw_os_error(), Some(ERROR_FILE_NOT_FOUND as i32));
}

#[path = "windows-interrupt.rs"]
mod interrupt;

#[test]
fn file_and_reader_inputs_share_strict_utf8_validation() {
    use std::io::Write;
    let cases: &[&[u8]] = &[
        "valid-é🦀\n".as_bytes(), "valid-\u{fffd}".as_bytes(),
        b"prefix\xc0X\n", b"prefix\xe2\x82\nNEXT\n", b"prefix\xf0\x9f",
    ];
    for &source in cases {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(source).unwrap();
        let file_config = ConfigBuilder::new().input_file_path(file.path().to_str().unwrap()).output_discard().build();
        let reader_config = ConfigBuilder::new().input_data(source).output_discard().build();
        let from_file = read_password_with_config(file_config).map_err(|error| error.kind());
        let from_reader = read_password_with_config(reader_config).map_err(|error| error.kind());
        assert_eq!(from_file, from_reader);
    }
}

#[test]
fn output_open_failure_releases_input_handle() {
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.txt");
    let missing = directory.path().join("missing.txt");
    fs::write(&input, b"password\n").unwrap();
    let config = ConfigBuilder::new()
        .input_file_path(input.to_str().unwrap())
        .output_file_path(missing.to_str().unwrap())
        .build();

    let error = read_password_with_config(config).unwrap_err();
    assert_eq!(error.raw_os_error(), Some(ERROR_FILE_NOT_FOUND as i32));
    // A leaked input handle permits shared access only. An exclusive open must
    // succeed immediately after failure, without relying on process-wide counts.
    let _exclusive = OpenOptions::new().read(true).write(true).share_mode(0)
        .open(&input).expect("constructor failure leaked the input handle");
}

#[test]
fn dropping_input_releases_both_handles_including_for_the_same_path() {
    use crate::RawPasswordInput;
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("input.txt");
    let output = directory.path().join("output.txt");
    fs::write(&input, b"password\n").unwrap();
    fs::write(&output, b"").unwrap();

    for target in [&output, &input] {
        let config = ConfigBuilder::new()
            .input_file_path(input.to_str().unwrap())
            .output_file_path(target.to_str().unwrap())
            .build();
        let terminal = super::RawModeInput::new(config).unwrap();
        drop(terminal);
        for path in [&input, &output] {
            let _exclusive = OpenOptions::new().read(true).write(true).share_mode(0)
                .open(path).expect("dropping input leaked a file handle");
        }
    }
}

#[test]
fn console_restores_modes_for_success_errors_and_unwinding() {
    if !crate::test_process::isolated(
        "windows::tests::console_restores_modes_for_success_errors_and_unwinding", true,
    ) { return; }
    use crate::lifecycle_tests::{self, Failure, Output};
    use std::io;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{
        ENABLE_ECHO_INPUT, ENABLE_EXTENDED_FLAGS, ENABLE_LINE_INPUT, ENABLE_PROCESSED_INPUT,
        FlushConsoleInputBuffer, INPUT_RECORD, INPUT_RECORD_0, KEY_EVENT, KEY_EVENT_RECORD,
        KEY_EVENT_RECORD_0, SetConsoleMode, WriteConsoleInputW,
    };
    let console = super::open_file_or_console("CONIN$").unwrap();
    let raw = console.as_raw_handle();
    let cooked = ENABLE_ECHO_INPUT | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT;
    let original = super::get_console_mode(raw).unwrap() | cooked | ENABLE_EXTENDED_FLAGS;
    assert_ne!(unsafe { SetConsoleMode(raw, original) }, 0);
    let original = super::get_console_mode(raw).unwrap();

    for failure in [Failure::None, Failure::PromptWrite, Failure::PromptFlush,
        Failure::FinishWrite, Failure::FinishFlush, Failure::Panic] {
        let sources = if failure == Failure::None {
            vec![("private-é🦀\r", Ok("private-é🦀")), ("\r", Ok("")),
                ("\x04", Err(io::ErrorKind::UnexpectedEof))]
        } else {
            vec![("private\r", Ok("private"))]
        };
        for (source, expected) in sources {
            assert_ne!(unsafe { FlushConsoleInputBuffer(raw) }, 0);
            let injecting = console.try_clone().unwrap();
            let writer = Output::new(move || {
                assert_eq!(super::get_console_mode(injecting.as_raw_handle()).unwrap() & cooked, 0,
                    "terminal must be protected before the prompt is written");
                let records: Vec<INPUT_RECORD> = source.encode_utf16().map(|character| INPUT_RECORD {
                    EventType: KEY_EVENT as u16,
                    Event: INPUT_RECORD_0 { KeyEvent: KEY_EVENT_RECORD {
                        bKeyDown: 1, wRepeatCount: 1, wVirtualKeyCode: 0, wVirtualScanCode: 0,
                        uChar: KEY_EVENT_RECORD_0 { UnicodeChar: character }, dwControlKeyState: 0,
                    } },
                }).collect();
                let mut written = 0;
                assert_ne!(unsafe { WriteConsoleInputW(injecting.as_raw_handle(), records.as_ptr(),
                    records.len() as u32, &mut written) }, 0);
                assert_eq!(written as usize, records.len());
            }, failure);
            let config = ConfigBuilder::new().output_writer(writer).build();
            lifecycle_tests::check(config, failure, expected);
            assert_eq!(super::get_console_mode(raw).unwrap(), original);
        }
    }
}

#[test]
fn restoration_errors_attempt_both_handles_and_drop_retries_pending_cleanup() {
    if !crate::test_process::isolated(
        "windows::tests::restoration_errors_attempt_both_handles_and_drop_retries_pending_cleanup", true,
    ) { return; }
    use crate::RawPasswordInput;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::ERROR_INVALID_HANDLE;
    use windows_sys::Win32::System::Console::ENABLE_WRAP_AT_EOL_OUTPUT;

    for fail_input in [true, false] {
        let input = super::open_file_or_console("CONIN$").unwrap();
        let output = super::open_file_or_console("CONOUT$").unwrap();
        let input_observer = input.try_clone().unwrap();
        let output_observer = output.try_clone().unwrap();
        let input_mode = super::get_console_mode(input.as_raw_handle()).unwrap();
        let output_mode = super::get_console_mode(output.as_raw_handle()).unwrap();
        let mut backend = super::RawModeInput {
            input: super::WindowsInput::Console(input), input_mode,
            output: super::WindowsOutput::Console(output), output_mode,
            configured: false,
        };
        backend.apply_terminal_configuration().unwrap();
        super::set_console_mode(output_observer.as_raw_handle(), output_mode ^ ENABLE_WRAP_AT_EOL_OUTPUT).unwrap();
        // A valid owned file handle is not a console. SetConsoleMode therefore
        // fails deterministically, without manufacturing invalid OwnedHandles.
        let saved_input = if fail_input {
            let broken = tempfile::tempfile().unwrap().into();
            Some(std::mem::replace(&mut backend.input, super::WindowsInput::Console(broken)))
        } else { None };
        let saved_output = if !fail_input {
            let broken = tempfile::tempfile().unwrap().into();
            Some(std::mem::replace(&mut backend.output, super::WindowsOutput::Console(broken)))
        } else { None };
        assert_eq!(backend.restore().unwrap_err().raw_os_error(), Some(ERROR_INVALID_HANDLE as i32));
        assert!(backend.configured);
        if fail_input {
            assert_eq!(super::get_console_mode(output_observer.as_raw_handle()).unwrap(), output_mode);
        } else {
            assert_eq!(super::get_console_mode(input_observer.as_raw_handle()).unwrap(), input_mode);
        }
        assert_eq!(backend.send_signal_sigint().unwrap_err().raw_os_error(), Some(ERROR_INVALID_HANDLE as i32));
        if let Some(input) = saved_input { backend.input = input; }
        if let Some(output) = saved_output { backend.output = output; }
        drop(backend);
        assert_eq!(super::get_console_mode(input_observer.as_raw_handle()).unwrap(), input_mode);
        assert_eq!(super::get_console_mode(output_observer.as_raw_handle()).unwrap(), output_mode);
    }
}

#[test]
fn successful_restoration_clears_pending_cleanup() {
    if !crate::test_process::isolated(
        "windows::tests::successful_restoration_clears_pending_cleanup", true,
    ) { return; }
    use crate::RawPasswordInput;
    use std::os::windows::io::AsRawHandle;
    let input = super::open_file_or_console("CONIN$").unwrap();
    let output = super::open_file_or_console("CONOUT$").unwrap();
    let input_mode = super::get_console_mode(input.as_raw_handle()).unwrap();
    let output_mode = super::get_console_mode(output.as_raw_handle()).unwrap();
    let mut backend = super::RawModeInput {
        input: super::WindowsInput::Console(input), input_mode,
        output: super::WindowsOutput::Console(output), output_mode,
        configured: false,
    };
    backend.apply_terminal_configuration().unwrap();
    backend.restore().unwrap();
    assert!(!backend.configured);
    // A second call and Drop must skip OS cleanup after explicit success.
    backend.input = super::WindowsInput::Console(tempfile::tempfile().unwrap().into());
    backend.output = super::WindowsOutput::Console(tempfile::tempfile().unwrap().into());
    backend.restore().unwrap();
}
