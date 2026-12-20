//! Вид всего, что рисуется поверх терминала: таблица `ui` из конфига.
//!
//! `None` у цвета означает «вывести из темы»: так вид не ломается при смене
//! темы, пока пользователь не задал цвет явно.

use crate::Action;

/// Подложка всплывающих панелей: палитры, истории, поиска, монитора.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelStyle {
    /// Цвет фона панели; `None` — из темы.
    pub background: Option<u32>,
    /// Цвет текста панели; `None` — из темы.
    pub color: Option<u32>,
    /// Цвет фона выбранной строки; `None` — из темы.
    pub selected_background: Option<u32>,
    /// Цвет текста выбранной строки; `None` — из темы.
    pub selected_color: Option<u32>,
    /// Радиус скругления углов в пикселях.
    pub radius: u32,
    /// Внутренний отступ вокруг текста в пикселях.
    pub padding: u32,
    /// Непрозрачность подложки (0.0..=1.0).
    pub opacity: f32,
}

impl Default for PanelStyle {
    fn default() -> Self {
        Self {
            background: None,
            color: None,
            selected_background: None,
            selected_color: None,
            radius: 0,
            padding: 0,
            opacity: 1.0,
        }
    }
}

/// Горизонтальное положение.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// По левому краю.
    Left,
    /// По центру.
    Center,
    /// По правому краю.
    Right,
}

/// Вертикальное положение.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// У верхнего края.
    Top,
    /// По вертикальному центру.
    Center,
    /// У нижнего края.
    Bottom,
}

/// Тип кнопки управления окном.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowButton {
    /// Свернуть окно.
    Minimize,
    /// Развернуть или восстановить окно.
    Maximize,
    /// Закрыть окно.
    Close,
}

/// Кнопка своей полосы заголовка.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleButton {
    /// Назначение кнопки.
    pub kind: WindowButton,
    /// Ширина кнопки в ячейках; сам текст виден, когда значка нет.
    pub text: String,
    /// SVG-путь (атрибут `d`) в квадрате 24×24.
    pub icon: Option<String>,
    /// Цвет значка или текста; `None` — из темы.
    pub color: Option<u32>,
}

/// Вид значков и подложек под ними.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconStyle {
    /// Сторона значка в пикселях (0 — по высоте строки).
    pub size: u32,
    /// Толщина линии в единицах квадрата 24×24 (0 — заливка).
    pub line: f32,
    /// Скруглённые концы и стыки линий.
    pub round: bool,
    /// Сторона подложки в пикселях (0 — по размеру значка).
    pub backdrop_size: u32,
    /// Радиус скругления углов подложки в пикселях.
    pub backdrop_radius: u32,
    /// Непрозрачность подложки (0.0 — подложки нет).
    pub backdrop_opacity: f32,
    /// Цвет подложки; `None` — из темы.
    pub backdrop_color: Option<u32>,
}

impl Default for IconStyle {
    fn default() -> Self {
        Self {
            size: 0,
            line: 1.8,
            round: true,
            backdrop_size: 0,
            backdrop_radius: 6,
            backdrop_opacity: 0.08,
            backdrop_color: None,
        }
    }
}

/// Своя полоса заголовка.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleStyle {
    /// Вертикальные поля сверх высоты строки в пикселях.
    pub padding: u32,
    /// Шаблон заголовка (`{title}` заменяется на заголовок от программы).
    pub format: String,
    /// Горизонтальное выравнивание заголовка.
    pub align: Align,
    /// Цвет фона полосы заголовка; `None` — из темы.
    pub background: Option<u32>,
    /// Цвет текста заголовка; `None` — из темы.
    pub color: Option<u32>,
    /// Кнопки управления окном.
    pub buttons: Vec<TitleButton>,
    /// Размещать кнопки слева вместо правого края.
    pub buttons_left: bool,
    /// Стиль значков на кнопках заголовка.
    pub icons: IconStyle,
}

fn button(kind: WindowButton, icon: &str) -> TitleButton {
    TitleButton {
        kind,
        text: "   ".to_owned(),
        icon: Some(icon.to_owned()),
        color: None,
    }
}

impl Default for TitleStyle {
    fn default() -> Self {
        Self {
            padding: 8,
            format: "{title}".to_owned(),
            align: Align::Left,
            background: None,
            color: None,
            buttons: vec![
                button(WindowButton::Minimize, "M6 12H18"),
                button(
                    WindowButton::Maximize,
                    "M8 6H16Q18 6 18 8V16Q18 18 16 18H8Q6 18 6 16V8Q6 6 8 6Z",
                ),
                button(WindowButton::Close, "M7 7L17 17M17 7L7 17"),
            ],
            buttons_left: false,
            icons: IconStyle::default(),
        }
    }
}

/// Палитра команд.
#[derive(Debug, Clone, PartialEq)]
pub struct PaletteStyle {
    /// Ширина палитры в ячейках.
    pub width: usize,
    /// Число видимых строк списка.
    pub rows: usize,
    /// Вертикальная привязка панели в окне.
    pub position: Anchor,
    /// Приглашение перед строкой ввода.
    pub prompt: String,
    /// Свой список команд вместо встроенного; пустой — встроенный.
    pub items: Vec<(String, Action)>,
    /// Разделы, названия, пояснения и значки пунктов.
    pub layout: crate::PaletteLayout,
}

impl Default for PaletteStyle {
    fn default() -> Self {
        Self {
            width: 90,
            rows: 11,
            position: Anchor::Top,
            prompt: " > ".to_owned(),
            items: Vec::new(),
            layout: crate::PaletteLayout::default(),
        }
    }
}

/// Панель истории команд.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryStyle {
    /// Доля ширины окна, занимаемая панелью истории.
    pub width: f32,
    /// Число видимых строк в списке истории.
    pub rows: usize,
    /// Размещать панель у левого края вместо правого.
    pub left: bool,
}

impl Default for HistoryStyle {
    fn default() -> Self {
        Self {
            width: 0.6,
            rows: 10,
            left: false,
        }
    }
}

/// Цвета меток на ссылках и подсветок в тексте.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Цвет текста на метках подсказок.
    pub hint_color: u32,
    /// Цвет фона меток подсказок.
    pub hint_background: u32,
    /// Цвет подсветки всех совпадений поиска.
    pub found: u32,
    /// Цвет подсветки текущего совпадения поиска.
    pub current: u32,
    /// Цвет подсветки обнаруженных ссылок.
    pub link: u32,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            hint_color: 0x11131a,
            hint_background: 0xe0af68,
            found: 0x6b5a1e,
            current: 0xb0620f,
            link: 0x2f4a7a,
        }
    }
}

/// Полоса прокрутки и миникарта.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strip {
    /// Ширина полосы в пикселях.
    pub width: u32,
    /// Цвет ползунка полосы прокрутки или текста миникарты.
    pub color: u32,
    /// Цвет отметок начала команд.
    pub command: u32,
    /// Цвет отметок команд с ненулевым кодом выхода.
    pub error: u32,
    /// Цвет отметок совпадений поиска.
    pub found: u32,
    /// Размещать полосу слева вместо правого края.
    pub left: bool,
}

impl Strip {
    fn sized(width: u32) -> Self {
        Self {
            width,
            color: 0x9aa5ce,
            command: 0x7aa2f7,
            error: 0xf7768e,
            found: 0xe0af68,
            left: false,
        }
    }
}

/// Монитор ресурсов в углу.
#[derive(Debug, Clone, PartialEq)]
pub struct MonitorStyle {
    /// Показывать монитор у левого края.
    pub left: bool,
    /// Показывать монитор у нижнего края.
    pub bottom: bool,
    /// Формат строки для процесса: `{process}`, `{cpu}`, `{memory}`.
    pub format: String,
    /// Вся система, пока программа не запущена: `{cpu}`, `{memory}`.
    pub system: String,
    /// Текст до получения первых замеров.
    pub waiting: String,
}

impl Default for MonitorStyle {
    fn default() -> Self {
        Self {
            left: false,
            bottom: false,
            format: " {process}  CPU {cpu}%  {memory} ".to_owned(),
            system: " система  CPU {cpu}%  {memory} ".to_owned(),
            waiting: " ожидание ".to_owned(),
        }
    }
}

/// Тексты режимов и панелей.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texts {
    /// Подсказка в режиме VI.
    pub vi: String,
    /// Подсказка в режиме меток ссылок.
    pub hint: String,
    /// Подсказка в режиме миникарты.
    pub minimap: String,
    /// Формат строки поиска: `{query}`, `{position}`, `{count}`, `{kind}`.
    pub search: String,
    /// Подпись обычного текстового поиска.
    pub search_plain: String,
    /// Подпись поиска по регулярному выражению.
    pub search_regex: String,
    /// Подсказка клавиш в панели истории команд.
    pub history: String,
    /// Подпись кнопки/режима вывода команды в истории.
    pub history_output: String,
    /// Шаблон описания ошибки команды: `{code}`, `{reason}`.
    pub history_failed: String,
}

impl Default for Texts {
    fn default() -> Self {
        Self {
            vi: " VI: hjkl w b 0 $ g G · v V · y копировать · / поиск · q выход ".into(),
            hint: " Метка — открыть, ЗАГЛАВНАЯ — копировать, Esc ".into(),
            minimap: " Карта: j/k прокрутка · g/G края · Enter здесь · Esc назад ".into(),
            search: " Поиск: {query}_  {position}/{count}  [{kind}, Ctrl+R] ".into(),
            search_plain: "текст".into(),
            search_regex: "regex".into(),
            history: " j/k выбор · Enter вставить · y вывод · q".into(),
            history_output: "вывод".into(),
            history_failed: "код {code}: {reason}".into(),
        }
    }
}

/// Плашка «скопировано».
#[derive(Debug, Clone, PartialEq)]
pub struct NoticeStyle {
    /// Показывать уведомление при копировании в буфер обмена.
    pub copy: bool,
    /// Показывать и при выделении мышью, когда текст идёт только в primary.
    pub primary: bool,
    /// Шаблон текста уведомления: `{count}`, `{lines}`, `{preview}`, `{target}`; `\n` — новая строка.
    pub text: String,
    /// Время показа уведомления в миллисекундах.
    pub duration: u32,
    /// Горизонтальное выравнивание плашки.
    pub side: Align,
    /// Вертикальная привязка плашки.
    pub position: Anchor,
    /// Отступы от краёв окна по горизонтали и вертикали в пикселях.
    pub margin: (u32, u32),
    /// Свои цвета и форма; `None` — как у остальных панелей.
    pub look: Option<PanelStyle>,
}

impl Default for NoticeStyle {
    fn default() -> Self {
        Self {
            copy: true,
            primary: false,
            text: " ✓ Скопировано: {count} ".to_owned(),
            duration: 1200,
            side: Align::Right,
            position: Anchor::Bottom,
            margin: (10, 4),
            look: None,
        }
    }
}

/// Вся таблица `ui`.
#[derive(Debug, Clone, PartialEq)]
pub struct Ui {
    /// Включены ли элементы интерфейса поверх терминала (`ui`).
    pub enabled: bool,
    /// Общий стиль всплывающих панелей.
    pub panel: PanelStyle,
    /// Стиль собственной полосы заголовка.
    pub title: TitleStyle,
    /// Настройки палитры команд.
    pub palette: PaletteStyle,
    /// Настройки панели истории команд.
    pub history: HistoryStyle,
    /// Цвета меток и подсветок в тексте.
    pub marks: Marks,
    /// Параметры полосы прокрутки.
    pub scrollbar: Strip,
    /// Параметры миникарты.
    pub minimap: Strip,
    /// Параметры монитора ресурсов.
    pub monitor: MonitorStyle,
    /// Параметры уведомления о копировании.
    pub notice: NoticeStyle,
    /// Где строка поиска и подсказки режимов: `true` — сверху.
    pub prompt_top: bool,
    /// Тексты подсказок режимов и панелей.
    pub texts: Texts,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            enabled: true,
            panel: PanelStyle::default(),
            title: TitleStyle::default(),
            palette: PaletteStyle::default(),
            history: HistoryStyle::default(),
            marks: Marks::default(),
            scrollbar: Strip::sized(5),
            minimap: Strip::sized(90),
            monitor: MonitorStyle::default(),
            notice: NoticeStyle::default(),
            prompt_top: false,
            texts: Texts::default(),
        }
    }
}
