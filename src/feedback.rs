use crate::config::PasswordFeedback;
use crate::PasswordBuffer;
use std::io;
use rtoolbox::safe_string::SafeString;
use std::cmp::min;

pub struct FeedbackState<Buffer = SafeString> {
    password: Buffer,
    needs_terminal_configuration: bool,
    displayed_count: usize,
    feedback: PasswordFeedback,
}

impl FeedbackState {
    pub fn new(feedback: PasswordFeedback, needs_terminal_configuration: bool) -> Self {
        Self::with_buffer(feedback, needs_terminal_configuration, SafeString::new())
    }
}

impl<Buffer: PasswordBuffer> FeedbackState<Buffer> {
    pub fn with_buffer(feedback: PasswordFeedback, needs_terminal_configuration: bool, password: Buffer) -> Self {
        FeedbackState {
            password,
            needs_terminal_configuration,
            displayed_count: 0,
            feedback,
        }
    }

    pub fn push_char(&mut self, c: char) -> io::Result<String> {
        self.password.push(c)?;

        if !self.needs_terminal_configuration {
            return Ok(String::new());
        }

        Ok(match self.feedback {
            PasswordFeedback::Hide => String::new(),
            PasswordFeedback::Mask(mask) => {
                self.displayed_count += 1;
                mask.to_string()
            }
            PasswordFeedback::PartialMask(mask, n) => {
                self.displayed_count += 1;
                if self.displayed_count <= n {
                    c.to_string()
                } else {
                    mask.to_string()
                }
            }
        })
    }

    pub fn pop_char(&mut self) -> io::Result<String> {
        let new_len = self.password.with_str(|text| text.char_indices().next_back().map(|(offset, _)| offset))?;
        if let Some(new_len) = new_len {
            self.password.truncate(new_len)?;
            if self.needs_terminal_configuration && self.displayed_count > 0 {
                self.displayed_count -= 1;
                return Ok("\x08 \x08".to_string());
            }
        }
        Ok(String::new())
    }

    pub fn clear(&mut self) -> String {
        self.password.clear();

        if !self.needs_terminal_configuration {
            return String::new();
        }

        let count = self.displayed_count;
        self.displayed_count = 0;
        "\x08 \x08".repeat(count).to_string()
    }

    pub fn clear_til_last_space(&mut self) -> io::Result<String> {
        let (length, new_displayed_count, removed_chars) = self.password.with_str(|text| {
            let trimmed = text.trim_end();
            let trimmed = match trimmed.rfind(' ') {
                Some(position) => &trimmed[..=position],
                None => "",
            };
            (trimmed.len(), trimmed.chars().count(), text.chars().count() - trimmed.chars().count())
        })?;
        self.password.truncate(length)?;
        if !self.needs_terminal_configuration {
            return Ok(String::new());
        }
        let count = self.displayed_count;
        self.displayed_count = new_displayed_count;
        Ok("\x08 \x08".repeat(min(removed_chars, count)))
    }

    pub fn abort(&mut self) -> String {
        self.password.clear();

        if !self.needs_terminal_configuration {
            return String::new();
        }

        self.displayed_count = 0;
        '\n'.to_string()
    }

    pub fn finish(&mut self) -> String {
        if !self.needs_terminal_configuration {
            return String::new();
        }

        '\n'.to_string()
    }

    pub fn is_empty(&self) -> bool {
        self.password.is_empty()
    }

    pub fn into_buffer(self) -> Buffer {
        self.password
    }
}

#[cfg(test)]
#[path = "../tests/feedback.rs"]
mod tests;
