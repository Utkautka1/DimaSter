//! Настройки `dimaster docker` из `docker.lua`.
//!
//! Колонки, цвета, клавиши, функции `format` и `status` устроены так же, как в
//! `view.lua`, поэтому разбираются тем же кодом; здесь только своё.

use mlua::Table;

use crate::{ConfigError, Viewer, config_dir};

/// Своя команда `docker` по клавише; `{id}` и `{name}` подставляются.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerCommand {
    /// Клавиша запуска команды.
    pub key: String,
    /// Вкладки, где работает; пусто — на всех.
    pub tabs: Vec<String>,
    /// Аргументы команды `docker`.
    pub args: Vec<String>,
}

/// Основные настройки панели `dimaster docker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerSettings {
    /// Включить ли инструмент Docker.
    pub enabled: bool,
    /// Период обновления в секундах.
    pub refresh: u64,
    /// Спрашивать перед удалением.
    pub confirm: bool,
    /// Собирать ли статистику CPU/RAM контейнеров.
    pub stats: bool,
    /// Число последних строк лога при открытии.
    pub log_tail: usize,
    /// Максимум строк в буфере живых логов; `None` — системный лимит.
    pub log_buffer_lines: Option<usize>,
    /// Интервал опроса событий экрана в мс; `None` — системный лимит.
    pub poll_ms: Option<u64>,
    /// Шаг прокрутки страницы; `None` — по высоте экрана.
    pub page_step: Option<usize>,
    /// Стартовая вкладка (`containers`, `compose`, `images`, `volumes`, `networks`).
    pub default_tab: String,
    /// Клавиши подтверждения опасных действий (например, `y`, `Y`).
    pub confirm_keys: Vec<String>,
    /// Своя подсказка в нижней строке списка; `None` — стандартная.
    pub footer_hint: Option<String>,
    /// Команда оболочки для входа в контейнер.
    pub shell: Vec<String>,
    /// Серверы; `None` — все из `~/.ssh/config`.
    pub hosts: Option<Vec<String>>,
    /// Пользовательские команды по клавишам.
    pub commands: Vec<DockerCommand>,
    /// Таймауты запросов и SSH-соединений.
    pub timing: DockerTiming,
}

/// Ожидания и повторы, все в секундах.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockerTiming {
    /// Таймаут запросов чтения (список, логи, инспекция).
    pub query_timeout: u64,
    /// Таймаут изменяющих действий (старт, стоп, удаление).
    pub action_timeout: u64,
    /// Время удержания постоянного SSH-соединения.
    pub ssh_persist: u64,
    /// Таймаут установки SSH-туннеля.
    pub tunnel_timeout: u64,
    /// Пауза перед повтором упавшего SSH-туннеля.
    pub tunnel_retry: u64,
}

impl Default for DockerTiming {
    fn default() -> Self {
        Self {
            query_timeout: 10,
            action_timeout: 120,
            ssh_persist: 60,
            tunnel_timeout: 10,
            tunnel_retry: 60,
        }
    }
}

impl Default for DockerSettings {
    fn default() -> Self {
        let shell = "command -v bash >/dev/null && exec bash || exec sh";
        Self {
            enabled: true,
            refresh: 3,
            confirm: true,
            stats: true,
            log_tail: 500,
            log_buffer_lines: None,
            poll_ms: None,
            page_step: None,
            default_tab: "containers".to_owned(),
            confirm_keys: vec!["y".to_owned()],
            footer_hint: None,
            shell: ["sh", "-c", shell].map(String::from).to_vec(),
            hosts: None,
            commands: Vec::new(),
            timing: DockerTiming::default(),
        }
    }
}

/// Загруженный `docker.lua`.
#[derive(Default)]
pub struct Docker {
    /// Собственные параметры Docker.
    pub settings: DockerSettings,
    /// Общие настройки отображения таблиц.
    pub view: Viewer,
}

fn command(table: &Table) -> mlua::Result<DockerCommand> {
    Ok(DockerCommand {
        key: table.get("key")?,
        tabs: table
            .get::<Option<Vec<String>>>("tabs")?
            .unwrap_or_default(),
        args: table.get("args")?,
    })
}

fn commands(root: &Table) -> mlua::Result<Vec<DockerCommand>> {
    let listed = root.get::<Option<Vec<Table>>>("commands")?;
    listed.unwrap_or_default().iter().map(command).collect()
}

fn timing(root: &Table) -> mlua::Result<DockerTiming> {
    let base = DockerTiming::default();
    let seconds = |key: &str, default: u64| {
        let found = root.get::<Option<u64>>(key)?;
        Ok::<_, mlua::Error>(found.unwrap_or(default).clamp(1, 3600))
    };
    Ok(DockerTiming {
        query_timeout: seconds("query_timeout", base.query_timeout)?,
        action_timeout: seconds("action_timeout", base.action_timeout)?,
        ssh_persist: seconds("ssh_persist", base.ssh_persist)?,
        tunnel_timeout: seconds("tunnel_timeout", base.tunnel_timeout)?,
        tunnel_retry: seconds("tunnel_retry", base.tunnel_retry)?,
    })
}

fn settings(root: &Table) -> mlua::Result<DockerSettings> {
    let base = DockerSettings::default();
    let (log_buffer_lines, poll_ms, page_step) = limits(root)?;
    let (default_tab, confirm_keys, footer_hint) = ui_options(root, &base)?;
    let (enabled, confirm, stats) = flags(root, &base)?;
    Ok(DockerSettings {
        enabled,
        refresh: num(root, "refresh", base.refresh)?.max(1),
        confirm,
        stats,
        log_tail: root
            .get::<Option<usize>>("log_tail")?
            .unwrap_or(base.log_tail),
        log_buffer_lines,
        poll_ms,
        page_step,
        default_tab,
        confirm_keys,
        footer_hint,
        shell: root
            .get::<Option<Vec<String>>>("shell")?
            .unwrap_or(base.shell),
        hosts: root.get("hosts")?,
        commands: commands(root)?,
        timing: timing(root)?,
    })
}

fn flags(root: &Table, base: &DockerSettings) -> mlua::Result<(bool, bool, bool)> {
    let flag = |key: &str, default: bool| {
        Ok::<_, mlua::Error>(root.get::<Option<bool>>(key)?.unwrap_or(default))
    };
    Ok((
        flag("enabled", base.enabled)?,
        flag("confirm", base.confirm)?,
        flag("stats", base.stats)?,
    ))
}

fn num(root: &Table, key: &str, default: u64) -> mlua::Result<u64> {
    Ok(root.get::<Option<u64>>(key)?.unwrap_or(default))
}

fn limits(root: &Table) -> mlua::Result<(Option<usize>, Option<u64>, Option<usize>)> {
    // ограничиваем значения, чтобы 0 не ломал буферы и цикл опроса
    let log_buffer_lines = root
        .get::<Option<usize>>("log_buffer_lines")?
        .map(|n| n.max(1));
    let poll_ms = root
        .get::<Option<u64>>("poll_ms")?
        .map(|ms| ms.clamp(5, 5000));
    let page_step = root.get::<Option<usize>>("page_step")?.map(|n| n.max(1));
    Ok((log_buffer_lines, poll_ms, page_step))
}

fn ui_options(
    root: &Table,
    base: &DockerSettings,
) -> mlua::Result<(String, Vec<String>, Option<String>)> {
    let default_tab = root
        .get::<Option<String>>("default_tab")?
        .unwrap_or_else(|| base.default_tab.clone());
    let confirm_keys = root
        .get::<Option<Vec<String>>>("confirm_keys")?
        .filter(|keys| !keys.is_empty())
        .unwrap_or_else(|| base.confirm_keys.clone());
    let footer_hint = root.get::<Option<String>>("footer_hint")?;
    Ok((default_tab, confirm_keys, footer_hint))
}

impl Docker {
    /// `tools/docker.lua` или `docker.lua` из каталога настроек; без файла — значения по умолчанию.
    pub fn load() -> Result<Self, ConfigError> {
        let path = config_dir()
            .and_then(|d| crate::resolve_config_file(&d, "tools/docker.lua", "docker.lua"));
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let source = std::fs::read_to_string(path)
            .map_err(|e| ConfigError::new("docker.lua", &e.to_string()))?;
        Self::parse(&source)
    }

    /// Разбирает текст `docker.lua`.
    pub fn parse(source: &str) -> Result<Self, ConfigError> {
        let view = Viewer::parse(source)?;
        let settings = match view.root() {
            Some(root) => settings(root)?,
            None => DockerSettings::default(),
        };
        Ok(Self { settings, view })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_keys_and_shared_view_rules() {
        let source = "return { refresh = 0, hosts = { 'web' }, gap = 3, \
            commands = { { key = 'v', args = { 'top', '{id}' } } } }";
        let docker = Docker::parse(source).expect("docker.lua");
        assert_eq!((docker.settings.refresh, docker.view.settings.gap), (1, 3));
        assert_eq!(docker.settings.commands[0].args, ["top", "{id}"]);
        assert!(Docker::parse("return { commands = { {} } }").is_err());
    }

    #[test]
    fn new_ui_and_log_keys_keep_defaults_and_clamp() {
        let defaults = Docker::parse("return {}").expect("defaults").settings;
        assert_eq!(defaults.default_tab, "containers");
        assert_eq!(defaults.confirm_keys, ["y"]);
        assert_eq!(defaults.log_buffer_lines, None);
        assert_eq!(defaults.poll_ms, None);
        assert_eq!(defaults.page_step, None);
        assert_eq!(defaults.footer_hint, None);

        let custom = Docker::parse(
            "return { log_buffer_lines = 0, poll_ms = 1, page_step = 0, \
             default_tab = 'images', confirm_keys = { 'y', 'Y' }, footer_hint = 'q quit' }",
        )
        .expect("custom")
        .settings;
        assert_eq!(custom.log_buffer_lines, Some(1));
        assert_eq!(custom.poll_ms, Some(5));
        assert_eq!(custom.page_step, Some(1));
        assert_eq!(custom.default_tab, "images");
        assert_eq!(custom.confirm_keys, ["y", "Y"]);
        assert_eq!(custom.footer_hint.as_deref(), Some("q quit"));

        let empty_keys = Docker::parse("return { confirm_keys = {} }")
            .expect("empty confirm_keys")
            .settings;
        assert_eq!(empty_keys.confirm_keys, ["y"]);
    }
}
