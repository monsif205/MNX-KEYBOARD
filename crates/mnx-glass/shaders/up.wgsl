// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
// Blur pyramid: one upsample step (8-tap ring, diagonals weighted double).

struct Frame {
    screen: vec4<f32>,
    time: vec4<f32>,
    light: vec4<f32>,
    liquid: vec4<f32>,
    touch: vec4<f32>,
    shapes: array<vec4<f32>, 16>,
    shape_info: array<vec4<f32>, 16>,
};

@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var src: texture_2d<f32>;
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
    let texel = 1.0 / vec2<f32>(textureDimensions(src, 0));
    let o = texel * f.time.z;
    var c = textureSample(src, lin, in.uv + vec2<f32>(-2.0 * o.x, 0.0));
    c += textureSample(src, lin, in.uv + vec2<f32>(2.0 * o.x, 0.0));
    c += textureSample(src, lin, in.uv + vec2<f32>(0.0, -2.0 * o.y));
    c += textureSample(src, lin, in.uv + vec2<f32>(0.0, 2.0 * o.y));
    c += textureSample(src, lin, in.uv + vec2<f32>(-o.x, -o.y)) * 2.0;
    c += textureSample(src, lin, in.uv + vec2<f32>(o.x, -o.y)) * 2.0;
    c += textureSample(src, lin, in.uv + vec2<f32>(-o.x, o.y)) * 2.0;
    c += textureSample(src, lin, in.uv + vec2<f32>(o.x, o.y)) * 2.0;
    return c / 12.0;
}
