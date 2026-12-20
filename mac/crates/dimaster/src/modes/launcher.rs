//! Списки SSH, сниппетов и Docker поверх общего пикера.

use dimaster_i18n::{t, tr};

use crate::app::view::View;
use crate::modes::Mode;
use crate::modes::launch::Command;
use crate::modes::picker::{Kind, Picker};
use crate::modes::sources;

impl View {
    // в полноэкранной программе список напечатал бы команду не туда
    pub(crate) fn open_list(&mut self, kind: Kind, items: Vec<String>, values: Vec<String>) {
        if self.term.is_alternate() {
            return;
        }
        self.mode = Mode::Picker(Picker {
            kind,
            title: String::new(),
            items,
            values,
            query: String::new(),
            selected: 0,
        });
        self.window.request_redraw();
    }

    // пустой список объясняет, почему он пуст
    fn items_or(items: Vec<String>, empty: &str) -> Vec<String> {
        match items.is_empty() {
            true => vec![tr(empty)],
            false => items,
        }
    }

    pub(crate) fn open_ssh(&mut self) {
        let hosts = sources::ssh_hosts();
        let items = Self::items_or(hosts.clone(), "в ~/.ssh/config нет серверов");
        self.open_list(Kind::Ssh, items, hosts);
    }

    pub(crate) fn open_snippets(&mut self) {
        let snippets = &self.config.snippets;
        let items = snippets
            .iter()
            .map(|s| format!("{}  —  {}", s.name, s.command));
        let items = Self::items_or(
            items.collect(),
            "нет сниппетов: добавьте snippets в local.lua",
        );
        let values = snippets.iter().map(|s| s.command.clone()).collect();
        self.open_list(Kind::Snippets, items, values);
    }

    // команды берутся из локальной папки, а набрались бы они на сервере
    fn remote_program(&self) -> Option<String> {
        let shell = self.session.as_ref()?.pid();
        let remote = &self.config.project.remote_programs;
        let running = crate::assist::sensors::running_programs(shell);
        running.into_iter().find(|name| remote.contains(name))
    }

    pub(crate) fn open_project(&mut self) {
        if let Some(program) = self.remote_program() {
            let note = t!(
                "сеанс на сервере ({program}): команды локальной папки скрыты",
                program = program
            );
            return self.open_list(Kind::Project, vec![note], Vec::new());
        }
        let directory = self.term.cwd().map(std::path::PathBuf::from);
        let directory = directory.or_else(|| self.shell_directory());
        let (found, missing) =
            directory.map_or_else(Default::default, |d| self.project_commands(&d));
        let items = match (found.is_empty(), missing.is_empty()) {
            (true, false) => vec![t!(
                "команды есть, но не установлены: {names}",
                names = missing.join(", ")
            )],
            _ => Self::items_or(found.clone(), "в этой папке команд проекта нет"),
        };
        self.open_list(Kind::Project, items, found);
    }

    // команды проекта; недостающие программы скрыты, если не выключено `hide_missing`
    fn project_commands(&self, directory: &std::path::Path) -> (Vec<String>, Vec<String>) {
        let found = crate::project::commands(directory, &self.config.project);
        match self.config.project.hide_missing {
            true => crate::project::installed(found, directory),
            false => (found, Vec::new()),
        }
    }

    pub(crate) fn open_docker(&mut self) {
        self.term.release();
        let found = sources::containers(self.config.tuning.docker_timeout);
        self.term.acquire();
        let empty = match found {
            Some(_) => "контейнеров нет",
            None => "Docker не отвечает",
        };
        let found = found.unwrap_or_default();
        let items = Self::items_or(found.iter().map(|c| c.line.clone()).collect(), empty);
        let values = found
            .iter()
            .map(|c| format!("{}\t{}", c.name, u8::from(c.up)))
            .collect();
        self.open_list(Kind::Docker, items, values);
    }

    /// Выполняет только у пустого приглашения; иначе команда лишь вставляется.
    pub(crate) fn launch(&mut self, command: Command) {
        let prompt = self.term.input_start().is_some();
        let busy_line = crate::assist::syntax::input_text_at_end(&self.term).is_some();
        let mut text = command.text;
        // перевод строки из сниппета выполнил бы команду сам
        text.retain(|c| !c.is_control());
        if command.run && prompt && !busy_line {
            text.push('\r');
        }
        self.type_bytes(text.into_bytes());
    }
}
