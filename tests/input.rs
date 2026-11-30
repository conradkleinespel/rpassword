use super::*;
use std::io::Cursor;

fn mock_input_crlf() -> Cursor<&'static [u8]> {
    Cursor::new(&b"A mocked response.\r\nAnother mocked response.\r\n"[..])
}

fn mock_input_lf() -> Cursor<&'static [u8]> {
    Cursor::new(&b"A mocked response.\nAnother mocked response.\n"[..])
}

#[test]
#[allow(deprecated)]
fn can_read_from_redirected_input_many_times() {
    let mut reader_crlf = mock_input_crlf();

    let response = read_password_from_bufread(&mut reader_crlf).unwrap();
    assert_eq!(response, "A mocked response.");
    let response = read_password_from_bufread(&mut reader_crlf).unwrap();
    assert_eq!(response, "Another mocked response.");

    let mut reader_lf = mock_input_lf();
    let response = read_password_from_bufread(&mut reader_lf).unwrap();
    assert_eq!(response, "A mocked response.");
    let response = read_password_from_bufread(&mut reader_lf).unwrap();
    assert_eq!(response, "Another mocked response.");
}

#[test]
fn test_read_password_with_config_with_input_file() {
    let mut temp_file = tempfile::NamedTempFile::new().unwrap();
    temp_file.write_all(b"password\n").unwrap();
    let path = temp_file.path().to_str().unwrap().to_string();

    let config = ConfigBuilder::new()
        .input_file_path(path.as_str())
        .output_discard()
        .build();

    let result = read_password_with_config(config);
    assert_eq!("password", result.unwrap());
}

#[test]
fn test_read_password_with_config_with_input_cursor() {
    let config = ConfigBuilder::new()
        .input_data("hello world\x7F\x7F\x7F\n")
        .output_discard()
        .build();

    let result = read_password_with_config(config);
    assert_eq!("hello wo", result.unwrap());
}
