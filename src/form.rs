use glam::{Vec2, Vec3};

use crate::mesh::Mesh;
use crate::noise::fbm;

/// A shape built from soft parts. The parts blend into one smooth surface, so
/// the result has no blocky joins and no leftover primitive.
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Part {
    Sphere {
        c: Vec3,
        r: f32,
    },
    Ellipsoid {
        c: Vec3,
        r: Vec3,
    },
    Capsule {
        a: Vec3,
        b: Vec3,
        r: f32,
    },
    /// A limb or a horn: a capsule whose radius changes along its length.
    Cone {
        a: Vec3,
        b: Vec3,
        ra: f32,
        rb: f32,
    },
    RoundBox {
        c: Vec3,
        half: Vec3,
        r: f32,
    },
    /// A body of revolution. Keys are (height 0..1, radius).
    Lathe {
        y0: f32,
        y1: f32,
        keys: &'static [(f32, f32)],
    },
}

impl Part {
    pub fn dist(&self, p: Vec3) -> f32 {
        match *self {
            Part::Sphere { c, r } => p.distance(c) - r,
            Part::Ellipsoid { c, r } => {
                let q = (p - c) / r;
                (q.length() - 1.0) * r.min_element()
            }
            Part::Capsule { a, b, r } => segment_dist(p, a, b) - r,
            Part::Cone { a, b, ra, rb } => round_cone(p, a, b, ra, rb),
            Part::RoundBox { c, half, r } => {
                let q = (p - c).abs() - half;
                q.max(Vec3::ZERO).length() + q.x.max(q.y).max(q.z).min(0.0) - r
            }
            Part::Lathe { y0, y1, keys } => {
                let mid = (y0 + y1) * 0.5;
                let half = ((y1 - y0) * 0.5).abs();
                let t = ((p.y - y0) / (y1 - y0)).clamp(0.0, 1.0);
                let radius = lathe_radius(keys, t);
                let q = Vec2::new(
                    Vec2::new(p.x, p.z).length() - radius,
                    (p.y - mid).abs() - half,
                );
                q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
            }
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Part::Sphere { c, r } => (c - Vec3::splat(r), c + Vec3::splat(r)),
            Part::Ellipsoid { c, r } => (c - r, c + r),
            Part::Capsule { a, b, r } => (a.min(b) - Vec3::splat(r), a.max(b) + Vec3::splat(r)),
            Part::Cone { a, b, ra, rb } => {
                let r = ra.max(rb);
                (a.min(b) - Vec3::splat(r), a.max(b) + Vec3::splat(r))
            }
            Part::RoundBox { c, half, r } => (c - half - Vec3::splat(r), c + half + Vec3::splat(r)),
            Part::Lathe { y0, y1, keys } => {
                let r = keys.iter().fold(0.0f32, |m, k| m.max(k.1));
                (
                    Vec3::new(-r, y0, -r),
                    Vec3::new(r, y1, r),
                )
            }
        }
    }
}

/// How the whole shape is pulled away from a machine-made pose.
#[derive(Clone, Copy)]
pub struct Warp {
    /// Lean the top away from the base.
    pub bend: f32,
    /// Turn the section as it rises. Radians per unit of height.
    pub twist: f32,
    /// How far the section leaves a circle.
    pub lobe: f32,
    /// How many lobes the section has. Whole numbers keep the seam closed.
    pub lobes: f32,
    /// Large soft lumps.
    pub lump: f32,
    pub seed: u32,
}

impl Default for Warp {
    fn default() -> Self {
        Self {
            bend: 0.0,
            twist: 0.0,
            lobe: 0.0,
            lobes: 5.0,
            lump: 0.0,
            seed: 7,
        }
    }
}

impl Warp {
    pub fn apply(&self, p: Vec3) -> Vec3 {
        let mut q = p;
        if self.twist != 0.0 {
            let a = q.y * self.twist;
            let (s, c) = a.sin_cos();
            q = Vec3::new(q.x * c - q.z * s, q.y, q.x * s + q.z * c);
        }
        if self.bend != 0.0 {
            q.x += self.bend * q.y * q.y;
        }
        if self.lobe != 0.0 {
            let angle = q.z.atan2(q.x);
            let k = 1.0 + self.lobe * (angle * self.lobes).sin();
            q.x *= k;
            q.z *= k;
        }
        if self.lump != 0.0 {
            let mask = 0.6 + 0.4 * (q.y * 1.7 + 0.3).sin();
            q += q.normalize_or_zero() * fbm(q * 1.6, self.seed, 2) * self.lump * mask;
        }
        q
    }
}

pub struct Shape {
    pub parts: Vec<Part>,
    pub carves: Vec<Part>,
    pub blend: f32,
    pub carve_blend: f32,
    pub warp: Warp,
}

impl Shape {
    pub fn dist(&self, p: Vec3) -> f32 {
        let q = self.warp.apply(p);
        let mut d = f32::MAX;
        for part in &self.parts {
            d = smooth_min(d, part.dist(q), self.blend);
        }
        for carve in &self.carves {
            d = -smooth_min(-d, carve.dist(q), self.carve_blend);
        }
        d
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for part in self.parts.iter().chain(self.carves.iter()) {
            let (lo, hi) = part.bounds();
            min = min.min(lo);
            max = max.max(hi);
        }
        (min, max)
    }
}

fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn segment_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

/// A capsule whose radius runs from ra to rb.
fn round_cone(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let ba = b - a;
    let l2 = ba.length_squared().max(1e-9);
    let rr = ra - rb;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = p - a;
    let y = pa.dot(ba);
    let z = y - l2;
    let xv = pa * l2 - ba * y;
    let x2 = xv.length_squared();
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - rb;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - ra;
    }
    ((x2 * a2 * il2).sqrt() + y * rr) * il2 - ra
}

fn lathe_radius(keys: &[(f32, f32)], t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    for pair in keys.windows(2) {
        let (t0, r0) = pair[0];
        let (t1, r1) = pair[1];
        if t <= t1 || (t1 - t0).abs() < 1e-6 {
            let f = ((t - t0) / (t1 - t0).max(1e-6)).clamp(0.0, 1.0);
            let f = f * f * (3.0 - 2.0 * f);
            return r0 + (r1 - r0) * f;
        }
    }
    keys.last().map(|k| k.1).unwrap_or(0.3)
}

// ---------------------------------------------------------------------------
// Presets
// ---------------------------------------------------------------------------

const VASE: [(f32, f32); 9] = [
    (0.00, 0.30),
    (0.04, 0.36),
    (0.10, 0.27),
    (0.30, 0.46),
    (0.55, 0.54),
    (0.70, 0.40),
    (0.85, 0.29),
    (0.95, 0.33),
    (1.00, 0.37),
];

const VASE_MOUTH: [(f32, f32); 3] = [(0.0, 0.16), (0.5, 0.235), (1.0, 0.305)];

const MUG_WALL: [(f32, f32); 8] = [
    (0.00, 0.330),
    (0.02, 0.388),
    (0.06, 0.400),
    (0.45, 0.412),
    (0.80, 0.420),
    (0.94, 0.432),
    (0.98, 0.436),
    (1.00, 0.424),
];

const MUG_HOLLOW: [(f32, f32); 4] = [(0.0, 0.308), (0.4, 0.326), (0.85, 0.338), (1.0, 0.334)];

const TOTEM: [(f32, f32); 12] = [
    (0.00, 0.26),
    (0.03, 0.33),
    (0.08, 0.29),
    (0.20, 0.42),
    (0.30, 0.37),
    (0.45, 0.45),
    (0.55, 0.35),
    (0.65, 0.43),
    (0.80, 0.30),
    (0.88, 0.34),
    (0.96, 0.25),
    (1.00, 0.21),
];

/// Build one named shape. The caller then runs `humanize` on it.
pub fn shape(name: &str, seed: u32) -> Option<Shape> {
    let mut shape = Shape {
        parts: Vec::new(),
        carves: Vec::new(),
        blend: 0.16,
        carve_blend: 0.07,
        warp: Warp {
            seed,
            ..Warp::default()
        },
    };

    match name {
        "figure" => {
            // A small standing figure. Narrow waist, thin limbs, a head above
            // the shoulders: the parts a hand-made character has.
            shape.parts = vec![
                // pelvis
                Part::Ellipsoid {
                    c: Vec3::new(0.0, -0.33, 0.0),
                    r: Vec3::new(0.215, 0.16, 0.16),
                },
                // waist
                Part::Ellipsoid {
                    c: Vec3::new(0.0, -0.11, 0.0),
                    r: Vec3::new(0.205, 0.20, 0.16),
                },
                // chest
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.19, 0.02),
                    r: Vec3::new(0.255, 0.20, 0.155),
                },
                // shoulder caps
                Part::Capsule {
                    a: Vec3::new(0.09, 0.25, 0.0),
                    b: Vec3::new(0.22, 0.235, -0.01),
                    r: 0.085,
                },
                Part::Capsule {
                    a: Vec3::new(-0.09, 0.25, 0.0),
                    b: Vec3::new(-0.22, 0.235, -0.01),
                    r: 0.085,
                },
                // neck
                Part::Cone {
                    a: Vec3::new(0.0, 0.30, 0.0),
                    b: Vec3::new(0.0, 0.47, 0.005),
                    ra: 0.082,
                    rb: 0.072,
                },
                // head
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.605, 0.015),
                    r: Vec3::new(0.126, 0.138, 0.132),
                },
                // nose
                Part::Cone {
                    a: Vec3::new(0.0, 0.59, 0.12),
                    b: Vec3::new(0.0, 0.57, 0.162),
                    ra: 0.023,
                    rb: 0.019,
                },
                // eyes
                Part::Sphere {
                    c: Vec3::new(0.05, 0.62, 0.105),
                    r: 0.026,
                },
                Part::Sphere {
                    c: Vec3::new(-0.05, 0.62, 0.105),
                    r: 0.026,
                },
                // ears
                Part::Ellipsoid {
                    c: Vec3::new(0.115, 0.595, 0.0),
                    r: Vec3::new(0.022, 0.038, 0.028),
                },
                Part::Ellipsoid {
                    c: Vec3::new(-0.115, 0.595, 0.0),
                    r: Vec3::new(0.022, 0.038, 0.028),
                },
                // upper arms
                Part::Cone {
                    a: Vec3::new(0.245, 0.235, -0.01),
                    b: Vec3::new(0.315, -0.06, 0.02),
                    ra: 0.062,
                    rb: 0.05,
                },
                Part::Cone {
                    a: Vec3::new(-0.245, 0.235, -0.01),
                    b: Vec3::new(-0.315, -0.06, 0.02),
                    ra: 0.062,
                    rb: 0.05,
                },
                // forearms
                Part::Cone {
                    a: Vec3::new(0.315, -0.06, 0.02),
                    b: Vec3::new(0.335, -0.30, 0.07),
                    ra: 0.05,
                    rb: 0.038,
                },
                Part::Cone {
                    a: Vec3::new(-0.315, -0.06, 0.02),
                    b: Vec3::new(-0.335, -0.30, 0.07),
                    ra: 0.05,
                    rb: 0.038,
                },
                // hands
                Part::Ellipsoid {
                    c: Vec3::new(0.34, -0.36, 0.08),
                    r: Vec3::new(0.045, 0.072, 0.042),
                },
                Part::Ellipsoid {
                    c: Vec3::new(-0.34, -0.36, 0.08),
                    r: Vec3::new(0.045, 0.072, 0.042),
                },
                // thighs
                Part::Cone {
                    a: Vec3::new(0.135, -0.37, 0.0),
                    b: Vec3::new(0.13, -0.66, 0.01),
                    ra: 0.098,
                    rb: 0.065,
                },
                Part::Cone {
                    a: Vec3::new(-0.135, -0.37, 0.0),
                    b: Vec3::new(-0.13, -0.66, 0.01),
                    ra: 0.098,
                    rb: 0.065,
                },
                // shins
                Part::Cone {
                    a: Vec3::new(0.13, -0.66, 0.01),
                    b: Vec3::new(0.125, -0.92, 0.02),
                    ra: 0.065,
                    rb: 0.045,
                },
                Part::Cone {
                    a: Vec3::new(-0.13, -0.66, 0.01),
                    b: Vec3::new(-0.125, -0.92, 0.02),
                    ra: 0.065,
                    rb: 0.045,
                },
                // feet
                Part::Ellipsoid {
                    c: Vec3::new(0.125, -0.945, 0.055),
                    r: Vec3::new(0.052, 0.042, 0.095),
                },
                Part::Ellipsoid {
                    c: Vec3::new(-0.125, -0.945, 0.055),
                    r: Vec3::new(0.052, 0.042, 0.095),
                },
            ];
            shape.carves = vec![Part::Capsule {
                a: Vec3::new(-0.034, 0.535, 0.125),
                b: Vec3::new(0.034, 0.535, 0.125),
                r: 0.009,
            }];
            shape.blend = 0.05;
            shape.carve_blend = 0.02;
            shape.warp.bend = 0.012;
            shape.warp.lump = 0.004;
        }
        "creature" => {
            shape.parts = vec![
                // barrel body along Z
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.02, -0.06),
                    r: Vec3::new(0.40, 0.38, 0.58),
                },
                // chest
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.02, 0.34),
                    r: Vec3::new(0.36, 0.36, 0.30),
                },
                // haunch
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.03, -0.44),
                    r: Vec3::new(0.35, 0.34, 0.28),
                },
                // neck
                Part::Cone {
                    a: Vec3::new(0.0, 0.28, 0.44),
                    b: Vec3::new(0.0, 0.56, 0.68),
                    ra: 0.235,
                    rb: 0.175,
                },
                // head
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.68, 0.82),
                    r: Vec3::new(0.245, 0.225, 0.245),
                },
                // snout
                Part::Cone {
                    a: Vec3::new(0.0, 0.64, 0.98),
                    b: Vec3::new(0.0, 0.58, 1.16),
                    ra: 0.135,
                    rb: 0.088,
                },
                // ears
                Part::Cone {
                    a: Vec3::new(0.14, 0.86, 0.74),
                    b: Vec3::new(0.21, 1.06, 0.66),
                    ra: 0.082,
                    rb: 0.022,
                },
                Part::Cone {
                    a: Vec3::new(-0.14, 0.86, 0.74),
                    b: Vec3::new(-0.21, 1.06, 0.66),
                    ra: 0.082,
                    rb: 0.022,
                },
                // small horns
                Part::Cone {
                    a: Vec3::new(0.10, 0.86, 0.90),
                    b: Vec3::new(0.14, 0.99, 1.00),
                    ra: 0.034,
                    rb: 0.008,
                },
                Part::Cone {
                    a: Vec3::new(-0.10, 0.86, 0.90),
                    b: Vec3::new(-0.14, 0.99, 1.00),
                    ra: 0.034,
                    rb: 0.008,
                },
                // front legs
                Part::Cone {
                    a: Vec3::new(0.25, 0.10, 0.42),
                    b: Vec3::new(0.27, -0.66, 0.47),
                    ra: 0.135,
                    rb: 0.082,
                },
                Part::Cone {
                    a: Vec3::new(-0.25, 0.10, 0.42),
                    b: Vec3::new(-0.27, -0.66, 0.47),
                    ra: 0.135,
                    rb: 0.082,
                },
                // back legs
                Part::Cone {
                    a: Vec3::new(0.27, 0.05, -0.42),
                    b: Vec3::new(0.31, -0.66, -0.34),
                    ra: 0.15,
                    rb: 0.082,
                },
                Part::Cone {
                    a: Vec3::new(-0.27, 0.05, -0.42),
                    b: Vec3::new(-0.31, -0.66, -0.34),
                    ra: 0.15,
                    rb: 0.082,
                },
                // feet
                Part::Ellipsoid {
                    c: Vec3::new(0.27, -0.70, 0.52),
                    r: Vec3::new(0.09, 0.06, 0.13),
                },
                Part::Ellipsoid {
                    c: Vec3::new(-0.27, -0.70, 0.52),
                    r: Vec3::new(0.09, 0.06, 0.13),
                },
                Part::Ellipsoid {
                    c: Vec3::new(0.31, -0.70, -0.30),
                    r: Vec3::new(0.09, 0.06, 0.13),
                },
                Part::Ellipsoid {
                    c: Vec3::new(-0.31, -0.70, -0.30),
                    r: Vec3::new(0.09, 0.06, 0.13),
                },
                // tail
                Part::Cone {
                    a: Vec3::new(0.0, 0.16, -0.60),
                    b: Vec3::new(0.10, 0.48, -0.98),
                    ra: 0.088,
                    rb: 0.02,
                },
            ];
            shape.carves = vec![
                // eye sockets
                Part::Sphere {
                    c: Vec3::new(0.115, 0.73, 0.99),
                    r: 0.058,
                },
                Part::Sphere {
                    c: Vec3::new(-0.115, 0.73, 0.99),
                    r: 0.058,
                },
                // mouth
                Part::Capsule {
                    a: Vec3::new(-0.07, 0.55, 1.14),
                    b: Vec3::new(0.07, 0.55, 1.14),
                    r: 0.022,
                },
            ];
            shape.blend = 0.18;
            shape.warp.bend = 0.03;
            shape.warp.lump = 0.010;
        }
        "vase" => {
            shape.parts = vec![Part::Lathe {
                y0: -0.95,
                y1: 0.95,
                keys: &VASE,
            }];
            shape.carves = vec![Part::Lathe {
                y0: 0.30,
                y1: 1.30,
                keys: &VASE_MOUTH,
            }];
            shape.blend = 0.06;
            shape.warp.lobe = 0.045;
            shape.warp.lobes = 6.0;
            shape.warp.twist = 0.18;
            shape.warp.lump = 0.010;
        }
        "mug" => {
            // A cup: a turned wall with a hollow inside and a handle that
            // grows out of the side. The handle is a chain of capsules.
            shape.parts = vec![Part::Lathe {
                y0: -0.5,
                y1: 0.5,
                keys: &MUG_WALL,
            }];
            shape.carves = vec![Part::Lathe {
                y0: -0.36,
                y1: 0.72,
                keys: &MUG_HOLLOW,
            }];
            let (cx, cy, arc_r) = (0.56f32, 0.0f32, 0.30f32);
            let start = 132f32.to_radians();
            let segs = 28;
            for i in 0..segs {
                let a0 = -start + (2.0 * start) * i as f32 / segs as f32;
                let a1 = -start + (2.0 * start) * (i + 1) as f32 / segs as f32;
                shape.parts.push(Part::Capsule {
                    a: Vec3::new(cx + arc_r * a0.cos(), cy + arc_r * a0.sin(), 0.0),
                    b: Vec3::new(cx + arc_r * a1.cos(), cy + arc_r * a1.sin(), 0.0),
                    r: 0.075,
                });
            }
            shape.blend = 0.045;
            shape.carve_blend = 0.018;
            shape.warp.lump = 0.004;
        }
        "totem" => {
            shape.parts = vec![Part::Lathe {
                y0: -1.0,
                y1: 1.0,
                keys: &TOTEM,
            }];
            shape.carves = vec![
                Part::Sphere {
                    c: Vec3::new(0.0, 0.30, 0.34),
                    r: 0.14,
                },
                Part::Sphere {
                    c: Vec3::new(0.0, -0.55, 0.36),
                    r: 0.10,
                },
                Part::Capsule {
                    a: Vec3::new(-0.18, -0.62, 0.34),
                    b: Vec3::new(0.18, -0.62, 0.34),
                    r: 0.035,
                },
            ];
            shape.blend = 0.06;
            shape.warp.lobe = 0.085;
            shape.warp.lobes = 5.0;
            shape.warp.twist = -0.12;
            shape.warp.bend = 0.04;
            shape.warp.lump = 0.012;
        }
        "rock" => {
            shape.parts = vec![
                Part::Ellipsoid {
                    c: Vec3::new(0.0, 0.0, 0.0),
                    r: Vec3::new(0.70, 0.54, 0.62),
                },
                Part::Ellipsoid {
                    c: Vec3::new(0.16, 0.28, 0.10),
                    r: Vec3::new(0.34, 0.26, 0.30),
                },
            ];
            shape.carves = vec![
                Part::Sphere {
                    c: Vec3::new(0.52, 0.16, 0.26),
                    r: 0.34,
                },
                Part::Sphere {
                    c: Vec3::new(-0.46, -0.12, 0.28),
                    r: 0.32,
                },
                Part::Sphere {
                    c: Vec3::new(0.06, -0.40, -0.34),
                    r: 0.28,
                },
            ];
            shape.blend = 0.24;
            shape.carve_blend = 0.12;
            shape.warp.bend = 0.10;
            shape.warp.lump = 0.05;
        }
        _ => return None,
    }

    Some(shape)
}

pub fn names() -> &'static str {
    "figure, creature, mug, vase, totem, rock"
}

// ---------------------------------------------------------------------------
// Extraction
// ---------------------------------------------------------------------------

/// Turn the shape into a mesh with smooth isosurface nets.
pub fn build(shape: &Shape, res: usize, seed: u32) -> Mesh {
    let (bound_min, bound_max) = shape.bounds();
    let extent = (bound_max - bound_min).max_element().max(1e-3);
    let res = res.clamp(24, 160);
    let cell = extent / res as f32;
    let pad = cell * 3.0;
    let min = bound_min - Vec3::splat(pad);
    let max = bound_max + Vec3::splat(pad);

    let n = res + 1;
    let step = (max - min) / res as f32;
    let mut values = vec![0.0f32; n * n * n];
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let p = min + Vec3::new(i as f32, j as f32, k as f32) * step;
                values[(k * n + j) * n + i] = shape.dist(p);
            }
        }
    }

    let mut cell_vertex = vec![u32::MAX; res * res * res];
    let mut positions: Vec<Vec3> = Vec::new();
    let corner = [
        (0, 0, 0),
        (1, 0, 0),
        (0, 1, 0),
        (1, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (0, 1, 1),
        (1, 1, 1),
    ];
    let edges: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];

    for k in 0..res {
        for j in 0..res {
            for i in 0..res {
                let mut v = [0.0f32; 8];
                for (c, (dx, dy, dz)) in corner.iter().enumerate() {
                    v[c] = values[((k + dz) * n + (j + dy)) * n + (i + dx)];
                }
                if v.iter().all(|x| *x > 0.0) || v.iter().all(|x| *x <= 0.0) {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                let mut count = 0.0;
                for (a, b) in edges.iter() {
                    let (va, vb) = (v[*a], v[*b]);
                    if (va < 0.0) == (vb < 0.0) {
                        continue;
                    }
                    let t = va / (va - vb);
                    let pa = min
                        + Vec3::new(
                            (i + corner[*a].0) as f32,
                            (j + corner[*a].1) as f32,
                            (k + corner[*a].2) as f32,
                        ) * step;
                    let pb = min
                        + Vec3::new(
                            (i + corner[*b].0) as f32,
                            (j + corner[*b].1) as f32,
                            (k + corner[*b].2) as f32,
                        ) * step;
                    sum += pa.lerp(pb, t);
                    count += 1.0;
                }
                if count == 0.0 {
                    continue;
                }
                cell_vertex[(k * res + j) * res + i] = positions.len() as u32;
                positions.push(sum / count);
            }
        }
    }

    let mut indices: Vec<[u32; 3]> = Vec::new();
    let index = |c: (usize, usize, usize)| cell_vertex[(c.2 * res + c.1) * res + c.0];

    // One quad for each grid edge that the surface crosses.
    for k in 1..res {
        for j in 1..res {
            for i in 0..res {
                let low = values[(k * n + j) * n + i];
                let high = values[(k * n + j) * n + i + 1];
                if (low < 0.0) == (high < 0.0) {
                    continue;
                }
                push_quad(
                    &mut indices,
                    [
                        index((i, j - 1, k - 1)),
                        index((i, j, k - 1)),
                        index((i, j, k)),
                        index((i, j - 1, k)),
                    ],
                    low < 0.0,
                );
            }
        }
    }
    for k in 1..res {
        for j in 0..res {
            for i in 1..res {
                let low = values[(k * n + j) * n + i];
                let high = values[(k * n + (j + 1)) * n + i];
                if (low < 0.0) == (high < 0.0) {
                    continue;
                }
                push_quad(
                    &mut indices,
                    [
                        index((i - 1, j, k - 1)),
                        index((i - 1, j, k)),
                        index((i, j, k)),
                        index((i, j, k - 1)),
                    ],
                    low < 0.0,
                );
            }
        }
    }
    for k in 0..res {
        for j in 1..res {
            for i in 1..res {
                let low = values[(k * n + j) * n + i];
                let high = values[((k + 1) * n + j) * n + i];
                if (low < 0.0) == (high < 0.0) {
                    continue;
                }
                push_quad(
                    &mut indices,
                    [
                        index((i - 1, j - 1, k)),
                        index((i, j - 1, k)),
                        index((i, j, k)),
                        index((i - 1, j, k)),
                    ],
                    low < 0.0,
                );
            }
        }
    }

    let mut mesh = Mesh::new(positions, indices);
    let debug = std::env::var("SCULPT_DEBUG").is_ok();
    if debug {
        eprintln!("debug: net {} faces, {} open edges", mesh.indices.len(), open_edges(&mesh));
    }
    clean(&mut mesh, step.max_element() * 0.02);
    if debug {
        eprintln!(
            "debug: clean {} faces, {} open edges",
            mesh.indices.len(),
            open_edges(&mesh)
        );
    }

    // The net learns the surface in cells, so it is pulled onto the true
    // surface and relaxed again. This removes the stair steps.
    let eps = step.max_element().max(1e-5) * 0.4;
    for _ in 0..4 {
        relax(&mut mesh, 0.28);
        project(&mut mesh, shape, eps);
    }
    mesh.rebuild();

    if debug {
        eprintln!(
            "debug: smooth {} faces, {} open edges",
            mesh.indices.len(),
            open_edges(&mesh)
        );
    }

    // A little colour depth, so a flat light still reads the form.
    let (min, max) = mesh.bounds();
    let height = (max.y - min.y).max(1e-4);
    for (i, p) in mesh.positions.iter().enumerate() {
        let t = ((p.y - min.y) / height).clamp(0.0, 1.0);
        let shade = 0.80 + 0.30 * t + 0.05 * (fbm(*p * 1.3, seed, 2));
        mesh.colors[i] = Vec3::new(0.80, 0.63, 0.50) * shade.max(0.35);
    }
    mesh.rebuild();
    mesh
}

fn open_edges(mesh: &Mesh) -> usize {
    use std::collections::HashMap;
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for tri in &mesh.indices {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let key = if a < b { (a, b) } else { (b, a) };
            *edges.entry(key).or_insert(0) += 1;
        }
    }
    edges.values().filter(|c| **c == 1).count()
}

fn push_quad(indices: &mut Vec<[u32; 3]>, q: [u32; 4], low_inside: bool) {
    if q.contains(&u32::MAX) {
        return;
    }
    let [a, b, c, d] = q;
    if low_inside {
        indices.push([a, b, c]);
        indices.push([a, c, d]);
    } else {
        indices.push([a, c, b]);
        indices.push([a, d, c]);
    }
}

/// Weld points that sit on top of each other and drop sliver faces. Without
/// this the surface shows small bright specks.
fn clean(mesh: &mut Mesh, eps: f32) {
    use std::collections::HashMap;
    let inv = 1.0 / eps.max(1e-9);
    let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut remap = vec![0u32; mesh.positions.len()];
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut uvs = Vec::new();

    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let key = (
            (p.x * inv).round() as i64,
            (p.y * inv).round() as i64,
            (p.z * inv).round() as i64,
        );
        let index = *map.entry(key).or_insert_with(|| {
            positions.push(p);
            colors.push(mesh.colors[i]);
            uvs.push(mesh.uvs[i]);
            (positions.len() - 1) as u32
        });
        remap[i] = index;
    }

    let mut indices = Vec::new();
    for tri in &mesh.indices {
        let a = remap[tri[0] as usize];
        let b = remap[tri[1] as usize];
        let c = remap[tri[2] as usize];
        if a == b || b == c || a == c {
            continue;
        }
        let area = (positions[b as usize] - positions[a as usize])
            .cross(positions[c as usize] - positions[a as usize])
            .length();
        if area < eps * eps {
            continue;
        }
        indices.push([a, b, c]);
    }

    mesh.positions = positions;
    mesh.colors = colors;
    mesh.uvs = uvs;
    mesh.indices = indices;
    mesh.rebuild();
}

fn relax(mesh: &mut Mesh, weight: f32) {
    let before = mesh.positions.clone();
    for i in 0..before.len() {
        let neighbors = &mesh.neighbors[i];
        if neighbors.len() < 3 {
            continue;
        }
        let mut sum = Vec3::ZERO;
        for &n in neighbors {
            sum += before[n as usize];
        }
        let average = sum / neighbors.len() as f32;
        mesh.positions[i] = before[i].lerp(average, weight);
    }
}

/// Move each vertex onto the nearest point of the shape surface.
fn project(mesh: &mut Mesh, shape: &Shape, eps: f32) {
    for p in &mut mesh.positions {
        let d = shape.dist(*p);
        let dx = shape.dist(*p + Vec3::X * eps) - shape.dist(*p - Vec3::X * eps);
        let dy = shape.dist(*p + Vec3::Y * eps) - shape.dist(*p - Vec3::Y * eps);
        let dz = shape.dist(*p + Vec3::Z * eps) - shape.dist(*p - Vec3::Z * eps);
        let gradient = Vec3::new(dx, dy, dz);
        let len = gradient.length();
        if len < 1e-9 {
            continue;
        }
        *p -= gradient / len * d.clamp(-eps * 2.0, eps * 2.0);
    }
}
