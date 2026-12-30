//! Сборка записей: раскладка из Lua, затем всё, что в разделы не попало.

use dimaster_config::{Action, Config, PaletteItem, PaletteLayout, PaletteSection};
use dimaster_i18n::tr;

use super::{Entry, describe};
use crate::input::binds;
use crate::modes::palette::builtin;
use crate::modes::settings_menu::palette_items;

type Pool = Vec<(Action, String)>;

// все действия, которые можно показать, с названиями по умолчанию
fn pool(config: &Config, plugins: &[(String, String)]) -> Pool {
    let own = builtin().into_iter().chain(palette_items(&config.editing));
    let own = own.map(|(title, action)| (action, title));
    let plugins = plugins
        .iter()
        .map(|(name, title)| (Action::Plugin(name.clone()), title.clone()));
    own.chain(plugins).collect()
}

/// Имя действия, как его пишут в `hide`, `titles` и `descriptions`.
fn key(action: &Action) -> String {
    match action {
        Action::Plugin(name) => format!("plugin:{name}"),
        other => other.name().unwrap_or_default().to_owned(),
    }
}

fn by<'a>(list: &'a [(String, String)], name: &str) -> Option<&'a str> {
    list.iter().find(|e| e.0 == name).map(|e| e.1.as_str())
}

fn keys_of(config: &Config, action: &Action) -> String {
    let chords = binds::chords_of(&config.keys, action);
    let shown: Vec<String> = chords.iter().map(|(k, m)| binds::label(k, m)).collect();
    shown.join(", ")
}

struct Context<'a> {
    config: &'a Config,
    layout: &'a PaletteLayout,
    pool: Pool,
}

impl Context<'_> {
    // название, пояснение и значок: сначала пункт, потом таблицы, потом встроенное
    fn labels(
        &self,
        item: &PaletteItem,
        name: &str,
        pooled: Option<&str>,
    ) -> (String, String, String) {
        let layout = self.layout;
        let pick = |own: &Option<String>, map: &[(String, String)]| {
            own.as_deref().or_else(|| by(map, name)).map(str::to_owned)
        };
        let title = pick(&item.title, &layout.titles)
            .or_else(|| pooled.map(str::to_owned))
            .unwrap_or_else(|| item.action.clone());
        let description = pick(&item.description, &layout.descriptions)
            .unwrap_or_else(|| describe::default(name));
        (
            title,
            description,
            pick(&item.icon, &layout.icons).unwrap_or_default(),
        )
    }

    fn entry(&self, item: &PaletteItem, section: &PaletteSection) -> Option<Entry> {
        let action = Action::parse(&item.action)?;
        let name = key(&action);
        if self.layout.hide.contains(&name) {
            return None;
        }
        let pooled = self
            .pool
            .iter()
            .find(|p| p.0 == action)
            .map(|p| p.1.as_str());
        let (title, description, icon) = self.labels(item, &name, pooled);
        Some(Entry {
            section: tr(&section.title),
            section_icon: section.icon.clone().unwrap_or_default(),
            keys: keys_of(self.config, &action),
            title,
            description,
            icon,
            action,
        })
    }

    fn sections(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        for section in &self.layout.sections {
            let items = section.items.iter();
            out.extend(items.filter_map(|i| self.entry(i, section)));
        }
        out
    }

    // не попавшее в разделы; `rest = false` его прячет
    fn leftover(&self, placed: &[Entry]) -> Vec<Entry> {
        let Some(title) = &self.layout.rest else {
            return Vec::new();
        };
        let left = self
            .pool
            .iter()
            .filter(|p| !placed.iter().any(|e| e.action == p.0));
        let item = |action: &Action| PaletteItem {
            action: key(action),
            title: None,
            description: None,
            icon: None,
        };
        let section = PaletteSection {
            title: title.clone(),
            icon: None,
            items: Vec::new(),
        };
        left.filter_map(|p| self.entry(&item(&p.0), &section))
            .collect()
    }
}

// прежний плоский `ui.palette.items` и команды плагинов
fn flat(config: &Config, plugins: &[(String, String)]) -> Vec<Entry> {
    let own = config.ui.palette.items.iter().cloned();
    let plugins = plugins
        .iter()
        .map(|(name, title)| (title.clone(), Action::Plugin(name.clone())));
    let make = |(title, action): (String, Action)| Entry {
        section: String::new(),
        section_icon: String::new(),
        keys: keys_of(config, &action),
        description: String::new(),
        icon: String::new(),
        title,
        action,
    };
    own.chain(plugins).map(make).collect()
}

/// Записи палитры по настройкам; `plugins` — команды плагинов: имя и название.
pub(crate) fn build(config: &Config, plugins: &[(String, String)]) -> Vec<Entry> {
    if !config.ui.palette.items.is_empty() {
        return flat(config, plugins);
    }
    let context = Context {
        config,
        layout: &config.ui.palette.layout,
        pool: pool(config, plugins),
    };
    let mut entries = context.sections();
    let left = context.leftover(&entries);
    entries.extend(left);
    entries
}

#[cfg(test)]
mod tests {
    use dimaster_config::parse;

    use super::*;

    #[test]
    fn default_layout_has_sections_and_keeps_every_builtin() {
        let entries = build(&Config::default(), &[]);
        let sections: Vec<&str> = entries.iter().map(|e| e.section.as_str()).collect();
        assert!(sections.contains(&"Настройки"));
        let copy = entries
            .iter()
            .find(|e| e.action == Action::Copy)
            .expect("copy");
        let expected = if cfg!(target_os = "macos") {
            "Ctrl+Shift+C, Super+C"
        } else {
            "Ctrl+Shift+C"
        };
        assert_eq!(copy.keys, expected);
        assert!(!copy.description.is_empty());
        assert!(entries.iter().any(|e| e.action == Action::Skins));
    }

    #[test]
    fn lua_can_hide_rename_and_regroup() {
        let source = r#"return { ui = { palette = {
            hide = { "paste" }, titles = { copy = "Скопировать" }, rest = false,
            icons = { copy = "C" },
            sections = { { title = "Моё", items = { "copy", "paste", { action = "search", description = "Найти" } } } },
        } } }"#;
        let config = parse(source, None).expect("Lua");
        let entries = build(&config, &[]);
        let titles: Vec<&str> = entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles.len(), 2);
        assert_eq!(titles[0], "Скопировать");
        assert_eq!(entries[0].icon, "C");
        assert_eq!(entries[1].description, "Найти");
        assert!(entries.iter().all(|e| e.section == "Моё"));
    }
}
