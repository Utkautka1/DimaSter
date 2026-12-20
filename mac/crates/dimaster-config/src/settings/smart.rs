//! Настройки «умной оболочки»: подсказки под командами и реакция на долгие.

/// Оформление реакций на ошибки и сброс.
#[derive(Debug, Clone, PartialEq)]
pub struct SmartUi {
    /// Полоса у левого края напротив неудачной команды и её вывода.
    pub error_block: bool,
    /// Ширина полосы ошибки в пикселях.
    pub error_block_width: u32,
    /// Цвет полосы; `None` — красный цвет темы.
    pub error_block_color: Option<u32>,
    /// Разбор кода выхода по `explain_exit`: `{command}`, `{code}`, `{reason}`.
    pub explain_text: String,
    /// Сообщение, когда неудачных команд в истории нет.
    pub explain_empty: String,
    /// Плашка после ручного сброса; пустая — без плашки.
    pub reset_notice: String,
}

impl Default for SmartUi {
    fn default() -> Self {
        Self {
            error_block: true,
            error_block_width: 3,
            error_block_color: None,
            explain_text: "{command}: код {code} — {reason}".to_owned(),
            explain_empty: "Неудачных команд нет".to_owned(),
            reset_notice: "Состояние терминала сброшено".to_owned(),
        }
    }
}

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
    /// Текст подсказки успешной команды; пустая строка отключает подсказку.
    pub ok: String,
    /// Текст подсказки пустого результата поиска.
    pub empty: String,
    /// Показывать ли подсказки об ошибках команд.
    pub errors: bool,
    /// Сбрасывать цвета, мышь и клавиатурный протокол на каждом приглашении.
    pub reset_on_prompt: bool,
    /// Ручной сброс (`reset_terminal`) возвращает и с альтернативного экрана.
    pub reset_leave_alternate: bool,
    /// Полоса ошибок, разбор кода выхода и плашка сброса.
    pub ui: SmartUi,
    /// Список программ, для которых показывается подсказка пустого результата.
    pub search_tools: Vec<String>,
    /// Порог долгой команды в секундах; 0 — не реагировать.
    pub long_command: f32,
    /// Подсвечивать рамку окна во время долгой команды.
    pub glow: bool,
    /// Цвет подсветки рамки при долгой команде (`0xRRGGBB`).
    pub glow_color: u32,
    /// Отправлять системное уведомление по завершении долгой команды.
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
            ui: SmartUi::default(),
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
