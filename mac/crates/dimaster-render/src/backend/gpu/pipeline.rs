//! Конвейер wgpu и ресурсы, которые он читает.

use crate::scene::frame::Quad;
use crate::text::atlas::{Upload, atlas_size};

/// Конвейер, атлас и uniform с размером окна.
pub(crate) struct Pipeline {
    pub(crate) pipeline: wgpu::RenderPipeline,
    pub(crate) bindings: wgpu::BindGroup,
    pub(crate) screen: wgpu::Buffer,
    sampler: wgpu::Sampler,
    atlas: wgpu::Texture,
    atlas_side: u32,
}

impl Pipeline {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let pipeline = create_pipeline(device, format);
        let side = atlas_size();
        let extent = wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        let atlas = create_texture(device, extent);
        let (screen, sampler) = (create_uniform(device), create_sampler(device));
        let bindings = bind(device, &pipeline, &screen, &sampler, &atlas);
        Self {
            pipeline,
            bindings,
            screen,
            sampler,
            atlas,
            atlas_side: side,
        }
    }

    /// Пересоздаёт GPU-текстуру атласа и bind group при изменении размера стороны.
    pub(crate) fn ensure_atlas_size(&mut self, device: &wgpu::Device, side: u32) -> bool {
        let side = side.clamp(256, device.limits().max_texture_dimension_2d);
        if self.atlas_side == side {
            return false;
        }
        let extent = wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        };
        self.atlas = create_texture(device, extent);
        self.bindings = bind(
            device,
            &self.pipeline,
            &self.screen,
            &self.sampler,
            &self.atlas,
        );
        self.atlas_side = side;
        true
    }

    /// Привязки с другой текстурой — для картинок.
    pub(crate) fn bind(&self, device: &wgpu::Device, texture: &wgpu::Texture) -> wgpu::BindGroup {
        bind(device, &self.pipeline, &self.screen, &self.sampler, texture)
    }

    pub(crate) fn upload(&self, queue: &wgpu::Queue, upload: &Upload) {
        let slot = upload.slot;
        if slot.x + slot.width > self.atlas_side || slot.y + slot.height > self.atlas_side {
            log::warn!(
                "Пропущена загрузка глифа за границы атласа ({}+{} > {})",
                slot.x,
                slot.width,
                self.atlas_side
            );
            return;
        }
        let target = texel_target(&self.atlas, slot.x, slot.y);
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(slot.width * 4),
            rows_per_image: None,
        };
        let size = extent_2d(slot.width, slot.height);
        queue.write_texture(target, &upload.data, layout, size);
    }
}

fn texel_target(texture: &wgpu::Texture, x: u32, y: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level: 0,
        origin: wgpu::Origin3d { x, y, z: 0 },
        aspect: wgpu::TextureAspect::All,
    }
}

fn extent_2d(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

// размер окна для перевода пикселей в координаты видеокарты
fn create_uniform(device: &wgpu::Device) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("screen"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

// картинки масштабируются под ячейки, поэтому нужна билинейная фильтрация
fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

pub(crate) fn create_texture(device: &wgpu::Device, size: wgpu::Extent3d) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("texture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn bind(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    screen: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    let texture = wgpu::BindingResource::TextureView(&view);
    let sampler = wgpu::BindingResource::Sampler(sampler);
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bindings"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: screen.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: texture,
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: sampler,
            },
        ],
    })
}

fn create_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x2,
        2 => Float32x2,
        3 => Uint32,
        4 => Float32x2
    ];
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Quad>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &attributes,
    })];
    let targets = [Some(wgpu::ColorTargetState {
        format,
        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    build_pipeline(device, &module, &buffers, &targets)
}

fn build_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
    targets: &[Option<wgpu::ColorTargetState>],
) -> wgpu::RenderPipeline {
    let topology = wgpu::PrimitiveTopology::TriangleStrip;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("quads"),
        layout: None,
        vertex: vertex_stage(module, buffers),
        primitive: wgpu::PrimitiveState {
            topology,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(fragment_stage(module, targets)),
        multiview_mask: None,
        cache: None,
    })
}

fn vertex_stage<'a>(
    module: &'a wgpu::ShaderModule,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
) -> wgpu::VertexState<'a> {
    let compilation_options = Default::default();
    wgpu::VertexState {
        module,
        entry_point: Some("vertex"),
        compilation_options,
        buffers,
    }
}

fn fragment_stage<'a>(
    module: &'a wgpu::ShaderModule,
    targets: &'a [Option<wgpu::ColorTargetState>],
) -> wgpu::FragmentState<'a> {
    let compilation_options = Default::default();
    wgpu::FragmentState {
        module,
        entry_point: Some("fragment"),
        compilation_options,
        targets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::atlas::{ATLAS_TEST_LOCK, Atlas, init_atlas_size};
    use dimaster_font::FontSystem;

    fn headless_gpu() -> Option<(wgpu::AdapterInfo, wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        Some((info, device, queue))
    }

    fn upload_glyph(
        pipe: &Pipeline,
        q: &wgpu::Queue,
        atlas: &mut Atlas,
        fonts: &mut FontSystem,
        ch: char,
    ) {
        let glyphs = fonts.shape(&ch.to_string(), false, false);
        assert!(
            atlas.get(fonts, glyphs[0].id, 1).is_some(),
            "глиф должен помещаться в атлас"
        );
        for up in atlas.uploads.drain(..) {
            pipe.upload(q, &up);
        }
    }

    #[test]
    fn gpu_atlas_hot_resize_recreates_texture_and_uploads() {
        let _guard = ATLAS_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((info, device, queue)) = headless_gpu() else {
            eprintln!("SKIP: headless GPU adapter unavailable in environment");
            return;
        };
        eprintln!("GPU: {} ({:?})", info.name, info.backend);
        init_atlas_size(512);
        let mut pipe = Pipeline::new(&device, wgpu::TextureFormat::Bgra8UnormSrgb);
        let mut fonts = FontSystem::new(24.0).expect("шрифт");
        let mut atlas = Atlas::default();
        upload_glyph(&pipe, &queue, &mut atlas, &mut fonts, 'A');
        assert_eq!(pipe.atlas.width(), 512);

        init_atlas_size(2048);
        assert!(pipe.ensure_atlas_size(&device, 2048));
        atlas.clear();
        assert_eq!(pipe.atlas.width(), 2048);
        upload_glyph(&pipe, &queue, &mut atlas, &mut fonts, 'Ж');

        init_atlas_size(256);
        assert!(pipe.ensure_atlas_size(&device, 256));
        atlas.clear();
        assert_eq!(pipe.atlas.width(), 256);
        upload_glyph(&pipe, &queue, &mut atlas, &mut fonts, 'Щ');
        queue.submit([]);
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        init_atlas_size(2048);
    }
}
