struct View {
    project: mat4x4<f32>,
    unproject: mat4x4<f32>,
    eye: vec4<f32>,
    screen: vec4<f32>,
}

struct Scene {
    beam: mat4x4<f32>,
    sunward: vec4<f32>,
    sun: vec4<f32>,
    sky: vec4<f32>,
    bounce: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    ground: vec4<f32>,
    accent: vec4<f32>,
    focus: vec4<f32>,
    tune: vec4<f32>,
}
