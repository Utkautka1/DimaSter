//! Настройки «умной оболочки»: подсказки под командами и реакция на долгие.

/// Таблица `smart` из конфига.
#[derive(Debug, Clone, PartialEq)]
pub struct Smart {
    /// Подключать ли скрипты интеграции к zsh, bash и fish.
    pub integration: bool,
    /// Запускать ли `dimaster fetch` автоматически при старте нового shell.
    pub startup_fetch: bool,
    /// Выводить fetch до чтения `.zshrc`: быстрее, но `clear` в нём его сотрёт.
    pub fetch_early: bool,
    /// Подсветка вводимых команд и проверка их существования средствами терминала.
    pub syntax_highlight: bool,
    /// Цветной `ls` и `LS_COLORS` для всех оболочек.
    pub color_ls: bool,
    /// Включать подсветку синтаксиса nano, если своего nanorc нет.
    pub color_nano: bool,
    /// Призрачные автоподсказки команд из истории (аналог zsh-autosuggestions).
    pub autosuggest: bool,
    /// Автоматическое закрытие скобок и кавычек (аналог zsh-autopair).
    pub autopair: bool,
    /// Своё «команда не найдена» на языке терминала.
    pub not_found: bool,
    // пустая строка отключает подсказку
    pub ok: String,
    pub empty: String,
    pub errors: bool,
    /// Сбрасывать цвета, мышь и клавиатурный протокол на каждом приглашении.
    pub reset_on_prompt: bool,
    /// Ручной сброс (`reset_terminal`) возвращает и с альтернативного экрана.
    pub reset_leave_alternate: bool,
    /// Плашка после ручного сброса; пустая — без плашки.
    pub reset_notice: String,
    pub search_tools: Vec<String>,
    // секунды; 0 — не реагировать на долгие команды
    pub long_command: f32,
    pub glow: bool,
    pub glow_color: u32,
    pub notify: bool,
    /// Двойной Alt вызывает Sudo Fix.
    pub double_alt_sudo: bool,
}

impl Default for Smart {
    fn default() -> Self {
        Self {
            integration: true,
            startup_fetch: true,
            fetch_early: false,
            syntax_highlight: true,
            color_ls: true,
            color_nano: true,
            autosuggest: true,
            autopair: true,
            not_found: true,
            ok: "➜ OK".to_owned(),
            empty: "∅ Ничего не найдено".to_owned(),
            errors: true,
            reset_on_prompt: true,
            reset_leave_alternate: true,
            reset_notice: "Состояние терминала сброшено".to_owned(),
            search_tools: ["grep", "rg", "find", "fd", "ls", "locate"]
                .map(str::to_owned)
                .to_vec(),
            long_command: 10.0,
            glow: true,
            glow_color: 0x7aa2f7,
            notify: true,
            double_alt_sudo: false,
        }
    }
}
