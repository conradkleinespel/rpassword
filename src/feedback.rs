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

    #[cfg(test)]
    pub fn into_password(self) -> String {
        self.password.into_inner()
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
mod tests {
    mod with_terminal_configuration {
        use crate::config::PasswordFeedback;
        use crate::feedback::FeedbackState;

        #[test]
        fn feedback_state_mask_star() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            assert_eq!(state.push_char('a').unwrap(), "*");
            assert_eq!(state.push_char('b').unwrap(), "*");
            assert_eq!(state.push_char('🚲').unwrap(), "*");
            assert_eq!(state.push_char('🚲').unwrap(), "*");
            assert_eq!(state.pop_char().unwrap(), "\x08 \x08");
            assert_eq!(state.into_password(), "ab🚲");
        }

        #[test]
        fn feedback_state_mask_hash() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('#'), true);
            assert_eq!(state.push_char('x').unwrap(), "#");
            assert_eq!(state.push_char('y').unwrap(), "#");
            assert_eq!(state.push_char('🚲').unwrap(), "#");
            assert_eq!(state.push_char('🚲').unwrap(), "#");
            assert_eq!(state.into_password(), "xy🚲🚲");
        }

        #[test]
        fn feedback_state_hide() {
            let mut state = FeedbackState::new(PasswordFeedback::Hide, true);
            assert!(state.push_char('a').unwrap().is_empty());
            assert!(state.push_char('b').unwrap().is_empty());
            assert!(state.push_char('🚲').unwrap().is_empty());
            assert!(state.pop_char().unwrap().is_empty());
            assert_eq!(state.into_password(), "ab");
        }

        #[test]
        fn feedback_state_partial_mask() {
            let mut state = FeedbackState::new(PasswordFeedback::PartialMask('*', 3), true);
            assert_eq!(state.push_char('a').unwrap(), "a");
            assert_eq!(state.push_char('b').unwrap(), "b");
            assert_eq!(state.push_char('c').unwrap(), "c");
            assert_eq!(state.push_char('🚲').unwrap(), "*");
            assert_eq!(state.push_char('🚲').unwrap(), "*");
            assert_eq!(state.into_password(), "abc🚲🚲");
        }

        #[test]
        fn feedback_state_backspace_empty() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            assert!(state.pop_char().unwrap().is_empty());
        }

        #[test]
        fn feedback_state_clear() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            state.push_char('🚲').unwrap();
            assert_eq!(state.clear(), "\x08 \x08\x08 \x08\x08 \x08\x08 \x08");
            assert!(state.is_empty());
        }

        #[test]
        fn feedback_state_clear_til_last_space() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            state.push_char(' ').unwrap();
            state.push_char('d').unwrap();
            state.push_char('🚲').unwrap();
            state.push_char(' ').unwrap();
            state.push_char(' ').unwrap();
            state.push_char(' ').unwrap();
            assert_eq!(
                state.clear_til_last_space().unwrap(),
                "\x08 \x08\x08 \x08\x08 \x08\x08 \x08\x08 \x08"
            );
            assert_eq!(state.into_password(), "abc ");
        }

        #[test]
        fn feedback_state_abort() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            assert_eq!(state.abort(), "\n");
            assert!(state.is_empty());
        }

        #[test]
        fn feedback_state_finish() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), true);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            assert_eq!(state.finish(), "\n");
            assert_eq!(state.into_password(), "abc");
        }

        #[test]
        fn feedback_state_partial_mask_zero() {
            let mut state = FeedbackState::new(PasswordFeedback::PartialMask('*', 0), true);
            assert_eq!(state.push_char('a').unwrap(), "*");
            assert_eq!(state.push_char('b').unwrap(), "*");
            assert_eq!(state.into_password(), "ab");
        }
    }

    mod without_terminal_configuration {
        use crate::config::PasswordFeedback;
        use crate::feedback::FeedbackState;

        #[test]
        fn feedback_state_mask_star() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            assert_eq!(state.push_char('a').unwrap(), "");
            assert_eq!(state.push_char('b').unwrap(), "");
            assert_eq!(state.push_char('c').unwrap(), "");
            assert_eq!(state.pop_char().unwrap(), "");
            assert_eq!(state.into_password(), "ab");
        }

        #[test]
        fn feedback_state_mask_hash() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('#'), false);
            assert_eq!(state.push_char('x').unwrap(), "");
            assert_eq!(state.push_char('y').unwrap(), "");
            assert_eq!(state.into_password(), "xy");
        }

        #[test]
        fn feedback_state_hide() {
            let mut state = FeedbackState::new(PasswordFeedback::Hide, false);
            assert!(state.push_char('a').unwrap().is_empty());
            assert!(state.push_char('b').unwrap().is_empty());
            assert!(state.pop_char().unwrap().is_empty());
            assert_eq!(state.into_password(), "a");
        }

        #[test]
        fn feedback_state_partial_mask() {
            let mut state = FeedbackState::new(PasswordFeedback::PartialMask('*', 3), false);
            assert_eq!(state.push_char('a').unwrap(), "");
            assert_eq!(state.push_char('b').unwrap(), "");
            assert_eq!(state.push_char('c').unwrap(), "");
            assert_eq!(state.push_char('d').unwrap(), "");
            assert_eq!(state.push_char('e').unwrap(), "");
            assert_eq!(state.into_password(), "abcde");
        }

        #[test]
        fn feedback_state_backspace_empty() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            assert!(state.pop_char().unwrap().is_empty());
        }

        #[test]
        fn feedback_state_clear() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            assert_eq!(state.clear(), "");
            assert!(state.is_empty());
        }

        #[test]
        fn feedback_state_clear_til_last_space() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            state.push_char(' ').unwrap();
            state.push_char('d').unwrap();
            state.push_char('🚲').unwrap();
            state.push_char(' ').unwrap();
            state.push_char(' ').unwrap();
            state.push_char(' ').unwrap();
            assert_eq!(state.clear_til_last_space().unwrap(), "");
            assert_eq!(state.into_password(), "abc ");
        }

        #[test]
        fn feedback_state_abort() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            assert_eq!(state.abort(), "");
            assert!(state.is_empty());
        }

        #[test]
        fn feedback_state_finish() {
            let mut state = FeedbackState::new(PasswordFeedback::Mask('*'), false);
            state.push_char('a').unwrap();
            state.push_char('b').unwrap();
            state.push_char('c').unwrap();
            assert_eq!(state.finish(), "");
            assert_eq!(state.into_password(), "abc");
        }

        #[test]
        fn feedback_state_partial_mask_zero() {
            let mut state = FeedbackState::new(PasswordFeedback::PartialMask('*', 0), false);
            assert_eq!(state.push_char('a').unwrap(), "");
            assert_eq!(state.push_char('b').unwrap(), "");
            assert_eq!(state.into_password(), "ab");
        }
    }
}
