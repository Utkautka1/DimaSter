//! Собственный графический протокол DimaSter (APC `D`).

use dimaster_image::{Animation, decode_base64};

use super::{Picture, Then, fit};
use crate::terminal::State;

impl State {
    /// `ESC _ D a=show,c=<колонки>,r=<строки>;<base64 файла> ESC \`:
    /// терминал сам декодирует любой формат, включая анимацию.
    pub(super) fn own_protocol(&mut self, data: &[u8]) {
        let Some(split) = data.iter().position(|&b| b == b';') else {
            return;
        };
        let header = String::from_utf8_lossy(&data[..split]).into_owned();
        if !header.split(',').any(|p| p == "a=show") {
            return;
        }
        if let Some(file) = decode_base64(&data[split + 1..]) {
            self.decode_or_defer(file, Then::Own(header));
        }
    }

    pub(super) fn show_own(&mut self, header: &str, animation: Option<Animation>) {
        let Some(animation) = animation else { return };
        let value = |key: &str| {
            header
                .split(',')
                .find_map(|p| p.strip_prefix(key)?.strip_prefix('=')?.parse().ok())
        };
        let picture = self.graphics.picture(animation);
        let mode = header.split(',').find_map(|p| p.strip_prefix("fit="));
        let (cells, crop) = self.own_cells(&picture, mode, (value("c"), value("r")));
        if value("C") == Some(1) {
            self.place(picture, cells, (0, 0), crop);
        } else {
            self.place_and_advance(picture, cells, (0, 0), crop);
        }
    }

    // `fit` имеет смысл, только когда рамка задана обеими сторонами
    fn own_cells(
        &self,
        picture: &Picture,
        mode: Option<&str>,
        size: (Option<usize>, Option<usize>),
    ) -> fit::Fitted {
        match (mode, size) {
            (Some(mode), (Some(c), Some(r))) => {
                fit::fit(mode, picture.dimensions(), (c, r), self.cell_size())
            }
            (_, (c, r)) => (self.image_cells(picture, c, r, None), None),
        }
    }
}
