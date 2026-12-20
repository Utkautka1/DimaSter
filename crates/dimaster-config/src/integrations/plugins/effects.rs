//! Действия (`Effect`), правила вывода, патчи ячеек и решения горячих хуков.
//!
//! Разбор таблиц Lua выполняется здесь с жёстким отсечением невалидных полей
//! и ограничением по лимитам из `dimaster-limits`.

use mlua::{Table, Value};

use crate::parse_color;

/// Пункт интерактивного меню `dimaster.pick`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickItem {
    /// Отображаемая подпись пункта.
    pub label: String,
    /// Значение, передаваемое в callback при выборе.
    pub value: String,
}

/// Быстрое декларативное правило подсветки и триггера на вывод PTY.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputRule {
    /// Подстрока или шаблон для поиска в выводе.
    pub pattern: String,
    /// Цвет текста совпадения (`0xRRGGBB`).
    pub fg: Option<u32>,
    /// Цвет фона совпадения (`0xRRGGBB`).
    pub bg: Option<u32>,
    /// Выделить совпадение жирным шрифтом.
    pub bold: bool,
    /// Подчеркнуть совпадение.
    pub underline: bool,
    /// Текст уведомления при срабатывании правила.
    pub notify: Option<String>,
    /// Действие терминала при срабатывании правила.
    pub action: Option<String>,
    /// Имя события плагина при срабатывании правила.
    pub event: Option<String>,
}

/// Кастомное переопределение ячейки или диапазона ячеек при сборке кадра.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellPatch {
    /// Номер строки (0-based).
    pub row: usize,
    /// Начальный столбец (0-based).
    pub col: usize,
    /// Количество ячеек диапазона.
    pub len: usize,
    /// Переопределённый цвет текста (`0xRRGGBB`).
    pub fg: Option<u32>,
    /// Переопределённый цвет фона (`0xRRGGBB`).
    pub bg: Option<u32>,
    /// Заменяющий символ.
    pub ch: Option<char>,
    /// Переопределение жирного начертания.
    pub bold: Option<bool>,
    /// Переопределение курсива.
    pub italic: Option<bool>,
    /// Переопределение подчёркивания.
    pub underline: Option<bool>,
    /// Переопределение тусклого начертания.
    pub dim: Option<bool>,
    /// Переопределение инверсии цветов.
    pub reverse: Option<bool>,
}

/// Событие клавиши, передаваемое в горячий хук `dimaster.on_key`.
#[derive(Debug, Clone, Default)]
pub struct KeyHookEvent {
    /// Имя нажатой клавиши.
    pub key: String,
    /// Введённый текст, если клавиша печатная.
    pub text: Option<String>,
    /// Строковое представление сочетания клавиш.
    pub chord: String,
    /// Зажата ли клавиша `Shift`.
    pub shift: bool,
    /// Зажата ли клавиша `Ctrl`.
    pub ctrl: bool,
    /// Зажата ли клавиша `Alt`.
    pub alt: bool,
    /// Зажата ли клавиша `Super`.
    pub super_key: bool,
    /// Является ли событие автоповтором клавиши.
    pub repeat: bool,
}

/// Решение горячего хука клавиатуры `dimaster.on_key`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum KeyDecision {
    /// Пропустить событие дальше в стандартную обработку.
    #[default]
    Pass,
    /// Поглотить нажатие без дальнейшей передачи.
    Consume,
    /// Отправить указанную строку в PTY вместо нажатия.
    Send(String),
    /// Выполнить указанное действие терминала.
    Action(String),
}

/// Решение горячего хука текстового ввода `dimaster.on_input`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum InputDecision {
    /// Пропустить текст без изменений.
    #[default]
    Pass,
    /// Отменить отправку текста в PTY.
    Cancel,
    /// Заменить вводимый текст указанной строкой.
    Replace(String),
}

/// Параметры асинхронного запуска процесса из Lua (`dimaster.spawn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnRequest {
    /// Идентификатор запроса для сопоставления callback.
    pub id: u64,
    /// Имя или путь исполняемой программы.
    pub program: String,
    /// Аргументы командной строки.
    pub args: Vec<String>,
    /// Рабочий каталог процесса.
    pub cwd: Option<String>,
    /// Дополнительные переменные окружения.
    pub env: Vec<(String, String)>,
    /// Данные для передачи в стандартный ввод.
    pub stdin: Option<String>,
    /// Таймаут выполнения в миллисекундах.
    pub timeout_ms: u64,
    /// Максимальный объём читаемого вывода в байтах.
    pub max_bytes: usize,
}

/// Результат фонового процесса, возвращаемый в Lua-callback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnResult {
    /// `true`, если процесс завершился с кодом 0 без таймаута.
    pub ok: bool,
    /// Код возврата процесса.
    pub code: i32,
    /// Собранный стандартный вывод.
    pub stdout: String,
    /// Собранный вывод ошибок.
    pub stderr: String,
    /// `true`, если процесс был прерван по таймауту.
    pub timed_out: bool,
}

/// Действие, запрошенное плагином.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Отправить строку в PTY.
    Send(String),
    /// Показать системное уведомление.
    Notify {
        /// Заголовок уведомления.
        title: String,
        /// Текст уведомления.
        body: String,
    },
    /// Выполнить встроенное действие терминала.
    Action(String),
    /// Таблица настроек литералом Lua: накладывается поверх файлов.
    Set(String),
    /// Забыть всё, что установили плагины.
    Reset,
    /// Положить текст в буфер обмена.
    Copy(String),
    /// Сдвинуть прокрутку на число строк (+ вниз, - вверх).
    Scroll(i32),
    /// Показать всплывающее сообщение внутри окна.
    Notice(String),
    /// Выбрать тему/скин (`None` — сбросить скин).
    Skin(Option<String>),
    /// Выбрать стиль витрины (`None` — сбросить стиль).
    Style(Option<String>),
    /// Открыть новое окно терминала.
    NewWindow {
        /// Начальный рабочий каталог нового окна.
        directory: Option<String>,
        /// Команда запуска вместо shell по умолчанию.
        command: Option<String>,
    },
    /// Закрыть текущее окно.
    CloseWindow,
    /// Показать интерактивный список выбора; ответ вернётся в callback `id`.
    Pick {
        /// Идентификатор callback.
        id: u64,
        /// Заголовок списка.
        title: String,
        /// Варианты выбора.
        items: Vec<PickItem>,
    },
    /// Запросить строку текста у пользователя; ответ вернётся в callback `id`.
    Prompt {
        /// Идентификатор callback.
        id: u64,
        /// Заголовок запроса.
        title: String,
        /// Начальное значение поля ввода.
        initial: String,
    },
    /// Показать подтверждение `да/нет`; ответ вернётся в callback `id`.
    Confirm {
        /// Идентификатор callback.
        id: u64,
        /// Текст вопроса подтверждения.
        title: String,
    },
    /// Задать быстрые правила обработки вывода PTY.
    OutputRules(Vec<OutputRule>),
    /// Запустить дочерний процесс асинхронно без блокировки окна.
    Spawn(SpawnRequest),
    /// Отменить ранее запущенный фоновый процесс по `id`.
    CancelSpawn(u64),
}

fn opt_str(table: &Table, key: &str) -> Option<String> {
    table
        .get::<Option<String>>(key)
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
}

fn opt_color(table: &Table, key: &str) -> Option<u32> {
    opt_str(table, key).and_then(|s| parse_color(&s))
}

fn opt_bool(table: &Table, key: &str) -> Option<bool> {
    table.get::<Option<bool>>(key).ok().flatten()
}

fn parse_pick_item(val: Value) -> Option<PickItem> {
    match val {
        Value::String(s) => s.to_str().ok().map(|t| PickItem {
            label: t.to_owned(),
            value: t.to_owned(),
        }),
        Value::Table(item) => {
            let label = opt_str(&item, "label").or_else(|| opt_str(&item, "title"))?;
            let value = opt_str(&item, "value").unwrap_or_else(|| label.clone());
            Some(PickItem { label, value })
        }
        _ => None,
    }
}

pub(super) fn parse_pick_items(table: &Table) -> Vec<PickItem> {
    table
        .sequence_values::<Value>()
        .flatten()
        .filter_map(parse_pick_item)
        .take(512)
        .collect()
}

pub(super) fn parse_output_rules(table: &Table) -> Vec<OutputRule> {
    let limit = dimaster_limits::PLUGIN_OUTPUT_RULES.size();
    let mut out = Vec::new();
    for entry in table.sequence_values::<Table>().flatten().take(limit) {
        let Some(pattern) = opt_str(&entry, "pattern") else {
            continue;
        };
        out.push(OutputRule {
            pattern,
            fg: opt_color(&entry, "fg").or_else(|| opt_color(&entry, "color")),
            bg: opt_color(&entry, "bg").or_else(|| opt_color(&entry, "background")),
            bold: opt_bool(&entry, "bold").unwrap_or(false),
            underline: opt_bool(&entry, "underline").unwrap_or(false),
            notify: opt_str(&entry, "notify"),
            action: opt_str(&entry, "action"),
            event: opt_str(&entry, "event"),
        });
    }
    out
}

fn parse_cell_patch(entry: &Table) -> Option<CellPatch> {
    let row = entry.get::<usize>("row").ok()?.saturating_sub(1);
    let col = entry.get::<usize>("col").ok()?.saturating_sub(1);
    let len = entry
        .get::<Option<usize>>("len")
        .ok()
        .flatten()
        .unwrap_or(1);
    let ch = opt_str(entry, "ch").and_then(|s| s.chars().next());
    Some(CellPatch {
        row,
        col,
        len: len.clamp(1, 512),
        fg: opt_color(entry, "fg").or_else(|| opt_color(entry, "color")),
        bg: opt_color(entry, "bg").or_else(|| opt_color(entry, "background")),
        ch,
        bold: opt_bool(entry, "bold"),
        italic: opt_bool(entry, "italic"),
        underline: opt_bool(entry, "underline"),
        dim: opt_bool(entry, "dim"),
        reverse: opt_bool(entry, "reverse"),
    })
}

fn parse_spawn_args(table: &Table) -> Vec<String> {
    if let Ok(Some(args)) = table.get::<Option<Vec<String>>>("args") {
        return args;
    }
    table
        .sequence_values::<Value>()
        .flatten()
        .filter_map(|v| match v {
            Value::String(s) => s.to_str().ok().map(|t| t.to_owned()),
            Value::Integer(i) => Some(i.to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .take(256)
        .collect()
}

fn parse_spawn_env(table: &Table) -> Vec<(String, String)> {
    let Ok(Some(env)) = table.get::<Option<Table>>("env") else {
        return Vec::new();
    };
    env.pairs::<String, String>()
        .flatten()
        .filter(|(k, _)| !k.is_empty() && !k.contains('='))
        .take(128)
        .collect()
}

pub(super) fn parse_spawn_request(id: u64, program: String, opts: Option<&Table>) -> SpawnRequest {
    let def_ms = dimaster_limits::PLUGIN_SPAWN_TIMEOUT_MS.get();
    let def_bytes = dimaster_limits::PLUGIN_SPAWN_BYTES.size();
    let timeout_ms = opts
        .and_then(|t| t.get::<Option<u64>>("timeout_ms").ok().flatten())
        .map_or(def_ms, |v| v.clamp(100, def_ms));
    let max_bytes = opts
        .and_then(|t| t.get::<Option<usize>>("max_bytes").ok().flatten())
        .map_or(def_bytes, |v| v.clamp(1024, def_bytes));
    SpawnRequest {
        id,
        program,
        args: opts.map_or_else(Vec::new, parse_spawn_args),
        cwd: opts.and_then(|t| opt_str(t, "cwd")),
        env: opts.map_or_else(Vec::new, parse_spawn_env),
        stdin: opts.and_then(|t| t.get::<Option<String>>("stdin").ok().flatten()),
        timeout_ms,
        max_bytes,
    }
}

pub(super) fn parse_cell_patches(table: &Table) -> Vec<CellPatch> {
    let limit = dimaster_limits::PLUGIN_CELL_PATCHES.size();
    table
        .sequence_values::<Table>()
        .flatten()
        .filter_map(|t| parse_cell_patch(&t))
        .take(limit)
        .collect()
}
