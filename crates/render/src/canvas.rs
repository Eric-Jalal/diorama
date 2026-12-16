pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn open(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>) -> Result<Gpu, String> {
        pollster::block_on(async {
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: surface,
                    ..Default::default()
                })
                .await
                .map_err(|error| format!("no graphics adapter: {error}"))?;
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor { label: Some("diorama"), ..Default::default() })
                .await
                .map_err(|error| format!("no graphics device: {error}"))?;
            Ok(Gpu { adapter, device, queue })
        })
    }

    pub fn headless() -> Result<Gpu, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        Gpu::open(&instance, None)
    }
}

pub struct Target<'a> {
    pub color: &'a wgpu::TextureView,
    pub resolve: Option<&'a wgpu::TextureView>,
    pub depth: &'a wgpu::TextureView,
}

pub struct Canvas {
    pub size: [u32; 2],
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

impl Canvas {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2], samples: u32) -> Canvas {
        let size = size.map(|side| side.max(1));
        let layer = |format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        Canvas { size, color: (samples > 1).then(|| layer(format)), depth: layer(wgpu::TextureFormat::Depth32Float) }
    }

    pub fn target<'a>(&'a self, onto: &'a wgpu::TextureView) -> Target<'a> {
        match &self.color {
            Some(color) => Target { color, resolve: Some(onto), depth: &self.depth },
            None => Target { color: onto, resolve: None, depth: &self.depth },
        }
    }
}

pub struct Offscreen {
    pub canvas: Canvas,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Offscreen {
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

    pub fn new(device: &wgpu::Device, size: [u32; 2], samples: u32) -> Offscreen {
        let canvas = Canvas::new(device, Offscreen::FORMAT, size, samples);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d { width: canvas.size[0], height: canvas.size[1], depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Offscreen::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Offscreen { canvas, texture, view }
    }

    pub fn target(&self) -> Target<'_> {
        self.canvas.target(&self.view)
    }

    pub fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
        let [width, height] = self.canvas.size;
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (stride * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("the device answers");
        let mapped = buffer.get_mapped_range(..).expect("the readback is mapped");
        mapped.chunks(stride as usize).flat_map(|row| &row[..(width * 4) as usize]).copied().collect()
    }
}
