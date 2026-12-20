//! Одна запись палитры.

use dimaster_config::Action;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    /// Заголовок раздела; пустой — запись без раздела.
    pub(crate) section: String,
    /// Значок раздела, если он задан.
    pub(crate) section_icon: String,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) icon: String,
    /// Действующие сочетания через запятую.
    pub(crate) keys: String,
    pub(crate) action: Action,
}

impl Entry {
    /// Подходит ли запись под набранное: по названию, пояснению и разделу.
    pub(crate) fn matches(&self, query: &str) -> bool {
        let wanted = query.to_lowercase();
        [&self.title, &self.description, &self.section]
            .iter()
            .any(|text| text.to_lowercase().contains(&wanted))
    }
}
