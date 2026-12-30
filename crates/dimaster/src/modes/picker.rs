//! Встроенный нечёткий пикер файлов и частых каталогов (аналог fzf + zoxide).

use std::path::{Path, PathBuf};

use dimaster_config::Tuning;

use super::Press;
use super::launch::{self, Command};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Files,
    Dirs,
    Ssh,
    Snippets,
    Docker,
    Project,
    /// Меню дополнения по `Tab`; `values` — дополняемое слово.
    Complete,
    /// Заполнение поля сниппета: набранное и есть значение.
    Fill,
    /// Файлы настроек; `values` — готовые команды редактора.
    ConfigFiles,
    /// Действия с их клавишами; `values` — имена действий.
    Binds,
    /// Пользовательский список выбора из Lua (`dimaster.pick`).
    LuaPick(u64),
    /// Запрос строки ввода из Lua (`dimaster.prompt`).
    LuaPrompt(u64),
}

#[derive(Debug)]
pub(crate) struct Picker {
    pub(crate) kind: Kind,
    pub(crate) title: String,
    pub(crate) items: Vec<String>,
    /// Что стоит за каждой строкой списков SSH, сниппетов и Docker;
    /// для `Fill` — один шаблон.
    pub(crate) values: Vec<String>,
    pub(crate) query: String,
    pub(crate) selected: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    Close,
    Insert(String),
    /// Заменить набранное слово выбранным.
    Complete {
        word: String,
        choice: String,
    },
    ChangeDir(String),
    Launch(Command),
    /// Спросить значения полей шаблона.
    Fill(String),
    /// Начать перепривязку действия; пустое имя — сбросить свои клавиши.
    Rebind(String),
    /// Открыть файл настроек в редакторе: путь (для копии) и команда.
    Edit {
        path: String,
        command: Command,
    },
    /// Возврат выбранного элемента в Lua-callback `dimaster.pick`.
    LuaPick {
        id: u64,
        value: String,
        label: String,
    },
    /// Возврат введённой строки в Lua-callback `dimaster.prompt`.
    LuaPrompt {
        id: u64,
        text: String,
    },
}

/// Оценка нечёткого совпадения подпоследовательности символов (больше — лучше).
pub(crate) fn fuzzy_score(query: &str, candidate: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let q_low = query.to_lowercase();
    let q: Vec<char> = q_low.chars().collect();
    let mut qi = 0usize;
    let (mut score, mut streak, mut prev_sep) = (0i32, 0i32, true);
    for ch in candidate.chars() {
        let low = ch.to_lowercase().next().unwrap_or(ch);
        if qi < q.len() && low == q[qi] {
            streak += 1;
            score += 4 + streak * 8 + if prev_sep { 10 } else { 0 };
            qi += 1;
        } else {
            streak = 0;
        }
        prev_sep = matches!(ch, '/' | '_' | '-' | ' ' | '.');
    }
    let exact = i32::from(candidate.to_lowercase().contains(&q_low)) * 40;
    (qi == q.len()).then_some(score + exact - candidate.len() as i32 / 8)
}

pub(crate) fn shell_escape(text: &str) -> String {
    if text
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~'))
    {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub(crate) fn collect_files(root: &Path, limits: &Tuning) -> Vec<String> {
    let mut out = Vec::new();
    walk(root, Path::new(""), 0, &mut out, limits);
    out.sort();
    out
}

fn walk(base: &Path, rel: &Path, depth: usize, out: &mut Vec<String>, limits: &Tuning) {
    if depth > limits.picker_depth || out.len() >= limits.picker_files {
        return;
    }
    let Ok(entries) = std::fs::read_dir(base.join(rel)) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= limits.picker_files {
            break;
        }
        visit_entry(base, rel, depth, entry, out, limits);
    }
}

fn visit_entry(
    base: &Path,
    rel: &Path,
    depth: usize,
    entry: std::fs::DirEntry,
    out: &mut Vec<String>,
    limits: &Tuning,
) {
    let name = entry.file_name();
    let Some(name_str) = name.to_str() else {
        return;
    };
    let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
    if is_dir && limits.picker_skip.iter().any(|s| s == name_str) {
        return;
    }
    let next = rel.join(&name);
    let display = next.to_string_lossy().into_owned();
    out.push(if is_dir {
        format!("{display}/")
    } else {
        display
    });
    if is_dir {
        walk(base, &next, depth + 1, out, limits);
    }
}

pub(crate) fn merge_dirs(root: &Path, ranked: &[(u32, String)]) -> Vec<String> {
    let mut out: Vec<String> = ranked
        .iter()
        .filter(|(_, p)| Path::new(p).is_dir())
        .map(|(_, p)| p.clone())
        .collect();
    if let Ok(entries) = std::fs::read_dir(root) {
        let mut local: Vec<String> = entries
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().to_str().map(|n| root.join(n)))
            .map(|p: PathBuf| p.to_string_lossy().into_owned())
            .filter(|p| !out.contains(p))
            .collect();
        local.sort();
        out.extend(local);
    }
    out
}

impl Picker {
    pub(crate) fn matches(&self) -> Vec<&str> {
        let mut scored: Vec<(i32, usize, &str)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| Some((fuzzy_score(&self.query, item)?, idx, item.as_str())))
            .collect();
        if !self.query.is_empty() {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        }
        scored.into_iter().map(|(_, _, item)| item).collect()
    }

    pub(crate) fn press(&mut self, press: Press) -> Outcome {
        let count = self.matches().len();
        if let Some(outcome) = self.special(press) {
            return outcome;
        }
        match press {
            Press::Escape | Press::Ctrl('c') => Outcome::Close,
            Press::Up => {
                self.selected = (self.selected + count.max(1) - 1) % count.max(1);
                Outcome::Stay
            }
            Press::Down => {
                self.selected = (self.selected + 1) % count.max(1);
                Outcome::Stay
            }
            Press::Enter { shift } => self.accept(shift),
            Press::Backspace => {
                self.query.pop();
                self.retype()
            }
            Press::Char(ch) => {
                self.query.push(ch);
                self.retype()
            }
            _ => Outcome::Stay,
        }
    }

    // новый запрос начинает выбор сверху
    fn retype(&mut self) -> Outcome {
        self.selected = 0;
        Outcome::Stay
    }

    // значение выбранной строки; у поясняющей строки пустого списка его нет
    fn chosen_value(&self) -> Option<&str> {
        let chosen = self.matches().get(self.selected).copied()?;
        let index = self.items.iter().position(|i| i == chosen)?;
        self.values.get(index).map(String::as_str)
    }

    // клавиши, смысл которых зависит от вида списка
    fn special(&self, press: Press) -> Option<Outcome> {
        let enter = match press {
            Press::Enter { shift } => Some(shift),
            _ => None,
        };
        if self.kind == Kind::Docker {
            let (name, up) = self.chosen_value()?.split_once('\t')?;
            return launch::docker(name, up == "1", press).map(Outcome::Launch);
        }
        let shift = enter?;
        self.special_enter(shift)
    }

    fn special_enter(&self, shift: bool) -> Option<Outcome> {
        match self.kind {
            Kind::Ssh => {
                let host = self.chosen_value().map(|h| launch::ssh(h, shift));
                Some(host.map_or(Outcome::Close, Outcome::Launch))
            }
            Kind::Snippets => Some(self.snippet()),
            Kind::Project => Some(self.project(!shift)),
            Kind::Fill => Some(self.filled()),
            Kind::ConfigFiles => Some(self.editing()),
            Kind::Binds => Some(self.rebinding()),
            Kind::LuaPick(id) => Some(self.lua_picked(id)),
            Kind::LuaPrompt(id) => Some(Outcome::LuaPrompt {
                id,
                text: self.query.clone(),
            }),
            Kind::Files | Kind::Dirs | Kind::Complete | Kind::Docker => None,
        }
    }

    fn lua_picked(&self, id: u64) -> Outcome {
        let Some(label) = self.matches().get(self.selected).copied() else {
            return Outcome::Close;
        };
        let value = self.chosen_value().unwrap_or(label).to_owned();
        Outcome::LuaPick {
            id,
            value,
            label: label.to_owned(),
        }
    }

    // значение строки: `путь<TAB>команда редактора`
    fn editing(&self) -> Outcome {
        let value = self.chosen_value().and_then(|v| v.split_once('\t'));
        let edit = value.map(|(path, text)| Outcome::Edit {
            path: path.to_owned(),
            command: Command {
                text: text.to_owned(),
                run: true,
            },
        });
        edit.unwrap_or(Outcome::Close)
    }

    fn rebinding(&self) -> Outcome {
        let name = self.chosen_value();
        name.map_or(Outcome::Close, |n| Outcome::Rebind(n.to_owned()))
    }

    fn project(&self, run: bool) -> Outcome {
        let command = self.chosen_value().map(|text| Command {
            text: text.to_owned(),
            run,
        });
        command.map_or(Outcome::Close, Outcome::Launch)
    }

    fn snippet(&self) -> Outcome {
        self.chosen_value()
            .map_or(Outcome::Close, |template| after_fill(template.to_owned()))
    }

    fn filled(&self) -> Outcome {
        let template = self.values.first().map(String::as_str).unwrap_or_default();
        after_fill(launch::fill_field(template, &self.query))
    }

    fn accept(&self, shift: bool) -> Outcome {
        let Some(chosen) = self.matches().get(self.selected).copied() else {
            return Outcome::Close;
        };
        if self.kind == Kind::Complete {
            let word = self.values.first().cloned().unwrap_or_default();
            let choice = chosen.to_owned();
            return Outcome::Complete { word, choice };
        }
        let escaped = shell_escape(chosen);
        match (self.kind, shift) {
            (Kind::Dirs, false) => Outcome::ChangeDir(escaped),
            _ => Outcome::Insert(escaped),
        }
    }
}

// пока в шаблоне есть поля — спрашиваем дальше, потом вставляем
fn after_fill(template: String) -> Outcome {
    match launch::next_field(&template) {
        Some(_) => Outcome::Fill(template),
        None => Outcome::Launch(Command {
            text: template,
            run: false,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_ranks_contiguous_matches_higher() {
        let exact = fuzzy_score("syn", "src/syntax.rs").unwrap();
        let spread = fuzzy_score("syn", "src/a_y_n_file.rs").unwrap();
        assert!(exact > spread);
        assert!(fuzzy_score("zzz", "src/syntax.rs").is_none());
        assert_eq!(shell_escape("a b.txt"), "'a b.txt'");
    }
}
