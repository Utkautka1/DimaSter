//! Пользовательские WGSL-шейдеры фона (`shader_bg`) и пост-обработки (`shader`).
//!
//! Перед передачей в драйвер видеокарты любой пользовательский код проверяется
//! через `naga`, чтобы синтаксическая ошибка не роняла окно терминала.

use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use naga::ShaderStage;
use naga::valid::{Capabilities, ValidationFlags, Validator};

/// Параметры кадра, доступные WGSL-шейдеру в `@group(0) @binding(0)`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct ShaderParams {
    pub(crate) resolution: [f32; 2],
    pub(crate) time: f32,
    pub(crate) opacity: f32,
    pub(crate) background: [f32; 4],
}

pub(crate) struct PreparedShader {
    pub(crate) wgsl: String,
    pub(crate) vs_entry: String,
    pub(crate) fs_entry: String,
    pub(crate) uses_time: bool,
}

struct ShaderPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    group: Option<wgpu::BindGroup>,
    uses_time: bool,
}

struct OffscreenTarget {
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
}

/// Состояние пользовательских проходов `bg` и `post` на стороне `Gpu`.
pub(crate) struct CustomShaders {
    params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    bg: Option<ShaderPass>,
    post: Option<ShaderPass>,
    offscreen: Option<OffscreenTarget>,
    animate: bool,
    started: Instant,
}

const VERTEX_HEADER: &str = "\
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    let x = f32((idx << 1u) & 2u);
    let y = f32(idx & 2u);
    let uv = vec2<f32>(x, y);
    let ndc = vec2<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0);
    return VsOut(vec4<f32>(ndc, 0.0, 1.0), uv);
}
";

const PARAMS_STRUCT: &str = "\
struct ShaderParams {
    resolution: vec2<f32>,
    time: f32,
    opacity: f32,
    background: vec4<f32>,
}
@group(0) @binding(0) var<uniform> params: ShaderParams;
";

const POST_BINDINGS: &str = "\
@group(0) @binding(1) var screen_tex: texture_2d<f32>;
@group(0) @binding(2) var screen_samp: sampler;
";

fn assemble_source(user: &str, post: bool) -> String {
    let mut full = String::new();
    if !user.contains("@group(0)") {
        full.push_str(PARAMS_STRUCT);
        if post {
            full.push_str(POST_BINDINGS);
        }
    }
    if !user.contains("@vertex") {
        full.push_str(VERTEX_HEADER);
    }
    full.push_str(user);
    full
}

fn find_entry(module: &naga::Module, stage: ShaderStage) -> Option<String> {
    module
        .entry_points
        .iter()
        .find(|e| e.stage == stage)
        .map(|e| e.name.clone())
}

fn prepare_shader(user: &str, post: bool) -> Result<PreparedShader, String> {
    let wgsl = assemble_source(user, post);
    let module = naga::front::wgsl::parse_str(&wgsl).map_err(|e| e.emit_to_string(&wgsl))?;
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .map_err(|e| e.to_string())?;
    let vs_entry = find_entry(&module, ShaderStage::Vertex)
        .ok_or_else(|| "WGSL: отсутствует @vertex".to_owned())?;
    let fs_entry = find_entry(&module, ShaderStage::Fragment)
        .ok_or_else(|| "WGSL: отсутствует @fragment".to_owned())?;
    let uses_time = user.contains(".time") || user.contains("params.time");
    Ok(PreparedShader {
        wgsl,
        vs_entry,
        fs_entry,
        uses_time,
    })
}

/// Проверяет пользовательский WGSL-шейдер без видеокарты (`post`: доступ к `screen_tex`).
pub fn validate_wgsl(source: &str, post: bool) -> Result<(), String> {
    prepare_shader(source, post).map(|_| ())
}

fn bind_layout(device: &wgpu::Device, post: bool) -> wgpu::BindGroupLayout {
    let mut entries = vec![wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }];
    if post {
        entries.push(texture_entry(1));
        entries.push(sampler_entry(2));
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("custom_shader_bgl"),
        entries: &entries,
    })
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn build_pass(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    source: &str,
    post: bool,
    params: &wgpu::Buffer,
) -> Result<ShaderPass, String> {
    let prep = prepare_shader(source, post)?;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(if post { "post_wgsl" } else { "bg_wgsl" }),
        source: wgpu::ShaderSource::Wgsl(prep.wgsl.as_str().into()),
    });
    let layout = bind_layout(device, post);
    let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("custom_shader_layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = create_pass_pipeline(device, format, &module, &pipe_layout, &prep, post);
    let group = (!post).then(|| bg_bind_group(device, &layout, params));
    Ok(ShaderPass {
        pipeline,
        layout,
        group,
        uses_time: prep.uses_time,
    })
}

fn pass_vertex<'a>(module: &'a wgpu::ShaderModule, entry: &'a str) -> wgpu::VertexState<'a> {
    wgpu::VertexState {
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        buffers: &[],
    }
}

fn pass_targets(format: wgpu::TextureFormat, post: bool) -> [Option<wgpu::ColorTargetState>; 1] {
    let blend = match post {
        true => wgpu::BlendState::REPLACE,
        false => wgpu::BlendState::ALPHA_BLENDING,
    };
    [Some(wgpu::ColorTargetState {
        format,
        blend: Some(blend),
        write_mask: wgpu::ColorWrites::ALL,
    })]
}

fn create_pass_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    module: &wgpu::ShaderModule,
    pipe_layout: &wgpu::PipelineLayout,
    prep: &PreparedShader,
    post: bool,
) -> wgpu::RenderPipeline {
    let targets = pass_targets(format, post);
    let fragment = wgpu::FragmentState {
        module,
        entry_point: Some(&prep.fs_entry),
        compilation_options: Default::default(),
        targets: &targets,
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("custom_shader"),
        layout: Some(pipe_layout),
        vertex: pass_vertex(module, &prep.vs_entry),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(fragment),
        multiview_mask: None,
        cache: None,
    })
}

fn bg_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bg_shader_group"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: params.as_entire_binding(),
        }],
    })
}

fn post_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    params: &wgpu::Buffer,
    view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post_shader_group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn create_offscreen(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    post: &ShaderPass,
    params: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
) -> OffscreenTarget {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shader_offscreen"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let group = post_bind_group(device, &post.layout, params, &view, sampler);
    OffscreenTarget {
        view,
        group,
        width: width.max(1),
        height: height.max(1),
        format,
    }
}

impl CustomShaders {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shader_params"),
            size: size_of::<ShaderParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            params,
            sampler,
            bg: None,
            post: None,
            offscreen: None,
            animate: false,
            started: Instant::now(),
        }
    }

    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        post_wgsl: Option<&str>,
        bg_wgsl: Option<&str>,
        animate: bool,
    ) -> Result<(), String> {
        self.offscreen = None;
        self.post = post_wgsl
            .map(|s| build_pass(device, format, s, true, &self.params))
            .transpose()?;
        self.bg = bg_wgsl
            .map(|s| build_pass(device, format, s, false, &self.params))
            .transpose()?;
        self.animate = animate;
        Ok(())
    }

    pub(crate) fn has_bg(&self) -> bool {
        self.bg.is_some()
    }

    pub(crate) fn has_post(&self) -> bool {
        self.post.is_some()
    }

    pub(crate) fn is_animated(&self) -> bool {
        self.animate
            || self.bg.as_ref().is_some_and(|p| p.uses_time)
            || self.post.as_ref().is_some_and(|p| p.uses_time)
    }

    pub(crate) fn upload_params(
        &self,
        queue: &wgpu::Queue,
        size: (u32, u32),
        background: u32,
        opacity: f32,
    ) {
        if self.bg.is_none() && self.post.is_none() {
            return;
        }
        let ch = |shift: u32| f32::from(((background >> shift) & 0xff) as u8) / 255.0;
        let data = ShaderParams {
            resolution: [size.0 as f32, size.1 as f32],
            time: self.started.elapsed().as_secs_f32(),
            opacity,
            background: [ch(16), ch(8), ch(0), opacity],
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&data));
    }

    pub(crate) fn ensure_offscreen(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) {
        let Some(post) = self.post.as_ref() else {
            return;
        };
        let stale = self.offscreen.as_ref().is_none_or(|t| {
            t.width != width.max(1) || t.height != height.max(1) || t.format != format
        });
        if stale {
            let off = create_offscreen(
                device,
                width,
                height,
                format,
                post,
                &self.params,
                &self.sampler,
            );
            self.offscreen = Some(off);
        }
    }

    pub(crate) fn offscreen_view(&self) -> Option<&wgpu::TextureView> {
        self.offscreen.as_ref().map(|t| &t.view)
    }

    pub(crate) fn draw_bg(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(bg) = &self.bg else { return };
        let Some(group) = &bg.group else { return };
        pass.set_pipeline(&bg.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub(crate) fn draw_post(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(post) = &self.post else { return };
        let Some(off) = &self.offscreen else { return };
        pass.set_pipeline(&post.pipeline);
        pass.set_bind_group(0, &off.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
