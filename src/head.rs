use glam::Vec3;

use crate::mesh::{uv_sphere, Mesh};

/// A starting head. It comes from a sphere shaped by soft "blobs" so it stays
/// symmetric and has no seams. The artist sculpts on top of it.
pub fn base_head(rings: usize, segments: usize) -> Mesh {
    let mut mesh = uv_sphere(rings, segments);

    for position in &mut mesh.positions {
        let mut p = *position;

        // Head proportions: a little wider than deep, taller than both.
        p.x *= 0.80;
        p.y *= 1.00;
        p.z *= 0.92;

        // Flatten the face plane and keep the skull round at the back.
        if p.z > 0.0 {
            p.z *= 0.97;
        }

        // Narrow the jaw below the cheek line, and the cranium stays wide.
        if p.y < 0.05 {
            let t = ((0.05 - p.y) / 1.05).clamp(0.0, 1.0);
            p.x *= 1.0 - 0.42 * t * t;
            p.z *= 1.0 - 0.10 * t;
        }

        // Slight lift of the cranium.
        if p.y > 0.35 {
            let t = ((p.y - 0.35) / 0.65).clamp(0.0, 1.0);
            p.y += 0.04 * t;
        }

        // Symmetric shaping: use |x| so both sides always match.
        let radial = p.normalize_or_zero();
        let mut push = 0.0;

        // Nose bridge, tip and brow.
        push += blob(p, Vec3::new(0.0, 0.18, 0.90), 0.26, 0.11);
        push += blob(p, Vec3::new(0.0, -0.02, 0.98), 0.16, 0.09);
        push += blob(p, Vec3::new(0.20, 0.36, 0.86), 0.22, 0.05);
        push += blob(p, Vec3::new(0.24, 0.24, 0.88), 0.16, -0.05);
        push += blob(p, Vec3::new(0.44, 0.02, 0.62), 0.28, 0.04);
        push += blob(p, Vec3::new(0.0, -0.36, 0.86), 0.14, 0.03);
        push += blob(p, Vec3::new(0.0, -0.52, 0.80), 0.17, 0.03);
        push += blob(p, Vec3::new(0.0, -0.80, 0.52), 0.26, 0.09);
        push += blob(p, Vec3::new(0.76, 0.10, -0.02), 0.18, 0.06);
        push += blob(p, Vec3::new(0.0, -0.98, 0.22), 0.22, -0.05);

        p += radial * push;
        *position = p;
    }

    mesh.rebuild();
    mesh
}

/// Smooth push outward along the surface near `center`.
/// `abs_x` keeps the shape mirror-symmetric.
fn blob(p: Vec3, center: Vec3, radius: f32, amount: f32) -> f32 {
    let center = Vec3::new(center.x.abs(), center.y, center.z);
    let sample = Vec3::new(p.x.abs(), p.y, p.z);
    let d = sample.distance(center) / radius;
    if d >= 1.0 {
        return 0.0;
    }
    let w = 1.0 - d * d;
    amount * w * w
}
