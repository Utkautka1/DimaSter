//! Палитра команд: все действия терминала с поиском по названию.

use dimaster_config::Action;
use dimaster_i18n::tr;

use super::Press;
use crate::modes::palette_menu::Entry;

const COMMANDS: [(&str, Action); 35] = [
    ("Скины: витрина цветов", Action::Skins),
    ("SSH: подключиться к серверу", Action::SshHosts),
    ("Сниппеты", Action::Snippets),
    ("Команды проекта", Action::ProjectCommands),
    ("Docker: быстрый вход в контейнер", Action::Docker),
    ("Docker", Action::Containers),
    ("Монитор процессов", Action::Processes),
    ("Сбросить состояние терминала", Action::ResetTerminal),
    ("Разобрать последнюю ошибку", Action::ExplainExit),
    ("Открыть вывод в просмотрщике", Action::ViewOutput),
    ("Копировать вывод последней команды", Action::CopyLastOutput),
    ("Миникарта", Action::Minimap),
    ("Плашка загрузки системы", Action::ToggleMonitor),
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
    let mut items: Vec<(String, Action)> =
        COMMANDS.map(|(name, action)| (tr(name), action)).to_vec();
    items.push((
        tr("Стандартный CPU-рендерер — сбросить Lua-настройки"),
        Action::ResetDefaultCpuRenderer,
    ));
    if dimaster_render::Renderer::has_gpu() {
        items.push((
            tr("Переключиться на GPU-рендерер"),
            Action::SelectGpuRenderer,
        ));
    }
    items
}

#[derive(Debug, Default)]
pub(crate) struct Palette {
    // записи собираются при открытии: `palette_menu::build`
    pub(crate) entries: Vec<Entry>,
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
    /// Записи под набранный запрос.
    pub(crate) fn matches(&self) -> Vec<&Entry> {
        self.entries
            .iter()
            .filter(|e| e.matches(&self.query))
            .collect()
    }

    pub(crate) fn press(&mut self, press: Press) -> Outcome {
        let count = self.matches().len();
        match press {
            Press::Escape => return Outcome::Close,
            Press::Enter { .. } => {
                let chosen = self.matches().get(self.selected).map(|c| c.action.clone());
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
    use dimaster_config::Config;

    use super::*;
    use crate::modes::palette_menu::build;

    #[test]
    fn filters_and_runs() {
        let mut palette = Palette {
            entries: build(&Config::default(), &[]),
            ..Palette::default()
        };
        for ch in "мельче".chars() {
            palette.press(Press::Char(ch));
        }
        let outcome = palette.press(Press::Enter { shift: false });
        assert_eq!(outcome, Outcome::Run(Action::FontDecrease));
    }
}
