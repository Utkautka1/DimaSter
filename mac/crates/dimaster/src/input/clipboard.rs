//! Системный буфер обмена и primary selection (вставка средней кнопкой).

#[cfg(target_os = "linux")]
use arboard::{GetExtLinux, LinuxClipboardKind, SetExtLinux};
use dimaster_i18n::t;

#[derive(Debug, Clone, Copy)]
pub(crate) enum Target {
    Clipboard,
    Primary,
}

#[cfg(target_os = "linux")]
impl Target {
    fn kind(self) -> LinuxClipboardKind {
        match self {
            Self::Clipboard => LinuxClipboardKind::Clipboard,
            Self::Primary => LinuxClipboardKind::Primary,
        }
    }
}

/// Буфер обмена; без него терминал продолжает работать.
pub(crate) struct Clipboard(Option<arboard::Clipboard>);

impl Clipboard {
    pub(crate) fn new() -> Self {
        let clipboard = arboard::Clipboard::new()
            .inspect_err(|e| log::warn!("{}", t!("Буфер обмена недоступен: {error}", error = e)));
        Self(clipboard.ok())
    }

    /// `true`, если текст действительно попал в буфер.
    pub(crate) fn set(&mut self, target: Target, text: String) -> bool {
        let Some(clipboard) = &mut self.0 else {
            return false;
        };
        #[cfg(target_os = "linux")]
        let result = clipboard.set().clipboard(target.kind()).text(text);
        #[cfg(not(target_os = "linux"))]
        let result = clipboard.set().text(text);
        if let Err(e) = result {
            log::warn!(
                "{}",
                t!(
                    "Не удалось скопировать в {target}: {error}",
                    target = format!("{:?}", target),
                    error = e
                )
            );
            return false;
        }
        true
    }

    pub(crate) fn get(&mut self, target: Target) -> Option<String> {
        let clipboard = self.0.as_mut()?;
        #[cfg(target_os = "linux")]
        let result = clipboard.get().clipboard(target.kind()).text();
        #[cfg(not(target_os = "linux"))]
        let result = clipboard.get().text();
        result
            .inspect_err(|e| {
                log::debug!(
                    "{}",
                    t!(
                        "в {target} нет текста: {error}",
                        target = format!("{:?}", target),
                        error = e
                    )
                )
            })
            .ok()
    }
}
