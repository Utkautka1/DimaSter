//! Все настройки со значениями по умолчанию.

use std::path::PathBuf;

use crate::Snippet;
use crate::keys::default_bindings;
use crate::{
    Bell, Binding, CursorLook, Effects, MacosConfig, Programs, Smart, Theme, Ui, Widgets,
    WindowConfig,
};
use crate::{Help, Native, Tuning};

/// Форма текстового курсора.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CursorStyle {
    /// Прямоугольный блок на всю ячейку.
    #[default]
    Block,
    /// Нижнее подчёркивание.
    Underline,
    /// Вертикальная черта.
    Bar,
}

impl CursorStyle {
    /// Разбирает форму курсора из строки конфигурации.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "block" | "beam_block" => Some(Self::Block),
            "underline" => Some(Self::Underline),
            "bar" | "beam" => Some(Self::Bar),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Underline => "underline",
            Self::Bar => "bar",
        }
    }
}

/// Куда попадает выделенное мышью.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum CopyOnSelect {
    /// Копировать только в буфер primary (X11/Wayland).
    #[default]
    Primary,
    /// Копировать в основной буфер обмена.
    Clipboard,
    /// Не копировать выделение автоматически.
    Off,
}

impl CopyOnSelect {
    /// Разбирает режим копирования при выделении из строки.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "primary" => Some(Self::Primary),
            "clipboard" => Some(Self::Clipboard),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Clipboard => "clipboard",
            Self::Off => "off",
        }
    }
}

/// Настройки терминала.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// `auto`, `ru`, `en` или код своего файла `lang/<код>.lua`.
    pub language: String,
    /// `None` — моноширинный шрифт из fontconfig.
    pub font_family: Option<String>,
    /// Семейства для жирного, курсива и жирного курсива.
    pub font_styles: [Option<String>; 3],
    /// Кегль шрифта в пунктах (1 pt = 4/3 пикселя при масштабе 1).
    pub font_size: f32,
    /// Сколько колонок держать в узком окне, уменьшая шрифт; 0 — не менять.
    pub fit_columns: u32,
    /// Мельче этого кегля подбор не опускается.
    pub fit_min_size: f32,
    /// Дополнительные каталоги со шрифтами.
    pub font_dirs: Vec<PathBuf>,
    /// Активная цветовая тема терминала.
    pub theme: Theme,
    /// Горизонтальный и вертикальный отступы от краёв окна в пикселях.
    pub padding: (u32, u32),
    /// Форма курсора.
    pub cursor: CursorStyle,
    /// Дополнительный вид и анимация курсора.
    pub cursor_look: CursorLook,
    /// Рисовать процессором вместо видеокарты; действует после перезапуска.
    pub cpu_render: bool,
    /// Настройки рендерера из Lua (`settings/renderer.lua`, `settings/render_*.lua`).
    pub renderer: crate::RendererConfig,
    /// Максимальное число строк в истории прокрутки.
    pub scrollback: usize,
    /// Команда вместо `$SHELL`.
    pub shell: Vec<String>,
    /// Уезжают ли картинки в историю вместе с текстом.
    pub images_scroll: bool,
    /// Строки без автопереноса (fetch) при сужении окна обрезаются.
    pub clip_unwrapped: bool,
    /// Переставлять ли RTL-текст при отрисовке.
    pub rtl: bool,
    /// Значение `TERM`.
    pub term: String,
    /// Список привязок сочетаний клавиш.
    pub keys: Vec<Binding>,
    /// Настройки окна, фона и шейдеров.
    pub window: WindowConfig,
    /// Настройки интеграции с macOS (безопасно загружаются и на Linux).
    pub macos: MacosConfig,
    /// Флаги визуальных эффектов.
    pub effects: Effects,
    /// Восстанавливать окна, папки и историю после перезапуска.
    pub restore_session: bool,
    /// Сколько строк истории сохранять в сессии.
    pub session_history: usize,
    /// Разрешить `dimaster ctl` управлять окнами.
    pub remote_control: bool,
    /// Включена ли поддержка доступности (accessibility / screen reader).
    pub accessibility_enabled: bool,
    /// Множитель высоты строки (1.0 — как задано шрифтом).
    pub line_height: f32,
    /// Включить отображение лигатур.
    pub ligatures: bool,
    /// OpenType-фичи (например `{"-calt", "ss01"}`).
    pub font_features: Vec<String>,
    /// Минимальный контраст текста и фона (1.0 — выкл., до 21.0).
    pub minimum_contrast: f32,
    /// Куда автоматически копировать выделенный мышью текст.
    pub copy_on_select: CopyOnSelect,
    /// Количество строк прокрутки на один щелчок колеса мыши.
    pub scroll_multiplier: f32,
    /// Разрешить программам писать в буфер обмена (OSC 52).
    pub clipboard_write: bool,
    /// Предупреждать перед вставкой опасного текста.
    pub clipboard_paste_protection: bool,
    /// Скрывать указатель мыши при наборе текста.
    pub mouse_hide_while_typing: bool,
    /// Спрашивать подтверждение перед закрытием окна.
    pub confirm_close: bool,
    /// Настройки умных подсказок и автоопределений.
    pub smart: Smart,
    /// Приветствие и советы при ошибке.
    pub help: Help,
    /// Тайминги и пределы.
    pub tuning: Tuning,
    /// Удобства shell силами терминала.
    pub native: Native,
    /// Раскладка клавиш Vi-режима.
    pub vim: crate::Vim,
    /// Настройки поиска команд проекта.
    pub project: crate::Project,
    /// Настройки встроенных CLI-утилит.
    pub tools: crate::Tools,
    /// Настройки системного монитора.
    pub monitor: crate::Monitor,
    /// Настройки правки конфигов из палитры команд.
    pub editing: crate::Editing,
    /// Правила защиты от опасных вставок и команд.
    pub paste_guard: crate::Guard,
    /// Настройки открытия вывода в `dimaster view`.
    pub view_output: crate::ViewOutput,
    /// Настройки файловых утилит (`list`, `show`, `changes`).
    pub files: crate::Files,
    /// Изменённые защитные пределы: имя и значение.
    pub limits: Vec<(String, u64)>,
    /// Свои команды для списка сниппетов.
    pub snippets: Vec<Snippet>,
    /// Полоса прокрутки с метками команд.
    pub scrollbar: bool,
    /// Видимость и интервал обновления виджетов.
    pub widgets: Widgets,
    /// Разрешения на управляющие последовательности программ.
    pub programs: Programs,
    /// Реакция терминала на звонок (BEL).
    pub bell: Bell,
    /// Вид интерфейса поверх терминала.
    pub ui: Ui,
    /// Переменные окружения для shell этого терминала.
    pub env: Vec<(String, String)>,
}

impl Default for Config {
    // плоское перечисление значений без логики
    #[allow(clippy::too_many_lines)]
    fn default() -> Self {
        Self {
            language: "auto".to_owned(),
            font_family: None,
            font_styles: Default::default(),
            font_size: 11.0,
            fit_columns: 90,
            fit_min_size: 6.0,
            font_dirs: Vec::new(),
            theme: Theme::default(),
            padding: (25, 20),
            cursor: CursorStyle::Bar,
            cursor_look: CursorLook::default(),
            cpu_render: true,
            renderer: crate::RendererConfig::default(),
            scrollback: 10_000,
            shell: Vec::new(),
            images_scroll: true,
            clip_unwrapped: true,
            rtl: true,
            term: "xterm-256color".to_owned(),
            keys: default_bindings(),
            window: WindowConfig::default(),
            macos: MacosConfig::default(),
            effects: Effects::default(),
            restore_session: false,
            session_history: 2000,
            remote_control: true,
            accessibility_enabled: true,
            line_height: 1.0,
            ligatures: true,
            font_features: Vec::new(),
            minimum_contrast: 1.0,
            copy_on_select: CopyOnSelect::Primary,
            scroll_multiplier: 3.0,
            clipboard_write: true,
            clipboard_paste_protection: true,
            mouse_hide_while_typing: false,
            confirm_close: false,
            smart: Smart::default(),
            help: Help::default(),
            tuning: Tuning::default(),
            native: Native::default(),
            vim: Default::default(),
            project: Default::default(),
            tools: Default::default(),
            monitor: Default::default(),
            editing: Default::default(),
            paste_guard: Default::default(),
            view_output: Default::default(),
            files: Default::default(),
            limits: Vec::new(),
            snippets: Vec::new(),
            scrollbar: true,
            widgets: Widgets::default(),
            programs: Programs::default(),
            bell: Bell::default(),
            ui: Ui::default(),
            env: Vec::new(),
        }
    }
}

impl Config {
    /// Новое сочетание заменяет прежние с тем же началом.
    pub fn bind(&mut self, binding: Binding) {
        self.keys.retain(|old| !binding.overrides(old));
        self.keys.push(binding);
    }
}
