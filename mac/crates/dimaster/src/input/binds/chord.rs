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

pub(crate) fn chord_spec(key: &str, mods: &str) -> String {
    match mods.is_empty() {
        true => key.to_owned(),
        false => format!("{mods}+{key}"),
    }
}

fn label_one(key: &str, mods: &str) -> String {
    let big = |word: &str| {
        let mut chars = word.chars();
        chars.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(chars).collect()
        })
    };
    let parts = mods.split('+').filter(|p| !p.is_empty()).chain([key]);
    parts.map(big).collect::<Vec<_>>().join("+")
}

/// `ctrl+shift` и `c` → `Ctrl+Shift+C`; цепочки `a>a` → `A>A`.
pub(crate) fn label(key: &str, mods: &str) -> String {
    if mods.is_empty() && key.contains('>') && key.chars().count() > 1 {
        return key
            .split('>')
            .map(|part| label_one(part, ""))
            .collect::<Vec<_>>()
            .join(">");
    }
    label_one(key, mods)
}

/// Сочетания и цепочки основной таблицы, на которые назначено действие.
pub(crate) fn chords_of(bindings: &[Binding], action: &Action) -> Vec<Pair> {
    let own = |b: &&Binding| {
        b.table.is_empty() && !b.chords.is_empty() && b.actions.as_slice() == [action.clone()]
    };
    bindings
        .iter()
        .filter(own)
        .map(|b| match b.chords.as_slice() {
            [one] => (one.key.clone(), mods_text(one.mods)),
            many => {
                let parts: Vec<_> = many
                    .iter()
                    .map(|c| chord_spec(&c.key, &mods_text(c.mods)))
                    .collect();
                (parts.join(">"), String::new())
            }
        })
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
