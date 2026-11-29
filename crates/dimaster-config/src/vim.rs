//! Таблица `vim`: клавиши Vi-режима и перемещение по меню.

use mlua::Table;

use crate::ConfigError;

/// Клавиша Vi-режима: символ, при `ctrl` — вместе с `Ctrl`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VimPress {
    pub ctrl: bool,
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

// вариант, имя в Lua и клавиша по умолчанию
macro_rules! vim_keys {
    ($($variant:ident $name:literal $default:literal,)*) => {
        /// Что умеет Vi-режим.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum VimKey { $($variant,)* }

        const KEYS: &[(VimKey, &str, &str)] = &[$((VimKey::$variant, $name, $default),)*];
    };
}

vim_keys! {
    Left "left" "h",
    Down "down" "j",
    Up "up" "k",
    Right "right" "l",
    Word "word" "w",
    Back "back" "b",
    WordEnd "word_end" "e",
    BigWord "big_word" "W",
    BigBack "big_back" "B",
    BigEnd "big_end" "E",
    LineStart "line_start" "0",
    FirstChar "first_char" "^",
    LineEnd "line_end" "$",
    Top "top" "g",
    Bottom "bottom" "G",
    ScreenTop "screen_top" "H",
    ScreenMiddle "screen_middle" "M",
    ScreenBottom "screen_bottom" "L",
    ParagraphBack "paragraph_back" "{",
    Paragraph "paragraph" "}",
    HalfUp "half_up" "ctrl+u",
    HalfDown "half_down" "ctrl+d",
    PageUp "page_up" "ctrl+b",
    PageDown "page_down" "ctrl+f",
    Find "find" "f",
    FindBack "find_back" "F",
    Till "till" "t",
    TillBack "till_back" "T",
    Repeat "find_again" ";",
    RepeatBack "find_again_back" ",",
    Select "select" "v",
    SelectLine "select_line" "V",
    SelectBlock "select_block" "ctrl+v",
    Yank "yank" "y",
    Search "search" "/",
    NextMatch "next_match" "n",
    PreviousMatch "previous_match" "N",
    Quit "quit" "q",
    Insert "insert" "i",
}

/// Раскладка Vi-режима и клавиши списков.
#[derive(Debug, Clone, PartialEq)]
pub struct Vim {
    keys: Vec<(VimPress, VimKey)>,
    /// Вниз и вверх по меню, палитре, истории и найденному.
    pub list_down: VimPress,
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
