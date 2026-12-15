use std::time::Duration;

use async_trait::async_trait;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

use glossa_app::{ports::PasteBackend, AppError};
use glossa_core::PasteMode;

/// Paste backend that emulates keyboard shortcuts via Windows `SendInput`.
#[derive(Debug, Default, Clone)]
pub struct NativePasteBackend;

impl NativePasteBackend {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn paste_sync(mode: PasteMode) -> Result<(), AppError> {
        // Brief delay so the clipboard commit is visible to the focused app.
        std::thread::sleep(Duration::from_millis(40));

        let mut enigo = Enigo::new(&Settings::default()).map_err(|error| {
            AppError::message(format!("failed to initialize input backend: {error}"))
        })?;

        send_shortcut(&mut enigo, mode)
    }
}

// why: Key::Unicode('v') has no virtual key under non-Latin layouts (e.g. Russian), so enigo
// silently types the character instead of pressing the key and nothing is pasted.
fn send_shortcut(keyboard: &mut impl Keyboard, mode: PasteMode) -> Result<(), AppError> {
    match mode {
        PasteMode::CtrlV => {
            keyboard
                .key(Key::Control, Direction::Press)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::V, Direction::Click)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Control, Direction::Release)
                .map_err(map_enigo_error)?;
        }
        PasteMode::CtrlShiftV => {
            keyboard
                .key(Key::Control, Direction::Press)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Shift, Direction::Press)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::V, Direction::Click)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Shift, Direction::Release)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Control, Direction::Release)
                .map_err(map_enigo_error)?;
        }
        PasteMode::ShiftInsert => {
            keyboard
                .key(Key::Shift, Direction::Press)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Insert, Direction::Click)
                .map_err(map_enigo_error)?;
            keyboard
                .key(Key::Shift, Direction::Release)
                .map_err(map_enigo_error)?;
        }
    }

    Ok(())
}

fn map_enigo_error(error: impl std::fmt::Display) -> AppError {
    AppError::message(format!("failed to synthesize paste shortcut: {error}"))
}

#[async_trait]
impl PasteBackend for NativePasteBackend {
    async fn paste(&self, mode: PasteMode) -> Result<(), AppError> {
        tokio::task::spawn_blocking(move || Self::paste_sync(mode))
            .await
            .map_err(|error| AppError::message(format!("paste task failed: {error}")))?
    }
}

#[cfg(test)]
mod tests {
    use enigo::{Direction, InputResult, Key, Keyboard};
    use glossa_core::PasteMode;

    use super::send_shortcut;

    #[derive(Default)]
    struct RecordingKeyboard {
        keys: Vec<(Key, Direction)>,
    }

    impl Keyboard for RecordingKeyboard {
        fn fast_text(&mut self, _text: &str) -> InputResult<Option<()>> {
            Ok(None)
        }

        fn key(&mut self, key: Key, direction: Direction) -> InputResult<()> {
            self.keys.push((key, direction));
            Ok(())
        }

        fn raw(&mut self, _keycode: u16, _direction: Direction) -> InputResult<()> {
            Ok(())
        }
    }

    fn sent_keys(mode: PasteMode) -> Vec<(Key, Direction)> {
        let mut keyboard = RecordingKeyboard::default();
        send_shortcut(&mut keyboard, mode).expect("shortcut should be sent");
        keyboard.keys
    }

    #[test]
    fn ctrl_v_should_press_the_layout_independent_v_key() {
        assert_eq!(
            sent_keys(PasteMode::CtrlV),
            vec![
                (Key::Control, Direction::Press),
                (Key::V, Direction::Click),
                (Key::Control, Direction::Release),
            ]
        );
    }

    #[test]
    fn ctrl_shift_v_should_press_the_layout_independent_v_key() {
        assert_eq!(
            sent_keys(PasteMode::CtrlShiftV),
            vec![
                (Key::Control, Direction::Press),
                (Key::Shift, Direction::Press),
                (Key::V, Direction::Click),
                (Key::Shift, Direction::Release),
                (Key::Control, Direction::Release),
            ]
        );
    }
}
