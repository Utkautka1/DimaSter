//! Палитра команд: все действия терминала с поиском по названию.

use dimaster_config::Action;
use dimaster_i18n::tr;

use super::Press;

const COMMANDS: [(&str, Action); 32] = [
    ("Скины: витрина цветов", Action::Skins),
    ("SSH: подключиться к серверу", Action::SshHosts),
    ("Сниппеты", Action::Snippets),
    ("Команды проекта", Action::ProjectCommands),
    ("Docker: контейнеры", Action::Docker),
    ("Docker: управление", Action::Containers),
    ("Монитор процессов", Action::Processes),
    ("Копировать вывод последней команды", Action::CopyLastOutput),
    ("Миникарта", Action::Minimap),
    ("Монитор ресурсов", Action::ToggleMonitor),
    ("Строка статуса", Action::ToggleStatusBar),
    ("Метки на ссылках", Action::HintMode),
    ("История команд", Action::CommandHistory),
    ("Выбрать файл (fzf)", Action::PickFile),
    ("Перейти в папку (zoxide)", Action::JumpDir),
    ("Добавить sudo", Action::SudoFix),
    ("Режим презентации", Action::Presentation),
    ("Новое окно", Action::NewWindow),
    ("Полный экран", Action::ToggleFullscreen),
    ("Предыдущее приглашение", Action::PromptPrevious),
    ("Следующее приглашение", Action::PromptNext),
    ("Копировать", Action::Copy),
    ("Вставить", Action::Paste),
    ("Поиск по истории", Action::Search),
    ("Vi-режим", Action::ViMode),
    ("Увеличить шрифт", Action::FontIncrease),
    ("Уменьшить шрифт", Action::FontDecrease),
    ("Сбросить шрифт", Action::FontReset),
    ("В начало истории", Action::ScrollTop),
    ("В конец истории", Action::ScrollBottom),
    ("Перечитать конфиг", Action::ReloadConfig),
    ("Вставить выделенное (primary)", Action::PastePrimary),
];

/// Встроенные команды с названиями на языке программы.
pub(crate) fn builtin() -> Vec<(String, Action)> {
    COMMANDS.map(|(name, action)| (tr(name), action)).to_vec()
}

#[derive(Debug, Default)]
pub(crate) struct Palette {
    // команды плагинов: имя и название
    pub(crate) plugins: Vec<(String, String)>,
    // список из `ui.palette.items`; пустой — встроенный
    pub(crate) custom: Vec<(String, Action)>,
    // пункты меню настроек с названиями из Lua
    pub(crate) extra: Vec<(String, Action)>,
    pub(crate) query: String,
    pub(crate) selected: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    Close,
    Run(Action),
}

impl Palette {
    pub(crate) fn items(&self) -> Vec<(String, Action)> {
        let query = self.query.to_lowercase();
        let own = match self.custom.is_empty() {
            true => COMMANDS.map(|(name, action)| (tr(name), action)).to_vec(),
            false => self.custom.clone(),
        };
        let menu = self.extra.iter().cloned();
        let extra = self
            .plugins
            .iter()
            .map(|(name, title)| (title.clone(), Action::Plugin(name.clone())));
        own.into_iter()
            .chain(menu)
            .chain(extra)
            .filter(|c| c.0.to_lowercase().contains(&query))
            .collect()
    }

    pub(crate) fn press(&mut self, press: Press) -> Outcome {
        let count = self.items().len();
        match press {
            Press::Escape => return Outcome::Close,
            Press::Enter { .. } => {
                let chosen = self.items().get(self.selected).map(|c| c.1.clone());
                return chosen.map_or(Outcome::Close, Outcome::Run);
            }
            Press::Up => self.selected = (self.selected + count.max(1) - 1) % count.max(1),
            Press::Down => self.selected = (self.selected + 1) % count.max(1),
            Press::Backspace => {
                self.query.pop();
                self.selected = 0;
            }
            Press::Char(ch) => {
                self.query.push(ch);
                self.selected = 0;
            }
            _ => {}
        }
        Outcome::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_runs() {
        let mut palette = Palette::default();
        for ch in "шрифт".chars() {
            palette.press(Press::Char(ch));
        }
        assert_eq!(palette.items().len(), 3);
        palette.press(Press::Down);
        let outcome = palette.press(Press::Enter { shift: false });
        assert_eq!(outcome, Outcome::Run(Action::FontDecrease));
    }
}
