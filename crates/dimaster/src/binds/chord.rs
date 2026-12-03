//! Сочетания клавиш в тексте: так их пишут в Lua и так их видит человек.

use dimaster_config::{Action, Binding, Mods};

/// Клавиша и модификаторы через `+`, как в `keys`.
pub(crate) type Pair = (String, String);

pub(crate) fn mods_text(mods: Mods) -> String {
    let parts = [
        (mods.ctrl, "ctrl"),
        (mods.shift, "shift"),
        (mods.alt, "alt"),
        (mods.logo, "super"),
    ];
    let on: Vec<&str> = parts.iter().filter(|p| p.0).map(|p| p.1).collect();
    on.join("+")
}

/// `ctrl+shift` и `c` → `Ctrl+Shift+C`.
pub(crate) fn label(key: &str, mods: &str) -> String {
    let big = |word: &str| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    };
    let parts = mods.split('+').filter(|p| !p.is_empty()).chain([key]);
    parts.map(big).collect::<Vec<_>>().join("+")
}

/// Одиночные сочетания основной таблицы, на которые назначено действие.
pub(crate) fn chords_of(bindings: &[Binding], action: &Action) -> Vec<Pair> {
    let own = |b: &&Binding| {
        b.table.is_empty() && b.chords.len() == 1 && b.actions.as_slice() == [action.clone()]
    };
    let found = bindings.iter().filter(own);
    found
        .map(|b| (b.chords[0].key.clone(), mods_text(b.chords[0].mods)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_chords_for_people_and_for_lua() {
        let mods = Mods {
            ctrl: true,
            shift: true,
            ..Mods::default()
        };
        assert_eq!(mods_text(mods), "ctrl+shift");
        assert_eq!(label("c", "ctrl+shift"), "Ctrl+Shift+C");
        assert_eq!(label("f5", ""), "F5");
    }
}
