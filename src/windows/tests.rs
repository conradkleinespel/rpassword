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

mod interrupt;
