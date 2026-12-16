//! Short hands for the graphics calls the renderer makes over and over.

pub(crate) const LIT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const SHADE: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
pub(crate) const SAMPLES: u32 = 4;

const TYPES: &str = include_str!("shaders/types.wgsl");

pub(crate) fn sheet(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

pub(crate) fn uniform(device: &wgpu::Device, label: &str, size: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) const BLOCK: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};
pub(crate) const PICTURE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::D2,
    multisampled: false,
};
pub(crate) const SMOOTH: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
pub(crate) const COMPARE: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison);

pub(crate) const fn depths(multisampled: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled,
    }
}

/// A bind group layout whose bindings are numbered in the order given.
pub(crate) fn layout(
    device: &wgpu::Device,
    label: &str,
    entries: &[(wgpu::ShaderStages, wgpu::BindingType)],
) -> wgpu::BindGroupLayout {
    let entries: Vec<wgpu::BindGroupLayoutEntry> = entries
        .iter()
        .enumerate()
        .map(|(binding, &(visibility, ty))| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
}

pub(crate) fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = resources
        .iter()
        .enumerate()
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding: binding as u32, resource: resource.clone() })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

pub(crate) struct Depth {
    pub writes: bool,
    pub compare: wgpu::CompareFunction,
    pub bias: wgpu::DepthBiasState,
}

impl Depth {
    pub(crate) fn tested(writes: bool) -> Option<Depth> {
        let compare = if writes { wgpu::CompareFunction::Less } else { wgpu::CompareFunction::LessEqual };
        Some(Depth { writes, compare, bias: Default::default() })
    }
}

/// How one pipeline differs from the next. `sources` are joined after the shared types.
pub(crate) struct Recipe<'a> {
    pub label: &'a str,
    pub sources: &'a [&'a str],
    pub paints: Option<&'a str>,
    pub layout: &'a wgpu::BindGroupLayout,
    pub buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    pub onto: Option<wgpu::TextureFormat>,
    pub blend: Option<wgpu::BlendState>,
    pub depth: Option<Depth>,
    pub samples: u32,
    pub cull: Option<wgpu::Face>,
}

impl Recipe<'_> {
    pub(crate) fn build(self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let source = format!("{TYPES}\n{}", self.sources.join("\n"));
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(self.label),
            source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
        });
        if pollster::block_on(scope.pop()).is_some() {
            panic!("the {} shader does not compile:\n{}", self.label, complaints(&module, &source));
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.label),
            bind_group_layouts: &[Some(self.layout)],
            immediate_size: 0,
        });
        let targets = [self.onto.map(|format| wgpu::ColorTargetState {
            format,
            blend: self.blend,
            write_mask: wgpu::ColorWrites::ALL,
        })];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: self.buffers,
            },
            primitive: wgpu::PrimitiveState { cull_mode: self.cull, ..Default::default() },
            depth_stencil: self.depth.map(|depth| wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(depth.writes),
                depth_compare: Some(depth.compare),
                stencil: Default::default(),
                bias: depth.bias,
            }),
            multisample: wgpu::MultisampleState { count: self.samples, ..Default::default() },
            fragment: self.paints.map(|entry| wgpu::FragmentState {
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: if self.onto.is_some() { &targets } else { &[] },
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// What the shader compiler said, each complaint with the line it is about.
fn complaints(module: &wgpu::ShaderModule, source: &str) -> String {
    let lines: Vec<&str> = source.lines().collect();
    let said = pollster::block_on(module.get_compilation_info());
    let told = |message: &wgpu::CompilationMessage| match message.location {
        Some(place) => {
            let line = lines.get(place.line_number.saturating_sub(1) as usize).copied().unwrap_or_default();
            format!("{}\n  line {}: {}", message.message, place.line_number, line.trim())
        }
        None => message.message.clone(),
    };
    said.messages.iter().map(told).collect::<Vec<String>>().join("\n")
}

/// One pass that fills `onto` with a single triangle.
pub(crate) fn wash(
    encoder: &mut wgpu::CommandEncoder,
    onto: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    keep: bool,
) {
    let load = if keep { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: onto,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}
