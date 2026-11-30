use std::io::{self, Read};

pub fn read_char(reader: &mut impl Read) -> io::Result<char> {
    read_char_with(|| {
        let mut byte = [0u8; 1];
        reader.read_exact(&mut byte)?;
        Ok(byte[0])
    })
}

/// Decode one scalar without exporting partial or replacement credentials.
/// EOF before a character remains EOF; EOF within a character is invalid data.
/// Windows file input supplies bytes through the same validation path.
pub(crate) fn read_char_with(mut next: impl FnMut() -> io::Result<u8>) -> io::Result<char> {
    let mut bytes = zeroize::Zeroizing::new([0u8; 4]);
    for length in 1..=bytes.len() {
        bytes[length - 1] = loop {
            match next() {
                Ok(byte) => break byte,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) if length > 1 && error.kind() == io::ErrorKind::UnexpectedEof => {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                Err(error) => return Err(error),
            }
        };
        // Rust validates overlong encodings, surrogate code points and the
        // Unicode limit. An incomplete prefix alone may consume another byte.
        match std::str::from_utf8(&bytes[..length]) {
            Ok(text) => return text.chars().next().ok_or_else(|| io::ErrorKind::InvalidData.into()),
            Err(error) if error.error_len().is_some() => return Err(io::ErrorKind::InvalidData.into()),
            Err(_) => {}
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}

#[cfg(test)]
#[path = "../tests/utf8.rs"]
mod tests;
