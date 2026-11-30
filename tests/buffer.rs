#![cfg(any(all(unix, not(target_family = "wasm")), windows))]

use rpassword::{ConfigBuilder, PasswordBuffer, prompt_password_into, read_password_with_config};
use rtoolbox::safe_string::SafeString;
use std::io::{self, Cursor, Read};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use zeroize::Zeroize;

#[test]
fn standard_buffers_preserve_unicode_and_editing() -> io::Result<()> {
    let source = "discard\x15sentinel-é🦀秘密!X\x7f old\x17\x7f!\r";
    let text = prompt_password_into("", ConfigBuilder::new().input_data(source).output_discard().build(), String::new())?;
    assert_eq!(text, "sentinel-é🦀秘密!!");
    let bytes = prompt_password_into("", ConfigBuilder::new().input_data(source).output_discard().build(), Vec::new())?;
    assert_eq!(bytes, "sentinel-é🦀秘密!!".as_bytes());
    Ok(())
}

#[test]
fn byte_buffers_accept_input_larger_than_the_initial_allocation() -> io::Result<()> {
    let source = format!("{}\n", "é🦀".repeat(5000));
    let config = ConfigBuilder::new().input_data(source).output_discard().build();
    let bytes = prompt_password_into("", config, Vec::with_capacity(1))?;
    assert_eq!(bytes.len(), 30_000);
    bytes.with_str(|text| assert_eq!(text.chars().count(), 10_000))?;
    Ok(())
}

#[test]
fn populated_buffers_are_rejected_before_opening_input() {
    let config = ConfigBuilder::new().input_file_path("/missing/password-buffer-input").output_discard().build();
    let error = prompt_password_into("", config, String::from("existing input")).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn standard_buffers_reject_invalid_utf8_boundaries() -> io::Result<()> {
    let mut text = String::from("é");
    assert_eq!(PasswordBuffer::truncate(&mut text, 1).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(text, "é");
    PasswordBuffer::truncate(&mut text, 3)?;
    assert_eq!(text, "é");
    let mut bytes = text.as_bytes().to_vec();
    assert_eq!(PasswordBuffer::truncate(&mut bytes, 1).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(bytes, "é".as_bytes());
    assert_eq!(vec![0xff].with_str(|_| ()).unwrap_err().kind(), io::ErrorKind::InvalidData);
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Failure { Push, Inspect, Truncate }

/// Observe ownership and inject storage failures without depending on any
/// particular protected-memory crate. The fixture wipes its own storage.
struct TrackedBuffer {
    storage: Vec<u8>,
    dropped: Arc<AtomicBool>,
    failure: Option<Failure>,
}

impl TrackedBuffer {
    fn new(dropped: Arc<AtomicBool>, failure: Option<Failure>) -> Self {
        Self { storage: Vec::new(), dropped, failure }
    }
}

impl Drop for TrackedBuffer {
    fn drop(&mut self) {
        self.storage.zeroize();
        self.dropped.store(true, Ordering::SeqCst);
    }
}

impl PasswordBuffer for TrackedBuffer {
    fn push(&mut self, character: char) -> io::Result<()> {
        if self.failure == Some(Failure::Push) && !self.storage.is_empty() {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        PasswordBuffer::push(&mut self.storage, character)
    }

    fn with_str<Output>(&self, operation: impl FnOnce(&str) -> Output) -> io::Result<Output> {
        if self.failure == Some(Failure::Inspect) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        self.storage.with_str(operation)
    }

    fn truncate(&mut self, length: usize) -> io::Result<()> {
        if self.failure == Some(Failure::Truncate) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(removed) = self.storage.get_mut(length..) { removed.zeroize(); }
        PasswordBuffer::truncate(&mut self.storage, length)
    }

    fn clear(&mut self) { self.storage.zeroize(); }
    fn is_empty(&self) -> bool { self.storage.is_empty() }
}

#[test]
fn storage_failures_drop_the_owned_custom_buffer() {
    for failure in [Failure::Push, Failure::Inspect, Failure::Truncate] {
        let dropped = Arc::new(AtomicBool::new(false));
        let buffer = TrackedBuffer::new(dropped.clone(), Some(failure));
        let config = ConfigBuilder::new().input_data("xy\x7f\n").output_discard().build();
        let error = prompt_password_into("", config, buffer).err().expect("storage should fail");
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert!(dropped.load(Ordering::SeqCst));
    }
}

struct BrokenReader;
impl Read for BrokenReader {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

#[test]
fn read_failure_drops_partially_populated_custom_storage() {
    let dropped = Arc::new(AtomicBool::new(false));
    let buffer = TrackedBuffer::new(dropped.clone(), None);
    let reader = Cursor::new(b"partial input").chain(BrokenReader);
    let config = ConfigBuilder::new().input_reader(reader).output_discard().build();
    let error = prompt_password_into("", config, buffer).err().expect("reader should fail");
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(dropped.load(Ordering::SeqCst));
}

struct PanickingReader;
impl Read for PanickingReader {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        panic!("intentional reader panic")
    }
}

#[test]
fn unwinding_drops_partially_populated_custom_storage() {
    let dropped = Arc::new(AtomicBool::new(false));
    let buffer = TrackedBuffer::new(dropped.clone(), None);
    let reader = Cursor::new(b"partial input").chain(PanickingReader);
    let config = ConfigBuilder::new().input_reader(reader).output_discard().build();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = prompt_password_into("", config, buffer);
    }));
    assert!(result.is_err());
    assert!(dropped.load(Ordering::SeqCst));
}

#[test]
fn successful_return_preserves_custom_buffer_ownership() -> io::Result<()> {
    let dropped = Arc::new(AtomicBool::new(false));
    let buffer = TrackedBuffer::new(dropped.clone(), None);
    let config = ConfigBuilder::new().input_data("secret\n").output_discard().build();
    let buffer = prompt_password_into("", config, buffer)?;
    assert!(!dropped.load(Ordering::SeqCst));
    buffer.with_str(|text| assert_eq!(text, "secret"))?;
    drop(buffer);
    assert!(dropped.load(Ordering::SeqCst));
    Ok(())
}

// These tests inspect the still-owned allocation, never freed memory. Every
// inspected byte was initialized by the input before an in-place truncation.
fn assert_wiped_tail(value: String, original: &str, expected: &str) {
    assert_eq!(value, expected);
    assert!(value.capacity() >= original.len());
    // SAFETY: The tested path appends `original` before truncating in place.
    // String::truncate preserves its allocation and initialized bytes; the
    // owned String stays alive until after this read, including at length zero.
    let initialized = unsafe { std::slice::from_raw_parts(value.as_ptr(), original.len()) };
    assert!(initialized[value.len()..].iter().all(|&byte| byte == 0),
        "Deleted input must be wiped before its bytes leave the live length");
}

#[test]
fn safe_string_truncation_wipes_the_removed_utf8_suffix() -> io::Result<()> {
    let original = "keep-é🦀秘密";
    for length in [0, 5, 7, 11, original.len()] {
        let mut buffer = SafeString::from_string(original.to_owned());
        PasswordBuffer::truncate(&mut buffer, length)?;
        assert_wiped_tail(buffer.into_inner(), original, &original[..length]);
    }
    Ok(())
}

#[test]
fn safe_string_invalid_boundaries_and_long_lengths_preserve_input() -> io::Result<()> {
    let original = "é🦀";
    let mut buffer = SafeString::from_string(original.to_owned());
    for length in [1, 3, 4, 5] {
        assert_eq!(PasswordBuffer::truncate(&mut buffer, length).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(buffer.as_str(), original);
    }
    for length in [original.len(), original.len() + 1, usize::MAX] {
        PasswordBuffer::truncate(&mut buffer, length)?;
        assert_eq!(buffer.as_str(), original);
    }
    Ok(())
}

#[test]
fn legacy_backspace_wipes_the_removed_unicode_character() -> io::Result<()> {
    let original = "keep 🦀";
    for control in ['\x08', '\x7f'] {
        let config = ConfigBuilder::new().input_data(format!("{original}{control}\n")).output_discard().build();
        assert_wiped_tail(read_password_with_config(config)?, original, "keep ");
    }
    Ok(())
}

#[test]
fn legacy_and_generic_safe_string_ctrl_w_wipe_the_removed_word() -> io::Result<()> {
    for (original, expected) in [("keep deleted", "keep "), ("秘密", "")] {
        let source = format!("{original}\x17\n");
        let config = ConfigBuilder::new().input_data(source.as_bytes()).output_discard().build();
        assert_wiped_tail(read_password_with_config(config)?, original, expected);
        let config = ConfigBuilder::new().input_data(source).output_discard().build();
        let buffer = prompt_password_into("", config, SafeString::new())?;
        assert_wiped_tail(buffer.into_inner(), original, expected);
    }
    Ok(())
}

#[test]
fn malformed_utf8_rejects_and_drops_partially_populated_storage() {
    let invalid: &[&[u8]] = &[
        &[0xff], &[0xc0, 0x80], &[0xed, 0xa0, 0x80],
        &[0xf4, 0x90, 0x80, 0x80], &[0xf0, 0x9f], &[0xc2, b'\n', b'X', b'\n'],
    ];
    for &suffix in invalid {
        let mut source = b"credential-disclosure-sentinel".to_vec();
        source.extend_from_slice(suffix);
        let config = ConfigBuilder::new().input_data(source.as_slice()).output_discard().build();
        assert_eq!(read_password_with_config(config).unwrap_err().kind(), io::ErrorKind::InvalidData);
        let dropped = Arc::new(AtomicBool::new(false));
        let buffer = TrackedBuffer::new(dropped.clone(), None);
        let config = ConfigBuilder::new().input_data(source).output_discard().build();
        let error = prompt_password_into("", config, buffer).err().expect("Invalid UTF-8 must not return input");
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(!error.to_string().contains("credential-disclosure-sentinel"));
        assert!(dropped.load(Ordering::SeqCst));
    }
}

#[test]
fn eof_after_complete_characters_preserves_the_existing_return_contract() -> io::Result<()> {
    for text in ["", "valid-é🦀\u{fffd}"] {
        let config = ConfigBuilder::new().input_data(text).output_discard().build();
        assert_eq!(read_password_with_config(config)?, text);
        let config = ConfigBuilder::new().input_data(text).output_discard().build();
        assert_eq!(prompt_password_into("", config, Vec::new())?, text.as_bytes());
    }
    Ok(())
}
