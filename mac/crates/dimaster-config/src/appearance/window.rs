//! Настройки окна и анимаций.

use std::path::PathBuf;

/// Чья рамка у окна.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Decorations {
    /// В тайловом композиторе без полосы, иначе своя.
    #[default]
    Auto,
    /// Своя полоса заголовка DimaSter.
    Own,
    /// Системные декорации композитора.
    System,
    /// Без рамки и заголовка.
    None,
}

impl Decorations {
    /// Разбирает режим декораций из строки конфигурации.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "own" => Some(Self::Own),
            "system" => Some(Self::System),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Own => "own",
            Self::System => "system",
            Self::None => "none",
        }
    }
}

// переменные, которые выставляют сами композиторы
const MARKERS: [(&str, &str); 4] = [
    ("HYPRLAND_INSTANCE_SIGNATURE", "hyprland"),
    ("NIRI_SOCKET", "niri"),
    ("SWAYSOCK", "sway"),
    ("I3SOCK", "i3"),
];

const TILING: [&str; 10] = [
    "hyprland", "niri", "sway", "i3", "river", "bspwm", "dwm", "qtile", "awesome", "xmonad",
];

fn running(env: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let desktop = env("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let mut names: Vec<String> = desktop.split(':').map(str::to_lowercase).collect();
    let marked = MARKERS.iter().filter(|m| env(m.0).is_some());
    names.extend(marked.map(|m| m.1.to_owned()));
    names
}

impl WindowConfig {
    /// Что получится из `decorations` в окружении `env`; `Auto` не возвращает.
    pub fn frame_in(&self, env: impl Fn(&str) -> Option<String>) -> Decorations {
        if self.decorations != Decorations::Auto {
            return self.decorations;
        }
        let tiled = running(env)
            .iter()
            .any(|name| self.tiling.iter().any(|t| t.eq_ignore_ascii_case(name)));
        match tiled {
            true => Decorations::None,
            false => Decorations::Own,
        }
    }

    /// Рамка в текущем сеансе.
    pub fn frame(&self) -> Decorations {
        self.frame_in(|name| std::env::var(name).ok())
    }
}

/// Настройки окна, фона и шейдеров.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowConfig {
    /// Режим заголовка и рамки окна.
    pub decorations: Decorations,
    /// Композиторы, в которых `auto` обходится без полосы.
    pub tiling: Vec<String>,
    /// Непрозрачность фона: 0.0 — полностью прозрачный, 1.0 — сплошной.
    pub opacity: f32,
    /// Просить композитор размыть то, что под окном.
    pub blur: bool,
    /// Путь к фоновому изображению.
    pub background_image: Option<PathBuf>,
    /// Насколько заметна фоновая картинка (0.0..=1.0).
    pub background_opacity: f32,
    /// Каталог картинок: фон выбирается случайно.
    pub background_dir: Option<PathBuf>,
    /// Начальная ширина окна в ячейках (тайловые композиторы игнорируют).
    pub columns: Option<u32>,
    /// Начальная высота окна в ячейках (тайловые композиторы игнорируют).
    pub rows: Option<u32>,
    /// Пост-обработка всего кадра пользовательским WGSL-шейдером (путь или код).
    pub shader: Option<String>,
    /// Фоновый процедурный WGSL-шейдер позади текста (путь или код).
    pub shader_bg: Option<String>,
    /// Непрерывная анимация `time` в WGSL-шейдерах (~60 fps).
    pub shader_animate: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            decorations: Decorations::Auto,
            tiling: TILING.map(str::to_owned).to_vec(),
            opacity: 0.65,
            blur: true,
            background_image: None,
            background_opacity: 0.3,
            background_dir: None,
            columns: None,
            rows: None,
            shader: None,
            shader_bg: None,
            shader_animate: false,
        }
    }
}

/// Флаги визуальных эффектов терминала.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effects {
    /// Включить мигание курсора.
    pub cursor_blink: bool,
    /// Плавное перемещение курсора.
    pub cursor_animation: bool,
    /// «Хвост» за курсором при больших прыжках.
    pub cursor_trail: bool,
    /// Включить плавную прокрутку.
    pub smooth_scroll: bool,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            cursor_blink: false,
            cursor_animation: true,
            cursor_trail: false,
            smooth_scroll: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_hides_the_bar_only_in_tiling_sessions() {
        let mut window = WindowConfig::default();
        let only = |key: &'static str, value: &'static str| {
            move |k: &str| (k == key).then(|| value.into())
        };
        assert_eq!(window.frame_in(only("NIRI_SOCKET", "x")), Decorations::None);
        assert_eq!(
            window.frame_in(only("XDG_CURRENT_DESKTOP", "Hyprland")),
            Decorations::None
        );
        assert_eq!(
            window.frame_in(only("XDG_CURRENT_DESKTOP", "ubuntu:GNOME")),
            Decorations::Own
        );
        window.tiling.clear();
        assert_eq!(window.frame_in(only("NIRI_SOCKET", "x")), Decorations::Own);
    }
}
