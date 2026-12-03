//! Разделы палитры по умолчанию: название, значок Nerd Font и действия.

use crate::palette_layout::{PaletteItem, PaletteSection};

// сочетание с таблицей: действия через пробел, порядок — порядок в палитре
const SECTIONS: [(&str, &str, &str); 5] = [
    (
        "Настройки",
        "\u{f013}",
        "edit_config rebind_keys reload_config skins",
    ),
    (
        "Окна",
        "\u{f2d0}",
        "new_window toggle_fullscreen presentation processes reset_terminal",
    ),
    (
        "Shell",
        "\u{f120}",
        "project_commands command_history explain_exit view_output containers ssh_hosts snippets pick_file jump_dir sudo_fix",
    ),
    (
        "Вид",
        "\u{f1fc}",
        "minimap toggle_monitor toggle_statusbar font_increase font_decrease font_reset",
    ),
    (
        "Правка и поиск",
        "\u{f040}",
        "copy paste paste_primary copy_last_output search vi_mode hint_mode scroll_top scroll_bottom prompt_previous prompt_next",
    ),
];

fn item(action: &str) -> PaletteItem {
    PaletteItem {
        action: action.to_owned(),
        title: None,
        description: None,
        icon: None,
    }
}

pub(crate) fn sections() -> Vec<PaletteSection> {
    let one = |(title, icon, actions): &(&str, &str, &str)| PaletteSection {
        title: (*title).to_owned(),
        icon: Some((*icon).to_owned()),
        items: actions.split_whitespace().map(item).collect(),
    };
    SECTIONS.iter().map(one).collect()
}
