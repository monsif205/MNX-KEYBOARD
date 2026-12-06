// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
// Blur pyramid: one downsample step. 13 taps in three overlapping boxes
// (centre box weighted most), so thin bright details never flicker or block.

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

fn tap(uv: vec2<f32>, o: vec2<f32>, x: f32, y: f32) -> vec4<f32> {
    return textureSample(src, lin, uv + o * vec2<f32>(x, y));
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(src, 0));
    let o = texel * max(f.time.z, 0.5);
    let uv = in.uv;
    let a = tap(uv, o, -2.0, -2.0);
    let b = tap(uv, o, 0.0, -2.0);
    let c = tap(uv, o, 2.0, -2.0);
    let d = tap(uv, o, -2.0, 0.0);
    let e = tap(uv, o, 0.0, 0.0);
    let g = tap(uv, o, 2.0, 0.0);
    let h = tap(uv, o, -2.0, 2.0);
    let i = tap(uv, o, 0.0, 2.0);
    let j = tap(uv, o, 2.0, 2.0);
    let k = tap(uv, o, -1.0, -1.0);
    let l = tap(uv, o, 1.0, -1.0);
    let m = tap(uv, o, -1.0, 1.0);
    let n = tap(uv, o, 1.0, 1.0);
    var r = (k + l + m + n) * 0.125;
    r += (a + b + d + e) * 0.03125;
    r += (b + c + e + g) * 0.03125;
    r += (d + e + h + i) * 0.03125;
    r += (e + g + i + j) * 0.03125;
    return r;
}
