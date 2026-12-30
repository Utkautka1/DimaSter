//! Пункт стиля витрины: встроенный стиль, пользовательский `~/.config/dimaster/styles/*.lua` или свой фон.

use dimaster_config::{StyleSpec, config_dir, style, styles, theme_literal, user_styles};
use dimaster_i18n::{t, tr};

use crate::ui::photos::{Photo, photos};

const PHOTO: &str = "photo:";

#[derive(Clone)]
pub(crate) struct Choice {
    /// Окно, курсор, строка статуса и приглашение.
    pub(crate) style: StyleSpec,
    pub(crate) photo: Option<&'static Photo>,
}

impl Choice {
    fn builtin(style: &'static dimaster_config::Style) -> Self {
        Self {
            style: StyleSpec::BuiltIn(style),
            photo: None,
        }
    }

    fn custom(style: dimaster_config::UserStyle) -> Self {
        Self {
            style: StyleSpec::Custom(style),
            photo: None,
        }
    }

    fn own(photo: &'static Photo) -> Self {
        Self {
            style: StyleSpec::BuiltIn(photo.base),
            photo: Some(photo),
        }
    }

    pub(crate) fn id(&self) -> String {
        match self.photo {
            Some(photo) => format!("{PHOTO}{}", photo.name),
            None => self.style.id().to_owned(),
        }
    }

    pub(crate) fn title(&self) -> String {
        match self.photo {
            Some(photo) => t!("Фон: {name}", name = photo.name),
            None => match &self.style {
                StyleSpec::BuiltIn(s) => tr(s.title),
                StyleSpec::Custom(s) => s.title.clone(),
            },
        }
    }

    /// Слои настроек; цвета фона уступают выбранному скину.
    pub(crate) fn layers(&self, skin: Option<String>) -> Vec<String> {
        let own = || Some(theme_literal(&self.photo?.loaded()?.theme));
        let colors = skin.or_else(own);
        let shape = Some(self.style.literal().to_owned());
        colors.into_iter().chain(shape).collect()
    }
}

/// Все пункты в порядке витрины: встроенные, пользовательские, затем свои фоны.
pub(crate) fn choices() -> Vec<Choice> {
    let builtin = styles().iter().map(Choice::builtin);
    let custom = config_dir()
        .map(|d| user_styles(&d))
        .unwrap_or_default()
        .into_iter()
        .map(Choice::custom);
    builtin
        .chain(custom)
        .chain(photos().iter().map(Choice::own))
        .collect()
}

/// Пункт по записи из файла выбора.
pub(crate) fn choice(id: &str) -> Option<Choice> {
    if let Some(name) = id.strip_prefix(PHOTO) {
        return photos().iter().find(|p| p.name == name).map(Choice::own);
    }
    if let Some(found) = style(id) {
        return Some(Choice::builtin(found));
    }
    let dir = config_dir()?;
    user_styles(&dir)
        .into_iter()
        .find(|s| s.id == id)
        .map(Choice::custom)
}
