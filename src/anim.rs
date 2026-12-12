use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Bend,
    Twist,
    Wave,
    Squash,
}

impl Op {
    pub fn parse(text: &str) -> Option<Op> {
        match text {
            "bend" => Some(Op::Bend),
            "twist" => Some(Op::Twist),
            "wave" => Some(Op::Wave),
            "squash" => Some(Op::Squash),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Op::Bend => "bend",
            Op::Twist => "twist",
            Op::Wave => "wave",
            Op::Squash => "squash",
        }
    }
}

/// One keyframe. `start` and `end` are in seconds.
#[derive(Clone, Copy)]
pub struct Key {
    pub start: f32,
    pub end: f32,
    pub op: Op,
    pub amount: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The amount of one key at a time, in the range 0..1.
pub fn weight(key: &Key, time: f32) -> f32 {
    if key.end <= key.start {
        return if time >= key.start { 1.0 } else { 0.0 };
    }
    ease((time - key.start) / (key.end - key.start))
}

/// Apply every key that is active at `time` to the mesh.
pub fn deform(mesh: &mut Mesh, keys: &[Key], time: f32) {
    let (min, max) = mesh.bounds();
    let height = (max.y - min.y).max(1e-5);
    let center = (min + max) * 0.5;

    for key in keys {
        let w = weight(key, time);
        if w <= 0.0 {
            continue;
        }
        match key.op {
            Op::Bend => {
                // Lean the top of the model along X as it rises.
                let angle = key.amount * w;
                let base = min.y;
                for p in &mut mesh.positions {
                    let t = (p.y - base) / height;
                    let a = angle * t * t;
                    let x = p.x - center.x;
                    let y = p.y - base;
                    let (s, c) = a.sin_cos();
                    p.x = center.x + x * c - y * s;
                    p.y = base + x * s + y * c;
                }
            }
            Op::Twist => {
                let angle = key.amount * w;
                for p in &mut mesh.positions {
                    let t = (p.y - min.y) / height;
                    let (s, c) = (angle * t).sin_cos();
                    let x = p.x - center.x;
                    let z = p.z - center.z;
                    p.x = center.x + x * c - z * s;
                    p.z = center.z + x * s + z * c;
                }
            }
            Op::Wave => {
                for p in &mut mesh.positions {
                    let t = (p.y - min.y) / height;
                    let push = (((t * 3.5 + time * 2.0) * std::f32::consts::TAU).sin())
                        * key.amount
                        * w;
                    p.x += push;
                }
            }
            Op::Squash => {
                let scale = 1.0 + key.amount * w;
                let other = 1.0 / scale.max(0.2).sqrt();
                for p in &mut mesh.positions {
                    p.y = center.y + (p.y - center.y) * scale;
                    p.x = center.x + (p.x - center.x) * other;
                    p.z = center.z + (p.z - center.z) * other;
                }
            }
        }
    }
    mesh.rebuild();
}
