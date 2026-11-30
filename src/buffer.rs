use std::io;
use rtoolbox::safe_string::SafeString;
use zeroize::{Zeroize, Zeroizing};

/// Caller-owned UTF-8 password storage.
///
/// Implementations choose their allocation, growth and cleanup policy. The
/// standard String and Vec implementations use ordinary heap storage; they do
/// not guarantee wiping. A custom implementation can use locked or wiping memory.
/// No String export, cloning, Deref, or mutable slice access is required.
pub trait PasswordBuffer {
    /// Append one character, preserving existing input if allocation fails.
    fn push(&mut self, character: char) -> io::Result<()>;
    /// Inspect valid UTF-8 for one synchronous operation without exporting it.
    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output>;
    /// Remove bytes after a UTF-8 boundary. Lengths beyond the end are a no-op.
    /// Implementations own any wiping of removed bytes.
    fn truncate(&mut self, length: usize) -> io::Result<()>;
    /// Remove all input, applying the implementation's cleanup policy.
    fn clear(&mut self);
    /// Whether the buffer contains no password bytes.
    fn is_empty(&self) -> bool;
}

impl PasswordBuffer for String {
    fn push(&mut self, character: char) -> io::Result<()> {
        self.try_reserve(character.len_utf8())
            .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        String::push(self, character);
        Ok(())
    }

    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        Ok(operation(self.as_str()))
    }

    fn truncate(&mut self, length: usize) -> io::Result<()> {
        if length < self.len() && !self.is_char_boundary(length) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        String::truncate(self, length);
        Ok(())
    }

    fn clear(&mut self) { String::clear(self); }
    fn is_empty(&self) -> bool { String::is_empty(self) }
}

impl PasswordBuffer for Vec<u8> {
    fn push(&mut self, character: char) -> io::Result<()> {
        self.try_reserve(character.len_utf8())
            .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        let mut scratch = Zeroizing::new([0u8; 4]);
        self.extend_from_slice(character.encode_utf8(scratch.as_mut()).as_bytes());
        Ok(())
    }

    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        let text = std::str::from_utf8(self).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
        Ok(operation(text))
    }

    fn truncate(&mut self, length: usize) -> io::Result<()> {
        if length < self.len() && !self.with_str(|text| text.is_char_boundary(length))? {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        Vec::truncate(self, length);
        Ok(())
    }

    fn clear(&mut self) { Vec::clear(self); }
    fn is_empty(&self) -> bool { Vec::is_empty(self) }
}

impl PasswordBuffer for SafeString {
    fn push(&mut self, character: char) -> io::Result<()> {
        PasswordBuffer::push(&mut **self, character)
    }

    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        PasswordBuffer::with_str(&**self, operation)
    }

    fn truncate(&mut self, length: usize) -> io::Result<()> {
        if length >= self.len() {
            return Ok(());
        }
        // SafeString only wipes its live length on drop. Wipe the suffix while
        // it is still accessible, validating its UTF-8 boundary before mutation.
        self.get_mut(length..).ok_or(io::ErrorKind::InvalidInput)?.zeroize();
        String::truncate(self, length);
        Ok(())
    }

    fn clear(&mut self) { *self = SafeString::new(); }
    fn is_empty(&self) -> bool { String::is_empty(self) }
}
