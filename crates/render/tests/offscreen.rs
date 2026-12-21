use diorama_model::Shape;
use diorama_render::{Eye, Frame, Gpu, Light, Line, Offscreen, Painter, Renderer, Solid, hex};
use glam::Vec3;
use std::path::Path;

const SIZE: [u32; 2] = [960, 600];

fn solid(center: [f32; 3], size: [f32; 3], color: u32) -> Solid {
    Solid::new(center, size, hex(color))
}

fn eye(position: Vec3, target: Vec3) -> Eye {
    let lens = Eye::lens(0.8, SIZE[0] as f32 / SIZE[1] as f32, 0.1, 500.0);
    Eye {
        project: lens * Eye::toward(position, target),
        position,
        time: 0.4,
        screen: [SIZE[0] as f32, SIZE[1] as f32],
        haze: 0.004,
    }
}

fn save(name: &str, pixels: &[u8]) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/shots");
    std::fs::create_dir_all(&folder).unwrap();
    let file = std::fs::File::create(folder.join(name)).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), SIZE[0], SIZE[1]);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(pixels).unwrap();
}

fn at(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let start = ((y * SIZE[0] + x) * 4) as usize;
    [pixels[start], pixels[start + 1], pixels[start + 2]]
}

fn bright(pixel: [u8; 3]) -> u32 {
    pixel.iter().map(|&part| part as u32).sum()
}

#[test]
fn a_frame_is_drawn_off_screen_and_read_back() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no graphics adapter here; nothing drawn");
        return;
    };
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 26.0);
    let mut frame = Frame::default();
    let lit = |load: f32, glow: [f32; 4], stain: f32, solid: Solid| Solid {
        load,
        glow,
        mark: [0.0, 0.0, 0.0, stain],
        ..solid
    };
    frame.solid(Shape::Hall, true, Solid { unit: 0.4, ..solid([0.0, 0.1, 0.0], [14.0, 0.2, 9.0], 0x2A2F3A) });
    frame.solid(Shape::Box, false, solid([-4.0, 1.2, 0.0], [2.0, 2.0, 2.0], 0x6F7C91));
    frame.solid(
        Shape::Unit,
        false,
        lit(0.7, [0.1, 0.9, 0.4, 0.6], 0.0, solid([-1.0, 0.8, 0.0], [2.4, 1.0, 2.0], 0x6F7C91)),
    );
    frame.solid(
        Shape::Crate,
        false,
        lit(-1.0, [1.0, 0.05, 0.05, 1.0], 1.0, solid([2.0, 1.2, 0.0], [2.0, 2.0, 2.0], 0x6F7C91)),
    );
    frame.solid(Shape::Cylinder, false, solid([5.0, 1.2, 0.0], [2.0, 2.0, 2.0], 0x4E8B7A));
    let floats = |solid: Solid| Solid { mark: [0.0, 1.0, 0.0, 0.0], ..solid };
    frame.solid(Shape::Sphere, false, floats(solid([-4.0, 5.0, 0.0], [1.6, 1.6, 1.6], 0x7A6FD0)));
    frame.solid(Shape::Gate, false, floats(solid([0.0, 5.0, 0.0], [1.9, 1.7, 0.6], 0xD08A4E)));
    frame.solid(Shape::Hub, false, floats(Solid { unit: 0.6, ..solid([4.0, 5.0, 0.0], [1.8, 0.7, 1.8], 0x4E9FD0) }));
    let [red, green, blue] = hex(0xDDFD02);
    let style = Line { color: [red, green, blue, 0.9], width: 3.0, dash: 1.2, speed: 1.0, ..Default::default() };
    frame.curve(Vec3::new(-4.0, 4.2, 0.0), Vec3::new(-4.0, 2.2, 0.0), 0.0, 8, style);
    frame.curve(Vec3::new(0.0, 4.2, 0.0), Vec3::new(2.0, 2.2, 0.0), 0.6, 16, style);

    let mut painter = Painter::new(renderer.font().clone());
    let paper = [0.02, 0.022, 0.028, 0.92];
    painter.tag(Vec3::new(-4.0, 6.0, 0.0), 6.0, "svc/checkout", 0.8, [1.0, 1.0, 1.0, 1.0], paper);
    painter.rect([24.0, 24.0, 380.0, 150.0], 14.0, paper);
    painter.text(44.0, 40.0, "pod  web-7f9c4-x2k", 1.0, [1.0, 1.0, 1.0, 1.0]);
    painter.text(44.0, 40.0 + painter.font.line, "status   Running", 1.0, [0.6, 0.65, 0.7, 1.0]);
    painter.text(44.0, 40.0 + 2.0 * painter.font.line, "restarts 0 · → ● ▲", 1.0, [red, green, blue, 1.0]);
    frame.quads = painter.quads;

    frame.light = Light { focus: Vec3::ZERO, reach: 14.0 };

    let offscreen = Offscreen::new(&gpu.device, SIZE);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.load(&gpu.device, &gpu.queue, &mut encoder, &frame);
    let view = eye(Vec3::new(3.0, 9.0, 17.0), Vec3::new(0.0, 2.2, 0.0));
    renderer.draw(&gpu.device, &gpu.queue, &mut encoder, offscreen.view(), SIZE, &view, 0);
    gpu.queue.submit([encoder.finish()]);
    let pixels = offscreen.read(&gpu.device, &gpu.queue);
    save("render-test.png", &pixels);

    assert_eq!(pixels.len(), (SIZE[0] * SIZE[1] * 4) as usize);
    let sky = at(&pixels, 940, 20);
    assert!(bright(sky) < 120, "the sky is dark: {sky:?}");
    let panel = at(&pixels, 300, 150);
    assert!(panel.iter().all(|&part| (30..60).contains(&part)), "the panel is its own ink: {panel:?}");
    let lit: Vec<u32> =
        (0..SIZE[0] * SIZE[1]).map(|spot| bright(at(&pixels, spot % SIZE[0], spot / SIZE[0]))).collect();
    assert!(lit.iter().filter(|&&sum| sum > 300).count() > 20_000, "solids are lit");
    let white =
        (44..360).flat_map(|x| (40..70).map(move |y| (x, y))).filter(|&(x, y)| bright(at(&pixels, x, y)) > 600).count();
    assert!(white > 300, "text is written: {white} bright pixels");
    let red_glow = (0..SIZE[0] * SIZE[1])
        .map(|spot| at(&pixels, spot % SIZE[0], spot / SIZE[0]))
        .filter(|pixel| pixel[0] > 200 && pixel[1] < 90 && pixel[2] < 90)
        .count();
    assert!(red_glow > 200, "a glow shows: {red_glow} red pixels");
}

#[test]
fn two_eyes_are_drawn_in_one_frame_and_each_sees_its_own_view() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no graphics adapter here; nothing drawn");
        return;
    };
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 26.0);
    let mut frame = Frame::default();
    frame.solid(Shape::Box, false, solid([0.0, 1.0, 0.0], [2.0, 2.0, 2.0], 0xE8EAED));

    let (left, right) = (Offscreen::new(&gpu.device, SIZE), Offscreen::new(&gpu.device, SIZE));
    let (apart, target) = (Vec3::X * 0.6, Vec3::new(0.0, 1.0, 0.0));
    let stand = Vec3::new(0.0, 4.0, 12.0);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    renderer.load(&gpu.device, &gpu.queue, &mut encoder, &frame);
    let (first, second) = (eye(stand - apart, target - apart), eye(stand + apart, target + apart));
    renderer.draw(&gpu.device, &gpu.queue, &mut encoder, left.view(), SIZE, &first, 0);
    renderer.draw(&gpu.device, &gpu.queue, &mut encoder, right.view(), SIZE, &second, 1);
    gpu.queue.submit([encoder.finish()]);

    let middle = |pixels: &[u8]| {
        let lit: Vec<u32> =
            (0..SIZE[0] * SIZE[1]).filter(|&spot| bright(at(pixels, spot % SIZE[0], spot / SIZE[0])) > 380).collect();
        assert!(lit.len() > 3000, "the block is seen: {} lit pixels", lit.len());
        lit.iter().map(|spot| (spot % SIZE[0]) as f32).sum::<f32>() / lit.len() as f32
    };
    let (seen_left, seen_right) =
        (middle(&left.read(&gpu.device, &gpu.queue)), middle(&right.read(&gpu.device, &gpu.queue)));
    assert!(seen_left > seen_right + 20.0, "the left eye sees the block further right: {seen_left} and {seen_right}");
    assert!((seen_left + seen_right - SIZE[0] as f32).abs() < 6.0, "the two views mirror each other about the middle");
}

#[test]
fn a_block_throws_a_shadow_and_one_that_floats_does_not() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no graphics adapter here; nothing drawn");
        return;
    };
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 26.0);
    let view = eye(Vec3::new(0.0, 20.0, 7.0), Vec3::ZERO);
    let toward = renderer.look.sunward.normalize();
    let top = Vec3::new(0.0, 2.2, 0.0);
    let shaded = top - toward * ((top.y - 0.2) / toward.y);
    let open = Vec3::new(-shaded.x, 0.2, -shaded.z);
    let pixel = |place: Vec3| {
        let seen = view.project.project_point3(place);
        (((seen.x * 0.5 + 0.5) * SIZE[0] as f32) as u32, ((0.5 - seen.y * 0.5) * SIZE[1] as f32) as u32)
    };
    let mut seen = |floats: f32| {
        let mut frame = Frame::default();
        frame.solids[0].push(solid([0.0, 0.1, 0.0], [16.0, 0.2, 16.0], 0xB0B4BC));
        frame.solids[0]
            .push(Solid { mark: [0.0, floats, 0.0, 0.0], ..solid([0.0, 1.2, 0.0], [2.0, 2.0, 2.0], 0xB0B4BC) });
        frame.light = Light { focus: Vec3::ZERO, reach: 12.0 };
        let offscreen = Offscreen::new(&gpu.device, SIZE);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.load(&gpu.device, &gpu.queue, &mut encoder, &frame);
        renderer.draw(&gpu.device, &gpu.queue, &mut encoder, offscreen.view(), SIZE, &view, 0);
        gpu.queue.submit([encoder.finish()]);
        let pixels = offscreen.read(&gpu.device, &gpu.queue);
        let light = |place: Vec3| {
            let (x, y) = pixel(place);
            bright(at(&pixels, x, y))
        };
        (light(shaded), light(open))
    };
    let (in_shadow, in_light) = seen(0.0);
    assert!(in_light > 300, "the floor in the open is lit: {in_light}");
    assert!(in_shadow * 10 < in_light * 7, "the floor behind the block is in its shadow: {in_shadow} and {in_light}");
    let (under_floating, beside) = seen(1.0);
    assert!(under_floating * 10 > beside * 9, "what floats throws no shadow: {under_floating} and {beside}");
}

#[test]
fn a_shell_is_seen_and_seen_through_and_throws_no_shadow() {
    let Ok(gpu) = Gpu::headless() else {
        eprintln!("no graphics adapter here; nothing drawn");
        return;
    };
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, Offscreen::FORMAT, 26.0);
    let view = eye(Vec3::new(0.0, 9.0, 24.0), Vec3::new(0.0, 3.0, 0.0));
    let pixel = |place: Vec3| {
        let seen = view.project.project_point3(place);
        (((seen.x * 0.5 + 0.5) * SIZE[0] as f32) as u32, ((0.5 - seen.y * 0.5) * SIZE[1] as f32) as u32)
    };
    let mut drawn = |ground: Shape, name: &str| {
        let mut frame = Frame::default();
        frame.solid(ground, true, Solid { unit: 0.5, ..solid([0.0, 4.5, 0.0], [20.0, 9.0, 20.0], 0x3D66A8) });
        frame.solid(Shape::Box, false, solid([0.0, 1.25, 0.0], [2.0, 2.0, 2.0], 0xE8EAED));
        frame.light = Light { focus: Vec3::ZERO, reach: 14.0 };
        let offscreen = Offscreen::new(&gpu.device, SIZE);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.load(&gpu.device, &gpu.queue, &mut encoder, &frame);
        renderer.draw(&gpu.device, &gpu.queue, &mut encoder, offscreen.view(), SIZE, &view, 0);
        gpu.queue.submit([encoder.finish()]);
        let pixels = offscreen.read(&gpu.device, &gpu.queue);
        save(name, &pixels);
        pixels
    };
    let (under, open) = (drawn(Shape::Dome, "shell-test.png"), drawn(Shape::Plaza, "shell-test-open.png"));
    let apart = |x: u32, y: u32| {
        let (one, other) = (at(&under, x, y), at(&open, x, y));
        (0..3).map(|part| (one[part] as i32 - other[part] as i32).unsigned_abs()).sum::<u32>()
    };
    let (x, y) = pixel(Vec3::new(0.0, 1.5, 1.0));
    assert!(bright(at(&under, x, y)) > 380, "the block under the shell is seen: {:?}", at(&under, x, y));
    assert!(
        apart(x, y) < 90,
        "and nearly as it is without the shell: {:?} and {:?}",
        at(&under, x, y),
        at(&open, x, y)
    );
    let (x, y) = pixel(Vec3::new(0.0, 0.52, 6.0));
    assert!(apart(x, y) < 90, "the floor under the shell is not in its shadow: {}", apart(x, y));
    let over: Vec<(u32, u32)> = (0..SIZE[0]).flat_map(|x| (0..SIZE[1] / 2).map(move |y| (x, y))).collect();
    let tinted = over.iter().filter(|&&(x, y)| apart(x, y) > 8).count();
    assert!(tinted > 6000, "the shell shows against the sky behind it: {tinted} pixels differ");
    let lattice = over.iter().filter(|&&(x, y)| apart(x, y) > 40).count();
    assert!(lattice > 300 && lattice < tinted / 2, "its lattice is lines, not a sheet: {lattice} of {tinted}");
    let beside = pixel(Vec3::new(-14.5, 3.0, 0.0));
    assert_eq!(apart(beside.0, beside.1), 0, "beside the shell nothing changes");
}
