//! Входы в режимы и обработка клавиш внутри них.

use dimaster_config::VimPress;
use dimaster_grid::{Point, search_pattern};
use dimaster_i18n::t;
use winit::keyboard::Key;
use winit::window::Fullscreen;

use crate::app::view::View;
use crate::input::clipboard::Target;
use crate::input::keys;
use crate::integration::desktop;
use crate::modes::{
    Mode, Press, hint, history, minimap, palette, paste, picker, press, search, vi,
};

impl View {
    pub(crate) fn open_search(&mut self) {
        self.mode = Mode::Search(Default::default());
        self.window.request_redraw();
    }

    pub(crate) fn open_vi(&mut self) {
        let cursor = self.term.cursor();
        let line = self.term.visible_line(0) + cursor.row as u64;
        self.mode = Mode::Vi(vi::Vi::new(Point {
            line,
            col: cursor.col,
        }));
        self.window.request_redraw();
    }

    pub(crate) fn open_palette(&mut self) {
        let plugins = self
            .plugins
            .as_ref()
            .map(|p| p.commands())
            .unwrap_or_default();
        let state = palette::Palette {
            entries: crate::modes::palette_menu::build(&self.config, &plugins),
            ..Default::default()
        };
        self.mode = Mode::Palette(state);
        self.window.request_redraw();
    }

    /// `true` — клавиша принадлежит активному режиму.
    pub(crate) fn mode_key(&mut self, key: &Key, text: Option<&str>) -> bool {
        if matches!(self.mode, Mode::Normal) {
            return false;
        }
        if let Some(press) = press(key, text, self.modifiers) {
            self.mode_press(press);
            self.render_status();
            self.window.request_redraw();
        }
        true
    }

    // режим забирается из self на время обработки и возвращается, если не закрыт
    pub(crate) fn mode_press(&mut self, press: Press) {
        let press = self.list_press(press);
        match std::mem::take(&mut self.mode) {
            Mode::Normal => {}
            Mode::Search(state) => self.search_press(state, press),
            Mode::Vi(state) => self.vi_press(state, press),
            Mode::Hint(state) => self.hint_press(state, press),
            Mode::History(state) => self.history_press(state, press),
            Mode::Picker(state) => self.picker_press(state, press),
            Mode::Skins(state) => self.skin_press(state, press),
            Mode::Minimap(state) => self.minimap_press(state, press),
            Mode::Paste(state) => self.paste_press(state, press),
            Mode::CloseConfirm => self.close_press(press),
            Mode::LuaConfirm { id, title } => self.lua_confirm_press(id, title, press),
            Mode::Rebind(name) => self.mode = Mode::Rebind(name),
            Mode::Palette(mut state) => match state.press(press) {
                palette::Outcome::Stay => self.mode = Mode::Palette(state),
                palette::Outcome::Run(action) => self.perform(action),
                palette::Outcome::Close => {}
            },
        }
    }

    // в списках свои клавиши вниз и вверх; в Vi-режиме они не подменяются
    fn list_press(&self, press: Press) -> Press {
        let lists = matches!(
            self.mode,
            Mode::Search(_) | Mode::Palette(_) | Mode::History(_) | Mode::Picker(_)
        );
        let vim = &self.config.vim;
        match press {
            Press::Ctrl(ch) if lists && vim.list_down == (VimPress { ctrl: true, ch }) => {
                Press::Down
            }
            Press::Ctrl(ch) if lists && vim.list_up == (VimPress { ctrl: true, ch }) => Press::Up,
            other => other,
        }
    }

    fn search_press(&mut self, mut state: search::Search, press: Press) {
        let shown = state.press(press, &self.term) == search::Outcome::Show;
        self.last_search = (state.query.clone(), state.regex);
        if shown {
            if let Some(found) = state.matches.get(state.current) {
                self.reveal(found.start.line);
            }
            self.mode = Mode::Search(state);
        }
    }

    fn vi_jump(&mut self, state: &mut vi::Vi, forward: bool) {
        let (query, regex) = &self.last_search;
        if let Some(pattern) = search_pattern(query, *regex) {
            state.jump(&self.term.search(&pattern), forward);
        }
    }

    fn vi_press(&mut self, mut state: vi::Vi, press: Press) {
        match state.press(press, &self.config.vim, self.scroll, &self.term) {
            vi::Outcome::Match(forward) => {
                self.vi_jump(&mut state, forward);
                self.reveal(state.cursor.line);
                self.mode = Mode::Vi(state);
            }
            vi::Outcome::Stay => {
                self.reveal(state.cursor.line);
                self.mode = Mode::Vi(state);
            }
            vi::Outcome::Yank => {
                self.selecting.selection = state.selection();
                self.copy(Target::Clipboard);
                self.selecting.clear();
                self.scroll = 0;
            }
            vi::Outcome::Search => self.open_search(),
            vi::Outcome::Exit => self.scroll = 0,
        }
    }

    pub(crate) fn open_hints(&mut self) {
        let hints = hint::Hints::collect(&self.term, self.scroll, &self.config.tuning.hint_letters);
        if !hints.targets.is_empty() {
            self.mode = Mode::Hint(hints);
            self.window.request_redraw();
        }
    }

    pub(crate) fn open_history(&mut self) {
        let mut entries: Vec<_> = self.term.commands().rev().cloned().collect();
        for cmd in self.history_store.commands.iter().rev() {
            if !entries.iter().any(|e| e.command == *cmd) {
                entries.push(dimaster_grid::Finished {
                    command: cmd.clone(),
                    exit: 0,
                    duration: std::time::Duration::ZERO,
                    output: Vec::new(),
                });
            }
        }
        self.mode = Mode::History(history::History {
            entries,
            query: String::new(),
            selected: 0,
        });
        self.window.request_redraw();
    }

    pub(crate) fn open_picker(&mut self, kind: picker::Kind) {
        let root = self
            .term
            .cwd()
            .map(std::path::PathBuf::from)
            .or_else(|| self.shell_directory())
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let items = match kind {
            picker::Kind::Files => picker::collect_files(&root, &self.config.tuning),
            picker::Kind::Dirs => picker::merge_dirs(&root, &self.history_store.dirs),
            // остальные списки открывает launcher
            _ => return,
        };
        self.mode = Mode::Picker(picker::Picker {
            kind,
            title: String::new(),
            items,
            values: Vec::new(),
            query: String::new(),
            selected: 0,
        });
        self.window.request_redraw();
    }

    fn picker_press(&mut self, mut state: picker::Picker, press: Press) {
        let outcome = state.press(press);
        match outcome {
            picker::Outcome::Stay => self.mode = Mode::Picker(state),
            other => self.picker_outcome(other),
        }
    }

    fn picker_outcome(&mut self, outcome: picker::Outcome) {
        match outcome {
            picker::Outcome::Stay | picker::Outcome::Close => {}
            picker::Outcome::Insert(path) => self.type_bytes(format!("{path} ").into_bytes()),
            picker::Outcome::Complete { word, choice } => {
                self.type_bytes(crate::assist::complete::replace(&word, &choice));
            }
            picker::Outcome::ChangeDir(dir) => self.type_bytes(format!("cd {dir}\r").into_bytes()),
            picker::Outcome::Launch(command) => self.launch(command),
            picker::Outcome::Rebind(name) => self.start_rebind(name),
            picker::Outcome::Edit { path, command } => self.edit_file(&path, command),
            picker::Outcome::Fill(template) => self.open_fill(template),
            picker::Outcome::LuaPick { id, value, label } => {
                self.resolve_lua_callback(id, Some(&value), Some(&label));
            }
            picker::Outcome::LuaPrompt { id, text } => {
                self.resolve_lua_callback(id, Some(&text), None);
            }
        }
    }

    fn open_fill(&mut self, template: String) {
        self.mode = Mode::Picker(picker::Picker {
            kind: picker::Kind::Fill,
            title: String::new(),
            items: Vec::new(),
            values: vec![template],
            query: String::new(),
            selected: 0,
        });
    }

    fn lua_confirm_press(&mut self, id: u64, title: String, press: Press) {
        match press {
            Press::Enter { .. } | Press::Char('y' | 'Y' | 'д' | 'Д') => {
                self.resolve_lua_confirm(id, true);
            }
            Press::Escape | Press::Ctrl('c') | Press::Char('n' | 'N' | 'н' | 'Н') => {
                self.resolve_lua_confirm(id, false);
            }
            _ => self.mode = Mode::LuaConfirm { id, title },
        }
    }

    fn hint_press(&mut self, mut state: hint::Hints, press: Press) {
        match state.press(press) {
            hint::Outcome::Stay => self.mode = Mode::Hint(state),
            hint::Outcome::Open(link) => desktop::open(&link, self.term.cwd()),
            hint::Outcome::Copy(text) => self.put_clipboard(Target::Clipboard, text),
            hint::Outcome::Close => {}
        }
    }

    fn history_press(&mut self, mut state: history::History, press: Press) {
        match state.press(press) {
            history::Outcome::Stay => self.mode = Mode::History(state),
            history::Outcome::Insert(command) => self.type_bytes(command.into_bytes()),
            history::Outcome::CopyOutput(text) => self.put_clipboard(Target::Clipboard, text),
            history::Outcome::Close => {}
        }
    }

    pub(crate) fn open_minimap(&mut self) {
        self.mode = Mode::Minimap(minimap::Minimap {
            origin: self.scroll,
        });
        self.window.request_redraw();
    }

    fn minimap_press(&mut self, state: minimap::Minimap, press: Press) {
        let max = self.term.screen().history_len();
        match state.press(press, self.scroll, max, self.term.screen().rows().len()) {
            minimap::Outcome::Scroll(scroll) => {
                self.scroll = scroll;
                self.mode = Mode::Minimap(state);
            }
            minimap::Outcome::Accept => {}
            minimap::Outcome::Cancel => self.scroll = state.origin,
        }
    }

    fn paste_press(&mut self, state: paste::PasteConfirm, press: Press) {
        let bracketed = self.term.modes().bracketed_paste;
        match state.press(press) {
            paste::Outcome::Stay => self.mode = Mode::Paste(state),
            // подтверждённая команда выполняется, вставленный текст только вставляется
            paste::Outcome::PasteRaw if state.submit => self.type_bytes(b"\r".to_vec()),
            paste::Outcome::PasteRaw => self.type_bytes(keys::paste(&state.text, bracketed)),
            paste::Outcome::PasteSingleLine => {
                self.type_bytes(keys::paste_single_line(&state.text, bracketed))
            }
            paste::Outcome::Cancel => {}
        }
    }

    fn close_press(&mut self, press: Press) {
        match press {
            Press::Enter { .. } | Press::Char('y' | 'Y' | 'д' | 'Д') => self.closing = true,
            Press::Escape | Press::Ctrl('c') | Press::Char('n' | 'N' | 'н' | 'Н') => {}
            _ => self.mode = Mode::CloseConfirm,
        }
    }

    pub(crate) fn request_close(&mut self) -> bool {
        if self.config.confirm_close && !matches!(self.mode, Mode::CloseConfirm) {
            self.mode = Mode::CloseConfirm;
            self.window.request_redraw();
            return false;
        }
        true
    }

    // виджет включается до перечитывания конфига
    pub(crate) fn toggle_widget(&mut self, statusbar: bool) {
        let mut config = self.config.clone();
        match statusbar {
            true => config.widgets.statusbar = !config.widgets.statusbar,
            false => config.widgets.monitor = !config.widgets.monitor,
        }
        self.apply(config);
        // датчики узнают о виджете сразу, а не со следующими данными
        self.update_target();
        self.render_status();
    }

    /// Прокручивает так, чтобы строка стала видимой.
    pub(crate) fn reveal(&mut self, line: u64) {
        let rows = self.term.screen().rows().len() as u64;
        let first = self.term.visible_line(self.scroll);
        // нижнюю строку может закрывать панель поиска
        if line >= first && line + 1 < first + rows {
            return;
        }
        let bottom = self.term.visible_line(0);
        let wanted = line.saturating_sub(rows / 2);
        self.scroll = bottom.saturating_sub(wanted) as usize;
    }

    pub(crate) fn toggle_fullscreen(&self) {
        let full = self.window.fullscreen().is_none();
        self.window
            .set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
    }

    /// Ставит предыдущее или следующее приглашение в верх экрана.
    pub(crate) fn jump_prompt(&mut self, forward: bool) {
        let top = self.term.visible_line(self.scroll);
        match self.term.prompt_line(top, forward) {
            Some(line) => {
                self.scroll = self.term.visible_line(0).saturating_sub(line) as usize;
                self.window.request_redraw();
            }
            None if forward => self.scroll_by(isize::MIN),
            None => log::debug!("{}", t!("выше нет меток приглашения (OSC 133)")),
        }
    }
}
