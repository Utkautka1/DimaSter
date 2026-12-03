//! Команды проекта в текущей папке. Каждый формат читает свой разборщик
//! (`just`, `make`, `node`, `cargo`, `go`, `task`, `python`, `compose`, `ruby`,
//! `dart`, `matlab`, `markers`, `loose`); какие работают и в каком порядке, задаёт `project.parsers`.
//! Файлы только читаются, ничего не запускается.

mod cargo;
mod compose;
mod dart;
mod golang;
mod loose;
mod makefile;
mod markers;
mod matlab;
mod node;
mod python;
mod ruby;
mod source;
mod taskfile;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;

use dimaster_config::Project;

use source::Source;

type Parser = fn(&Source) -> Vec<String>;

const PARSERS: [(&str, Parser); 13] = [
    ("just", makefile::just),
    ("make", makefile::make),
    ("node", node::commands),
    ("cargo", cargo::commands),
    ("go", golang::commands),
    ("task", taskfile::commands),
    ("python", python::commands),
    ("compose", compose::commands),
    ("ruby", ruby::commands),
    ("dart", dart::commands),
    ("matlab", matlab::commands),
    ("markers", markers::commands),
    ("loose", loose::commands),
];

/// Команды для папки без повторов, в порядке `project.parsers`.
pub(crate) fn commands(directory: &Path, project: &Project) -> Vec<String> {
    let source = Source { directory, project };
    let mut found = Vec::new();
    for wanted in &project.parsers {
        // отдельные файлы показываются, только если проекта в папке нет
        if wanted == "loose" && !found.is_empty() {
            continue;
        }
        let parser = PARSERS.iter().find(|p| p.0 == wanted);
        found.extend(parser.map(|p| (p.1)(&source)).unwrap_or_default());
    }
    let mut seen = HashSet::new();
    found.retain(|c| seen.insert(c.clone()));
    found
}
