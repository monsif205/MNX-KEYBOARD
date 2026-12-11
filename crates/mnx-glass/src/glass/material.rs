// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! GlassMaterial: every visual property of a glass surface, all adjustable.
//! Defaults describe clear, lens-like glass: content stays readable through the
//! body, the rim bends what lies around the shape into it, light catches the edge.

/// Cross-section of the rim: how the surface rises from the edge to the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Profile {
    /// Quarter circle: strong bend right at the edge.
    #[default]
    Circle = 0,
    /// Superellipse: flat top, the bend packed into a thin outer rim (iOS).
    Squircle = 1,
    /// Soft dome: bend spread over the whole band.
    Convex = 2,
    /// Dished: bends the other way, the body shrinks what is behind it.
    Concave = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct GlassMaterial {
    pub radius: f32,
    /// Rim displacement in pixels; positive pulls surrounding content into the rim.
    pub refraction: f32,
    /// 0..1, colour separation of the bent rim.
    pub dispersion: f32,
    /// 0 clear backdrop .. 1 fully frosted.
    pub blur: f32,
    pub specular: f32,
    pub saturation: f32,
    /// Width of the curved rim in pixels.
    pub band: f32,
    /// rgb tint, a = tint strength.
    pub tint: [f32; 4],
    /// Hairline at the very edge, 0..1.
    pub border: f32,
    /// Darkening of the rim facing away from the light, 0..1.
    pub edge_shade: f32,
    /// 0..1, pulls the interior to a tone that keeps white text readable on any backdrop.
    pub adapt: f32,
    /// 0..0.9, convex magnification of everything under the body.
    pub zoom: f32,
    pub profile: Profile,
    /// Index of refraction: 1.0 no bend, 1.5 glass, 2.4 diamond.
    pub ior: f32,
    /// 0..1, frost rises toward the middle while the rim stays clear.
    pub blur_falloff: f32,
    /// 0..1, soft vertical light across the upper part of the glass (iOS bars).
    pub sheen: f32,
}

impl Default for GlassMaterial {
    fn default() -> Self {
        Self {
            radius: 28.0,
            refraction: 34.0,
            dispersion: 0.5,
            blur: 0.18,
            specular: 1.0,
            saturation: 1.5,
            band: 30.0,
            tint: [1.0, 1.0, 1.0, 0.04],
            border: 0.0,
            edge_shade: 0.5,
            adapt: 0.0,
            zoom: 0.0,
            profile: Profile::Squircle,
            ior: 1.5,
            blur_falloff: 0.0,
            sheen: 0.0,
        }
    }
}

/// System look. Light glass is milky and bright, dark glass is smoky.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

impl GlassMaterial {
    pub fn with_radius(mut self, r: f32) -> Self {
        self.radius = r;
        self
    }

    pub fn with_tint(mut self, tint: [f32; 4]) -> Self {
        self.tint = tint;
        self
    }

    /// Apple style thickness levels, from almost clear to heavy frost.
    pub fn ultra_thin() -> Self {
        Self { blur: 0.35, tint: [1.0, 1.0, 1.0, 0.03], saturation: 1.8, adapt: 0.2, ..Self::default() }
    }

    pub fn thin() -> Self {
        Self { blur: 0.55, tint: [1.0, 1.0, 1.0, 0.06], saturation: 1.7, adapt: 0.35, blur_falloff: 0.3, ..Self::default() }
    }

    pub fn regular() -> Self {
        Self { blur: 0.8, tint: [1.0, 1.0, 1.0, 0.10], saturation: 1.6, adapt: 0.5, blur_falloff: 0.4, ..Self::default() }
    }

    pub fn thick() -> Self {
        Self { blur: 1.0, tint: [0.92, 0.94, 1.0, 0.22], saturation: 1.4, adapt: 0.7, ..Self::default() }
    }

    /// Clear lens: no frost, strong bend, magnifies.
    pub fn clear() -> Self {
        Self { blur: 0.0, refraction: 46.0, zoom: 0.15, ior: 1.7, tint: [1.0, 1.0, 1.0, 0.0], ..Self::default() }
    }

    pub fn with_profile(mut self, p: Profile) -> Self {
        self.profile = p;
        self
    }

    /// Frosted variant for panels that carry dense text.
    pub fn frosted(mut self) -> Self {
        self.blur = 0.85;
        self.tint[3] = self.tint[3].max(0.10);
        self.adapt = 0.6;
        self
    }

    /// iOS light bar: bright milky glass that takes the colour behind it,
    /// light pouring from the top, thick white rim.
    pub fn ios_light() -> Self {
        Self {
            blur: 0.55,
            refraction: 22.0,
            dispersion: 0.0,
            saturation: 1.7,
            specular: 1.0,
            tint: [1.0, 1.0, 1.0, 0.26],
            border: 0.8,
            edge_shade: 0.0,
            adapt: 0.0,
            sheen: 0.0,
            blur_falloff: 0.0,
            band: 14.0,
            ..Self::default()
        }
    }

    /// iOS dark bar: smoky glass, light grey rim, content shows through.
    pub fn ios_dark() -> Self {
        Self {
            blur: 0.50,
            refraction: 24.0,
            dispersion: 0.0,
            saturation: 1.5,
            specular: 1.0,
            tint: [0.05, 0.05, 0.08, 0.32],
            border: 0.75,
            edge_shade: 0.25,
            adapt: 0.0,
            sheen: 0.0,
            blur_falloff: 0.0,
            band: 14.0,
            ..Self::default()
        }
    }

    /// Clear glass in the iOS 26 manner: almost see-through, content bends only at the rim,
    /// one thin bright edge, no thick ring, no painted sheen. Dark or light only changes the
    /// faint tint that keeps icons readable.
    pub fn ios_clear(a: Appearance) -> Self {
        let tint = match a {
            Appearance::Light => [1.0, 1.0, 1.0, 0.22],
            Appearance::Dark => [0.02, 0.02, 0.03, 0.16],
        };
        Self {
            refraction: 22.0,
            dispersion: 0.03,
            blur: 0.40,
            specular: 0.85,
            saturation: 1.3,
            tint,
            border: 0.10,
            edge_shade: 0.0,
            adapt: 0.0,
            zoom: 0.0,
            ior: 1.45,
            blur_falloff: 0.0,
            sheen: 0.0,
            ..Self::default()
        }
    }

    /// Frosted bars and pills: the content under them is strongly blurred, the edge barely bends.
    pub fn ios_frosted(a: Appearance) -> Self {
        let tint = match a {
            Appearance::Light => [1.0, 1.0, 1.0, 0.38],
            Appearance::Dark => [0.04, 0.04, 0.05, 0.34],
        };
        Self { refraction: 6.0, dispersion: 0.0, blur: 0.95, specular: 0.45, saturation: 1.2, tint, border: 0.12, edge_shade: 0.0, adapt: 0.0, zoom: 0.0, ior: 1.3, blur_falloff: 0.0, sheen: 0.0, ..Self::default() }
    }

    /// One entry point for app bars and keyboard: `style` 0 clear liquid, 1 frosted.
    pub fn bar(a: Appearance, style: u8) -> Self {
        if style == 1 { Self::ios_frosted(a) } else { Self::ios_clear(a) }
    }

    pub fn appearance(a: Appearance) -> Self {
        match a {
            Appearance::Light => Self::ios_light(),
            Appearance::Dark => Self::ios_dark(),
        }
    }

    /// True when the tint makes this glass bright (dark ink reads best on it).
    pub fn is_light(&self) -> bool {
        let l = 0.299 * self.tint[0] + 0.587 * self.tint[1] + 0.114 * self.tint[2];
        l * self.tint[3] + 0.0 > 0.2
    }
}
