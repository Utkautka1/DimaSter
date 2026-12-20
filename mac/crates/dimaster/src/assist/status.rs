//! Строка статуса и монитор ресурсов в окне.

use dimaster_i18n::tr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dimaster_config::{Shape, StatusBar};
use unicode_width::UnicodeWidthStr;

use crate::app::view::View;
use crate::assist::sensors::{self, Facts, Target};
use crate::modes::Mode;
use crate::ui::bar;
use crate::ui::overlay::{Drawn, fill};

/// Последние данные и готовая строка.
#[derive(Debug, Default)]
pub(crate) struct Status {
    pub(crate) target: Arc<Mutex<Target>>,
    pub(crate) facts: Facts,
    pub(crate) bar: StatusBar,
    pub(crate) canvas: Vec<Shape>,
}

fn mode_name(mode: &Mode) -> String {
    let name = match mode {
        Mode::Normal => "NORMAL",
        Mode::Search(_) => "ПОИСК",
        Mode::Vi(_) => "VI",
        Mode::Palette(_) => "КОМАНДЫ",
        Mode::Hint(_) => "МЕТКИ",
        Mode::History(_) => "ИСТОРИЯ",
        Mode::Picker(_) => "ВЫБОР",
        Mode::Skins(_) => "СКИНЫ",
        Mode::Minimap(_) => "КАРТА",
        Mode::Paste(_) => "ВСТАВКА",
        Mode::CloseConfirm => "ВЫХОД",
        Mode::LuaConfirm { .. } => "ПОДТВЕРЖДЕНИЕ",
        Mode::Rebind(_) => "КЛАВИШИ",
    };
    tr(name)
}

fn hostname() -> String {
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .unwrap_or_default()
            .trim()
            .to_owned()
    }
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 256];
        // SAFETY: buf действителен на buf.len() байт.
        let rc = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
        if rc != 0 {
            return String::new();
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).trim().to_owned()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        String::new()
    }
}

impl View {
    /// Высота бара в пикселях, 0 — он выключен.
    pub(crate) fn status_height(&self) -> u32 {
        match self.config.widgets.statusbar {
            true => bar::height(&self.status.bar, self.fonts.metrics().cell_height),
            false => 0,
        }
    }

    /// Где начинается сетка терминала по вертикали.
    pub(crate) fn content_top(&self) -> u32 {
        let top_bar = if self.status.bar.style.top {
            self.status_height()
        } else {
            0
        };
        self.title_height() + top_bar
    }

    /// Запускает опрос данных; результаты приходят через `deliver`.
    pub(crate) fn start_sensors(&self, deliver: impl Fn(Facts) -> bool + Send + 'static) {
        let secs = self.config.widgets.interval;
        let secs = if secs.is_finite() {
            secs.clamp(1.0, 60.0)
        } else {
            2.0
        };
        let interval = Duration::from_secs_f32(secs);
        sensors::start(interval, self.status.target.clone(), deliver);
    }

    pub(crate) fn update_target(&self) {
        let widgets = self.config.widgets;
        let wanted = widgets.statusbar || widgets.monitor;
        let target = Target {
            cwd: wanted.then(|| self.shell_directory()).flatten(),
            shell: self
                .session
                .as_ref()
                .filter(|_| wanted)
                .map_or(0, |s| s.pid()),
            docker: widgets.statusbar && widgets.docker,
            git_changes: widgets.git_changes,
        };
        if let Ok(mut shared) = self.status.target.lock() {
            *shared = target;
        }
    }

    pub(crate) fn receive_facts(&mut self, facts: Facts) {
        self.update_target();
        self.status.facts = facts;
        self.render_status();
        let widgets = self.config.widgets;
        if widgets.statusbar || widgets.monitor {
            self.window.request_redraw();
        }
    }

    // данные датчиков вместе с тем, что знает само окно
    pub(crate) fn interface_facts(&self) -> Vec<(String, String)> {
        let mut facts = self.status.facts.clone();
        let host = hostname();
        facts.push(("host".into(), host));
        facts.push(("user".into(), std::env::var("USER").unwrap_or_default()));
        facts.push(("mode".into(), mode_name(&self.mode)));
        if let Some(progress) = self.term.progress() {
            facts.push(("progress".into(), progress.value.to_string()));
        }
        if let Some((table, _)) = self.keymap.tables.last() {
            facts.push(("key_table".into(), table.clone()));
        }
        if !self.keymap.pending.is_empty() {
            facts.push(("sequence".into(), self.keymap.pending.len().to_string()));
        }
        facts
    }

    /// Строит бар и фигуры заново: при новых данных и смене режима.
    pub(crate) fn render_status(&mut self) {
        let facts = self.interface_facts();
        let resized = if self.config.widgets.statusbar {
            let snapshot = self.plugin_snapshot();
            let bar = self
                .plugins
                .as_ref()
                .and_then(|p| p.status(&facts, snapshot));
            self.replace_bar(bar.unwrap_or_default())
        } else {
            false
        };
        if !resized {
            self.render_canvas(&facts);
        }
    }

    // другая высота или сторона меняют размер сетки терминала
    fn replace_bar(&mut self, bar: StatusBar) -> bool {
        let before = (self.status_height(), self.content_top());
        self.status.bar = bar;
        let changed = before != (self.status_height(), self.content_top());
        if changed {
            self.apply_to_terminal();
            let size = self.window.inner_size();
            self.resize(size.width, size.height);
        }
        changed
    }

    // запущенная программа, а без неё — вся система
    fn monitor_text(&self) -> String {
        let style = &self.config.ui.monitor;
        let fact = |name: &str| self.status.facts.iter().find(|f| f.0 == name).map(|f| &f.1);
        let filled = |format: &str, process: &str, cpu: &str, memory: &str| {
            let values = [("process", process), ("cpu", cpu), ("memory", memory)];
            fill(&tr(format), &values)
        };
        if let (Some(process), Some(cpu), Some(memory)) =
            (fact("process"), fact("cpu"), fact("memory"))
        {
            return filled(&style.format, process, cpu, memory);
        }
        match (fact("system_cpu"), fact("system_memory")) {
            (Some(cpu), Some(memory)) => filled(&style.system, "", cpu, memory),
            _ => tr(&style.waiting),
        }
    }

    pub(crate) fn monitor_panel(&self) -> Drawn {
        // история занимает тот же край — подписи наложились бы друг на друга
        if !self.config.widgets.monitor || matches!(self.mode, Mode::History(_)) {
            return Drawn::default();
        }
        let text = self.monitor_text();
        let columns = text.width();
        self.panel(self.monitor_corner(columns), columns, &[(text, false)])
    }

    fn monitor_corner(&self, columns: usize) -> (u32, u32) {
        let (style, minimap) = (&self.config.ui.monitor, self.config.ui.minimap);
        let size = self.window.inner_size();
        let (width, height) = self.panel_size(columns, 1);
        let cell = self.fonts.metrics().cell_width;
        // миникарта у того же края — монитор встаёт рядом с ней
        let beside = self.config.widgets.minimap && minimap.left == style.left;
        let inset = cell
            + if beside {
                minimap.width + dimaster_limits::MONITOR_GAP_PX.u32()
            } else {
                0
            };
        let x = match style.left {
            true => inset,
            false => size.width.saturating_sub(width + inset),
        };
        let y = match style.bottom {
            true => size.height.saturating_sub(
                height + self.content_bottom() + dimaster_limits::MONITOR_MARGIN_PX.u32(),
            ),
            false => self.content_top() + dimaster_limits::MONITOR_MARGIN_PX.u32(),
        };
        (x, y)
    }
}
