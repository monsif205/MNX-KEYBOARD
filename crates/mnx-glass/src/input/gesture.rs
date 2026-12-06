// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Multi-touch gestures: keeps every active finger and reports, each frame,
//! how the first two moved: pan of their centre, pinch scale, rotation.
//! With one finger it reports pan only; taps and double taps are detected too.

use crate::input::{Phase, Touch};

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    /// Centre movement since last frame, pixels.
    pub pan: (f32, f32),
    /// Scale factor since last frame (1 = unchanged).
    pub scale: f32,
    /// Rotation since last frame, radians.
    pub rotate: f32,
    /// Current centre of the fingers.
    pub center: (f32, f32),
    pub fingers: usize,
}

pub enum Tap {
    None,
    Single(f32, f32),
    Double(f32, f32),
}

#[derive(Default)]
pub struct Gestures {
    active: Vec<(i32, f32, f32)>,
    prev: Option<((f32, f32), f32, f32, usize)>,
    down_at: Option<(i32, f32, f32, f32)>,
    last_tap: Option<(f32, f32, f32)>,
    clock: f32,
    travelled: f32,
}

fn pair(a: (f32, f32), b: (f32, f32)) -> ((f32, f32), f32, f32) {
    let c = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (c, dx.hypot(dy).max(1.0), dy.atan2(dx))
}

impl Gestures {
    pub fn fingers(&self) -> usize {
        self.active.len()
    }

    /// Feeds this frame's touches; `slop` is the move distance that cancels a tap.
    pub fn update(&mut self, touches: &[Touch], dt: f32, slop: f32) -> (Motion, Tap) {
        self.clock += dt;
        let mut tap = Tap::None;
        for t in touches {
            match t.phase {
                Phase::Down => {
                    self.active.push((t.id, t.x, t.y));
                    if self.active.len() == 1 {
                        self.down_at = Some((t.id, t.x, t.y, self.clock));
                        self.travelled = 0.0;
                    } else {
                        self.down_at = None;
                    }
                }
                Phase::Move => {
                    if let Some(a) = self.active.iter_mut().find(|a| a.0 == t.id) {
                        self.travelled += (t.x - a.1).hypot(t.y - a.2);
                        *a = (t.id, t.x, t.y);
                    }
                }
                Phase::Up => {
                    self.active.retain(|a| a.0 != t.id);
                    if let Some((id, _, _, at)) = self.down_at.take() {
                        if id == t.id && self.travelled < slop && self.clock - at < 0.35 {
                            tap = match self.last_tap {
                                Some((x, y, when)) if self.clock - when < 0.3 && (x - t.x).hypot(y - t.y) < slop * 3.0 => {
                                    self.last_tap = None;
                                    Tap::Double(t.x, t.y)
                                }
                                _ => {
                                    self.last_tap = Some((t.x, t.y, self.clock));
                                    Tap::Single(t.x, t.y)
                                }
                            };
                        }
                    }
                }
            }
        }

        let n = self.active.len();
        let now = match n {
            0 => None,
            1 => Some(((self.active[0].1, self.active[0].2), 1.0, 0.0, 1)),
            _ => {
                let (c, d, a) = pair((self.active[0].1, self.active[0].2), (self.active[1].1, self.active[1].2));
                Some((c, d, a, 2))
            }
        };
        let mut m = Motion { scale: 1.0, fingers: n, ..Default::default() };
        if let Some((c, d, a, k)) = now {
            m.center = c;
            if let Some((pc, pd, pa, _)) = self.prev.filter(|p| p.3 == k) {
                m.pan = (c.0 - pc.0, c.1 - pc.1);
                if k == 2 {
                    m.scale = d / pd;
                    let mut r = a - pa;
                    if r > std::f32::consts::PI {
                        r -= std::f32::consts::TAU;
                    } else if r < -std::f32::consts::PI {
                        r += std::f32::consts::TAU;
                    }
                    m.rotate = r;
                }
            }
        }
        self.prev = now;
        (m, tap)
    }
}
