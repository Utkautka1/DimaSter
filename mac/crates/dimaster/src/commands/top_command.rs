//! `dimaster top`: монитор с настройками из таблицы `monitor`.

use std::io;

use dimaster_config::Config;

pub(crate) fn run(config: &Config) -> io::Result<()> {
    dimaster_top::run(dimaster_top::App::new(config.monitor.clone()))
}
