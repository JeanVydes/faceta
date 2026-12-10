//! Offscreen GPU rasterization through Vello on a wgpu device.
//!
//! The device is created without a window, so the renderer runs in headless
//! tests and CI. Rendering a scene produces a [`Capture`] that tests can
//! compare pixel by pixel.

use faceta_core::identity::NodeId;
use faceta_core::runtime::Snapshot;
use faceta_core::view::LayoutResult;
use faceta_style::Color;
use faceta_style::Length;
use vello::{
    AaConfig, Glyph, RenderParams, Renderer, RendererOptions, Scene,
    kurbo::{Affine, Rect, RoundedRect},
    peniko::{Color as PenikoColor, Fill},
    wgpu,
};

use super::{Capture, Painted, Shape, TextRun, paint_boxes};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// A wgpu device with a Vello renderer and an optional window surface.
///
/// Without a surface it renders offscreen into a texture, which is what
/// headless tests use. With a surface it presents to a window.
pub struct GpuRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    last: FrameTiming,
    present_target: Option<PresentTarget>,
}

struct PresentTarget {
    size: (u32, u32),
    format: wgpu::TextureFormat,
    view: wgpu::TextureView,
    blitter: wgpu::util::TextureBlitter,
}

/// Wall-clock and GPU cost of the last rendered frame.
///
/// The wall time is always available. The GPU time is only filled in when the
/// `gpu-timing` feature is enabled, because timer queries need extra device
/// features that not every adapter supports.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameTiming {
    /// Time from scene submission to the end of the CPU-side call.
    pub cpu: std::time::Duration,
    /// GPU execution time, when timer queries are enabled and supported.
    pub gpu: Option<std::time::Duration>,
}

/// Picks the surface format a Vello frame is presented through.
///
/// Vello produces sRGB-encoded bytes in an `Rgba8Unorm` texture, so a plain
/// (non-sRGB) target shows them unchanged. An sRGB target would treat them as
/// linear and encode them again, which is what makes window colors look
/// washed out compared with an offscreen capture. The first non-sRGB format is
/// therefore preferred, and the first offered format is the fallback.
pub fn present_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    formats
        .iter()
        .find(|format| !format.is_srgb())
        .or_else(|| formats.first())
        .copied()
}

impl GpuRenderer {
    /// Creates an offscreen device and renderer.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::NoAdapter`] when no GPU or software adapter is
    /// available, and [`RenderError::Init`] when the renderer cannot be built.
    pub fn new() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::default();
        Self::from_instance(&instance, None)
    }

    /// Creates a device and configures a surface for a window.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::NoAdapter`] when no adapter supports the
    /// surface, [`RenderError::Init`] when the device cannot be created, and
    /// [`RenderError::ZeroSize`] for a zero-extent window.
    pub fn attach(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::ZeroSize);
        }
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(target)
            .map_err(|error| RenderError::Init(error.to_string()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|_| RenderError::NoAdapter)?;
        let capabilities = surface.get_capabilities(&adapter);
        let mut renderer = Self::from_instance(&instance, Some(&surface))?;
        let format = present_format(&capabilities.formats).ok_or(RenderError::NoAdapter)?;
        // Vello writes sRGB-encoded bytes into an `Rgba8Unorm` texture. When the
        // surface only offers the sRGB variant of that format, blitting through
        // it would encode the bytes a second time and wash the colors out, so
        // the plain variant is added as a view format where the adapter allows
        // it.
        let plain = format.remove_srgb_suffix();
        let view_formats = if format.is_srgb()
            && capabilities.formats.contains(&plain)
            && adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS)
        {
            vec![plain]
        } else {
            Vec::new()
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            // Mailbox shows the newest frame as soon as it is ready, which
            // keeps input responsive; Fifo is the fallback everywhere else.
            present_mode: if capabilities
                .present_modes
                .contains(&wgpu::PresentMode::Mailbox)
            {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::Fifo
            },
            alpha_mode: capabilities
                .alpha_modes
                .first()
                .copied()
                .unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats,
            // One frame in flight keeps the picture close to the input.
            desired_maximum_frame_latency: 1,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&renderer.device, &config);
        renderer.surface = Some((surface, config));
        Ok(renderer)
    }

    fn from_instance(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, RenderError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: surface,
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|_| RenderError::NoAdapter)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("faceta-render"),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|error| RenderError::Init(error.to_string()))?;
        let renderer = Renderer::new(&device, RendererOptions::default())
            .map_err(|error| RenderError::Init(error.to_string()))?;
        Ok(Self {
            device,
            queue,
            renderer,
            surface: None,
            last: FrameTiming::default(),
            present_target: None,
        })
    }

    /// Returns the timing of the last rendered frame.
    pub fn last_timing(&self) -> FrameTiming {
        self.last
    }

    fn record(&mut self, started: std::time::Instant) {
        let gpu = self.gpu_time();
        self.last = FrameTiming {
            cpu: started.elapsed(),
            gpu,
        };
    }

    #[cfg(feature = "gpu-timing")]
    fn gpu_time(&mut self) -> Option<std::time::Duration> {
        // Vello instruments its own passes; the profiler resolves them after
        // the submission.
        self.renderer.profile_result.take().and_then(|results| {
            // Timings are in microseconds; a query that was not resolved is
            // absent rather than zero.
            let total: f64 = results
                .iter()
                .filter_map(|result| result.time.as_ref())
                .map(|time| time.end - time.start)
                .sum();
            (total > 0.0).then(|| std::time::Duration::from_secs_f64(total / 1000.0))
        })
    }

    #[cfg(not(feature = "gpu-timing"))]
    fn gpu_time(&mut self) -> Option<std::time::Duration> {
        None
    }

    /// Resizes the configured surface after a window resize.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if let Some((surface, config)) = self.surface.as_mut() {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
        }
    }

    /// Renders a scene to the surface and presents it.
    ///
    /// Vello rasterizes into an RGBA8 texture, which is then blitted to the
    /// surface's own format. A skipped frame is not an error: the surface may
    /// be occluded or between configurations, and the next redraw retries.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::NoSurface`] when nothing is attached and
    /// [`RenderError::Init`] when rasterization or presentation fails.
    pub fn present(&mut self, scene: &Scene) -> Result<(), RenderError> {
        let started = std::time::Instant::now();
        let Some((surface, config)) = self.surface.as_ref() else {
            return Err(RenderError::NoSurface);
        };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&self.device, config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Lost => return Err(RenderError::NoSurface),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err(RenderError::Init("surface validation error".to_owned()));
            }
        };

        let plain = config.format.remove_srgb_suffix();
        let has_plain = config.view_formats.contains(&plain);
        let target_format = if has_plain { plain } else { config.format };
        let size = (config.width, config.height);
        if self
            .present_target
            .as_ref()
            .is_none_or(|target| target.size != size || target.format != target_format)
        {
            let target = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("faceta-render present target"),
                size: wgpu::Extent3d {
                    width: config.width,
                    height: config.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });

            self.present_target = Some(PresentTarget {
                size,
                format: target_format,
                view: target.create_view(&wgpu::TextureViewDescriptor::default()),
                blitter: wgpu::util::TextureBlitter::new(&self.device, target_format),
            });
        }
        let Some(target) = &self.present_target else {
            return Err(RenderError::NoSurface);
        };
        self.renderer
            .render_to_texture(
                &self.device,
                &self.queue,
                scene,
                &target.view,
                &RenderParams {
                    base_color: PenikoColor::WHITE,
                    width: config.width,
                    height: config.height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .map_err(|error| RenderError::Init(error.to_string()))?;

        let frame_view = if has_plain {
            frame.texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(plain),
                ..wgpu::TextureViewDescriptor::default()
            })
        } else {
            frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("faceta-render blit"),
            });
        target
            .blitter
            .copy(&self.device, &mut encoder, &target.view, &frame_view);
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        self.record(started);
        Ok(())
    }

    /// Paints a projection and captures the result.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::ZeroSize`] for an empty target and
    /// [`RenderError::Init`] when rasterization fails.
    pub fn capture(
        &mut self,
        snapshot: &Snapshot,
        layout: &LayoutResult<NodeId>,
        size: (u32, u32),
    ) -> Result<(Capture, Vec<Painted>), RenderError> {
        self.capture_with(snapshot, layout, size, &[])
    }

    /// Paints a projection plus text runs and captures the result.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::ZeroSize`] for an empty target and
    /// [`RenderError::Init`] when rasterization fails.
    pub fn capture_with(
        &mut self,
        snapshot: &Snapshot,
        layout: &LayoutResult<NodeId>,
        size: (u32, u32),
        text: &[TextRun],
    ) -> Result<(Capture, Vec<Painted>), RenderError> {
        self.capture_scene(snapshot, layout, size, text, &[])
    }

    /// Paints a projection with text and vector shapes.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::ZeroSize`] for an empty target and
    /// [`RenderError::Init`] when rasterization fails.
    pub fn capture_scene(
        &mut self,
        snapshot: &Snapshot,
        layout: &LayoutResult<NodeId>,
        size: (u32, u32),
        text: &[TextRun],
        shapes: &[Shape],
    ) -> Result<(Capture, Vec<Painted>), RenderError> {
        self.capture_custom(snapshot, layout, size, text, shapes, &[])
    }

    /// Paints a projection with text, vector shapes, and extra painted boxes.
    ///
    /// The extra boxes are appended after the projection, so a test can render
    /// a style that no node declares yet.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError::ZeroSize`] for an empty target and
    /// [`RenderError::Init`] when rasterization fails.
    pub fn capture_custom(
        &mut self,
        snapshot: &Snapshot,
        layout: &LayoutResult<NodeId>,
        size: (u32, u32),
        text: &[TextRun],
        shapes: &[Shape],
        extra: &[Painted],
    ) -> Result<(Capture, Vec<Painted>), RenderError> {
        let (width, height) = size;
        if width == 0 || height == 0 {
            return Err(RenderError::ZeroSize);
        }
        let mut painted = paint_boxes(snapshot, layout);
        painted.extend_from_slice(extra);
        let mut scene = scene(&painted);
        // Text and shapes are clipped to the innermost box that contains them,
        // so a long label never spills past its card.
        for run in text {
            clipped(
                &mut scene,
                &painted,
                (run.origin.0, run.origin.1),
                |scene| {
                    draw_text(scene, run);
                },
            );
        }
        for shape in shapes {
            draw_shape(&mut scene, shape);
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("faceta-render target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render_to_texture(
                &self.device,
                &self.queue,
                &scene,
                &view,
                &RenderParams {
                    base_color: PenikoColor::WHITE,
                    width,
                    height,
                    antialiasing_method: AaConfig::Area,
                },
            )
            .map_err(|error| RenderError::Init(error.to_string()))?;

        // Texture-to-buffer copies require 256-byte row alignment.
        const ALIGN: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let unpadded = width * 4;
        let bytes_per_row = unpadded.div_ceil(ALIGN) * ALIGN;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("faceta-render readback"),
            size: u64::from(bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("faceta-render copy"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        receiver
            .recv()
            .map_err(|_| RenderError::Init("readback did not complete".to_owned()))?
            .map_err(|error| RenderError::Init(error.to_string()))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| RenderError::Init(error.to_string()))?;
        // Strip the row padding so the capture is tightly packed RGBA8.
        let mut pixels = Vec::with_capacity((unpadded * height) as usize);
        for row in 0..height {
            let start = (row * bytes_per_row) as usize;
            let end = start + unpadded as usize;
            if let Some(line) = mapped.get(start..end) {
                pixels.extend_from_slice(line);
            }
        }
        drop(mapped);
        buffer.unmap();

        Ok((
            Capture {
                width,
                height,
                pixels,
            },
            painted,
        ))
    }
}

/// Builds a scene from painted boxes.
pub fn scene(painted: &[Painted]) -> Scene {
    let mut scene = Scene::new();
    for box_ in painted {
        for shadow in &box_.shadows {
            draw_shadow(&mut scene, box_, *shadow);
        }
        let rect = Rect::new(
            f64::from(box_.bounds.x),
            f64::from(box_.bounds.y),
            f64::from(box_.bounds.x) + f64::from(box_.bounds.size.width.get()),
            f64::from(box_.bounds.y) + f64::from(box_.bounds.size.height.get()),
        );
        let radius = f64::from(box_.radius.left.get());
        if let Some(gradient) = &box_.gradient {
            draw_gradient(&mut scene, box_, gradient, radius);
        } else if let Some(background) = box_.background {
            let brush = brush(background, box_.opacity);
            if radius > 0.0 {
                scene.fill(
                    Fill::NonZero,
                    Affine::IDENTITY,
                    brush,
                    None,
                    &RoundedRect::from_rect(rect, radius),
                );
            } else {
                scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &rect);
            }
        }
        if let Some(border) = box_.border {
            draw_border(&mut scene, box_, border, rect, radius);
        }
    }
    scene
}

/// Strokes a border, honoring per-side widths.
///
/// A uniform border follows the rounded outline. When only some sides are
/// stroked, each one is drawn as its own edge, so `border-top` paints a single
/// line instead of a full rectangle.
fn draw_border(
    scene: &mut Scene,
    box_: &Painted,
    border: faceta_style::Border,
    rect: Rect,
    radius: f64,
) {
    let widths = border.width;
    let uniform =
        widths.left == widths.right && widths.top == widths.bottom && widths.left == widths.top;
    let brush = brush(border.color, box_.opacity);
    if uniform {
        let stroke = vello::kurbo::Stroke::new(f64::from(widths.left.get()));
        if radius > 0.0 {
            scene.stroke(
                &stroke,
                Affine::IDENTITY,
                brush,
                None,
                &RoundedRect::from_rect(rect, radius),
            );
        } else {
            scene.stroke(&stroke, Affine::IDENTITY, brush, None, &rect);
        }
        return;
    }
    let edges = [
        (
            widths.top.get(),
            Rect::new(
                rect.x0,
                rect.y0,
                rect.x1,
                rect.y0 + f64::from(widths.top.get()),
            ),
        ),
        (
            widths.bottom.get(),
            Rect::new(
                rect.x0,
                rect.y1 - f64::from(widths.bottom.get()),
                rect.x1,
                rect.y1,
            ),
        ),
        (
            widths.left.get(),
            Rect::new(
                rect.x0,
                rect.y0,
                rect.x0 + f64::from(widths.left.get()),
                rect.y1,
            ),
        ),
        (
            widths.right.get(),
            Rect::new(
                rect.x1 - f64::from(widths.right.get()),
                rect.y0,
                rect.x1,
                rect.y1,
            ),
        ),
    ];
    for (width, edge) in edges {
        if width <= 0.0 {
            continue;
        }
        scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &edge);
    }
}

fn brush(color: Color, opacity: f32) -> PenikoColor {
    let alpha = f32::from(color.alpha()) / 255.0 * opacity.clamp(0.0, 1.0);
    PenikoColor::from_rgba8(
        color.red(),
        color.green(),
        color.blue(),
        (alpha * 255.0).round() as u8,
    )
}

/// Converts a logical length to device pixels at unit scale.
pub fn pixels(length: Length) -> f64 {
    f64::from(length.get())
}

/// A render pass failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    /// No GPU or software adapter was available.
    #[error("no suitable GPU adapter is available")]
    NoAdapter,
    /// The device or renderer could not be initialized.
    #[error("renderer initialization failed: {0}")]
    Init(String),
    /// The target had a zero extent.
    #[error("the render target has a zero extent")]
    ZeroSize,
    /// No window surface is attached to this renderer.
    #[error("no surface is attached")]
    NoSurface,
}

/// Everything one frame draws, in paint order.
///
/// A presenter collects the boxes, the shaped text, and the vector shapes,
/// then hands them over once. Clipping text to the box that contains it is
/// part of composition, so an application never has to reason about it.
#[derive(Default)]
pub struct FrameScene<'a> {
    /// Boxes from the projection, in paint order.
    pub painted: &'a [Painted],
    /// Shaped text runs.
    pub text: &'a [TextRun],
    /// Vector shapes, such as icons and rings.
    pub shapes: &'a [Shape],
    /// Boxes drawn last, after text and shapes, such as a caret.
    pub over: &'a [Painted],
}

/// Composes one frame into a scene.
pub fn compose_frame(frame: &FrameScene<'_>) -> Scene {
    // Text and shapes are clipped to the innermost box that contains them, so
    // a long label never spills past its card.
    let mut composed = scene(frame.painted);
    for run in frame.text {
        clipped(
            &mut composed,
            frame.painted,
            (run.origin.0, run.origin.1),
            |scene| {
                draw_text(scene, run);
            },
        );
    }
    for shape in frame.shapes {
        draw_shape(&mut composed, shape);
    }
    composed.append(&scene(frame.over), None);
    composed
}

/// Appends one shaped text run to a scene.
pub fn draw_text(scene: &mut Scene, run: &TextRun) {
    let color = PenikoColor::from_rgba8(
        run.color.red(),
        run.color.green(),
        run.color.blue(),
        run.color.alpha(),
    );
    scene
        .draw_glyphs(&run.font)
        .font_size(run.size)
        .brush(color)
        .transform(Affine::translate((
            f64::from(run.origin.0),
            f64::from(run.origin.1),
        )))
        .draw(
            Fill::NonZero,
            run.glyphs.iter().map(|(id, x, y)| Glyph {
                id: u32::from(*id),
                x: *x,
                y: *y,
            }),
        );
}

/// Appends one vector shape to a scene.
pub fn draw_shape(scene: &mut Scene, shape: &Shape) {
    use vello::kurbo::BezPath;

    let mut path = BezPath::new();
    let (ox, oy) = (f64::from(shape.origin.0), f64::from(shape.origin.1));
    for (kind, values) in &shape.commands {
        match kind {
            0 => path.move_to((f64::from(values[0]) + ox, f64::from(values[1]) + oy)),
            1 => path.line_to((f64::from(values[0]) + ox, f64::from(values[1]) + oy)),
            2 => path.curve_to(
                (f64::from(values[0]) + ox, f64::from(values[1]) + oy),
                (f64::from(values[2]) + ox, f64::from(values[3]) + oy),
                (f64::from(values[4]) + ox, f64::from(values[5]) + oy),
            ),
            3 => path.close_path(),
            _ => {}
        }
    }
    let brush = PenikoColor::from_rgba8(
        shape.color.red(),
        shape.color.green(),
        shape.color.blue(),
        shape.color.alpha(),
    );
    if shape.stroke > 0.0 {
        scene.stroke(
            &vello::kurbo::Stroke::new(f64::from(shape.stroke)),
            Affine::IDENTITY,
            brush,
            None,
            &path,
        );
    } else {
        scene.fill(Fill::NonZero, Affine::IDENTITY, brush, None, &path);
    }
}

/// Runs `body` inside the clip of the smallest painted box containing a point.
///
/// When no box contains the point the body still runs unclipped: a label can
/// legitimately start at its parent's origin.
fn clipped(
    scene: &mut Scene,
    painted: &[Painted],
    point: (f32, f32),
    body: impl FnOnce(&mut Scene),
) {
    let clip = painted
        .iter()
        // Only boxes that actually clip participate: a text run sits inside
        // its own node's box, and clipping it to that box would cut the line
        // whenever the origin lands on the box's edge.
        .filter(|painted| {
            painted.clips
                && point.0 >= painted.bounds.x
                && point.1 >= painted.bounds.y
                && point.0 <= painted.bounds.x + painted.bounds.size.width.get()
                && point.1 <= painted.bounds.y + painted.bounds.size.height.get()
        })
        .min_by(|a, b| {
            let area = |p: &Painted| p.bounds.size.width.get() * p.bounds.size.height.get();
            area(a).total_cmp(&area(b))
        });
    if let Some(clip) = clip {
        let rect = Rect::new(
            f64::from(clip.bounds.x),
            f64::from(clip.bounds.y),
            f64::from(clip.bounds.x + clip.bounds.size.width.get()),
            f64::from(clip.bounds.y + clip.bounds.size.height.get()),
        );
        scene.push_clip_layer(Fill::NonZero, Affine::IDENTITY, &rect);
        body(scene);
        scene.pop_layer();
    } else {
        body(scene);
    }
}

/// Paints a blurred shadow behind a box.
fn draw_shadow(scene: &mut Scene, box_: &Painted, shadow: faceta_style::Shadow) {
    let mut rect = Rect::new(
        f64::from(box_.bounds.x + shadow.x.get()),
        f64::from(box_.bounds.y + shadow.y.get()),
        f64::from(box_.bounds.x + shadow.x.get() + box_.bounds.size.width.get()),
        f64::from(box_.bounds.y + shadow.y.get() + box_.bounds.size.height.get()),
    );
    // A zero-size box still casts a visible shadow from its origin.
    rect = rect.abs();
    let color = PenikoColor::from_rgba8(
        shadow.color.red(),
        shadow.color.green(),
        shadow.color.blue(),
        shadow.color.alpha(),
    );
    scene.draw_blurred_rounded_rect(
        Affine::IDENTITY,
        rect,
        color,
        f64::from(box_.radius.left.get()),
        f64::from(shadow.blur.get()),
    );
}

/// Paints a gradient across a box using a real gradient brush.
///
/// The gradient is positioned in the box's own coordinates, so any angle,
/// stop count, and gradient kind is exact rather than approximated.
fn draw_gradient(
    scene: &mut Scene,
    box_: &Painted,
    gradient: &faceta_style::Gradient,
    radius: f64,
) {
    use vello::peniko::{
        ColorStop, ColorStops, Extend, Gradient as PenikoGradient, GradientKind as PenikoKind,
        LinearGradientPosition, RadialGradientPosition, SweepGradientPosition,
    };

    let mut stops = ColorStops::new();
    for stop in &gradient.stops {
        stops.push(ColorStop {
            offset: stop.at.clamp(0.0, 1.0),
            color: PenikoColor::from_rgba8(
                stop.color.red(),
                stop.color.green(),
                stop.color.blue(),
                stop.color.alpha(),
            )
            .into(),
        });
    }

    let (x, y) = (box_.bounds.x, box_.bounds.y);
    let (width, height) = (box_.bounds.size.width.get(), box_.bounds.size.height.get());
    let kind = match gradient.kind {
        faceta_style::GradientKind::Linear { angle } => {
            // A CSS angle: 0 points up, 90 right, 180 down. The gradient line
            // spans the box, so the projection of the box onto it is the
            // half-extent along that direction.
            let radians = angle.to_radians();
            let (sin, cos) = radians.sin_cos();
            let half = (width * sin.abs() + height * cos.abs()) / 2.0;
            let center = (x + width / 2.0, y + height / 2.0);
            // The CSS angle is clockwise from up, so x grows with sin.
            let direction = (sin, -cos);
            PenikoKind::Linear(LinearGradientPosition::new(
                (center.0 - direction.0 * half, center.1 - direction.1 * half),
                (center.0 + direction.0 * half, center.1 + direction.1 * half),
            ))
        }
        faceta_style::GradientKind::Radial { cx, cy, radius } => {
            let center = (x + width * cx, y + height * cy);
            let extent = width.min(height) * radius.max(0.01);
            PenikoKind::Radial(RadialGradientPosition::new(center, extent))
        }
        faceta_style::GradientKind::Conic { cx, cy, angle } => {
            let center = (x + width * cx, y + height * cy);
            PenikoKind::Sweep(SweepGradientPosition::new(
                center,
                angle.to_radians(),
                angle.to_radians() + std::f32::consts::TAU,
            ))
        }
        _ => return,
    };
    let brush = PenikoGradient {
        kind,
        extend: if gradient.repeating {
            Extend::Repeat
        } else {
            Extend::Pad
        },
        stops,
        ..PenikoGradient::default()
    };
    let rect = Rect::new(
        f64::from(x),
        f64::from(y),
        f64::from(x + width),
        f64::from(y + height),
    );
    if radius > 0.0 {
        scene.fill(
            Fill::NonZero,
            Affine::IDENTITY,
            &brush,
            None,
            &RoundedRect::from_rect(rect, radius),
        );
    } else {
        scene.fill(Fill::NonZero, Affine::IDENTITY, &brush, None, &rect);
    }
}
