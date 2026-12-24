use crate::DEFAULT_INPUT_PATH;
use crate::DEFAULT_OUTPUT_PATH;
use std::io::{Cursor, Read, Write};

/// Controls visual feedback when the user types a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub(crate) enum PasswordFeedback {
    /// Show nothing while typing (current default behavior).
    #[default]
    Hide,
    /// Show the given mask char for every character typed.
    /// e.g. `Mask('*')` shows stars.
    Mask(char),
    /// Show the actual character for the first N chars, then the given
    /// mask char for the rest.
    /// e.g. `PartialMask('*', 3)` shows first 3 chars in plaintext, then stars.
    PartialMask(char, usize),
}

/// Specifies the source for input.
pub(crate) enum InputTarget<'a> {
    FilePath(String),
    Data(Cursor<Vec<u8>>),
    Reader(&'a mut dyn Read),
}

/// Specifies the destination for output.
///
/// This enum defines where input is read from or where output is written to.
/// It supports file paths, in-memory cursors, or no input/output at all.
pub(crate) enum OutputTarget<'a> {
    FilePath(String),
    Writer(&'a mut dyn Write),
    Void,
}

/// Configuration for prompting and reading a password.
///
/// Obtained from `ConfigBuilder::build()`.
pub struct Config<'a> {
    pub(crate) password_feedback: PasswordFeedback,
    pub(crate) input: InputTarget<'a>,
    pub(crate) output: OutputTarget<'a>,
}

/// A builder for creating a [`Config`].
///
/// This struct provides a convenient way to configure the behavior of password reading,
/// such as setting visual feedback, specifying an input path, discarding output, etc.
///
/// # Examples
///
/// ## Customising how the password is hidden
/// ```
/// use rpassword::{ConfigBuilder};
///
/// let config = ConfigBuilder::new()
///     .password_feedback_mask('*')
///     .password_feedback_partial_mask('*', 3)
///     .password_feedback_hide() // this is the default
///     .build();
/// ```
///
/// ## Setting custom input file path
/// ```
/// use rpassword::{ConfigBuilder};
///
/// let config = ConfigBuilder::new()
///     .input_file_path("path/to/file/containing/password")
///     .build();
/// ```
///
/// ## Reading from in-memory data
/// ```
/// use rpassword::{ConfigBuilder};
///
/// let config = ConfigBuilder::new()
///     .input_data("my-password\n")
///     .build();
/// ```
///
/// ## Reading from `impl Read`
/// ```
/// use std::io::Cursor;
/// use rpassword::{ConfigBuilder};
///
/// let mut input = Cursor::new("my-password\n");
/// let config = ConfigBuilder::new()
///     .input_reader(&mut input)
///     .build();
/// ```
///
/// ## Setting custom output file path
/// ```
/// use rpassword::{ConfigBuilder};
///
/// let config = ConfigBuilder::new()
///     .output_file_path("path/to/file/for/prompt/output")
///     .build();
/// ```
///
/// ## Writing to `impl Write`
/// ```
/// use std::io::Cursor;
/// use rpassword::{ConfigBuilder};
///
/// let mut output = Cursor::new(Vec::<u8>::new());
/// let config = ConfigBuilder::new()
///     .output_writer(&mut output)
///     .build();
/// ```
///
/// ## Discarding output
/// ```
/// use rpassword::{ConfigBuilder};
///
/// let config = ConfigBuilder::new()
///     .output_discard()
///     .build();
/// ```
pub struct ConfigBuilder<'a> {
    feedback: PasswordFeedback,
    input: InputTarget<'a>,
    output: OutputTarget<'a>,
}

impl<'a> Default for ConfigBuilder<'a> {
    fn default() -> Self {
        ConfigBuilder {
            feedback: PasswordFeedback::default(),
            input: InputTarget::FilePath(DEFAULT_INPUT_PATH.to_string()),
            output: OutputTarget::FilePath(DEFAULT_OUTPUT_PATH.to_string()),
        }
    }
}

impl<'a> ConfigBuilder<'a> {
    pub fn new() -> ConfigBuilder<'a> {
        ConfigBuilder::default()
    }

    /// Sets the visual feedback to a mask with the given character.
    pub fn password_feedback_mask(self, mask: char) -> ConfigBuilder<'a> {
        ConfigBuilder {
            feedback: PasswordFeedback::Mask(mask),
            ..self
        }
    }

    /// Sets the visual feedback to a mask with the given character.
    pub fn password_feedback_partial_mask(self, mask: char, length: usize) -> ConfigBuilder<'a> {
        ConfigBuilder {
            feedback: PasswordFeedback::PartialMask(mask, length),
            ..self
        }
    }

    /// Sets the visual feedback none, hides the password entirely.
    pub fn password_feedback_hide(self) -> ConfigBuilder<'a> {
        ConfigBuilder {
            feedback: PasswordFeedback::Hide,
            ..self
        }
    }

    /// Reads the password from the file at the given path.
    pub fn input_file_path(self, file_path: impl Into<String>) -> ConfigBuilder<'a> {
        ConfigBuilder {
            input: InputTarget::FilePath(file_path.into()),
            ..self
        }
    }

    /// Reads the passwords from the data.
    pub fn input_data(self, data: impl Into<Vec<u8>>) -> ConfigBuilder<'a> {
        ConfigBuilder {
            input: InputTarget::Data(Cursor::new(data.into())),
            ..self
        }
    }

    /// Reads the passwords from a custom Read implementation.
    pub fn input_reader(self, reader: &'a mut dyn Read) -> ConfigBuilder<'a> {
        ConfigBuilder {
            input: InputTarget::Reader(reader),
            ..self
        }
    }

    /// Sends the output to the file at the given path.
    pub fn output_file_path(self, file_path: impl Into<String>) -> ConfigBuilder<'a> {
        ConfigBuilder {
            output: OutputTarget::FilePath(file_path.into()),
            ..self
        }
    }

    /// Sends output to a custom Write implementation.
    pub fn output_writer(self, writer: &'a mut dyn Write) -> ConfigBuilder<'a> {
        ConfigBuilder {
            output: OutputTarget::Writer(writer),
            ..self
        }
    }

    /// Discards any output.
    pub fn output_discard(self) -> ConfigBuilder<'a> {
        ConfigBuilder {
            output: OutputTarget::Void,
            ..self
        }
    }

    /// Builds the final [`Config`].
    pub fn build(self) -> Config<'a> {
        Config {
            password_feedback: self.feedback,
            input: self.input,
            output: self.output,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ConfigBuilder, InputTarget, OutputTarget, PasswordFeedback};
    use crate::{DEFAULT_INPUT_PATH, DEFAULT_OUTPUT_PATH};
    use std::fs::OpenOptions;
    use std::io::{Cursor, Read, Write};

    #[test]
    fn test_config_builder_new_defaults() {
        let config = ConfigBuilder::new().build();
        assert_eq!(config.password_feedback, PasswordFeedback::Hide);
        match config.input {
            InputTarget::FilePath(path) => {
                assert_eq!(path, DEFAULT_INPUT_PATH.to_string());
            }
            _ => panic!("expected default input file path"),
        }
        match config.output {
            OutputTarget::FilePath(path) => {
                assert_eq!(path, DEFAULT_OUTPUT_PATH.to_string());
            }
            _ => panic!("expected default output file path"),
        }
    }

    #[test]
    fn test_config_builder_default_defaults() {
        let config = ConfigBuilder::default().build();
        assert_eq!(config.password_feedback, PasswordFeedback::Hide);
        match config.input {
            InputTarget::FilePath(path) => {
                assert_eq!(path, DEFAULT_INPUT_PATH.to_string());
            }
            _ => panic!("expected default input file path"),
        }
        match config.output {
            OutputTarget::FilePath(path) => {
                assert_eq!(path, DEFAULT_OUTPUT_PATH.to_string());
            }
            _ => panic!("expected default output file path"),
        }
    }

    #[test]
    fn test_password_feedback_mask() {
        let config = ConfigBuilder::new().password_feedback_mask('*').build();
        assert_eq!(config.password_feedback, PasswordFeedback::Mask('*'));
    }

    #[test]
    fn test_password_feedback_partial_mask() {
        let config = ConfigBuilder::new()
            .password_feedback_partial_mask('#', 3)
            .build();
        assert_eq!(
            config.password_feedback,
            PasswordFeedback::PartialMask('#', 3)
        );
    }

    #[test]
    fn test_input_file_path() {
        let mut temp_file = tempfile::NamedTempFile::new().unwrap();
        temp_file.write_all(b"secret\n").unwrap();
        let path = temp_file.path().to_str().unwrap().to_string();

        let config = ConfigBuilder::new().input_file_path(&path).build();
        match config.input {
            InputTarget::FilePath(captured) => {
                assert_eq!(captured, path);
                assert_eq!(std::fs::read_to_string(&captured).unwrap(), "secret\n");
            }
            _ => panic!("expected input file path target"),
        }
    }

    #[test]
    fn test_input_data() {
        let config = ConfigBuilder::new().input_data("data").build();
        match config.input {
            InputTarget::Data(mut cursor) => {
                let mut contents = Vec::new();
                cursor.read_to_end(&mut contents).unwrap();
                assert_eq!(contents, b"data".to_vec());
            }
            _ => panic!("expected input data target"),
        }
    }

    #[test]
    fn test_input_reader() {
        let mut reader = Cursor::new(b"reader".to_vec());
        let config = ConfigBuilder::new().input_reader(&mut reader).build();
        match config.input {
            InputTarget::Reader(stored) => {
                let mut contents = Vec::new();
                stored.read_to_end(&mut contents).unwrap();
                assert_eq!(contents, b"reader".to_vec());
            }
            _ => panic!("expected input reader target"),
        }
    }

    #[test]
    fn test_output_file_path() {
        let temp_file = tempfile::NamedTempFile::new().unwrap();
        let path = temp_file.path().to_str().unwrap().to_string();

        let config = ConfigBuilder::new().output_file_path(&path).build();
        match config.output {
            OutputTarget::FilePath(captured) => {
                assert_eq!(captured, path);
                let mut file = OpenOptions::new().write(true).open(&captured).unwrap();
                file.write_all(b"prompt").unwrap();
                file.flush().unwrap();
                assert_eq!(std::fs::read_to_string(&captured).unwrap(), "prompt");
            }
            _ => panic!("expected output file path target"),
        }
    }

    #[test]
    fn test_output_writer() {
        let mut writer = Cursor::new(Vec::<u8>::new());
        {
            let config = ConfigBuilder::new().output_writer(&mut writer).build();
            match config.output {
                OutputTarget::Writer(stored) => {
                    stored.write_all(b"written").unwrap();
                }
                _ => panic!("expected output writer target"),
            }
        }
        assert_eq!(writer.into_inner(), b"written".to_vec());
    }

    #[test]
    fn test_output_discard() {
        let config = ConfigBuilder::new().output_discard().build();
        assert!(matches!(config.output, OutputTarget::Void));
    }

    #[test]
    fn test_build_preserves_feedback_input_and_output() {
        let mut reader = Cursor::new(b"input".to_vec());
        let mut writer = Cursor::new(Vec::<u8>::new());
        let config = ConfigBuilder::new()
            .password_feedback_partial_mask('*', 2)
            .input_reader(&mut reader)
            .output_writer(&mut writer)
            .build();

        assert_eq!(
            config.password_feedback,
            PasswordFeedback::PartialMask('*', 2)
        );
        assert!(matches!(config.input, InputTarget::Reader(_)));
        assert!(matches!(config.output, OutputTarget::Writer(_)));
    }

    #[test]
    fn test_password_feedback_last_setter_wins() {
        let config = ConfigBuilder::new()
            .password_feedback_mask('*')
            .password_feedback_partial_mask('#', 2)
            .build();
        assert_eq!(
            config.password_feedback,
            PasswordFeedback::PartialMask('#', 2)
        );

        let config = ConfigBuilder::new()
            .password_feedback_partial_mask('#', 2)
            .password_feedback_hide()
            .build();
        assert_eq!(config.password_feedback, PasswordFeedback::Hide);
    }

    #[test]
    fn test_input_last_setter_wins() {
        let first_file = tempfile::NamedTempFile::new().unwrap();
        let first_path = first_file.path().to_str().unwrap().to_string();
        let mut reader = Cursor::new(b"reader".to_vec());
        let config = ConfigBuilder::new()
            .input_file_path(&first_path)
            .input_reader(&mut reader)
            .build();
        match config.input {
            InputTarget::Reader(stored) => {
                let mut contents = Vec::new();
                stored.read_to_end(&mut contents).unwrap();
                assert_eq!(contents, b"reader".to_vec());
            }
            _ => panic!("expected last input setter to win"),
        }

        let second_file = tempfile::NamedTempFile::new().unwrap();
        let second_path = second_file.path().to_str().unwrap().to_string();
        let config = ConfigBuilder::new()
            .input_data("first")
            .input_file_path(&second_path)
            .build();
        match config.input {
            InputTarget::FilePath(path) => assert_eq!(path, second_path),
            _ => panic!("expected last input setter to win"),
        }
    }

    #[test]
    fn test_output_last_setter_wins() {
        let mut writer = Cursor::new(Vec::<u8>::new());
        {
            let config = ConfigBuilder::new()
                .output_discard()
                .output_writer(&mut writer)
                .build();
            match config.output {
                OutputTarget::Writer(stored) => {
                    stored.write_all(b"last").unwrap();
                }
                _ => panic!("expected last output setter to win"),
            }
        }
        {
            let config = ConfigBuilder::new()
                .output_writer(&mut writer)
                .output_discard()
                .build();
            assert!(matches!(config.output, OutputTarget::Void));
        }
        assert_eq!(writer.into_inner(), b"last".to_vec());
    }
}
