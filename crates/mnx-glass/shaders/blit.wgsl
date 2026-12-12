// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
// Final pass background: copies the sharp scene onto the swapchain image.

struct Frame {
    screen: vec4<f32>,
    time: vec4<f32>,
    light: vec4<f32>,
    liquid: vec4<f32>,
    touch: vec4<f32>,
    shapes: array<vec4<f32>, 16>,
    shape_info: array<vec4<f32>, 16>,
    light2: vec4<f32>,
    ripple: vec4<f32>,
    backdrop: vec4<f32>,
    fx: vec4<f32>,
};

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(4) var lin: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: VOut;
    o.pos = vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
    o.uv = uv;
    return o;
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    // time.w = 1 in see-through mode: the backdrop is not drawn, the window behind shows instead
    let k = 1.0 - clamp(f.time.w, 0.0, 1.0);
    return vec4<f32>(textureSample(scene, lin, in.uv).rgb * k, k);
}
