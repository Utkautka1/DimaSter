//! Декодирование и размещение картинок Sixel (DCS `q`).

use dimaster_image::{Animation, decode_sixel};

use crate::terminal::State;

impl State {
    /// DCS `q`: после картинки курсор встаёт в начало следующей строки.
    pub(crate) fn sixel(&mut self, data: &[u8]) {
        let Some(image) = decode_sixel(data) else {
            return;
        };
        let animation = Animation::still(image.width, image.height, image.pixels);
        let picture = self.graphics.picture(animation);
        let cells = self.image_cells(&picture, None, None, None);
        self.place_and_advance(picture, cells, (0, 0), None);
        self.set_col(0);
        self.line_feed();
    }
}
