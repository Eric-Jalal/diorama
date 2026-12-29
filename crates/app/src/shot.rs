use crate::app::App;
use diorama_layout::View;
use diorama_model::Source;
use diorama_render::{Gpu, Offscreen, Renderer};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Shot {
    pub path: Option<PathBuf>,
    pub bench: usize,
    pub size: [u32; 2],
    pub scale: f32,
    pub frames: usize,
    pub find: Option<String>,
    pub dive: bool,
    pub at: Option<String>,
    pub search: Option<String>,
    /// The parts of the card to draw folded, by the name on their head.
    pub fold: Vec<String>,
    /// The view to draw the world in.
    pub view: View,
    pub turn: Option<f32>,
    pub tilt: Option<f32>,
    pub zoom: f32,
    pub wait: f32,
}

impl Shot {
    pub fn new() -> Shot {
        Shot {
            path: None,
            bench: 0,
            size: [2400, 1500],
            scale: 2.0,
            frames: 90,
            find: None,
            dive: false,
            at: None,
            search: None,
            fold: Vec::new(),
            view: View::default(),
            turn: None,
            tilt: None,
            zoom: 1.0,
            wait: 0.0,
        }
    }
}

pub fn shoot(sources: Vec<Box<dyn Source>>, shot: &Shot) -> Result<(), String> {
    let gpu = Gpu::headless()?;
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 13.0 * shot.scale);
    let mut app = App::new(renderer.font().clone(), renderer.script().clone(), sources);
    app.screen = shot.size.map(|side| side as f32);
    app.scale = shot.scale;
    app.stage.look(shot.view);
    if !app.feeds.wait(&mut app.stage.world, Duration::from_secs(20)) {
        return Err("no source described a world within twenty seconds".into());
    }
    std::thread::sleep(Duration::from_secs_f32(shot.wait.clamp(0.0, 600.0)));
    app.feeds.quiet(&mut app.stage.world, Duration::from_millis(700), Duration::from_secs(15));
    let pace = 1.0 / 30.0;
    app.tick(pace);
    if let Some(find) = &shot.find {
        let key = app.stage.world.search(find, 1).first().map(|entity| entity.key.clone());
        let key = key.ok_or_else(|| format!("nothing is called {find}"))?;
        match shot.dive {
            true => app.dive(key),
            false => app.choose(Some(key), true),
        }
    }
    if let Some(at) = &shot.at {
        let key = app.stage.world.search(at, 1).first().map(|entity| entity.key.clone());
        app.dive(key.ok_or_else(|| format!("nothing is called {at}"))?);
        app.choose(None, false);
    }
    if shot.turn.is_some() || shot.tilt.is_some() {
        let (turn, tilt) = (shot.turn.unwrap_or(29.0), shot.tilt.unwrap_or(32.0));
        app.camera.turn_to(turn.to_radians(), tilt.to_radians());
    }
    app.camera.zoom(1.0 / shot.zoom.max(0.01), None);
    app.hud.search = shot.search.clone();
    for part in &shot.fold {
        app.hud.fold_part(part);
    }
    for _ in 0..shot.frames {
        std::thread::sleep(Duration::from_millis(2));
        app.tick(pace);
    }
    let offscreen = Offscreen::new(&gpu.device, shot.size);
    let draw = |renderer: &mut Renderer, app: &App| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.load(&gpu.device, &gpu.queue, &mut encoder, &app.frame);
        renderer.draw(&gpu.device, &gpu.queue, &mut encoder, offscreen.view(), shot.size, &app.eye(), 0);
        gpu.queue.submit([encoder.finish()]);
    };
    if shot.bench > 0 {
        draw(&mut renderer, &app);
        let start = Instant::now();
        for _ in 0..shot.bench {
            app.tick(pace);
            draw(&mut renderer, &app);
            gpu.device.poll(diorama_render::wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        }
        let each = start.elapsed().as_secs_f64() * 1000.0 / shot.bench as f64;
        let [wide, tall] = shot.size;
        let solids = app.stage.solids();
        println!("{wide}x{tall}, {solids} solids: {each:.2} ms a frame, {:.0} frames a second", 1000.0 / each);
        let (things, laid) = (app.stage.world.len(), app.stage.laid());
        let faults = app.stage.world.entities().filter(|thing| thing.kind == diorama_model::FAULT).count();
        println!("{things} things, {faults} faults, laid out {laid} times, revision {}", app.stage.world.revision());
    }
    draw(&mut renderer, &app);
    match &shot.path {
        Some(path) => save(path, shot.size, &offscreen.read(&gpu.device, &gpu.queue)),
        None => Ok(()),
    }
}

fn save(path: &Path, size: [u32; 2], pixels: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    let file = std::fs::File::create(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), size[0], size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer.write_image_data(pixels).map_err(|error| error.to_string())
}
