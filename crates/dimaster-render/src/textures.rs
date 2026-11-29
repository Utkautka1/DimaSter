//! Текстуры картинок: загружаются при первом показе и живут, пока жива сама
//! картинка, — прокрутка туда-обратно не загружает её заново. Объём ограничен
//! тем же лимитом, что и декодированные картинки.

use dimaster_i18n::t;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use dimaster_grid::Picture;

use crate::images::ImageQuad;
use crate::pipeline::Pipeline;

/// Привязки по номеру картинки, поколению кадров и номеру кадра.
#[derive(Default)]
pub(crate) struct Textures(HashMap<(u64, u64, usize), (Weak<Picture>, wgpu::BindGroup)>);

impl Textures {
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &Pipeline,
        images: &[ImageQuad],
    ) {
        self.0.retain(|(_, generation, _), (picture, _)| {
            picture
                .upgrade()
                .is_some_and(|p| p.generation() == *generation)
        });
        for image in images {
            let key = (
                image.picture.serial,
                image.picture.generation(),
                image.frame,
            );
            if self.0.contains_key(&key) {
                continue;
            }
            if let Some(texture) = upload(device, queue, &image.picture, image.frame) {
                let owner = Arc::downgrade(&image.picture);
                self.0.insert(key, (owner, pipeline.bind(device, &texture)));
            }
        }
    }

    pub(crate) fn get(&self, image: &ImageQuad) -> Option<&wgpu::BindGroup> {
        let key = (
            image.picture.serial,
            image.picture.generation(),
            image.frame,
        );
        self.0.get(&key).map(|(_, bindings)| bindings)
    }
}

// картинка больше предела видеокарты не показывается
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    picture: &Picture,
    frame: usize,
) -> Option<wgpu::Texture> {
    let size = extent(device, picture)?;
    let texture = crate::pipeline::create_texture(device, size);
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(size.width * 4),
        rows_per_image: None,
    };
    picture.with_frame(frame, |pixels| {
        queue.write_texture(texture.as_image_copy(), pixels, layout, size);
    })?;
    Some(texture)
}

fn extent(device: &wgpu::Device, picture: &Picture) -> Option<wgpu::Extent3d> {
    let (width, height) = picture.dimensions();
    let limit = device.limits().max_texture_dimension_2d as usize;
    if width > limit || height > limit {
        log::warn!(
            "{}",
            t!(
                "Картинка {width}x{height} слишком велика",
                width = width,
                height = height
            )
        );
        return None;
    }
    Some(wgpu::Extent3d {
        width: width as u32,
        height: height as u32,
        depth_or_array_layers: 1,
    })
}
