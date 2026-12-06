// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GPU instance layout shared with shaders/ui.wgsl (6 x vec4 = 96 bytes).

#[repr(u32)]
#[derive(Clone, Copy)]
pub enum Kind {
    Solid = 0,
    Glass = 1,
    Glyph = 2,
    Shadow = 3,
    Group = 4,
    Icon = 5,
    Image = 6,
    Text = 7,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Instance {
    pub rect: [f32; 4],
    pub color: [f32; 4],
    /// radius, kind, refraction, dispersion
    pub p0: [f32; 4],
    /// blur mix, specular, saturation, edge band
    pub p1: [f32; 4],
    /// hairline, edge shade / glyph cell / icon id, shadow softness / adapt, shadow hidden depth
    pub p2: [f32; 4],
    /// glass: rim profile, index of refraction, blur falloff, reserved
    pub p3: [f32; 4],
}

pub const INSTANCE_STRIDE: u32 = std::mem::size_of::<Instance>() as u32;
pub const INSTANCE_VEC4S: u32 = 6;
