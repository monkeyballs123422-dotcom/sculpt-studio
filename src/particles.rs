use glam::Vec3;

use crate::mesh::Mesh;
use crate::noise::noise;
use crate::render::Dot;

/// Where the particles are born.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Shell,
    Ball,
    Ring,
    Line,
    Disc,
}

impl Shape {
    pub fn parse(text: &str) -> Option<Shape> {
        match text {
            "shell" => Some(Shape::Shell),
            "ball" => Some(Shape::Ball),
            "ring" => Some(Shape::Ring),
            "line" => Some(Shape::Line),
            "disc" | "disk" => Some(Shape::Disc),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Shape::Shell => "shell",
            Shape::Ball => "ball",
            Shape::Ring => "ring",
            Shape::Line => "line",
            Shape::Disc => "disc",
        }
    }
}

/// One emitter. Every value has a meaning a person can guess. The motion is
/// computed in closed form, so any time can be sampled without stepping.
#[derive(Clone)]
pub struct Particles {
    pub look: String,
    pub shape: Shape,
    pub count: usize,
    pub life: f32,
    pub speed: f32,
    pub size: f32,
    pub color_a: [u8; 3],
    pub color_b: [u8; 3],
    pub gravity: f32,
    pub turbulence: f32,
    pub swirl: f32,
    pub radius: f32,
    pub seed: u32,
}

impl Default for Particles {
    fn default() -> Self {
        Particles {
            look: "fireflies".into(),
            shape: Shape::Shell,
            count: 260,
            life: 3.2,
            speed: 0.10,
            size: 0.030,
            color_a: [255, 226, 140],
            color_b: [120, 255, 170],
            gravity: 0.02,
            turbulence: 0.55,
            swirl: 0.25,
            radius: 1.0,
            seed: 3,
        }
    }
}

/// A named set of settings. One word is easier than a form full of sliders.
pub fn preset(name: &str) -> Option<Particles> {
    let base = Particles::default();
    let fx = match name {
        "fireflies" => base,
        "embers" => Particles {
            look: "embers".into(),
            shape: Shape::Ball,
            count: 220,
            life: 2.6,
            speed: 0.32,
            size: 0.022,
            color_a: [255, 196, 90],
            color_b: [160, 32, 8],
            gravity: -0.22,
            turbulence: 0.45,
            swirl: 0.55,
            ..base
        },
        "sparks" => Particles {
            look: "sparks".into(),
            shape: Shape::Shell,
            count: 320,
            life: 1.1,
            speed: 0.85,
            size: 0.014,
            color_a: [255, 250, 220],
            color_b: [90, 170, 255],
            gravity: -0.55,
            turbulence: 0.7,
            swirl: 0.35,
            ..base
        },
        "smoke" => Particles {
            look: "smoke".into(),
            shape: Shape::Disc,
            count: 160,
            life: 6.0,
            speed: 0.16,
            size: 0.085,
            color_a: [150, 150, 158],
            color_b: [40, 40, 46],
            gravity: -0.05,
            turbulence: 0.35,
            swirl: 0.30,
            ..base
        },
        "dust" => Particles {
            look: "dust".into(),
            shape: Shape::Ball,
            count: 420,
            life: 7.0,
            speed: 0.05,
            size: 0.010,
            color_a: [226, 214, 196],
            color_b: [150, 140, 126],
            gravity: 0.01,
            turbulence: 0.5,
            swirl: 0.08,
            ..base
        },
        "orbit" => Particles {
            look: "orbit".into(),
            shape: Shape::Ring,
            count: 300,
            life: 4.0,
            speed: 0.22,
            size: 0.020,
            color_a: [255, 232, 160],
            color_b: [80, 200, 220],
            gravity: 0.0,
            turbulence: 0.2,
            swirl: 1.6,
            ..base
        },
        "storm" => Particles {
            look: "storm".into(),
            shape: Shape::Ball,
            count: 600,
            life: 2.0,
            speed: 0.55,
            size: 0.018,
            color_a: [200, 235, 255],
            color_b: [70, 90, 200],
            gravity: -0.10,
            turbulence: 1.1,
            swirl: 0.9,
            ..base
        },
        "bloom" => Particles {
            look: "bloom".into(),
            shape: Shape::Line,
            count: 240,
            life: 3.4,
            speed: 0.26,
            size: 0.030,
            color_a: [255, 160, 210],
            color_b: [255, 240, 170],
            gravity: -0.12,
            turbulence: 0.5,
            swirl: 0.75,
            ..base
        },
        _ => return None,
    };
    Some(fx)
}

pub fn looks() -> &'static str {
    "fireflies, embers, sparks, smoke, dust, orbit, storm, bloom"
}

fn rnd(i: u32, seed: u32, salt: u32) -> f32 {
    let mut h = i
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(seed.wrapping_mul(0x85EB_CA77))
        .wrapping_add(salt.wrapping_mul(0xC2B2_AE3D));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2545_F491);
    h ^= h >> 13;
    h = h.wrapping_mul(0x9E37_79B1);
    h ^= h >> 16;
    (h & 0x00FF_FFFF) as f32 / 16_777_215.0
}

fn unit(seed: u32) -> Vec3 {
    let z = seed as f32 / 4294967295.0;
    let (s, c) = (z * std::f32::consts::TAU).sin_cos();
    let level = (1.0 - z).max(0.0).sqrt();
    Vec3::new(c * level, z, s * level)
}

impl Particles {
    /// Every particle at one moment, in closed form. Same seed and time give
    /// the same picture, so a render can be repeated and compared.
    pub fn sample(&self, time: f32) -> Vec<Dot> {
        let count = self.count.min(4000);
        let mut dots = Vec::with_capacity(count);
        if count == 0 {
            return dots;
        }
        let life_base = self.life.max(0.05);

        for i in 0..count as u32 {
            let r = |salt: u32| rnd(i, self.seed, salt);

            let lifespan = life_base * (0.7 + 0.7 * r(1));
            let phase = i as f32 / count as f32 + 0.07 * r(2);
            let age = (time + phase * life_base).rem_euclid(lifespan);
            let f = (age / lifespan).clamp(0.0, 1.0);

            // Birth point.
            let spot = r(3);
            let angle = r(4) * std::f32::consts::TAU;
            let (sa, ca) = angle.sin_cos();
            let origin = match self.shape {
                Shape::Shell => {
                    let dir = unit((r(3) * 4_294_967_295.0) as u32);
                    dir * self.radius * (1.0 + 0.14 * noise(dir * 2.0, self.seed))
                }
                Shape::Ball => {
                    let dir = unit((r(3) * 4_294_967_295.0) as u32);
                    dir * self.radius * spot.cbrt()
                }
                Shape::Ring => Vec3::new(ca, (r(5) - 0.5) * 0.18, sa) * self.radius,
                Shape::Line => Vec3::new(
                    (r(5) - 0.5) * 0.06,
                    (spot - 0.5) * 2.0,
                    (r(6) - 0.5) * 0.06,
                ) * self.radius,
                Shape::Disc => {
                    let q = Vec3::new(ca, 0.0, sa) * self.radius * spot.sqrt();
                    Vec3::new(q.x, (r(5) - 0.5) * 0.04, q.z)
                }
            };

            // Direction of travel.
            let out = origin.normalize_or_zero();
            let jitter = Vec3::new(r(7) - 0.5, r(8) - 0.5, r(9) - 0.5) * 0.9;
            let dir = match self.shape {
                Shape::Shell | Shape::Ball => (out + jitter * 0.6).normalize_or_zero(),
                Shape::Ring => {
                    let tangent = Vec3::new(-origin.z, (r(7) - 0.5) * 0.6, origin.x);
                    (tangent.normalize_or_zero() + out * 0.35).normalize_or_zero()
                }
                Shape::Line => Vec3::new((r(7) - 0.5) * 0.5, 1.0, (r(8) - 0.5) * 0.5)
                    .normalize_or_zero(),
                Shape::Disc => {
                    Vec3::new(jitter.x * 0.5, 1.0, jitter.z * 0.5).normalize_or_zero()
                }
            };

            let speed = self.speed * (0.55 + 0.9 * r(10));
            let mut pos = origin + dir * speed * age;
            pos.y += 0.5 * self.gravity * age * age;

            // Slow drifting noise, the part that makes smoke curl.
            if self.turbulence > 0.0 {
                let q = origin * 1.6 + Vec3::splat(age * 0.35);
                let wobble = Vec3::new(
                    noise(q, self.seed.wrapping_add(11)),
                    noise(q + Vec3::new(7.3, 3.1, 1.7), self.seed.wrapping_add(23)),
                    noise(q + Vec3::new(2.9, 9.4, 5.5), self.seed.wrapping_add(37)),
                );
                pos += wobble * self.turbulence * age * 0.55;
            }

            // Spin around the model, like a ring of moths.
            if self.swirl != 0.0 {
                let spin = self.swirl * age * (0.4 + 0.9 * r(11));
                let (s, c) = spin.sin_cos();
                pos = Vec3::new(pos.x * c - pos.z * s, pos.y, pos.x * s + pos.z * c);
            }

            let youth = 1.0 - f;
            let color = Vec3::new(
                self.color_b[0] as f32 / 255.0,
                self.color_b[1] as f32 / 255.0,
                self.color_b[2] as f32 / 255.0,
            )
            .lerp(
                Vec3::new(
                    self.color_a[0] as f32 / 255.0,
                    self.color_a[1] as f32 / 255.0,
                    self.color_a[2] as f32 / 255.0,
                ),
                youth,
            );

            let twinkle = 0.75 + 0.25 * ((time * 3.1 + phase * 37.0).sin() * 0.5 + 0.5);
            let alpha_in = (f / 0.12).min(1.0);
            let alpha_out = ((1.0 - f) / 0.35).min(1.0);
            let size = self.size * (0.45 + 0.85 * r(12)) * (0.55 + 0.85 * f);

            dots.push(Dot {
                pos,
                color: color * twinkle,
                size,
                alpha: alpha_in * alpha_out,
            });
        }
        dots
    }

    /// Particle positions as real geometry, so any tool can open it.
    pub fn bake(&self, time: f32) -> Mesh {
        let dots = self.sample(time);
        let template = crate::mesh::uv_sphere(4, 6);
        let mut positions = Vec::with_capacity(dots.len() * template.positions.len());
        let mut colors = Vec::with_capacity(positions.capacity());
        let mut indices = Vec::with_capacity(dots.len() * template.indices.len());

        for dot in &dots {
            let base = positions.len() as u32;
            for p in &template.positions {
                positions.push(*p * dot.size.max(0.001) + dot.pos);
                colors.push(dot.color * dot.alpha);
            }
            for tri in &template.indices {
                indices.push([base + tri[0], base + tri[1], base + tri[2]]);
            }
        }

        let mut mesh = Mesh::new(positions, indices);
        mesh.colors = colors;
        mesh.rebuild();
        mesh
    }

    pub fn line(&self) -> String {
        let hex = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        format!(
            "fx look={} shape={} count={} life={:.2} speed={:.3} size={:.4} color={} color2={} gravity={:.2} turb={:.2} swirl={:.2} radius={:.2} seed={}",
            self.look,
            self.shape.name(),
            self.count,
            self.life,
            self.speed,
            self.size,
            hex(self.color_a),
            hex(self.color_b),
            self.gravity,
            self.turbulence,
            self.swirl,
            self.radius,
            self.seed
        )
    }
}
