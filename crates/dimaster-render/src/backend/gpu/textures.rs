//! Текстуры картинок: загружаются при первом показе и живут, пока жива сама
//! картинка, — прокрутка туда-обратно не загружает её заново. Объём ограничен
//! тем же лимитом, что и декодированные картинки.

use dimaster_i18n::t;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

use dimaster_grid::Picture;

use crate::backend::gpu::pipeline::Pipeline;
use crate::scene::images::ImageQuad;

/// Привязки по номеру картинки, поколению кадров и номеру кадра.
#[derive(Default)]
pub(crate) struct Textures {
    entries: HashMap<(u64, u64, usize), TextureEntry>,
    tick: u64,
}

struct TextureEntry {
    picture: Weak<Picture>,
    bind: wgpu::BindGroup,
    last_seen: u64,
}

const MAX_GPU_TEXTURES: usize = 64;

impl Textures {
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &Pipeline,
        images: &[ImageQuad],
    ) {
        self.tick += 1;
        let tick = self.tick;
        self.entries.retain(|(_, generation, _), entry| {
            entry
                .picture
                .upgrade()
                .is_some_and(|p| p.generation() == *generation)
        });
        for image in images {
            let key = key_of(image);
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.last_seen = tick;
                continue;
            }
            if let Some(texture) = upload(device, queue, &image.picture, image.frame) {
                let entry = TextureEntry {
                    picture: Arc::downgrade(&image.picture),
                    bind: pipeline.bind(device, &texture),
                    last_seen: tick,
                };
                self.entries.insert(key, entry);
            }
        }
        self.evict_excess(tick);
    }

    fn evict_excess(&mut self, current_tick: u64) {
        while self.entries.len() > MAX_GPU_TEXTURES {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, e)| e.last_seen < current_tick)
                .min_by_key(|(_, e)| e.last_seen)
                .map(|(k, _)| *k);
            let Some(key) = oldest else { break };
            self.entries.remove(&key);
        }
    }

    pub(crate) fn get(&self, image: &ImageQuad) -> Option<&wgpu::BindGroup> {
        self.entries.get(&key_of(image)).map(|e| &e.bind)
    }
}

fn key_of(image: &ImageQuad) -> (u64, u64, usize) {
    (
        image.picture.serial,
        image.picture.generation(),
        image.frame,
    )
}

// картинка больше предела видеокарты не показывается
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    picture: &Picture,
    frame: usize,
) -> Option<wgpu::Texture> {
    let size = extent(device, picture)?;
    let texture = crate::backend::gpu::pipeline::create_texture(device, size);
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(size.width * 4),
        rows_per_image: None,
    };
    picture.with_frame(frame, |pixels| {
        let needed = size.width as usize * size.height as usize * 4;
        if pixels.len() >= needed {
            queue.write_texture(texture.as_image_copy(), &pixels[..needed], layout, size);
        }
    })?;
    Some(texture)
}

fn extent(device: &wgpu::Device, picture: &Picture) -> Option<wgpu::Extent3d> {
    let (width, height) = picture.dimensions();
    let limit = device.limits().max_texture_dimension_2d as usize;
    if width == 0 || height == 0 || width > limit || height > limit {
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
