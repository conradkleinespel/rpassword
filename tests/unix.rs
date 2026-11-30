use crate::config::ConfigBuilder;
use crate::read_password_with_config;

#[test]
fn test_read_password_with_config_errors_with_file_not_found() {
    let config = ConfigBuilder::new()
        .input_file_path("/does/not/exist")
        .output_discard()
        .build();

    // This should fail because the file does not exist
    let result = read_password_with_config(config);
    assert!(result.is_err());

    let err = result.unwrap_err();
    assert_eq!(err.raw_os_error(), Some(libc::ENOENT));
}

#[test]
fn terminal_restores_modes_for_success_errors_and_unwinding() {
    if !crate::test_process::isolated(
        "unix::tests::terminal_restores_modes_for_success_errors_and_unwinding", false,
    ) { return; }
    use crate::{RawPasswordInput, lifecycle_tests::{self, Failure, Output}};
    use std::ffi::CStr;
    use std::fs::File;
    use std::io::{self, Write};
    use std::os::fd::{AsRawFd, FromRawFd};

    // Every scenario owns a fresh PTY; no real terminal, shared stdin or sleeps.
    for failure in [Failure::None, Failure::PromptWrite, Failure::PromptFlush,
        Failure::FinishWrite, Failure::FinishFlush, Failure::Panic] {
        let sources: &[(&[u8], Result<&str, io::ErrorKind>)] = if failure == Failure::None {
            &[("private-é🦀\n".as_bytes(), Ok("private-é🦀")), (b"\n", Ok("")),
                (b"\x04", Err(io::ErrorKind::UnexpectedEof)),
                (b"partial\xff", Err(io::ErrorKind::InvalidData))]
        } else {
            &[(b"private\n", Ok("private"))]
        };
        for &(source, expected) in sources {
            let (mut master, mut slave) = (-1, -1);
            assert_eq!(unsafe { libc::openpty(&mut master, &mut slave,
                std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
            // SAFETY: openpty returned two distinct owned descriptors.
            let master = unsafe { File::from_raw_fd(master) };
            let mut injecting = master.try_clone().unwrap();
            let slave = unsafe { File::from_raw_fd(slave) };
            let before = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
            let mut name = [0 as libc::c_char; 256];
            assert_eq!(unsafe { libc::ttyname_r(slave.as_raw_fd(), name.as_mut_ptr(), name.len()) }, 0);
            // SAFETY: ttyname_r succeeded and NUL-terminated this buffer.
            let path = unsafe { CStr::from_ptr(name.as_ptr()) }.to_str().unwrap().to_owned();
            let observed = slave.try_clone().unwrap();
            let source = source.to_vec();
            let writer = Output::new(move || {
                let mode = super::safe_tcgetattr(observed.as_raw_fd()).unwrap();
                assert_eq!(mode.c_lflag & (libc::ECHO | libc::ECHONL | libc::ICANON | libc::ISIG), 0,
                    "terminal must be protected before the prompt is written");
                injecting.write_all(&source).unwrap();
            }, failure);
            let config = ConfigBuilder::new().input_file_path(&path).output_writer(writer).build();
            lifecycle_tests::check(config, failure, expected);
            let after = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
            assert_eq!((after.c_iflag, after.c_oflag, after.c_cflag, after.c_lflag),
                (before.c_iflag, before.c_oflag, before.c_cflag, before.c_lflag));
            assert_eq!(after.c_cc, before.c_cc);
            assert_eq!(unsafe { libc::cfgetispeed(&after) }, unsafe { libc::cfgetispeed(&before) });
            assert_eq!(unsafe { libc::cfgetospeed(&after) }, unsafe { libc::cfgetospeed(&before) });

            // Also restore both handles when input and output address one PTY.
            let config = ConfigBuilder::new().input_file_path(&path).output_file_path(&path).build();
            let mut terminal = super::RawModeInput::new(config).unwrap();
            terminal.apply_terminal_configuration().unwrap();
            drop(terminal);
            let after = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
            assert_eq!(after.c_lflag, before.c_lflag);
            assert_eq!(after.c_cc, before.c_cc);
        }
    }
}

/// Own a private PTY and a backend whose borrowed descriptor metadata can fail
/// without closing or invalidating any owned File.
fn terminal() -> (super::RawModeInput, std::fs::File, std::fs::File, libc::termios) {
    use std::fs::File;
    use std::os::fd::{AsRawFd, FromRawFd};
    let (mut master, mut slave) = (-1, -1);
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave,
        std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
    // SAFETY: openpty returned two distinct, newly owned descriptors.
    let master = unsafe { File::from_raw_fd(master) };
    let slave = unsafe { File::from_raw_fd(slave) };
    let input = slave.try_clone().unwrap();
    let output = slave.try_clone().unwrap();
    let original = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
    let backend = super::RawModeInput {
        input_fd: Some(input.as_raw_fd()), input: Box::new(input),
        input_term_orig: Some(original), input_is_tty: true,
        output_fd: Some(output.as_raw_fd()), output: Box::new(output),
        output_term_orig: Some(original), output_is_tty: true,
        configured: false,
    };
    (backend, master, slave, original)
}

#[test]
fn restoration_errors_attempt_both_handles_and_drop_retries_pending_cleanup() {
    if !crate::test_process::isolated(
        "unix::tests::restoration_errors_attempt_both_handles_and_drop_retries_pending_cleanup", false,
    ) { return; }
    use crate::RawPasswordInput;
    use std::os::fd::AsRawFd;

    for fail_input in [true, false] {
        let (mut backend, _master, slave, original) = terminal();
        backend.apply_terminal_configuration().unwrap();
        let input_fd = backend.input_fd;
        let output_fd = backend.output_fd;
        // Only descriptor metadata changes. The underlying Files remain owned
        // and open, avoiding double-close bugs and descriptor-reuse races.
        if fail_input { backend.input_fd = Some(-1); }
        else { backend.output_fd = Some(-1); }
        assert_eq!(backend.restore().unwrap_err().raw_os_error(), Some(libc::EBADF));
        assert!(backend.configured, "Failed cleanup must remain pending for Drop");
        // The other descriptor addresses the same PTY and must still restore it.
        let after = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
        assert_eq!(after.c_lflag, original.c_lflag);
        assert_eq!(after.c_cc, original.c_cc);
        assert_eq!(backend.send_signal_sigint().unwrap_err().raw_os_error(), Some(libc::EBADF));

        backend.input_fd = input_fd;
        backend.output_fd = output_fd;
        // Dirty the PTY directly, leaving the failed-cleanup state untouched.
        // Drop must retry restoration rather than treating the error as success.
        let mut changed = original;
        changed.c_lflag &= !(libc::ECHO | libc::ICANON | libc::ISIG);
        super::safe_tcsetattr(slave.as_raw_fd(), &mut changed).unwrap();
        drop(backend);
        let after = super::safe_tcgetattr(slave.as_raw_fd()).unwrap();
        assert_eq!(after.c_lflag, original.c_lflag);
        assert_eq!(after.c_cc, original.c_cc);
    }
}

#[test]
fn partial_setup_failure_restores_input_and_successful_cleanup_is_not_repeated() {
    if !crate::test_process::isolated(
        "unix::tests::partial_setup_failure_restores_input_and_successful_cleanup_is_not_repeated", false,
    ) { return; }
    use crate::RawPasswordInput;
    use std::os::fd::AsRawFd;

    let (mut backend, _master, slave, original) = terminal();
    backend.output_fd = Some(-1);
    assert_eq!(backend.apply_terminal_configuration().unwrap_err().raw_os_error(), Some(libc::EBADF));
    assert_eq!(super::safe_tcgetattr(slave.as_raw_fd()).unwrap().c_lflag & libc::ECHO, 0);
    drop(backend);
    assert_eq!(super::safe_tcgetattr(slave.as_raw_fd()).unwrap().c_lflag, original.c_lflag);

    let (mut backend, _master, slave, original) = terminal();
    backend.apply_terminal_configuration().unwrap();
    backend.restore().unwrap();
    assert!(!backend.configured);
    // Closed-looking metadata must no longer be touched after successful cleanup.
    backend.input_fd = Some(-1);
    backend.output_fd = Some(-1);
    backend.restore().unwrap();
    drop(backend);
    assert_eq!(super::safe_tcgetattr(slave.as_raw_fd()).unwrap().c_lflag, original.c_lflag);
}
