use crate::draw::ViewBlock;
use crate::mesh::{Meshes, Vertex};
use crate::{Atlas, Eye, Font, Frame, Line, Look, Quad, SHAPES, Solid, Target};
use bytemuck::Pod;
use std::mem::size_of;
use std::ops::Range;
use wgpu::util::DeviceExt;

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const VIEW: &str = include_str!("shaders/view.wgsl");

pub struct Renderer {
    pub look: Look,
    font: Font,
    layout: wgpu::BindGroupLayout,
    atlas: wgpu::TextureView,
    sampler: wgpu::Sampler,
    slots: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    quad: wgpu::RenderPipeline,
    corners: wgpu::Buffer,
    ranges: Vec<Range<u32>>,
    solids: [Stream; SHAPES],
    lines: Stream,
    quads: Stream,
}

struct Stream {
    buffer: wgpu::Buffer,
    room: u64,
    count: u32,
}

impl Stream {
    fn new(device: &wgpu::Device) -> Stream {
        Stream { buffer: Stream::buffer(device, 1 << 14), room: 1 << 14, count: 0 }
    }

    fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        let usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    }

    fn fill<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, items: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        if bytes.len() as u64 > self.room {
            self.room = (bytes.len() as u64).next_power_of_two();
            self.buffer = Stream::buffer(device, self.room);
        }
        queue.write_buffer(&self.buffer, 0, bytes);
        self.count = items.len() as u32;
    }
}

struct Recipe<'a> {
    source: &'a str,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    writes_depth: bool,
    compare: wgpu::CompareFunction,
    blend: Option<wgpu::BlendState>,
    cull: Option<wgpu::Face>,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        samples: u32,
        text: f32,
    ) -> Renderer {
        let Atlas { pixels, size, font } = Atlas::build(text);
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0]), rows_per_image: Some(size[1]) },
            extent,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[
                entry(
                    0,
                    both,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let pipelines = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("diorama"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let build = |recipe: Recipe| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(format!("{VIEW}\n{}", recipe.source).into()),
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pipelines),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: recipe.buffers,
                },
                primitive: wgpu::PrimitiveState { cull_mode: recipe.cull, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(recipe.writes_depth),
                    depth_compare: Some(recipe.compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: recipe.blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let each = |stride: usize, attributes| {
            Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes,
            })
        };
        let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
        let solid = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let line = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let quad =
            wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let corners = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &corner,
        });
        let over = Some(wgpu::BlendState::ALPHA_BLENDING);
        let sky = build(Recipe {
            source: include_str!("shaders/sky.wgsl"),
            buffers: &[],
            writes_depth: false,
            compare: wgpu::CompareFunction::Always,
            blend: None,
            cull: None,
        });
        let solid = build(Recipe {
            source: include_str!("shaders/solid.wgsl"),
            buffers: &[corners, each(size_of::<Solid>(), &solid)],
            writes_depth: true,
            compare: wgpu::CompareFunction::Less,
            blend: None,
            cull: Some(wgpu::Face::Back),
        });
        let line = build(Recipe {
            source: include_str!("shaders/line.wgsl"),
            buffers: &[each(size_of::<Line>(), &line)],
            writes_depth: false,
            compare: wgpu::CompareFunction::LessEqual,
            blend: over,
            cull: None,
        });
        let quad = build(Recipe {
            source: include_str!("shaders/quad.wgsl"),
            buffers: &[each(size_of::<Quad>(), &quad)],
            writes_depth: false,
            compare: wgpu::CompareFunction::LessEqual,
            blend: over,
            cull: None,
        });
        let meshes = Meshes::build();
        let corners = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("shapes"),
            contents: bytemuck::cast_slice(&meshes.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Renderer {
            look: Look::default(),
            font,
            layout,
            atlas: texture.create_view(&Default::default()),
            sampler,
            slots: Vec::new(),
            sky,
            solid,
            line,
            quad,
            corners,
            ranges: meshes.ranges,
            solids: std::array::from_fn(|_| Stream::new(device)),
            lines: Stream::new(device),
            quads: Stream::new(device),
        }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    pub fn load(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame) {
        for (stream, solids) in self.solids.iter_mut().zip(&frame.solids) {
            stream.fill(device, queue, solids);
        }
        self.lines.fill(device, queue, &frame.lines);
        self.quads.fill(device, queue, &frame.quads);
    }

    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        eye: &Eye,
        slot: usize,
    ) {
        while self.slots.len() <= slot {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("view"),
                size: size_of::<ViewBlock>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("view"),
                layout: &self.layout,
                entries: &[
                    entry(0, buffer.as_entire_binding()),
                    entry(1, wgpu::BindingResource::TextureView(&self.atlas)),
                    entry(2, wgpu::BindingResource::Sampler(&self.sampler)),
                ],
            });
            self.slots.push((buffer, group));
        }
        let (buffer, group) = &self.slots[slot];
        queue.write_buffer(buffer, 0, bytemuck::bytes_of(&ViewBlock::of(eye, &self.look)));
        let keep = if target.resolve.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("diorama"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.color,
                depth_slice: None,
                resolve_target: target.resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: keep },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, group, &[]);
        pass.set_pipeline(&self.sky);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.solid);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (stream, range) in self.solids.iter().zip(&self.ranges) {
            if stream.count > 0 {
                pass.set_vertex_buffer(1, stream.buffer.slice(..));
                pass.draw(range.clone(), 0..stream.count);
            }
        }
        for (pipeline, stream) in [(&self.line, &self.lines), (&self.quad, &self.quads)] {
            if stream.count > 0 {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, stream.buffer.slice(..));
                pass.draw(0..6, 0..stream.count);
            }
        }
    }
}
