//! Поверхность окна, устройство и вывод кадра.

#[cfg(feature = "gpu")]
use dimaster_i18n::t;
use dimaster_i18n::{tr, trf};
use std::fmt;

use dimaster_font::FontSystem;
use dimaster_grid::Terminal;

use crate::backend::cpu::Cpu;
#[cfg(feature = "gpu")]
use crate::backend::gpu::custom_shader::CustomShaders;
#[cfg(feature = "gpu")]
use crate::backend::gpu::pipeline::Pipeline;
#[cfg(feature = "gpu")]
use crate::backend::gpu::textures::Textures;
use crate::scene::Scene;
use crate::scene::appearance::Appearance;
#[cfg(feature = "gpu")]
use crate::scene::frame::Quad;
use crate::scene::frame::Viewport;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

/// Ошибка инициализации графики.
#[derive(Debug)]
pub struct RenderError(String);

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let values = [("error", self.0.as_str())];
        f.write_str(&trf(
            "не удалось инициализировать графику: {error}",
            &values,
        ))
    }
}

impl std::error::Error for RenderError {}

pub(crate) fn fail(error: impl fmt::Display) -> RenderError {
    RenderError(error.to_string())
}

/// Устройство и поверхность видеокарты.
#[cfg(feature = "gpu")]
struct Gpu {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: Pipeline,
    shaders: CustomShaders,
    textures: Textures,
    instances: wgpu::Buffer,
    scratch: Vec<Quad>,
}

#[cfg(feature = "gpu")]
impl Gpu {
    /// `target` — окно; wgpu сам выберет Vulkan или запасной OpenGL.
    fn new(
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
    ) -> Result<Self, RenderError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            // терминалу хватает встроенной графики, батарея важнее
            power_preference: wgpu::PowerPreference::LowPower,
            ..Default::default()
        }))
        .map_err(fail)?;
        log::info!(
            "{}",
            t!(
                "Графический адаптер: {adapter}",
                adapter = format!("{:?}", adapter.get_info())
            )
        );
        let descriptor = wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            // терминалу не нужны крупные запасы видеопамяти впрок
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&descriptor)).map_err(fail)?;
        let config = configure(&adapter, &surface, size)?;
        surface.configure(&device, &config);
        Ok(Self::assemble(surface, device, queue, config))
    }

    fn assemble(
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        let pipeline = Pipeline::new(&device, config.format);
        let shaders = CustomShaders::new(&device);
        let instances = instance_buffer(&device, 4096);
        Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            shaders,
            textures: Textures::default(),
            instances,
            scratch: Vec::new(),
        }
    }

    fn upload(&mut self, scene: &Scene) {
        let screen = [
            self.config.width as f32,
            self.config.height as f32,
            0.0,
            0.0,
        ];
        self.queue
            .write_buffer(&self.pipeline.screen, 0, bytemuck::cast_slice(&screen));
        self.write_instances(scene);
        let (device, queue) = (&self.device, &self.queue);
        self.textures
            .prepare(device, queue, &self.pipeline, &scene.images.quads);
    }

    // порядок в буфере: текст, картинки (обои первыми), панели
    fn write_instances(&mut self, scene: &Scene) {
        self.scratch.clear();
        self.scratch.extend_from_slice(&scene.quads);
        self.scratch
            .extend(scene.images.quads.iter().map(|i| i.quad));
        self.scratch.extend_from_slice(&scene.overlay);
        let needed = self.scratch.len().next_power_of_two().max(4096);
        let bytes = size_of_val(self.scratch.as_slice()) as u64;
        let current = self.instances.size();
        if current < bytes || (current > (needed * size_of::<Quad>()) as u64 * 4) {
            self.instances = instance_buffer(&self.device, needed);
        }
        self.queue
            .write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.scratch));
    }

    fn draw_images(
        &self,
        scene: &Scene,
        pass: &mut wgpu::RenderPass<'_>,
        which: std::ops::Range<usize>,
    ) {
        let first = scene.quads.len();
        for index in which {
            if let Some(bindings) = self.textures.get(&scene.images.quads[index]) {
                let at = (first + index) as u32;
                pass.set_bind_group(0, bindings, &[]);
                pass.draw(0..4, at..at + 1);
            }
        }
    }

    // обои, текст, картинки программ, панели
    fn draw_layers(&self, scene: &Scene, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline.pipeline);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        self.draw_images(scene, pass, 0..scene.wallpaper);
        pass.set_bind_group(0, &self.pipeline.bindings, &[]);
        pass.draw(0..4, 0..scene.quads.len() as u32);
        self.draw_images(scene, pass, scene.wallpaper..scene.images.quads.len());
        let start = (scene.quads.len() + scene.images.quads.len()) as u32;
        pass.set_bind_group(0, &self.pipeline.bindings, &[]);
        pass.draw(0..4, start..start + scene.overlay.len() as u32);
    }

    fn present(&mut self, scene: &Scene) -> bool {
        use wgpu::CurrentSurfaceTexture as Current;
        let frame = match self.surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => frame,
            Current::Outdated | Current::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            // свёрнутое окно придёт в себя по событию от оконной системы
            _ => return true,
        };
        self.shaders.upload_params(
            &self.queue,
            (self.config.width, self.config.height),
            scene.background,
            scene.look.opacity,
        );
        self.shaders.ensure_offscreen(
            &self.device,
            self.config.width,
            self.config.height,
            self.config.format,
        );
        self.submit(scene, &frame.texture.create_view(&Default::default()));
        self.queue.present(frame);
        true
    }

    fn submit(&self, scene: &Scene, frame_view: &wgpu::TextureView) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let (color, opacity) = (scene.background, scene.look.opacity);
        let target = self.shaders.offscreen_view().unwrap_or(frame_view);
        if self.shaders.has_bg() {
            let mut bg = begin_pass(&mut encoder, target, Some((color, opacity)));
            self.shaders.draw_bg(&mut bg);
        }
        {
            let clear = (!self.shaders.has_bg()).then_some((color, opacity));
            let mut pass = begin_pass(&mut encoder, target, clear);
            self.draw_layers(scene, &mut pass);
        }
        if self.shaders.has_post() {
            let mut post = begin_pass(&mut encoder, frame_view, Some((0, 0.0)));
            self.shaders.draw_post(&mut post);
        }
        self.queue.submit([encoder.finish()]);
    }
}

enum Backend {
    #[cfg(feature = "gpu")]
    Gpu(Box<Gpu>),
    Cpu(Cpu),
}

/// Рисует терминал в окне.
pub struct Renderer {
    scene: Scene,
    backend: Backend,
}

impl Renderer {
    /// `target` — окно; wgpu сам выберет Vulkan или запасной OpenGL.
    #[cfg(feature = "gpu")]
    pub fn gpu<D, W>(display: D, window: W, size: (u32, u32)) -> Result<Self, RenderError>
    where
        D: HasDisplayHandle + Clone + Send + Sync + std::fmt::Debug + 'static,
        W: HasWindowHandle + Clone + Send + Sync + wgpu::rwh::HasDisplayHandle + 'static,
    {
        if std::env::var_os("WGPU_BACKEND").is_none() {
            match Self::gpu_with(
                display.clone(),
                window.clone(),
                size,
                wgpu::Backends::VULKAN,
            ) {
                Ok(r) => return Ok(r),
                Err(e) => log::warn!("Vulkan недоступен, пробуем OpenGL: {e}"),
            }
        }
        Self::gpu_with(display, window, size, wgpu::Backends::all())
    }

    #[cfg(feature = "gpu")]
    fn gpu_with<D, W>(
        display: D,
        window: W,
        size: (u32, u32),
        backends: wgpu::Backends,
    ) -> Result<Self, RenderError>
    where
        D: HasDisplayHandle + Send + Sync + std::fmt::Debug + 'static,
        W: HasWindowHandle + Send + Sync + wgpu::rwh::HasDisplayHandle + 'static,
    {
        let mut descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display));
        descriptor.backends &= backends;
        let instance = wgpu::Instance::new(descriptor);
        let surface = instance.create_surface(window).map_err(fail)?;
        let gpu = Gpu::new(instance, surface, size)?;
        Ok(Self::with(Backend::Gpu(Box::new(gpu))))
    }

    /// Доступен ли GPU-бэкенд в текущей сборке.
    pub const fn has_gpu() -> bool {
        cfg!(feature = "gpu")
    }

    /// Используется ли сейчас GPU-бэкенд.
    pub fn is_gpu(&self) -> bool {
        #[cfg(feature = "gpu")]
        {
            matches!(self.backend, Backend::Gpu(_))
        }
        #[cfg(not(feature = "gpu"))]
        {
            false
        }
    }

    /// Рендер процессором: меньше памяти, но без прозрачности окна.
    pub fn cpu<D, W>(display: D, window: W, size: (u32, u32)) -> Result<Self, RenderError>
    where
        D: HasDisplayHandle + Clone + 'static,
        W: HasWindowHandle + Clone + 'static,
    {
        Ok(Self::with(Backend::Cpu(Cpu::new(display, window, size)?)))
    }

    fn with(backend: Backend) -> Self {
        Self {
            scene: Scene::default(),
            backend,
        }
    }

    /// Изменяет размер поверхности вывода и переконфигурирует бэкенд.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        match &mut self.backend {
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) => {
                gpu.config.width = width;
                gpu.config.height = height;
                gpu.surface.configure(&gpu.device, &gpu.config);
            }
            Backend::Cpu(cpu) => cpu.resize((width, height)),
        }
    }

    /// Применяет параметры внешнего вида и при необходимости пересоздаёт атлас глифов.
    pub fn set_appearance(&mut self, look: Appearance) {
        let next_side = look.atlas_size.clamp(256, 8192);
        #[cfg(feature = "gpu")]
        let next_side = match &self.backend {
            Backend::Gpu(gpu) => next_side.min(gpu.device.limits().max_texture_dimension_2d),
            Backend::Cpu(_) => next_side,
        };
        crate::text::atlas::init_atlas_size(next_side);
        match &mut self.backend {
            Backend::Cpu(cpu) => {
                if cpu.ensure_atlas_size(next_side as usize) {
                    self.scene.atlas.clear();
                }
            }
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) => {
                if gpu.pipeline.ensure_atlas_size(&gpu.device, next_side) {
                    self.scene.atlas.clear();
                }
            }
        }
        self.scene.look = look;
    }

    /// Загружает пользовательские WGSL-шейдеры (`shader` и `shader_bg`).
    pub fn set_shaders(
        &mut self,
        post: Option<&str>,
        bg: Option<&str>,
        animate: bool,
    ) -> Result<(), String> {
        match &mut self.backend {
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) => {
                let format = gpu.config.format;
                gpu.shaders.set(&gpu.device, format, post, bg, animate)
            }
            Backend::Cpu(_) => {
                let _ = animate;
                if post.is_some() || bg.is_some() {
                    log::warn!(
                        "{}",
                        tr("Пользовательские WGSL-шейдеры работают только с renderer = gpu")
                    );
                }
                Ok(())
            }
        }
    }

    /// Сбрасывает глифы после смены кегля.
    pub fn reset_glyphs(&mut self) {
        self.scene.atlas.clear();
    }

    /// Через сколько перерисовать из-за анимации; `None` — анимаций не видно.
    pub fn next_frame(&self) -> Option<std::time::Duration> {
        let img = self.scene.images.next_frame;
        let shader = match &self.backend {
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) if gpu.shaders.is_animated() => {
                Some(dimaster_limits::MIN_WAKE_MS.millis())
            }
            _ => None,
        };
        [img, shader].into_iter().flatten().min()
    }

    /// Собирает кадр из состояния терминала; после этого он больше не нужен.
    pub fn prepare(&mut self, term: &Terminal, fonts: &mut FontSystem, view: Viewport<'_>) {
        let (width, height) = match &self.backend {
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) => (gpu.config.width, gpu.config.height),
            Backend::Cpu(cpu) => cpu.size,
        };
        let window = [width as f32, height as f32];
        self.scene.compose(term, fonts, view, window);
        for upload in self.scene.atlas.uploads.drain(..) {
            match &mut self.backend {
                #[cfg(feature = "gpu")]
                Backend::Gpu(gpu) => gpu.pipeline.upload(&gpu.queue, &upload),
                Backend::Cpu(cpu) => cpu.upload(&upload),
            }
        }
        #[cfg(feature = "gpu")]
        if let Backend::Gpu(gpu) = &mut self.backend {
            gpu.upload(&self.scene);
        }
    }

    /// Подключает или отключает пользовательский рендерер для CPU-бэкенда.
    pub fn set_custom_renderer(
        &mut self,
        custom: Option<Box<dyn crate::backend::cpu::lua_renderer::CustomFrameRenderer>>,
    ) {
        match &mut self.backend {
            Backend::Cpu(cpu) => cpu.set_custom(custom),
            #[cfg(feature = "gpu")]
            Backend::Gpu(_) => {}
        }
    }

    /// Показывает собранный кадр; может ждать монитор, поэтому терминал уже
    /// должен быть отпущен. `false` — кадр пропущен, нужно запросить снова.
    pub fn present(&mut self) -> bool {
        match &mut self.backend {
            #[cfg(feature = "gpu")]
            Backend::Gpu(gpu) => gpu.present(&self.scene),
            Backend::Cpu(cpu) => cpu.present(&self.scene),
        }
    }
}

#[cfg(feature = "gpu")]
fn begin_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    clear: Option<(u32, f32)>,
) -> wgpu::RenderPass<'a> {
    let load = match clear {
        Some((background, opacity)) => {
            // поверхность ждёт цвет, уже умноженный на альфу
            let alpha = f64::from(opacity);
            let ch = |shift: u32| f64::from((background >> shift) & 0xff) / 255.0 * alpha;
            wgpu::LoadOp::Clear(wgpu::Color {
                r: ch(16),
                g: ch(8),
                b: ch(0),
                a: alpha,
            })
        }
        None => wgpu::LoadOp::Load,
    };
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

#[cfg(feature = "gpu")]
fn configure(
    adapter: &wgpu::Adapter,
    surface: &wgpu::Surface<'_>,
    (width, height): (u32, u32),
) -> Result<wgpu::SurfaceConfiguration, RenderError> {
    let mut config = surface
        .get_default_config(adapter, width.max(1), height.max(1))
        .ok_or_else(|| fail(tr("поверхность не поддерживается адаптером")))?;
    // не-sRGB формат: цвета и сглаживание выглядят как в привычных терминалах
    config.format = config.format.remove_srgb_suffix();
    // без этого режима композитор игнорирует прозрачность
    let modes = surface.get_capabilities(adapter).alpha_modes;
    if modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
        config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
    }
    // минимальная задержка ввода
    config.desired_maximum_frame_latency = 1;
    Ok(config)
}

#[cfg(feature = "gpu")]
fn instance_buffer(device: &wgpu::Device, quads: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("quads"),
        size: (quads * size_of::<Quad>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
