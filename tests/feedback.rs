use crate::feedback::FeedbackState;

impl FeedbackState {
    fn into_password(self) -> String {
        self.password.into_inner()
    }
}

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
