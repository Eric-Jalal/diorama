use crate::app::App;
use diorama_model::Source;
use diorama_render::{Gpu, Offscreen, Renderer};
use std::path::PathBuf;
use std::time::Duration;

pub struct Shot {
    pub path: PathBuf,
    pub size: [u32; 2],
    pub scale: f32,
    pub frames: usize,
    pub find: Option<String>,
    pub dive: bool,
    pub search: Option<String>,
    pub turn: Option<f32>,
    pub tilt: Option<f32>,
    pub zoom: f32,
    pub wait: f32,
}

impl Shot {
    pub fn to(path: PathBuf) -> Shot {
        Shot {
            path,
            size: [2400, 1500],
            scale: 2.0,
            frames: 90,
            find: None,
            dive: false,
            search: None,
            turn: None,
            tilt: None,
            zoom: 1.0,
            wait: 0.0,
        }
    }
}

pub fn shoot(sources: Vec<Box<dyn Source>>, shot: &Shot) -> Result<(), String> {
    let gpu = Gpu::headless()?;
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 4, 13.0 * shot.scale);
    let mut app = App::new(renderer.font().clone(), sources);
    app.screen = shot.size.map(|side| side as f32);
    app.scale = shot.scale;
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
    if shot.turn.is_some() || shot.tilt.is_some() {
        let (turn, tilt) = (shot.turn.unwrap_or(34.0), shot.tilt.unwrap_or(41.0));
        app.camera.turn_to(turn.to_radians(), tilt.to_radians());
    }
    app.camera.zoom(1.0 / shot.zoom.max(0.01), None);
    app.hud.search = shot.search.clone();
    for _ in 0..shot.frames {
        std::thread::sleep(Duration::from_millis(2));
        app.tick(pace);
    }
    let offscreen = Offscreen::new(&gpu.device, shot.size, 4);
    renderer.load(&gpu.device, &gpu.queue, &app.frame);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.draw(&gpu.device, &gpu.queue, &mut encoder, &offscreen.target(), &app.eye(), 0);
    gpu.queue.submit([encoder.finish()]);
    let pixels = offscreen.read(&gpu.device, &gpu.queue);
    if let Some(folder) = shot.path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    let file = std::fs::File::create(&shot.path).map_err(|error| format!("{}: {error}", shot.path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), shot.size[0], shot.size[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer.write_image_data(&pixels).map_err(|error| error.to_string())
}
