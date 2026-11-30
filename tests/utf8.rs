use super::*;

#[test]
fn valid_scalar_boundaries_round_trip_and_preserve_eof() {
    for scalar in [0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xfffd, 0xffff, 0x10000, 0x10ffff] {
        let character = char::from_u32(scalar).unwrap();
        let mut encoded = [0; 4];
        let mut source = character.encode_utf8(&mut encoded).as_bytes();
        assert_eq!(read_char(&mut source).unwrap(), character);
        assert_eq!(read_char(&mut source).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
    }
}

#[test]
fn rejects_invalid_leads_continuations_and_scalar_encodings() {
    let invalid: &[&[u8]] = &[
        &[0x80], &[0xbf], &[0xc0, 0x80], &[0xc1, 0xbf], &[0xff],
        &[0xe0, 0x80, 0x80], &[0xed, 0xa0, 0x80],
        &[0xf0, 0x80, 0x80, 0x80], &[0xf4, 0x90, 0x80, 0x80],
        &[0xf5, 0x80, 0x80, 0x80], &[0xc2, b'X'],
    ];
    for &bytes in invalid {
        let mut source = bytes;
        assert_eq!(read_char(&mut source).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
}

#[test]
fn eof_inside_a_character_is_invalid_data() {
    for text in ["é", "€", "🦀"] {
        for length in 1..text.len() {
            let mut source = &text.as_bytes()[..length];
            assert_eq!(read_char(&mut source).unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }
}

#[test]
fn invalid_continuation_stops_before_the_next_line() {
    for delimiter in [b'\n', b'\r', 3] {
        let bytes = [0xe2, 0x82, delimiter, b'N', b'E', b'X', b'T', b'\n'];
        let mut reader = io::Cursor::new(bytes);
        assert_eq!(read_char(&mut reader).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert_eq!(reader.position(), 3);
    }
}

#[test]
fn byte_sources_retry_interruptions_between_utf8_bytes() {
    let mut source = "🦀".bytes();
    let mut interrupt = true;
    let character = read_char_with(|| {
        interrupt = !interrupt;
        if !interrupt { return Err(io::ErrorKind::Interrupted.into()); }
        source.next().ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
    }).unwrap();
    assert_eq!(character, '🦀');
}

#[test]
fn io_errors_inside_a_character_keep_their_original_kind() {
    let mut first = true;
    let error = read_char_with(|| {
        if first { first = false; return Ok(0xf0); }
        Err(io::ErrorKind::PermissionDenied.into())
    }).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}
