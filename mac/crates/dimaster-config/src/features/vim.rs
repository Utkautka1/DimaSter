//! Таблица `vim`: клавиши Vi-режима и перемещение по меню.

use mlua::Table;

use crate::ConfigError;

/// Клавиша Vi-режима: символ, при `ctrl` — вместе с `Ctrl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VimPress {
    /// Удерживается ли клавиша `Ctrl`.
    pub ctrl: bool,
    /// Нажатый символ.
    pub ch: char,
}

impl VimPress {
    fn parse(text: &str) -> Option<Self> {
        let (ctrl, rest) = match text.strip_prefix("ctrl+") {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let mut chars = rest.chars();
        let ch = chars.next()?;
        chars.next().is_none().then_some(Self { ctrl, ch })
    }

    fn text(self) -> String {
        match self.ctrl {
            true => format!("ctrl+{}", self.ch),
            false => self.ch.to_string(),
        }
    }
}

// вариант, имя в Lua, клавиша по умолчанию и описание
macro_rules! vim_keys {
    ($($variant:ident $name:literal $default:literal $doc:literal,)*) => {
        /// Что умеет Vi-режим.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum VimKey { $(#[doc = $doc] $variant,)* }

        const KEYS: &[(VimKey, &str, &str)] = &[$((VimKey::$variant, $name, $default),)*];
    };
}

vim_keys! {
    Left "left" "h" "Сдвинуть курсор влево.",
    Down "down" "j" "Сдвинуть курсор вниз.",
    Up "up" "k" "Сдвинуть курсор вверх.",
    Right "right" "l" "Сдвинуть курсор вправо.",
    Word "word" "w" "К началу следующего слова.",
    Back "back" "b" "К началу предыдущего слова.",
    WordEnd "word_end" "e" "К концу текущего или следующего слова.",
    BigWord "big_word" "W" "К началу следующего WORD.",
    BigBack "big_back" "B" "К началу предыдущего WORD.",
    BigEnd "big_end" "E" "К концу текущего или следующего WORD.",
    LineStart "line_start" "0" "К началу строки.",
    FirstChar "first_char" "^" "К первому непробельному символу строки.",
    LineEnd "line_end" "$" "К концу строки.",
    Top "top" "g" "К началу буфера.",
    Bottom "bottom" "G" "К концу буфера.",
    ScreenTop "screen_top" "H" "К верхней строке экрана.",
    ScreenMiddle "screen_middle" "M" "К средней строке экрана.",
    ScreenBottom "screen_bottom" "L" "К нижней строке экрана.",
    ParagraphBack "paragraph_back" "{" "К предыдущему пустому абзацу.",
    Paragraph "paragraph" "}" "К следующему пустому абзацу.",
    HalfUp "half_up" "ctrl+u" "На пол-экрана вверх.",
    HalfDown "half_down" "ctrl+d" "На пол-экрана вниз.",
    PageUp "page_up" "ctrl+b" "На экран вверх.",
    PageDown "page_down" "ctrl+f" "На экран вниз.",
    Find "find" "f" "К следующему указанному символу в строке.",
    FindBack "find_back" "F" "К предыдущему указанному символу в строке.",
    Till "till" "t" "До следующего указанного символа в строке.",
    TillBack "till_back" "T" "После предыдущего указанного символа в строке.",
    Repeat "find_again" ";" "Повторить последний поиск символа в строке.",
    RepeatBack "find_again_back" "," "Повторить поиск символа в обратном направлении.",
    Select "select" "v" "Начать посимвольное выделение.",
    SelectLine "select_line" "V" "Начать построчное выделение.",
    SelectBlock "select_block" "ctrl+v" "Начать прямоугольное выделение.",
    Yank "yank" "y" "Скопировать выделение.",
    Search "search" "/" "Начать поиск по тексту.",
    NextMatch "next_match" "n" "Перейти к следующему совпадению.",
    PreviousMatch "previous_match" "N" "Перейти к предыдущему совпадению.",
    Quit "quit" "q" "Выйти из Vi-режима.",
    Insert "insert" "i" "Выйти из Vi-режима и перейти к вводу.",
}

/// Раскладка Vi-режима и клавиши списков.
#[derive(Debug, Clone, PartialEq)]
pub struct Vim {
    keys: Vec<(VimPress, VimKey)>,
    /// Клавиша перехода вниз по меню, палитре, истории и найденному.
    pub list_down: VimPress,
    /// Клавиша перехода вверх по меню, палитре, истории и найденному.
    pub list_up: VimPress,
}

impl Default for Vim {
    fn default() -> Self {
        let keys = KEYS
            .iter()
            .filter_map(|k| Some((VimPress::parse(k.2)?, k.0)));
        Self {
            keys: keys.collect(),
            list_down: VimPress {
                ctrl: true,
                ch: 'j',
            },
            list_up: VimPress {
                ctrl: true,
                ch: 'k',
            },
        }
    }
}

impl Vim {
    /// Возвращает действие Vi-режима для указанного нажатия.
    pub fn action(&self, press: VimPress) -> Option<VimKey> {
        self.keys.iter().find(|k| k.0 == press).map(|k| k.1)
    }

    /// Пары «имя в Lua — клавиша» для генерации настроек.
    pub(crate) fn entries(&self) -> impl Iterator<Item = (&'static str, String)> + '_ {
        KEYS.iter().filter_map(|(action, name, _)| {
            let key = self.keys.iter().find(|k| k.1 == *action)?;
            Some((*name, key.0.text()))
        })
    }

    // переназначенная клавиша отбирается у прежнего действия
    fn bind(&mut self, action: VimKey, press: VimPress) {
        self.keys.retain(|k| k.0 != press && k.1 != action);
        self.keys.push((press, action));
    }
}

fn press(name: &str, text: &str) -> Result<VimPress, ConfigError> {
    VimPress::parse(text).ok_or_else(|| ConfigError::new(name, text))
}

fn bindings(table: &Table, vim: &mut Vim) -> Result<(), ConfigError> {
    let Some(found) = table.get::<Option<Table>>("keys")? else {
        return Ok(());
    };
    for pair in found.pairs::<String, String>() {
        let (name, text) = pair?;
        let known = KEYS.iter().find(|k| k.1 == name);
        let action = known.ok_or_else(|| ConfigError::new("vim.keys", &name))?.0;
        vim.bind(action, press(&name, &text)?);
    }
    Ok(())
}

pub(crate) fn apply(table: &Table, vim: &mut Vim) -> Result<(), ConfigError> {
    for (name, slot) in [
        ("list_down", &mut vim.list_down),
        ("list_up", &mut vim.list_up),
    ] {
        if let Some(text) = table.get::<Option<String>>(name)? {
            *slot = press(name, &text)?;
        }
    }
    bindings(table, vim)
}
