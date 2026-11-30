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
