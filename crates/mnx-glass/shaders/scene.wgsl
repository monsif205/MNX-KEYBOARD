// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
// Backdrop the glass refracts: drifting colour fields, light streaks, dot lattice.
// Without a palette (back[0].w = 0) it draws the original dark demo scene;
// with one (Backdrop::apply) it draws that palette, dark or light.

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
    back: array<vec4<f32>, 7>,
};

@group(0) @binding(0) var<uniform> f: Frame;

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

// Rational falloff: same shape as a gaussian glow, no transcendental per pixel.
fn field(p: vec2<f32>, c: vec2<f32>, r: f32) -> f32 {
    let d = length(p - c) / r;
    let q = 1.0 + 1.6 * d * d;
    return 1.0 / (q * q);
}

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let size = f.screen.xy;
    let p = in.uv * size;
    let custom = f.back[0].w > 0.5;
    var motion = 1.0;
    if (custom) {
        motion = f.back[6].y;
    }
    let t = f.time.x * 0.35;
    let s = min(size.x, size.y);

    let c0 = size * vec2<f32>(0.25 + 0.18 * sin(t * 1.1) * motion, 0.22 + 0.10 * cos(t * 0.8) * motion);
    let c1 = size * vec2<f32>(0.78 + 0.15 * cos(t * 0.9) * motion, 0.40 + 0.14 * sin(t * 1.3) * motion);
    let c2 = size * vec2<f32>(0.40 + 0.22 * sin(t * 0.7 + 2.0) * motion, 0.70 + 0.10 * cos(t * 1.0) * motion);
    let c3 = size * vec2<f32>(0.70 + 0.12 * sin(t * 1.4 + 1.0) * motion, 0.90 + 0.06 * cos(t * 0.6) * motion);
    let f0 = field(p, c0, s * 0.55);
    let f1 = field(p, c1, s * 0.60);
    let f2 = field(p, c2, s * 0.50);
    let f3 = field(p, c3, s * 0.45);

    var col: vec3<f32>;
    var dots = 0.06;
    var streaks = 0.22;
    if (custom) {
        col = mix(f.back[0].xyz, f.back[1].xyz, in.uv.y);
        col = mix(col, f.back[2].xyz, clamp(f.back[2].w * f0, 0.0, 1.0));
        col = mix(col, f.back[3].xyz, clamp(f.back[3].w * f1, 0.0, 1.0));
        col = mix(col, f.back[4].xyz, clamp(f.back[4].w * f2, 0.0, 1.0));
        col = mix(col, f.back[5].xyz, clamp(f.back[5].w * f3, 0.0, 1.0));
        dots = f.back[1].w;
        streaks = f.back[6].x;
    } else {
        col = mix(vec3<f32>(0.010, 0.012, 0.035), vec3<f32>(0.030, 0.008, 0.050), in.uv.y);
        col += vec3<f32>(0.80, 0.10, 0.34) * 0.55 * f0;
        col += vec3<f32>(0.06, 0.30, 0.95) * 0.55 * f1;
        col += vec3<f32>(0.02, 0.65, 0.45) * 0.55 * f2;
        col += vec3<f32>(0.95, 0.42, 0.04) * 0.55 * f3;
    }

    if (streaks > 0.0) {
        let diag = (p.x + p.y) / s;
        let streak = smoothstep(0.985, 1.0, sin(diag * 9.0 - t * 2.2));
        col += vec3<f32>(0.9, 0.9, 1.0) * streak * streaks;
    }

    if (dots != 0.0) {
        let cell = s / 14.0;
        let g = fract(p / cell) - 0.5;
        let dotv = 1.0 - smoothstep(0.05, 0.085, length(g));
        col += vec3<f32>(1.0) * dotv * dots;
    }

    return vec4<f32>(col, 1.0);
}
