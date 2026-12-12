// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
// All UI primitives in one instanced pipeline: solid, glass, glyph, shadow, merged glass group, icon.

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
@group(0) @binding(2) var blurred: texture_2d<f32>;
@group(0) @binding(3) var font: texture_2d<f32>;
@group(0) @binding(4) var lin: sampler;
@group(0) @binding(5) var atlas: texture_2d<f32>;
@group(0) @binding(6) var photo: texture_2d<f32>;

const KIND_SOLID: u32 = 0u;
const KIND_GLASS: u32 = 1u;
const KIND_GLYPH: u32 = 2u;
const KIND_SHADOW: u32 = 3u;
const KIND_GROUP: u32 = 4u;
const KIND_ICON: u32 = 5u;
const KIND_IMAGE: u32 = 6u;
const KIND_TEXT: u32 = 7u;

struct Inst {
    @location(0) rect: vec4<f32>,
    @location(1) color: vec4<f32>,
    @location(2) p0: vec4<f32>,
    @location(3) p1: vec4<f32>,
    @location(4) p2: vec4<f32>,
    @location(5) p3: vec4<f32>,
};

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) px: vec2<f32>,
    @location(1) @interpolate(flat) rect: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) p0: vec4<f32>,
    @location(4) @interpolate(flat) p1: vec4<f32>,
    @location(5) @interpolate(flat) p2: vec4<f32>,
    @location(6) @interpolate(flat) p3: vec4<f32>,
};

fn kind_of(p0: vec4<f32>) -> u32 {
    return u32(p0.y + 0.5);
}

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, inst: Inst) -> VOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let k = kind_of(inst.p0);
    var margin = 2.0;
    if (k == KIND_SHADOW) {
        margin = inst.p2.z * 2.0 + 2.0;
    } else if (k == KIND_GLYPH || k == KIND_TEXT) {
        margin = 0.0;
    }
    let c = corners[vi];
    let px = inst.rect.xy - vec2<f32>(margin) + c * (inst.rect.zw + vec2<f32>(2.0 * margin));

    var o: VOut;
    o.pos = vec4<f32>(px * f.screen.zw * 2.0 - 1.0, 0.0, 1.0);
    o.px = px;
    o.rect = inst.rect;
    o.color = inst.color;
    o.p0 = inst.p0;
    o.p1 = inst.p1;
    o.p2 = inst.p2;
    o.p3 = inst.p3;
    return o;
}

// ---- shape fields -------------------------------------------------------

fn sd_rrect(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Apple continuous corner: superellipse of exponent 2.79 (ported idea from liquid-rust).
fn sd_squircle(p: vec2<f32>, half: vec2<f32>, r: f32) -> f32 {
    let w = abs(p) - (half - vec2<f32>(r));
    let g = max(w.x, w.y);
    if (g > 0.0) {
        let q = max(w, vec2<f32>(1e-4));
        let n = 2.79;
        let l = pow(pow(q.x, n) + pow(q.y, n), 1.0 / n);
        let grad = pow(q / l, vec2<f32>(n - 1.0));
        return (l - r) / length(grad);
    }
    return g - r;
}

// Surface normal of a rounded rect: the exact gradient of its distance
// outside, and inside a soft blend of the two edge directions so the
// diagonal crease of the exact field becomes a smooth turn. Continuous
// everywhere, so melted groups never show seams or tiles.
// z = confidence: low only near the centre of round shapes, where no
// direction exists; lens effects fade there instead of swirling.
fn rrect_normal(p: vec2<f32>, half: vec2<f32>, r: f32, band: f32) -> vec3<f32> {
    let q = abs(p) - half + vec2<f32>(r);
    let sg = select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    let m = max(q, vec2<f32>(0.0));
    let lm = length(m);
    let soft = 0.12 * min(half.x, half.y) + 1.0;
    let tx = 1.0 / (1.0 + exp(clamp((q.y - q.x) / soft, -30.0, 30.0)));
    let inner = normalize(vec2<f32>(tx, 1.0 - tx));
    let outer = m / max(lm, 1e-4);
    let dir = mix(inner, outer, smoothstep(0.0, soft * 0.5, lm));
    let n = normalize(sg * dir + vec2<f32>(1e-9, 0.0));
    let deep = -max(q.x, q.y);
    let conf = 1.0 - smoothstep(0.55, 0.95, deep / max(min(half.x, half.y), 1e-3)) * (1.0 - smoothstep(0.0, soft, abs(q.x - q.y)) * 0.0);
    return vec3<f32>(n, conf);
}

// Group of shapes melted by polynomial smooth union. The gradient of that
// union is exactly mix(ga, gb, h), so distance, normal and color come from
// one pass over the shapes.
struct Field {
    d: f32,
    n: vec2<f32>,
    color: vec3<f32>,
    // 1 on a single shape, drops in the neck where melted normals disagree
    coh: f32,
};

fn group_field(p: vec2<f32>, band: f32) -> Field {
    let count = min(u32(f.liquid.x + 0.5), 16u);
    let k = max(f.liquid.y, 0.01);
    var out: Field;
    out.d = 1e5;
    out.n = vec2<f32>(0.0, -1.0);
    var col = vec3<f32>(0.0);
    var wsum = 0.0;
    var conf = 1.0;
    for (var i = 0u; i < count; i = i + 1u) {
        let s = f.shapes[i];
        let info = f.shape_info[i];
        let lp = p - s.xy;
        let di = sd_rrect(lp, s.zw, info.x);
        let ni = rrect_normal(lp, s.zw, info.x, band);
        let h = clamp(0.5 + 0.5 * (out.d - di) / k, 0.0, 1.0);
        out.d = mix(out.d, di, h) - k * h * (1.0 - h);
        out.n = mix(out.n, ni.xy, h);
        conf = mix(conf, ni.z, h);
        let o = max(di, 0.0) / k;
        let w = 1.0 / (1.0 + o * o * 4.0);
        col = col + info.yzw * w;
        wsum = wsum + w;
    }
    out.coh = smoothstep(0.35, 0.9, length(out.n)) * conf;
    out.n = normalize(out.n + vec2<f32>(1e-9, 0.0));
    out.color = col / max(wsum, 1e-4);
    return out;
}

// ---- icons: stroked outlines in a -1..1 box ----------------------------

fn sd_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// Signed distance to a closed 7-point polygon (negative inside).
fn sd_poly7(p: vec2<f32>, pts: array<vec2<f32>, 7>) -> f32 {
    var v = pts;
    var d = dot(p - v[0], p - v[0]);
    var s = 1.0;
    var j = 6u;
    for (var i = 0u; i < 7u; i = i + 1u) {
        let e = v[j] - v[i];
        let w = p - v[i];
        let b = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(b, b));
        let c0 = p.y >= v[i].y;
        let c1 = p.y < v[j].y;
        let c2 = e.x * w.y > e.y * w.x;
        if ((c0 && c1 && c2) || (!c0 && !c1 && !c2)) {
            s = -s;
        }
        j = i;
    }
    return s * sqrt(d);
}

fn shift_arrow() -> array<vec2<f32>, 7> {
    return array<vec2<f32>, 7>(vec2<f32>(0.0, -0.85), vec2<f32>(0.85, 0.0), vec2<f32>(0.4, 0.0), vec2<f32>(0.4, 0.62), vec2<f32>(-0.4, 0.62), vec2<f32>(-0.4, 0.0), vec2<f32>(-0.85, 0.0));
}

fn icon_field(id: u32, p: vec2<f32>) -> f32 {
    let w = 0.115;
    switch id {
        case 0u: { // home
            var d = min(sd_seg(p, vec2<f32>(-0.85, -0.02), vec2<f32>(0.0, -0.8)), sd_seg(p, vec2<f32>(0.0, -0.8), vec2<f32>(0.85, -0.02)));
            d = min(d, sd_seg(p, vec2<f32>(-0.58, -0.25), vec2<f32>(-0.58, 0.78)));
            d = min(d, sd_seg(p, vec2<f32>(0.58, -0.25), vec2<f32>(0.58, 0.78)));
            d = min(d, sd_seg(p, vec2<f32>(-0.58, 0.78), vec2<f32>(0.58, 0.78)));
            d = min(d, abs(sd_rrect(p - vec2<f32>(0.0, 0.52), vec2<f32>(0.17, 0.26), 0.06)));
            return d - w;
        }
        case 1u: { // grid
            let q = abs(p) - vec2<f32>(0.42);
            return abs(sd_rrect(q, vec2<f32>(0.28), 0.1)) - w;
        }
        case 2u: { // search
            let ring = abs(length(p - vec2<f32>(-0.15)) - 0.5);
            return min(ring, sd_seg(p, vec2<f32>(0.22), vec2<f32>(0.75))) - w;
        }
        case 3u: { // sliders
            var d = sd_seg(p, vec2<f32>(-0.8, -0.5), vec2<f32>(0.8, -0.5));
            d = min(d, sd_seg(p, vec2<f32>(-0.8, 0.0), vec2<f32>(0.8, 0.0)));
            d = min(d, sd_seg(p, vec2<f32>(-0.8, 0.5), vec2<f32>(0.8, 0.5)));
            d = d - w;
            d = min(d, length(p - vec2<f32>(0.32, -0.5)) - 0.2);
            d = min(d, length(p - vec2<f32>(-0.35, 0.0)) - 0.2);
            return min(d, length(p - vec2<f32>(0.1, 0.5)) - 0.2);
        }
        case 4u: { // person
            let head = abs(length(p - vec2<f32>(0.0, -0.42)) - 0.3);
            var body = abs(length(p - vec2<f32>(0.0, 0.85)) - 0.62);
            body = select(sd_seg(p, vec2<f32>(-0.62, 0.85), vec2<f32>(0.62, 0.85)), body, p.y < 0.85);
            return min(head, body) - w;
        }
        case 5u: { // plus
            return min(sd_seg(p, vec2<f32>(-0.7, 0.0), vec2<f32>(0.7, 0.0)), sd_seg(p, vec2<f32>(0.0, -0.7), vec2<f32>(0.0, 0.7))) - w;
        }
        case 6u: { // drop: arc below, two straight sides up to the tip
            let c = vec2<f32>(0.0, 0.25);
            var d = select(1e3, abs(length(p - c) - 0.55), p.y > 0.05);
            d = min(d, sd_seg(p, vec2<f32>(0.0, -0.85), vec2<f32>(-0.52, 0.07)));
            d = min(d, sd_seg(p, vec2<f32>(0.0, -0.85), vec2<f32>(0.52, 0.07)));
            return d - w;
        }
        case 8u: { // shift: outlined arrow
            return abs(sd_poly7(p, shift_arrow())) - w * 0.9;
        }
        case 9u: { // backspace: tag with a cross
            var d = sd_seg(p, vec2<f32>(-0.92, 0.0), vec2<f32>(-0.45, -0.58));
            d = min(d, sd_seg(p, vec2<f32>(-0.92, 0.0), vec2<f32>(-0.45, 0.58)));
            d = min(d, sd_seg(p, vec2<f32>(-0.45, -0.58), vec2<f32>(0.9, -0.58)));
            d = min(d, sd_seg(p, vec2<f32>(-0.45, 0.58), vec2<f32>(0.9, 0.58)));
            d = min(d, sd_seg(p, vec2<f32>(0.9, -0.58), vec2<f32>(0.9, 0.58)));
            d = min(d, sd_seg(p, vec2<f32>(-0.02, -0.25), vec2<f32>(0.5, 0.25)));
            d = min(d, sd_seg(p, vec2<f32>(-0.02, 0.25), vec2<f32>(0.5, -0.25)));
            return d - w;
        }
        case 10u: { // globe: ring, meridian, equator and two parallels
            // ring, a meridian ellipse (proper distance estimate), equator and two parallels
            let r = vec2<f32>(0.40, 0.82);
            let k0 = length(p / r);
            let k1 = length(p / (r * r));
            var d = abs(length(p) - 0.82);
            d = min(d, abs(k0 * (k0 - 1.0) / max(k1, 1e-4)));
            d = min(d, sd_seg(p, vec2<f32>(-0.82, 0.0), vec2<f32>(0.82, 0.0)));
            d = min(d, sd_seg(p, vec2<f32>(-0.71, -0.41), vec2<f32>(0.71, -0.41)));
            d = min(d, sd_seg(p, vec2<f32>(-0.71, 0.41), vec2<f32>(0.71, 0.41)));
            return d - w * 0.7;
        }
        case 11u: { // shift active: filled arrow
            return sd_poly7(p, shift_arrow());
        }
        case 12u: { // caps lock: filled arrow over a bar
            return min(sd_poly7(p + vec2<f32>(0.0, 0.12), shift_arrow()), sd_seg(p, vec2<f32>(-0.4, 0.86), vec2<f32>(0.4, 0.86)) - w * 1.1);
        }
        case 13u: { // smile: ring, two eyes, a lower arc
            let ring = abs(length(p) - 0.82);
            let smile = max(abs(length(p - vec2<f32>(0.0, -0.08)) - 0.46), 0.1 - p.y);
            let eyes = min(length(p - vec2<f32>(-0.3, -0.26)), length(p - vec2<f32>(0.3, -0.26))) - w * 0.5;
            return min(min(ring, smile) - w * 0.7, eyes);
        }
        case 15u: { // arrow right
            var d = sd_seg(p, vec2<f32>(-0.8, 0.0), vec2<f32>(0.8, 0.0));
            d = min(d, sd_seg(p, vec2<f32>(0.8, 0.0), vec2<f32>(0.25, -0.55)));
            return min(d, sd_seg(p, vec2<f32>(0.8, 0.0), vec2<f32>(0.25, 0.55))) - w;
        }
        case 14u: { // clipboard: board, clip and two lines
            var d = abs(sd_rrect(p - vec2<f32>(0.0, 0.12), vec2<f32>(0.58, 0.72), 0.14));
            d = min(d, sd_seg(p, vec2<f32>(-0.24, -0.62), vec2<f32>(0.24, -0.62)));
            d = min(d, sd_seg(p, vec2<f32>(-0.3, 0.1), vec2<f32>(0.3, 0.1)));
            d = min(d, sd_seg(p, vec2<f32>(-0.3, 0.45), vec2<f32>(0.18, 0.45)));
            return d - w * 0.75;
        }
        case 16u: {
            return sd_seg(p, vec2<f32>(-0.4, -0.6), vec2<f32>(0.65, 0.0)) - 0.2;
        }
        case 17u: {
            return sd_seg(p, vec2<f32>(-0.34, -0.6), vec2<f32>(-0.34, 0.6)) - 0.2;
        }
        case 18u: { // bell
            var d = select(1e3, abs(length(p - vec2<f32>(0.0, -0.1)) - 0.5), p.y < -0.1);
            d = min(d, sd_seg(p, vec2<f32>(-0.5, -0.1), vec2<f32>(-0.64, 0.5)));
            d = min(d, sd_seg(p, vec2<f32>(0.5, -0.1), vec2<f32>(0.64, 0.5)));
            d = min(d, sd_seg(p, vec2<f32>(-0.7, 0.52), vec2<f32>(0.7, 0.52)));
            return min(d - w, length(p - vec2<f32>(0.0, 0.8)) - 0.15);
        }
        case 19u: { // bars
            var d = sd_seg(p, vec2<f32>(-0.55, 0.7), vec2<f32>(-0.55, 0.0));
            d = min(d, sd_seg(p, vec2<f32>(0.0, 0.7), vec2<f32>(0.0, -0.7)));
            d = min(d, sd_seg(p, vec2<f32>(0.55, 0.7), vec2<f32>(0.55, -0.3)));
            return d - 0.17;
        }
        case 20u: { // video camera
            var d = abs(sd_rrect(p - vec2<f32>(-0.18, 0.0), vec2<f32>(0.52, 0.4), 0.12));
            d = min(d, sd_seg(p, vec2<f32>(0.42, -0.08), vec2<f32>(0.8, -0.34)));
            d = min(d, sd_seg(p, vec2<f32>(0.8, -0.34), vec2<f32>(0.8, 0.34)));
            return min(d, sd_seg(p, vec2<f32>(0.8, 0.34), vec2<f32>(0.42, 0.08))) - w;
        }
        default: { // heart-ish dot
            return length(p) - 0.4;
        }
    }
}

// ---- glass shading ------------------------------------------------------

// Solid icons for the selected tab: home and person are filled shapes, the
// rest get a heavier stroke.
fn icon_filled(id: u32, p: vec2<f32>) -> f32 {
    switch id {
        case 0u: {
            let q = p.y + 0.9 - abs(p.x) * 0.95;
            let roof = max(-q / 1.38, p.y - 0.02) - 0.04;
            let body = sd_rrect(p - vec2<f32>(0.0, 0.46), vec2<f32>(0.62, 0.38), 0.07);
            let door = sd_rrect(p - vec2<f32>(0.0, 0.58), vec2<f32>(0.17, 0.3), 0.05);
            return max(min(roof, body), -door);
        }
        case 4u: {
            let head = length(p - vec2<f32>(0.0, -0.42)) - 0.36;
            let body = max(length(p - vec2<f32>(0.0, 1.0)) - 0.78, p.y - 0.86);
            return min(head, body);
        }
        case 16u: {
            let a = (0.7 * (p.x + 0.5) - 1.25 * (p.y + 0.7)) / 1.4326;
            let b = (0.7 * (p.x + 0.5) + 1.25 * (p.y - 0.7)) / 1.4326;
            return max(max(-0.5 - p.x, max(a, b)), -9.0) - 0.07;
        }
        case 17u: {
            return min(sd_rrect(p - vec2<f32>(-0.34, 0.0), vec2<f32>(0.2, 0.68), 0.09), sd_rrect(p - vec2<f32>(0.34, 0.0), vec2<f32>(0.2, 0.68), 0.09));
        }
        default: {
            return icon_field(id, p) - 0.045;
        }
    }
}

fn backdrop(px: vec2<f32>, blur: f32) -> vec3<f32> {
    let uv = clamp(px * f.screen.zw, vec2<f32>(0.0), vec2<f32>(1.0));
    if (blur <= 0.001) {
        return textureSampleLevel(scene, lin, uv, 0.0).rgb;
    }
    if (blur >= 0.999) {
        return textureSampleLevel(blurred, lin, uv, 0.0).rgb;
    }
    let sharp = textureSampleLevel(scene, lin, uv, 0.0).rgb;
    let soft = textureSampleLevel(blurred, lin, uv, 0.0).rgb;
    return mix(sharp, soft, blur);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Slope of the rim surface at s (0 = inner end of the band, 1 = outer edge).
fn profile_slope(s: f32, prof: u32) -> f32 {
    var k: f32;
    switch prof {
        case 1u: { // squircle: flat top, steep thin rim
            let s4 = s * s * s * s;
            k = s * s * s / pow(max(1.0 - s4, 1e-4), 0.75);
        }
        case 2u: { // soft dome
            k = 1.5707963 * sin(s * 1.5707963);
        }
        case 3u: { // dished
            k = -0.75 * s / sqrt(max(1.0 - s * s, 1e-4));
        }
        default: { // quarter circle
            k = s / sqrt(max(1.0 - s * s, 1e-4));
        }
    }
    return clamp(k, -6.0, 6.0);
}

// Snell: a ray straight down through a surface tilted by `slope` leaves at
// an angle; its sideways travel per unit depth is tan(incident - refracted).
fn snell_bend(slope: f32, ior: f32) -> f32 {
    let ti = atan(abs(slope));
    let tt = asin(clamp(sin(ti) / max(ior, 1.0), -1.0, 1.0));
    return sign(slope) * tan(ti - tt);
}

fn light_dir3(l: vec4<f32>) -> vec3<f32> {
    return normalize(vec3<f32>(-l.xy, max(l.w, 0.35)));
}

// p0: radius, kind, refraction px (glass thickness), dispersion
// p1: blur, specular, saturation, rim band px
// p2: hairline, edge shade, adaptive legibility, magnification
// p3: profile, ior, blur falloff
// Liquid Glass, after the liquid-rust shader (MIT/Apache): squircle bevel refracted by Snell's
// law, frost, light/dark face tone, a lit crisp line and soft inner rim shadows.
var<private> in_half: vec2<f32>;
var<private> in_radius: f32;

fn lq_erf(x: f32) -> f32 {
    let c = clamp(x, -4.0, 4.0);
    return tanh(c * (1.1283792 + 0.1003 * c * c));
}

fn lq_phi(x: f32, sigma: f32) -> f32 {
    return 0.5 + 0.5 * lq_erf(x / (max(sigma, 1e-3) * 1.4142135));
}

fn lq_lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.3, 0.59, 0.11));
}

fn lq_setlum(c: vec3<f32>, l: f32) -> vec3<f32> {
    var x = c + vec3<f32>(l - lq_lum(c));
    let lx = lq_lum(x);
    let lo = min(min(x.r, x.g), x.b);
    let hi = max(max(x.r, x.g), x.b);
    if (lo < 0.0) {
        x = vec3<f32>(lx) + (x - vec3<f32>(lx)) * lx / max(lx - lo, 1e-5);
    }
    if (hi > 1.0) {
        x = vec3<f32>(lx) + (x - vec3<f32>(lx)) * (1.0 - lx) / max(hi - lx, 1e-5);
    }
    return x;
}

fn lq_tone(c: vec3<f32>, a: vec4<f32>, b: vec2<f32>) -> vec3<f32> {
    var x = min(c + vec3<f32>(a.x), vec3<f32>(1.0));
    x = mix(x, lq_setlum(x, a.y), a.z);
    x = mix(x, vec3<f32>(1.0), a.w);
    return mix(x, min(x, vec3<f32>(b.x)), b.y);
}

fn lq_slope(t: f32) -> f32 {
    let u = 1.0 - t;
    let u3 = u * u * u;
    return u3 * pow(max(1.0 - u3 * u, 1e-5), -0.75);
}

fn lq_refract(slope: f32, eta: f32) -> f32 {
    let th = atan(slope);
    return tan(th - asin(clamp(sin(th) / eta, -1.0, 1.0)));
}

fn lq_frost(q: vec2<f32>, sigma: f32) -> vec3<f32> {
    return backdrop(q, clamp(sigma / 14.0, 0.0, 1.0));
}

fn shade_glass(px: vec2<f32>, d: f32, n: vec2<f32>, coh: f32, tint: vec4<f32>, p0: vec4<f32>, p1: vec4<f32>, p2: vec4<f32>, p3: vec4<f32>, ctr: vec2<f32>, vy: f32) -> vec4<f32> {
    let cover = clamp(0.5 - d, 0.0, 1.0);
    let pt = f.screen.x / 360.0;
    let depth = max(p1.w, 1.0);
    let t = clamp(-d / depth, 0.0, 1.0);
    let sigma = p1.x * 14.0 * f.fx.y;
    let reach = p0.z * f.fx.x;
    let zoom = (ctr - px) * clamp(p2.w, 0.0, 0.9);

    // ripple: a ring of bent light running out from the finger
    let rp = f.ripple;
    var shift = zoom * coh;
    if (rp.w > 0.001) {
        let to = px - rp.xy;
        let dist = length(to);
        let x = (dist - rp.z) / max(depth * 0.6, 8.0);
        shift = shift + to / max(dist, 1e-3) * exp(-x * x) * rp.w * depth * 0.35;
    }

    var col: vec3<f32>;
    if (t < 1.0 && reach > 0.0) {
        let slope = lq_slope(t);
        let off_g = reach * lq_refract(slope, 1.5);
        let disp = p0.w * f.fx.w * 0.25;
        if (disp > 0.001) {
            let off_r = reach * lq_refract(slope, 1.5 - disp);
            let off_b = reach * lq_refract(slope, 1.5 + disp);
            col = vec3<f32>(lq_frost(px - n * off_r + shift, sigma).r, lq_frost(px - n * off_g + shift, sigma).g, lq_frost(px - n * off_b + shift, sigma).b);
        } else {
            col = lq_frost(px - n * off_g + shift, sigma);
        }
    } else {
        col = lq_frost(px + shift, sigma);
    }
    let l0 = luma(col);
    col = mix(vec3<f32>(l0), col, p1.z);

    var g = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    let cuv = clamp(ctr * f.screen.zw, vec2<f32>(0.0), vec2<f32>(1.0));
    let bg = luma(pow(textureSampleLevel(blurred, lin, cuv, 0.0).rgb, vec3<f32>(1.0 / 2.2)));
    if (p3.w > 0.001) {
        let scheme_edge = select(1.2, -0.2, f.backdrop.x > 0.5);
        let flip = mix(scheme_edge, 0.36, p2.z);
        let lightness = smoothstep(flip - 0.06, flip + 0.06, bg);
        let lt = lq_tone(g, vec4<f32>(0.0, 0.92, 0.3, 0.2), vec2<f32>(0.75, 0.1));
        let dk = lq_tone(g, vec4<f32>(0.03, 0.25, 0.2, 0.0), vec2<f32>(0.0, 0.25));
        g = mix(g, mix(dk, lt, lightness), clamp(p3.w, 0.0, 1.0));
    }
    g = mix(g, pow(max(tint.rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)), tint.a);

    // lit line, brightest where the edge faces the light
    let ld = normalize(f.light.xy + vec2<f32>(1e-5, 0.0));
    let facing = dot(n, ld);
    let splay = 0.2;
    let lit = splay + (1.0 - splay) * pow(max(facing, 0.0), 2.0);
    let back = splay + (0.4 - splay) * pow(max(-facing, 0.0), 2.0);
    let dir = select(back, lit, facing > 0.0);
    let line = exp(d / (0.25 * pt * (1.0 + splay)));
    let gl = lq_lum(g);
    let vivid = vec3<f32>(gl) + (g - vec3<f32>(gl)) * 2.2;
    g = mix(g, vivid * 1.45 + vec3<f32>(0.05), clamp(line * dir * p1.y * 0.3 * 2.5, 0.0, 1.0));

    // soft inner rim light and shade (Figma inner shadows from Apple's kit)
    let hs = in_half;
    if (-d < 45.0 * pt) {
        let o = 40.0 * pt;
        let away = -ld * o;
        let rr = in_radius;
        let q = px - ctr;
        let h1 = sd_squircle(q - away, hs, rr) - o;
        let h2 = sd_squircle(q + away, hs, rr) - o;
        let rims = lq_phi(h1, 5.0 * pt) + lq_phi(h2, 5.0 * pt);
        g = g + vec3<f32>(p2.x * 0.2 * rims);
        g = g - vec3<f32>(p2.y * lq_phi(h1, 15.0 * pt));
    }

    let tg = f.touch;
    if (tg.z > 0.001) {
        let dd = (px - tg.xy) / max(tg.w, 1.0);
        g = g + vec3<f32>(0.22 * tg.z * exp(-dot(dd, dd))) * (1.0 - clamp(g, vec3<f32>(0.0), vec3<f32>(1.0)));
    }
    let c = pow(max(g, vec3<f32>(0.0)), vec3<f32>(2.2));
    return vec4<f32>(c * cover, cover);
}

// Text and icons on glass: colour pulled from the blurred backdrop, lifted
// so it stays bright (Apple vibrancy).
fn vibrant(px: vec2<f32>, color: vec3<f32>, v: f32) -> vec3<f32> {
    if (v <= 0.001) {
        return color;
    }
    let uv = clamp(px * f.screen.zw, vec2<f32>(0.0), vec2<f32>(1.0));
    let bg = textureSampleLevel(blurred, lin, uv, 0.0).rgb;
    let l = luma(bg);
    let sat = mix(vec3<f32>(l), bg, 2.2);
    let lifted = clamp(sat * 0.55 + vec3<f32>(0.55), vec3<f32>(0.0), vec3<f32>(1.0));
    return mix(color, lifted * color, v);
}

// ---- entry --------------------------------------------------------------

@fragment
fn fs_main(in: VOut) -> @location(0) vec4<f32> {
    let k = kind_of(in.p0);

    if (k == KIND_GLYPH) {
        let lp = (in.px - in.rect.xy) / in.rect.zw;
        if (any(lp < vec2<f32>(0.0)) || any(lp >= vec2<f32>(1.0))) {
            discard;
        }
        let cell = u32(in.p2.y + 0.5);
        let origin = vec2<u32>((cell % 8u) * 8u, (cell / 8u) * 8u);
        let g = vec2<u32>(u32(lp.x * 5.0), u32(lp.y * 7.0));
        if (textureLoad(font, origin + g, 0).r < 0.5) {
            discard;
        }
        return vec4<f32>(in.color.rgb * in.color.a, in.color.a);
    }

    if (k == KIND_TEXT) {
        let lp = clamp((in.px - in.rect.xy) / in.rect.zw, vec2<f32>(0.0), vec2<f32>(1.0));
        let uv = mix(in.p1.xy, in.p1.zw, lp);
        let a = textureSampleLevel(atlas, lin, uv, 0.0).a * in.color.a;
        if (a <= 0.002) {
            discard;
        }
        return vec4<f32>(vibrant(in.px, in.color.rgb, in.p2.w) * a, a);
    }

    if (k == KIND_IMAGE) {
        let half = in.rect.zw * 0.5;
        let r = clamp(in.p0.x, 0.0, min(half.x, half.y));
        let d = sd_rrect(in.px - in.rect.xy - half, half, r);
        let cover = clamp(0.5 - d, 0.0, 1.0) * in.color.a;
        if (cover <= 0.0) {
            discard;
        }
        let lp = clamp((in.px - in.rect.xy) / in.rect.zw, vec2<f32>(0.0), vec2<f32>(1.0));
        let uv = mix(in.p1.xy, in.p1.zw, lp);
        var c: vec3<f32>;
        var cv = cover;
        if (in.p0.z > 0.5) {
            c = textureSampleLevel(photo, lin, uv, 0.0).rgb;
        } else {
            // atlas pictures (emoji) are straight-alpha: transparent pixels must stay transparent
            let t = textureSampleLevel(atlas, lin, uv, 0.0);
            c = t.rgb;
            cv = cover * t.a;
        }
        c = c * in.color.rgb;
        return vec4<f32>(c * cv, cv);
    }

    if (k == KIND_ICON) {
        let half = in.rect.zw * 0.5;
        let p = (in.px - in.rect.xy - half) / half.x;
        let id = u32(in.p2.y + 0.5);
        let d = select(icon_field(id, p), icon_filled(id, p), in.p2.x > 0.5) * half.x;
        let a = clamp(0.5 - d, 0.0, 1.0) * in.color.a;
        if (a <= 0.0) {
            discard;
        }
        return vec4<f32>(vibrant(in.px, in.color.rgb, in.p2.w) * a, a);
    }

    if (k == KIND_GROUP) {
        let fl = group_field(in.px, max(in.p1.w, 1.0));
        if (fl.d > 1.0) {
            discard;
        }
        in_half = in.rect.zw * 0.5;
        in_radius = min(in.p0.x * 1.3, min(in_half.x, in_half.y));
        return shade_glass(in.px, fl.d, fl.n, fl.coh, vec4<f32>(fl.color, in.color.a), in.p0, in.p1, in.p2, in.p3, in.rect.xy + in.rect.zw * 0.5, clamp((in.px.y - in.rect.y) / max(in.rect.w, 1.0), 0.0, 1.0));
    }

    let half = in.rect.zw * 0.5;
    var r = clamp(in.p0.x, 0.0, min(half.x, half.y));
    let lp = in.px - (in.rect.xy + half);
    var d = sd_rrect(lp, half, r);
    if (k == KIND_GLASS) {
        r = min(r * 1.3, min(half.x, half.y));
        d = sd_squircle(lp, half, r);
    }

    if (k == KIND_SHADOW) {
        // fully under the glass it belongs to: nothing visible, skip blending
        if (in.p2.w > 0.0 && d < -in.p2.w) {
            discard;
        }
        let soft = max(in.p2.z, 1.0);
        let a = in.color.a * (1.0 - smoothstep(-soft * 0.5, soft, d));
        if (in.p1.x <= 0.001 && in.p1.y <= 0.001) {
            return vec4<f32>(in.color.rgb * a, a);
        }
        // coloured shadow: the light that crossed the glass keeps its colour
        let uv = clamp((in.px - in.p1.zw) * f.screen.zw, vec2<f32>(0.0), vec2<f32>(1.0));
        let through = textureSampleLevel(blurred, lin, uv, 0.0).rgb;
        let l = luma(through);
        let tinted = mix(vec3<f32>(l), through, 2.0) * 0.35;
        let rgb = mix(in.color.rgb, tinted, in.p1.x);
        // caustic: the glass focuses light into a bright soft patch inside the shadow
        let inner = -d / max(min(half.x, half.y), 1.0);
        let focus = exp(-pow((inner - 0.35) * 4.0, 2.0)) * in.p1.y;
        let glow = clamp(through * 1.4 + vec3<f32>(0.25), vec3<f32>(0.0), vec3<f32>(1.0)) * focus * 0.5;
        return vec4<f32>(rgb * a + glow * clamp(0.5 - d, 0.0, 1.0), a);
    }

    if (d > 1.0) {
        discard;
    }

    if (k == KIND_GLASS) {
        in_half = half;
        in_radius = r;
        let n = rrect_normal(lp, half, r, max(in.p1.w, 1.0));
        return shade_glass(in.px, d, n.xy, n.z, in.color, in.p0, in.p1, in.p2, in.p3, in.rect.xy + half, clamp((in.px.y - in.rect.y) / max(in.rect.w, 1.0), 0.0, 1.0));
    }

    let a = clamp(0.5 - d, 0.0, 1.0) * in.color.a;
    return vec4<f32>(in.color.rgb * a, a);
}
