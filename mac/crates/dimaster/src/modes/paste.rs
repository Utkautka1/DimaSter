//! Подтверждение вставки потенциально опасного текста.

use super::Press;

/// Ожидающая подтверждения вставка из буфера обмена.
#[derive(Debug, Clone)]
pub(crate) struct PasteConfirm {
    pub(crate) text: String,
    pub(crate) reason: String,
    /// Опасная команда: вставляет только `y`, `Enter` не подтверждает.
    pub(crate) strict: bool,
    /// Подтверждается не вставка, а `Enter` на набранной команде.
    pub(crate) submit: bool,
}

/// Решение пользователя по опасной вставке.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    PasteRaw,
    PasteSingleLine,
    Cancel,
}

impl PasteConfirm {
    pub(crate) fn press(&self, press: Press) -> Outcome {
        if self.strict {
            return match press {
                Press::Char('y' | 'Y' | 'н' | 'Н') => Outcome::PasteRaw,
                Press::Escape | Press::Ctrl('c') | Press::Char('q' | 'n' | 'N' | 'т' | 'Т') => {
                    Outcome::Cancel
                }
                _ => Outcome::Stay,
            };
        }
        match press {
            Press::Enter { .. } => Outcome::PasteRaw,
            Press::Char(' ') if !self.submit => Outcome::PasteSingleLine,
            Press::Escape | Press::Ctrl('c') | Press::Char('q') => Outcome::Cancel,
            _ => Outcome::Stay,
        }
    }
}
