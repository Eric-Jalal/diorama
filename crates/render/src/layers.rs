use crate::kit::{DEPTH, LIT, SAMPLES, SHADE, group, sheet};

const GLARES: usize = 6;

pub(crate) struct Layouts {
    pub view: wgpu::BindGroupLayout,
    pub cast: wgpu::BindGroupLayout,
    pub shade: wgpu::BindGroupLayout,
    pub soften: wgpu::BindGroupLayout,
    pub sample: wgpu::BindGroupLayout,
    pub finish: wgpu::BindGroupLayout,
}

/// What one eye is drawn through before it reaches its picture: the lit scene, its shade and its glare.
pub(crate) struct Layers {
    pub size: [u32; 2],
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub lit: wgpu::TextureView,
    pub shade: [wgpu::TextureView; 2],
    pub glare: Vec<wgpu::TextureView>,
    pub shading: wgpu::BindGroup,
    pub softening: [wgpu::BindGroup; 2],
    /// `sources[0]` reads the lit scene, `sources[n + 1]` reads glare level `n`.
    pub sources: Vec<wgpu::BindGroup>,
    pub finishing: wgpu::BindGroup,
}

impl Layers {
    pub(crate) fn new(
        device: &wgpu::Device,
        layouts: &Layouts,
        size: [u32; 2],
        view: &wgpu::Buffer,
        scene: &wgpu::Buffer,
        smooth: &wgpu::Sampler,
    ) -> Layers {
        let size = size.map(|side| side.max(1));
        let half = size.map(|side| side.div_ceil(2));
        let color = sheet(device, "colour", size, LIT, SAMPLES);
        let depth = sheet(device, "depth", size, DEPTH, SAMPLES);
        let lit = sheet(device, "lit", size, LIT, 1);
        let shade = [sheet(device, "shade", half, SHADE, 1), sheet(device, "shade", half, SHADE, 1)];
        let glare: Vec<wgpu::TextureView> = (1..=GLARES as u32)
            .map(|level| size.map(|side| side >> level))
            .take_while(|small| small[0].min(small[1]) >= 8)
            .map(|small| sheet(device, "glare", small, LIT, 1))
            .collect();
        let picture = wgpu::BindingResource::TextureView;
        let sampler = wgpu::BindingResource::Sampler(smooth);
        let shading = group(device, &layouts.shade, &[view.as_entire_binding(), picture(&depth)]);
        let softening = [0, 1].map(|from: usize| {
            group(device, &layouts.soften, &[view.as_entire_binding(), picture(&depth), picture(&shade[from])])
        });
        let sources = std::iter::once(&lit)
            .chain(&glare)
            .map(|source| group(device, &layouts.sample, &[picture(source), sampler.clone()]))
            .collect();
        let glow = glare.first().unwrap_or(&lit);
        let finishing = group(
            device,
            &layouts.finish,
            &[scene.as_entire_binding(), picture(&lit), picture(&shade[0]), picture(glow), sampler.clone()],
        );
        Layers { size, color, depth, lit, shade, glare, shading, softening, sources, finishing }
    }
}
