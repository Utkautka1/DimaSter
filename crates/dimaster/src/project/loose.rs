//! Отдельные файлы без проекта: скрипты и исходники в папке, где нет ни
//! одного файла проекта. Разборщик вызывается, только когда остальные ничего
//! не нашли.

use super::markers::expand;
use super::source::Source;

pub(super) fn commands(source: &Source) -> Vec<String> {
    expand(source, &source.project.loose, source.project.loose_max)
}
