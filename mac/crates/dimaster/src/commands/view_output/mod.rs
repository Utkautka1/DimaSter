//! `view_output`: вывод последней команды или выделение открывается в
//! `dimaster view` в новом окне. Выделенный путь к файлу открывается как он есть.

mod detect;
mod store;

use crate::app::view::View;

impl View {
    // текст для просмотра: выделение, иначе вывод последней команды
    fn output_text(&self) -> (String, bool) {
        if let Some(selection) = self.selecting.selection {
            let text = self.term.selected_text(selection);
            if !text.trim().is_empty() {
                return (text, true);
            }
        }
        let last = self.term.commands().next_back();
        (last.map(|c| c.output.join("\n")).unwrap_or_default(), false)
    }

    /// Открывает данные в просмотрщике или сообщает, что открывать нечего.
    pub(crate) fn view_output(&mut self) {
        let settings = self.config.view_output.clone();
        if !settings.enabled {
            return;
        }
        let (text, selected) = self.output_text();
        let cwd = self.term.cwd().map(str::to_owned);
        // выделенный путь к таблице открывается как файл
        let one_line = selected && text.trim().lines().count() == 1;
        if one_line && crate::integration::desktop::view(text.trim(), cwd.as_deref()) {
            return;
        }
        let small = text.len() as u64 <= settings.max_kb.saturating_mul(1024);
        let found = detect::detect(&text, settings.gap, settings.lines).filter(|_| small);
        let saved =
            found.map(|(ext, body)| store::save(&settings.temp_dir, ext, &body, settings.keep));
        match saved {
            Some(Ok(path)) if crate::integration::desktop::view_file(&path) => {}
            Some(Err(e)) => self.notify(e.to_string()),
            _ => self.notify(dimaster_i18n::tr(&settings.none_text)),
        }
    }
}
