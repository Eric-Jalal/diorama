use crate::app::{App, Press};
use diorama_model::Source;
use diorama_render::wgpu;
use diorama_render::{Canvas, Gpu, Renderer};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

const SAMPLES: u32 = 4;

struct Held {
    button: MouseButton,
    travelled: f32,
}

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    renderer: Renderer,
    canvas: Canvas,
    app: App,
    last: Instant,
    held: Option<Held>,
    keys: ModifiersState,
    clicked: Option<(Instant, [f32; 2])>,
}

struct Shell {
    sources: Option<Vec<Box<dyn Source>>>,
    live: Option<Live>,
    failed: Option<String>,
}

pub fn run(sources: Vec<Box<dyn Source>>) -> Result<(), String> {
    let events = EventLoop::new().map_err(|error| error.to_string())?;
    let mut shell = Shell { sources: Some(sources), live: None, failed: None };
    events.run_app(&mut shell).map_err(|error| error.to_string())?;
    shell.failed.map_or(Ok(()), Err)
}

impl Live {
    fn open(events: &ActiveEventLoop, sources: Vec<Box<dyn Source>>) -> Result<Live, String> {
        let look = Window::default_attributes().with_title("Diorama").with_inner_size(LogicalSize::new(1440.0, 900.0));
        let window = Arc::new(events.create_window(look).map_err(|error| error.to_string())?);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).map_err(|error| error.to_string())?;
        let gpu = Gpu::open(&instance, Some(&surface))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics adapter cannot draw to the window")?;
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        config.format = formats.iter().copied().find(wgpu::TextureFormat::has_srgb_suffix).unwrap_or(config.format);
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&gpu.device, &config);
        let scale = window.scale_factor() as f32;
        let renderer = Renderer::new(&gpu.device, &gpu.queue, config.format, SAMPLES, 13.0 * scale);
        let canvas = Canvas::new(&gpu.device, config.format, [config.width, config.height], SAMPLES);
        let mut app = App::new(renderer.font().clone(), sources);
        app.screen = [config.width as f32, config.height as f32];
        app.scale = scale;
        Ok(Live {
            window,
            surface,
            config,
            gpu,
            renderer,
            canvas,
            app,
            last: Instant::now(),
            held: None,
            keys: ModifiersState::empty(),
            clicked: None,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        (self.config.width, self.config.height) = (width.max(1), height.max(1));
        self.surface.configure(&self.gpu.device, &self.config);
        self.canvas =
            Canvas::new(&self.gpu.device, self.config.format, [self.config.width, self.config.height], SAMPLES);
        self.app.screen = [self.config.width as f32, self.config.height as f32];
    }

    fn draw(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.app.tick(dt);
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                std::thread::sleep(Duration::from_millis(30));
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => return Err("the window surface refused a frame".into()),
        };
        let view = texture.texture.create_view(&Default::default());
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.renderer.load(device, queue, &self.app.frame);
        let mut encoder = device.create_command_encoder(&Default::default());
        self.renderer.draw(device, queue, &mut encoder, &self.canvas.target(&view), &self.app.eye(), 0);
        queue.submit([encoder.finish()]);
        queue.present(texture);
        Ok(())
    }

    fn moved(&mut self, to: [f32; 2]) {
        let (across, down) = (to[0] - self.app.cursor[0], to[1] - self.app.cursor[1]);
        self.app.cursor = to;
        if let Some(held) = &mut self.held {
            held.travelled += across.abs() + down.abs();
            if held.travelled > 4.0 {
                let pan = held.button != MouseButton::Left || self.keys.shift_key();
                self.app.drag(across, down, pan);
            }
        }
    }

    fn button(&mut self, state: ElementState, button: MouseButton) {
        match state {
            ElementState::Pressed => self.held = Some(Held { button, travelled: 0.0 }),
            ElementState::Released => {
                let still = self.held.take().is_some_and(|held| held.button == button && held.travelled <= 4.0);
                if still && button == MouseButton::Left {
                    let (now, at) = (Instant::now(), self.app.cursor);
                    let twice = self.clicked.is_some_and(|(when, place)| {
                        now.duration_since(when) < Duration::from_millis(380)
                            && (place[0] - at[0]).abs() + (place[1] - at[1]).abs() < 8.0
                    });
                    self.clicked = if twice { None } else { Some((now, at)) };
                    self.app.click(twice);
                }
            }
        }
    }

    fn wheel(&mut self, delta: MouseScrollDelta) {
        match delta {
            MouseScrollDelta::LineDelta(_, lines) => match self.app.hud.covers(self.app.cursor) {
                true => self.app.slide(0.0, lines * 60.0),
                false => self.app.zoom(0.86f32.powf(lines)),
            },
            MouseScrollDelta::PixelDelta(moved) => {
                if self.keys.super_key() || self.keys.control_key() {
                    self.app.zoom((-moved.y as f32 * 0.004).exp());
                } else {
                    self.app.slide(moved.x as f32, moved.y as f32);
                }
            }
        }
    }

    fn key(&mut self, key: &Key, text: Option<&str>) {
        let press = match key {
            Key::Named(NamedKey::Escape) => Some(Press::Back),
            Key::Named(NamedKey::Enter) => Some(Press::Enter),
            Key::Named(NamedKey::Backspace) => Some(Press::Erase),
            Key::Named(NamedKey::ArrowLeft) => Some(Press::Move(-1.0, 0.0)),
            Key::Named(NamedKey::ArrowRight) => Some(Press::Move(1.0, 0.0)),
            Key::Named(NamedKey::ArrowUp) => Some(Press::Move(0.0, -1.0)),
            Key::Named(NamedKey::ArrowDown) => Some(Press::Move(0.0, 1.0)),
            _ => None,
        };
        if let Some(press) = press {
            self.app.press(press);
        } else if !self.keys.super_key() && !self.keys.control_key() {
            for letter in text.unwrap_or_default().chars().filter(|letter| !letter.is_control()) {
                self.app.press(Press::Letter(letter));
            }
        }
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Some(sources) = self.sources.take() {
            match Live::open(events, sources) {
                Ok(live) => self.live = Some(live),
                Err(error) => {
                    self.failed = Some(error);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(live) = &mut self.live else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => live.resize(size.width, size.height),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => live.app.scale = scale_factor as f32,
            WindowEvent::RedrawRequested => {
                if let Err(error) = live.draw() {
                    self.failed = Some(error);
                    events.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => live.moved([position.x as f32, position.y as f32]),
            WindowEvent::CursorLeft { .. } => live.app.cursor = [-1.0, -1.0],
            WindowEvent::MouseInput { state, button, .. } => live.button(state, button),
            WindowEvent::MouseWheel { delta, .. } => live.wheel(delta),
            WindowEvent::PinchGesture { delta, .. } => live.app.zoom((1.0 - delta as f32).clamp(0.5, 2.0)),
            WindowEvent::ModifiersChanged(keys) => live.keys = keys.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                live.key(&event.logical_key, event.text.as_deref())
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(live) = &self.live {
            live.window.request_redraw();
        }
    }
}
