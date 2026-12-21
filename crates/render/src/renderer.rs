use crate::draw::{SceneBlock, Sun, ViewBlock};
use crate::kit::{self, BLOCK, COMPARE, DEPTH, Depth, LIT, PICTURE, Recipe, SAMPLES, SHADE, SMOOTH, depths, wash};
use crate::layers::{Layers, Layouts};
use crate::mesh::Vertex;
use crate::shapes::{MESHES, Shapes};
use crate::{Atlas, Eye, Field, Font, Frame, Label, Line, Look, Quad, Script, Solid};
use bytemuck::Pod;
use std::mem::size_of;
use wgpu::util::DeviceExt;

const SHADOW: u32 = 4096;
const LIGHT: &str = include_str!("shaders/light.wgsl");
const SCREEN: &str = include_str!("shaders/screen.wgsl");
const SEEN: &str = include_str!("shaders/depth.wgsl");
const PLACE: &str = include_str!("shaders/place.wgsl");
const GLARE: &str = include_str!("shaders/glare.wgsl");

/// Draws a frame: shadows once, then each eye through light, shade and glare onto its picture.
pub struct Renderer {
    pub look: Look,
    font: Font,
    script: Script,
    layouts: Layouts,
    atlas: wgpu::TextureView,
    field: wgpu::TextureView,
    text: wgpu::Sampler,
    smooth: wgpu::Sampler,
    compare: wgpu::Sampler,
    scene: wgpu::Buffer,
    shadow: wgpu::TextureView,
    casting: (wgpu::Buffer, wgpu::BindGroup),
    eyes: Vec<Held>,
    pipes: Pipes,
    corners: wgpu::Buffer,
    shapes: Shapes,
    solids: Vec<Stream>,
    labels: Stream,
    signs: Stream,
    lines: Stream,
    quads: Stream,
}

struct Held {
    view: wgpu::Buffer,
    group: wgpu::BindGroup,
    layers: Option<Layers>,
}

struct Pipes {
    shadow: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    /// What one sees through: its far side, drawn before names and lines, and its near side,
    /// drawn after them.
    glass: [wgpu::RenderPipeline; 2],
    label: wgpu::RenderPipeline,
    /// Writing that nothing hides: the same as a label, with no test of depth.
    sign: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    quad: wgpu::RenderPipeline,
    shade: wgpu::RenderPipeline,
    soften: [wgpu::RenderPipeline; 2],
    glare: [wgpu::RenderPipeline; 3],
    finish: wgpu::RenderPipeline,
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

fn layouts(device: &wgpu::Device) -> Layouts {
    let (both, paint) = (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::ShaderStages::FRAGMENT);
    Layouts {
        view: kit::layout(
            device,
            "view",
            &[
                (both, BLOCK),
                (both, BLOCK),
                (paint, PICTURE),
                (paint, SMOOTH),
                (paint, depths(false)),
                (paint, COMPARE),
                (paint, PICTURE),
            ],
        ),
        cast: kit::layout(device, "cast", &[(wgpu::ShaderStages::VERTEX, BLOCK)]),
        shade: kit::layout(device, "shade", &[(paint, BLOCK), (paint, depths(true))]),
        soften: kit::layout(device, "soften", &[(paint, BLOCK), (paint, depths(true)), (paint, PICTURE)]),
        sample: kit::layout(device, "sample", &[(paint, PICTURE), (paint, SMOOTH)]),
        finish: kit::layout(
            device,
            "finish",
            &[(paint, BLOCK), (paint, PICTURE), (paint, PICTURE), (paint, PICTURE), (paint, SMOOTH)],
        ),
    }
}

fn pipes(device: &wgpu::Device, layouts: &Layouts, format: wgpu::TextureFormat) -> Pipes {
    let each = |stride: usize, attributes| {
        Some(wgpu::VertexBufferLayout {
            array_stride: stride as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes,
        })
    };
    let corner = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Uint32];
    let solid =
        wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
    let line = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
    let label =
        wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
    let quad = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
    let corners = Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &corner,
    });
    let shapes = [corners, each(size_of::<Solid>(), &solid)];
    let over = Some(wgpu::BlendState::ALPHA_BLENDING);
    let added = Some(wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent::REPLACE,
    });
    let drawn = |label, source, buffers, depth, blend, cull, paints| {
        Recipe {
            label,
            sources: &[LIGHT, source],
            paints: Some(paints),
            layout: &layouts.view,
            buffers,
            onto: Some(LIT),
            blend,
            depth,
            samples: SAMPLES,
            cull,
        }
        .build(device)
    };
    let scene =
        |label, source, buffers, depth, blend, cull| drawn(label, source, buffers, depth, blend, cull, "fragment");
    let shaped = format!("{PLACE}\n{}", include_str!("shaders/solid.wgsl"));
    let glass = |cull| drawn("glass", &shaped, &shapes, Depth::tested(false), over, Some(cull), "glass");
    let screen = |label, sources: &[&str], paints, layout, onto, blend| {
        Recipe {
            label,
            sources,
            paints: Some(paints),
            layout,
            buffers: &[],
            onto: Some(onto),
            blend,
            depth: None,
            samples: 1,
            cull: None,
        }
        .build(device)
    };
    let soften = |along: &str| {
        let sources =
            [SCREEN, SEEN, &format!("const ALONG = vec2<i32>({along});"), include_str!("shaders/soften.wgsl")];
        screen("soften", &sources, "fragment", &layouts.soften, SHADE, None)
    };
    let glare = |paints, blend| screen("glare", &[SCREEN, GLARE], paints, &layouts.sample, LIT, blend);
    let backdrop = Some(Depth { writes: true, compare: wgpu::CompareFunction::Always, bias: Default::default() });
    Pipes {
        shadow: Recipe {
            label: "shadow",
            sources: &[PLACE, include_str!("shaders/shadow.wgsl")],
            paints: None,
            layout: &layouts.cast,
            buffers: &shapes,
            onto: None,
            blend: None,
            depth: Some(Depth {
                writes: true,
                compare: wgpu::CompareFunction::Less,
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 },
            }),
            samples: 1,
            cull: Some(wgpu::Face::Back),
        }
        .build(device),
        sky: scene("sky", include_str!("shaders/sky.wgsl"), &[], backdrop, None, None),
        solid: scene("solid", &shaped, &shapes, Depth::tested(true), None, Some(wgpu::Face::Back)),
        glass: [glass(wgpu::Face::Front), glass(wgpu::Face::Back)],
        label: scene(
            "label",
            include_str!("shaders/label.wgsl"),
            &[each(size_of::<Label>(), &label)],
            Depth::tested(false),
            over,
            None,
        ),
        sign: scene(
            "sign",
            include_str!("shaders/label.wgsl"),
            &[each(size_of::<Label>(), &label)],
            Some(Depth { writes: false, compare: wgpu::CompareFunction::Always, bias: Default::default() }),
            over,
            None,
        ),
        line: scene(
            "line",
            include_str!("shaders/line.wgsl"),
            &[each(size_of::<Line>(), &line)],
            Depth::tested(false),
            over,
            None,
        ),
        quad: Recipe {
            label: "quad",
            sources: &[LIGHT, include_str!("shaders/quad.wgsl")],
            paints: Some("fragment"),
            layout: &layouts.view,
            buffers: &[each(size_of::<Quad>(), &quad)],
            onto: Some(format),
            blend: over,
            depth: None,
            samples: 1,
            cull: None,
        }
        .build(device),
        shade: screen(
            "shade",
            &[SCREEN, SEEN, include_str!("shaders/shade.wgsl")],
            "fragment",
            &layouts.shade,
            SHADE,
            None,
        ),
        soften: [soften("1, 0"), soften("0, 1")],
        glare: [glare("first", None), glare("down", None), glare("up", added)],
        finish: screen(
            "finish",
            &[SCREEN, include_str!("shaders/finish.wgsl")],
            "fragment",
            &layouts.finish,
            format,
            None,
        ),
    }
}

/// A picture of one value a texel, for letters.
fn sheet_of(device: &wgpu::Device, queue: &wgpu::Queue, pixels: &[u8], size: [u32; 2]) -> wgpu::TextureView {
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
        pixels,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0]), rows_per_image: Some(size[1]) },
        extent,
    );
    texture.create_view(&Default::default())
}

impl Renderer {
    /// `format` is the format of the pictures drawn onto; `text` is the size of HUD text in pixels.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, text: f32) -> Renderer {
        let Atlas { pixels, size, font } = Atlas::build(text);
        let atlas = sheet_of(device, queue, &pixels, size);
        let Field { pixels, size, script } = Field::build();
        let field = sheet_of(device, queue, &pixels, size);
        let linear = wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        };
        let compare = wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), ..linear.clone() };
        let layouts = layouts(device);
        let cast = kit::uniform(device, "cast", size_of::<[[f32; 4]; 4]>());
        let casting = kit::group(device, &layouts.cast, &[cast.as_entire_binding()]);
        let shapes = Shapes::build();
        let corners = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("shapes"),
            contents: bytemuck::cast_slice(&shapes.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        Renderer {
            look: Look::default(),
            font,
            script,
            pipes: pipes(device, &layouts, format),
            atlas,
            field,
            text: device.create_sampler(&linear),
            smooth: device.create_sampler(&linear),
            compare: device.create_sampler(&compare),
            scene: kit::uniform(device, "scene", size_of::<SceneBlock>()),
            shadow: kit::sheet(device, "shadow", [SHADOW; 2], DEPTH, 1),
            casting: (cast, casting),
            layouts,
            eyes: Vec::new(),
            corners,
            shapes,
            solids: (0..MESHES).map(|_| Stream::new(device)).collect(),
            labels: Stream::new(device),
            signs: Stream::new(device),
            lines: Stream::new(device),
            quads: Stream::new(device),
        }
    }

    /// The typeface of the HUD.
    pub fn font(&self) -> &Font {
        &self.font
    }

    /// The typeface of what is written on things in the world.
    pub fn script(&self) -> &Script {
        &self.script
    }

    /// Takes in what is to be drawn and casts its shadows. Once a frame, before any eye is drawn.
    pub fn load(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &Frame,
    ) {
        for (stream, solids) in self.solids.iter_mut().zip(&frame.solids) {
            stream.fill(device, queue, solids);
        }
        self.labels.fill(device, queue, &frame.labels);
        self.signs.fill(device, queue, &frame.signs);
        self.lines.fill(device, queue, &frame.lines);
        self.quads.fill(device, queue, &frame.quads);
        let sun = Sun::over(&frame.light, self.look.sunward, SHADOW);
        queue.write_buffer(&self.scene, 0, bytemuck::bytes_of(&SceneBlock::of(&self.look, &sun)));
        queue.write_buffer(&self.casting.0, 0, bytemuck::bytes_of(&sun.cast.to_cols_array_2d()));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipes.shadow);
        pass.set_bind_group(0, &self.casting.1, &[]);
        self.shapes(&mut pass);
    }

    fn shapes(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (mesh, stream) in self.solids.iter().enumerate() {
            if stream.count > 0 {
                pass.set_vertex_buffer(1, stream.buffer.slice(..));
                pass.draw(self.shapes.range(mesh), 0..stream.count);
            }
        }
    }

    /// Draws the panes of every shape that has some, with the pipeline already set.
    fn panes(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        for (mesh, stream) in self.solids.iter().enumerate() {
            let panes = self.shapes.panes(mesh);
            if stream.count > 0 && !panes.is_empty() {
                pass.set_vertex_buffer(1, stream.buffer.slice(..));
                pass.draw(panes, 0..stream.count);
            }
        }
    }

    fn hold(&mut self, device: &wgpu::Device, slot: usize, size: [u32; 2]) {
        while self.eyes.len() <= slot {
            let view = kit::uniform(device, "view", size_of::<ViewBlock>());
            let group = kit::group(
                device,
                &self.layouts.view,
                &[
                    view.as_entire_binding(),
                    self.scene.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&self.atlas),
                    wgpu::BindingResource::Sampler(&self.text),
                    wgpu::BindingResource::TextureView(&self.shadow),
                    wgpu::BindingResource::Sampler(&self.compare),
                    wgpu::BindingResource::TextureView(&self.field),
                ],
            );
            self.eyes.push(Held { view, group, layers: None });
        }
        let held = &mut self.eyes[slot];
        if held.layers.as_ref().is_none_or(|layers| layers.size != size.map(|side| side.max(1))) {
            held.layers = Some(Layers::new(device, &self.layouts, size, &held.view, &self.scene, &self.smooth));
        }
    }

    /// Draws the loaded frame as one eye sees it onto a picture of the given size. `slot` names the eye:
    /// each slot keeps its own layers, so two eyes of different sizes do not fight over them.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        onto: &wgpu::TextureView,
        size: [u32; 2],
        eye: &Eye,
        slot: usize,
    ) {
        self.hold(device, slot, size);
        let held = &self.eyes[slot];
        let layers = held.layers.as_ref().expect("the eye's layers were just made");
        queue.write_buffer(&held.view, 0, bytemuck::bytes_of(&ViewBlock::of(eye)));
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &layers.color,
                    depth_slice: None,
                    resolve_target: Some(&layers.lit),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &layers.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &held.group, &[]);
            pass.set_pipeline(&self.pipes.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.pipes.solid);
            self.shapes(&mut pass);
            pass.set_pipeline(&self.pipes.glass[0]);
            self.panes(&mut pass);
            if self.labels.count > 0 {
                pass.set_pipeline(&self.pipes.label);
                pass.set_vertex_buffer(0, self.labels.buffer.slice(..));
                pass.draw(0..6, 0..self.labels.count);
            }
            if self.lines.count > 0 {
                pass.set_pipeline(&self.pipes.line);
                pass.set_vertex_buffer(0, self.lines.buffer.slice(..));
                pass.draw(0..6, 0..self.lines.count);
            }
            pass.set_pipeline(&self.pipes.glass[1]);
            self.panes(&mut pass);
            if self.signs.count > 0 {
                pass.set_pipeline(&self.pipes.sign);
                pass.set_vertex_buffer(0, self.signs.buffer.slice(..));
                pass.draw(0..6, 0..self.signs.count);
            }
        }
        wash(encoder, &layers.shade[0], &self.pipes.shade, &layers.shading, false);
        wash(encoder, &layers.shade[1], &self.pipes.soften[0], &layers.softening[0], false);
        wash(encoder, &layers.shade[0], &self.pipes.soften[1], &layers.softening[1], false);
        let [first, down, up] = &self.pipes.glare;
        for (level, glare) in layers.glare.iter().enumerate() {
            wash(encoder, glare, if level == 0 { first } else { down }, &layers.sources[level], false);
        }
        for level in (0..layers.glare.len().saturating_sub(1)).rev() {
            wash(encoder, &layers.glare[level], up, &layers.sources[level + 2], true);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("finish"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: onto,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipes.finish);
        pass.set_bind_group(0, &layers.finishing, &[]);
        pass.draw(0..3, 0..1);
        if self.quads.count > 0 {
            pass.set_pipeline(&self.pipes.quad);
            pass.set_bind_group(0, &held.group, &[]);
            pass.set_vertex_buffer(0, self.quads.buffer.slice(..));
            pass.draw(0..6, 0..self.quads.count);
        }
    }
}
