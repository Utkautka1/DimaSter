//! Плагины, снимок состояния, выполнение эффектов и внешние команды окна.

use dimaster_config::{
    Action, CellSnapshot, CursorInfo, Effect, GridSize, Plugins, RowSnapshot, Snapshot,
    SpawnResult, ThemeSnapshot, config_dir,
};
use dimaster_grid::{Flags, Underline};
use dimaster_i18n::{t, tr, trf};

use crate::app::view::View;
use crate::input::clipboard::Target;
use crate::integration::desktop;
use crate::integration::remote::Request;
use crate::modes::Mode;
use crate::modes::picker::{Kind, Picker};
use crate::storage::restore::open_window;

fn clearable(name: &str) -> Option<&str> {
    (!matches!(name, "default" | "none" | "-")).then_some(name)
}

fn hex_color(color: dimaster_grid::Color, ansi: &[u32; 16]) -> Option<String> {
    match color {
        dimaster_grid::Color::Default => None,
        dimaster_grid::Color::Rgb(r, g, b) => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        dimaster_grid::Color::Indexed(i) => {
            let rgb = ansi.get(usize::from(i)).copied().unwrap_or(0);
            Some(format!("#{rgb:06x}"))
        }
    }
}

impl View {
    pub(crate) fn load_plugins(&mut self) {
        let Some(directory) = config_dir() else {
            return;
        };
        match Plugins::load(&directory) {
            Ok((plugins, errors)) => {
                errors
                    .iter()
                    .for_each(|e| log::warn!("{}", t!("Плагин не загружен: {error}", error = e)));
                self.plugins = Some(plugins);
                self.hooks.last_output_line = self.term.line_range().end;
                self.collect_hooks();
                self.emit("startup", "");
                self.apply_style_bar();
                self.render_status();
            }
            Err(e) => log::warn!("{}", t!("Плагины недоступны: {error}", error = e)),
        }
    }

    fn base_snapshot(&self) -> Snapshot {
        let mut snap = Snapshot {
            title: self.term.title().to_owned(),
            screen: self.term.text(),
            mode: self.mode.name().to_owned(),
            alternate: self.term.is_alternate(),
            focused: self.focused,
            scroll: self.scroll,
            ..Snapshot::default()
        };
        self.fill_view_snapshot(&mut snap);
        snap
    }

    fn fill_view_snapshot(&self, snap: &mut Snapshot) {
        snap.cwd = self
            .shell_directory()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        snap.selection = self
            .selecting
            .selection
            .map(|sel| self.term.selected_text(sel))
            .unwrap_or_default();
        snap.line = crate::assist::syntax::input_text_at_end(&self.term).unwrap_or_default();
        snap.cursor = self.cursor_snapshot();
        snap.size = self.grid_size_snapshot();
        snap.theme = self.theme_snapshot();
        snap.env = self.config.env.clone();
    }

    fn cursor_snapshot(&self) -> CursorInfo {
        let c = self.term.cursor();
        CursorInfo {
            row: c.row,
            col: c.col,
            visible: self.term.modes().cursor_visible,
            shape: format!("{:?}", self.term.modes().cursor_shape).to_lowercase(),
        }
    }

    fn grid_size_snapshot(&self) -> GridSize {
        let screen = self.term.screen();
        let (m, s) = (self.fonts.metrics(), self.window.inner_size());
        GridSize {
            rows: screen.rows().len(),
            cols: screen.rows().first().map_or(0, |r| r.cells.len()),
            width: s.width,
            height: s.height,
            cell_width: m.cell_width,
            cell_height: m.cell_height,
        }
    }

    fn theme_snapshot(&self) -> ThemeSnapshot {
        let t = &self.config.theme;
        ThemeSnapshot {
            name: String::new(),
            foreground: format!("#{:06x}", t.foreground),
            background: format!("#{:06x}", t.background),
            cursor: format!("#{:06x}", t.cursor),
            selection_bg: format!("#{:06x}", t.selection),
            skin: String::new(),
            style: self.look.style.as_ref().map(|s| s.id()).unwrap_or_default(),
        }
    }

    fn visible_rows_snapshot(&self) -> Vec<RowSnapshot> {
        let ansi = &self.config.theme.ansi;
        let first = self.term.visible_line(self.scroll);
        let count = self.term.screen().rows().len() as u64;
        (first..first + count)
            .filter_map(|line| self.term.line(line))
            .map(|row| row_to_snapshot(&row, ansi))
            .collect()
    }

    /// Лёгкий снимок для `statusbar.lua`, `draw.lua`, событий и горячих хуков ввода.
    pub(crate) fn plugin_snapshot(&self) -> Snapshot {
        self.base_snapshot()
    }

    /// Снимок с видимыми строками/ячейками для `on_cells` (без истории и клипборда).
    pub(crate) fn cell_snapshot(&self) -> Snapshot {
        Snapshot {
            rows: self.visible_rows_snapshot(),
            ..self.base_snapshot()
        }
    }

    /// Полный снимок для команд, `bind`, `every` и события `command`.
    pub(crate) fn full_snapshot(&mut self) -> Snapshot {
        let range = self.term.line_range();
        let from = range
            .end
            .saturating_sub(dimaster_limits::PLUGIN_HISTORY_LINES.get())
            .max(range.start);
        let lines: Vec<String> = (from..range.end)
            .filter_map(|line| self.term.line(line).map(|row| row.text()))
            .collect();
        Snapshot {
            history: lines.join("\n").trim_end().to_owned(),
            clipboard: self.clipboard.get(Target::Clipboard).unwrap_or_default(),
            rows: self.visible_rows_snapshot(),
            ..self.base_snapshot()
        }
    }

    pub(crate) fn emit(&mut self, event: &str, value: &str) {
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.emit(event, value, self.plugin_snapshot());
        self.apply_effects(effects);
    }

    pub(crate) fn run_plugin(&mut self, name: &str) {
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.run(name, snap);
        self.apply_effects(effects);
    }

    pub(crate) fn resolve_lua_callback(&mut self, id: u64, arg1: Option<&str>, arg2: Option<&str>) {
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.resolve_callback(id, arg1, arg2, snap);
        self.apply_effects(effects);
    }

    pub(crate) fn resolve_lua_confirm(&mut self, id: u64, ok: bool) {
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.resolve_confirm(id, ok, snap);
        self.apply_effects(effects);
    }

    pub(crate) fn on_spawn_done(&mut self, id: u64, result: SpawnResult) {
        self.spawns.finish(id);
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else { return };
        let effects = plugins.resolve_spawn(id, &result, snap);
        self.apply_effects(effects);
        self.window.request_redraw();
    }

    /// Исполняет токен клика из `statusbar.lua` / `draw.lua`.
    pub(crate) fn run_ui_click(&mut self, token: &str) {
        if let Some(id_str) = token.strip_prefix("__cb:") {
            if let Ok(id) = id_str.parse::<u64>() {
                self.resolve_lua_callback(id, None, None);
            }
        } else if let Some(text) = token.strip_prefix("send:") {
            self.type_bytes(text.as_bytes().to_vec());
        } else if let Some(name) = token.strip_prefix("plugin:") {
            self.run_plugin(name);
        } else if let Some(name) = token.strip_prefix("action:") {
            self.perform_named_action(name);
        } else if Action::parse(token).is_some() {
            self.perform_named_action(token);
        } else {
            self.run_plugin(token);
        }
    }

    pub(crate) fn perform_named_action(&mut self, name: &str) {
        match Action::parse(name) {
            Some(action) => self.perform(action),
            None => log::warn!("{}", t!("Плагин: неизвестное действие {name}", name = name)),
        }
    }

    pub(crate) fn apply_effects(&mut self, effects: Vec<Effect>) {
        if self.plugin_depth >= dimaster_limits::PLUGIN_DEPTH.u8() {
            return log::warn!("{}", t!("Плагины вызывают друг друга по кругу"));
        }
        self.plugin_depth += 1;
        for effect in effects {
            self.apply_single_effect(effect);
        }
        self.plugin_depth -= 1;
    }

    fn show_notice(&mut self, text: String) {
        let dur = std::time::Duration::from_millis(u64::from(self.config.ui.notice.duration));
        self.notice.show(text, dur);
        self.window.request_redraw();
    }

    fn apply_single_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Send(text) => self.type_bytes(text.into_bytes()),
            effect @ (Effect::Set(_) | Effect::Reset) => self.plugin_settings(effect),
            Effect::Notify { title, body } => desktop::notify(&title, &body),
            Effect::Action(name) => self.perform_named_action(&name),
            Effect::Copy(text) => self.put_clipboard(Target::Clipboard, text),
            Effect::Scroll(lines) => self.scroll_by(lines as isize),
            Effect::Notice(text) => self.show_notice(text),
            other => self.apply_ui_effect(other),
        }
    }

    fn apply_ui_effect(&mut self, effect: Effect) {
        match effect {
            Effect::Skin(name) => self.apply_skin(name.as_deref()),
            Effect::Style(name) => self.apply_style(name.as_deref()),
            Effect::NewWindow { directory, command } => open_lua_window(directory, command),
            Effect::CloseWindow => self.closing = true,
            Effect::Pick { id, title, items } => self.open_lua_pick(id, title, items),
            Effect::Prompt { id, title, initial } => self.open_lua_prompt(id, title, initial),
            Effect::Confirm { id, title } => {
                self.mode = Mode::LuaConfirm { id, title };
                self.window.request_redraw();
            }
            Effect::OutputRules(rules) => {
                self.set_output_rules(rules);
                self.window.request_redraw();
            }
            Effect::Spawn(req) => self.spawns.spawn(req),
            Effect::CancelSpawn(id) => self.spawns.cancel(id),
            _ => {}
        }
    }

    fn open_lua_pick(&mut self, id: u64, title: String, items: Vec<dimaster_config::PickItem>) {
        let labels = items.iter().map(|i| i.label.clone()).collect();
        let values = items.into_iter().map(|i| i.value).collect();
        self.mode = Mode::Picker(Picker {
            kind: Kind::LuaPick(id),
            title,
            items: labels,
            values,
            query: String::new(),
            selected: 0,
        });
        self.window.request_redraw();
    }

    fn open_lua_prompt(&mut self, id: u64, title: String, initial: String) {
        self.mode = Mode::Picker(Picker {
            kind: Kind::LuaPrompt(id),
            title,
            items: Vec::new(),
            values: Vec::new(),
            query: initial,
            selected: 0,
        });
        self.window.request_redraw();
    }

    fn query(&self, words: &[&str]) -> Option<String> {
        match words {
            ["get-text"] => Some(self.term.text()),
            ["info"] => Some(self.info()),
            _ => None,
        }
    }

    fn command(&mut self, args: &[String]) -> Result<String, String> {
        let words: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Some(answer) = self.query(&words) {
            return Ok(answer);
        }
        match words.as_slice() {
            ["send-text", text] => self.type_bytes(text.as_bytes().to_vec()),
            ["action", name] => {
                let action = Action::parse(name)
                    .ok_or_else(|| trf("нет действия {name}", &[("name", name)]))?;
                self.perform(action);
            }
            ["set-title", title] => self.window.set_title(title),
            ["reload"] => self.reload(),
            ["new-window"] => open_window(self.shell_directory(), None),
            _ => return self.ctl_extended(&words),
        }
        Ok(String::new())
    }

    fn ctl_extended(&mut self, words: &[&str]) -> Result<String, String> {
        match words {
            ["notify", text] => {
                desktop::notify("DimaSter", text);
                self.show_notice((*text).to_owned());
            }
            ["notify", title, body] => desktop::notify(title, body),
            ["set-skin", name] => self.apply_skin(clearable(name)),
            ["set-style", name] => self.apply_style(clearable(name)),
            ["run-plugin", name] => {
                match self.plugins.as_ref().is_some_and(|p| p.has_command(name)) {
                    true => self.run_plugin(name),
                    false => self.emit(name, ""),
                }
            }
            ["run-plugin", event, value] => self.emit(event, value),
            ["lua", code @ ..] if !code.is_empty() => return self.ctl_eval(&code.join(" ")),
            _ => {
                return Err(trf(
                    "неизвестная команда: {command}",
                    &[("command", &words.join(" "))],
                ));
            }
        }
        Ok(String::new())
    }

    fn ctl_eval(&mut self, code: &str) -> Result<String, String> {
        let snap = self.full_snapshot();
        let Some(plugins) = &self.plugins else {
            return Err(tr("плагины не загружены"));
        };
        let (output, effects) = plugins.eval(code, snap)?;
        self.apply_effects(effects);
        Ok(output.unwrap_or_default())
    }

    fn info(&self) -> String {
        let cwd = self
            .shell_directory()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        let screen = self.term.screen();
        let rows = screen.rows().len();
        let cols = screen.rows().first().map_or(0, |r| r.cells.len());
        format!(
            "pid={}\ntitle={}\ncwd={cwd}\nsize={rows}x{cols}",
            std::process::id(),
            self.term.title()
        )
    }

    pub(crate) fn remote(&mut self, request: Request) {
        let result = self.command(&request.args);
        let _ = request.reply.send(result);
        self.window.request_redraw();
    }
}

fn open_lua_window(directory: Option<String>, command: Option<String>) {
    let dir = directory.map(std::path::PathBuf::from);
    let Some(cmd) = command else {
        return open_window(dir, None);
    };
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let mut proc = std::process::Command::new(program);
    proc.stdin(std::process::Stdio::null())
        .env_remove("DIMASTER_SOCKET");
    if let Some(d) = dir.filter(|d| d.is_dir()) {
        proc.current_dir(d);
    }
    proc.args(["-e", "sh", "-c", &cmd]);
    if let Ok(mut child) = proc.spawn() {
        drop(std::thread::spawn(move || child.wait()));
    }
}

fn row_to_snapshot(row: &dimaster_grid::Row, ansi: &[u32; 16]) -> RowSnapshot {
    let cells = row
        .cells
        .iter()
        .map(|c| CellSnapshot {
            ch: c.ch.to_string(),
            fg: hex_color(c.style.fg, ansi),
            bg: hex_color(c.style.bg, ansi),
            bold: c.style.flags.contains(Flags::BOLD),
            italic: c.style.flags.contains(Flags::ITALIC),
            underline: c.style.underline != Underline::None,
            dim: c.style.flags.contains(Flags::DIM),
            reverse: c.style.flags.contains(Flags::INVERSE),
            wide: c.style.flags.contains(Flags::WIDE),
        })
        .collect();
    RowSnapshot {
        text: row.text(),
        wrapped: row.wrapped,
        cells,
    }
}
