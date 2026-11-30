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
