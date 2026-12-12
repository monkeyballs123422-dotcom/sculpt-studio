use glam::Vec3;

use crate::mesh::Mesh;

/// Profile keys from the crown down to the neck:
/// (height, half width, front depth, back depth).
const PROFILE: [(f32, f32, f32, f32); 13] = [
    (1.00, 0.02, 0.02, 0.02),
    (0.92, 0.30, 0.28, 0.36),
    (0.74, 0.52, 0.44, 0.64),
    (0.54, 0.64, 0.56, 0.76),
    (0.34, 0.69, 0.62, 0.80),
    (0.12, 0.66, 0.64, 0.78),
    (-0.08, 0.61, 0.64, 0.70),
    (-0.28, 0.53, 0.60, 0.58),
    (-0.48, 0.45, 0.54, 0.46),
    (-0.64, 0.37, 0.48, 0.37),
    (-0.78, 0.31, 0.40, 0.31),
    (-0.88, 0.28, 0.26, 0.30),
    (-1.16, 0.29, 0.16, 0.28),
];

/// A starting head with no seams: a lofted skull plus soft facial features.
/// The artist sculpts on top of it.
pub fn base_head(rings: usize, segments: usize) -> Mesh {
    let mut positions = Vec::with_capacity((rings + 1) * segments + 1);
    let top = PROFILE[0].0;
    let bottom = PROFILE[PROFILE.len() - 1].0;

    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        let y = top + (bottom - top) * t;
        let (w, df, db) = sample_profile(y);
        for j in 0..segments {
            let phi = std::f32::consts::TAU * j as f32 / segments as f32;
            let (sin, cos) = phi.sin_cos();
            // A rounded box section: the exponent lifts the flat cheeks.
            let sx = sin.signum() * sin.abs().powf(0.78);
            let sz = cos.signum() * cos.abs().powf(0.78);
            let z = if sz >= 0.0 { df * sz } else { db * sz };
            positions.push(Vec3::new(w * sx, y, z));
        }
    }

    let mut indices = Vec::with_capacity(rings * segments * 2 + segments);
    let idx = |i: usize, j: usize| -> u32 { (i * segments + j % segments) as u32 };
    for i in 0..rings {
        for j in 0..segments {
            let a = idx(i, j);
            let b = idx(i + 1, j);
            let c = idx(i + 1, j + 1);
            let d = idx(i, j + 1);
            if i > 0 {
                indices.push([a, b, d]);
            }
            if i + 1 < rings {
                indices.push([b, c, d]);
            }
        }
    }

    // Close the neck opening with a flat fan so the model is watertight.
    let cap = positions.len() as u32;
    positions.push(Vec3::new(0.0, bottom, 0.0));
    for j in 0..segments as u32 {
        let a = (rings as u32) * segments as u32 + j;
        let b = (rings as u32) * segments as u32 + (j + 1) % segments as u32;
        indices.push([a, b, cap]);
    }

    let mut mesh = Mesh::new(positions, indices);
    shape_features(&mut mesh);
    mesh.rebuild();
    mesh
}

fn shape_features(mesh: &mut Mesh) {
    for position in &mut mesh.positions {
        let p = *position;
        let axis = Vec3::new(p.x, 0.0, p.z);
        let radial = if axis.length() > 1e-5 {
            axis.normalize()
        } else {
            Vec3::Z
        };

        let mut push = 0.0;
        // Brow, temple, eye socket.
        push += blob(p, Vec3::new(0.22, 0.38, 0.58), 0.22, 0.045);
        push += blob(p, Vec3::new(0.56, 0.46, 0.30), 0.22, -0.018);
        push += blob(p, Vec3::new(0.25, 0.26, 0.60), 0.14, -0.032);
        // Nose bridge, tip and wing.
        push += blob(p, Vec3::new(0.00, 0.24, 0.62), 0.16, 0.050);
        push += blob(p, Vec3::new(0.00, 0.03, 0.67), 0.11, 0.090);
        push += blob(p, Vec3::new(0.10, -0.07, 0.62), 0.09, 0.032);
        // Cheekbone and cheek.
        push += blob(p, Vec3::new(0.42, 0.02, 0.48), 0.26, 0.028);
        // Mouth: upper lip, lower lip, and the crease between them.
        push += blob(p, Vec3::new(0.00, -0.30, 0.63), 0.11, 0.022);
        push += blob(p, Vec3::new(0.00, -0.40, 0.62), 0.10, 0.026);
        push += blob(p, Vec3::new(0.00, -0.35, 0.62), 0.07, -0.018);
        // Chin and jaw corner.
        push += blob(p, Vec3::new(0.00, -0.60, 0.52), 0.16, 0.038);
        push += blob(p, Vec3::new(0.50, -0.44, 0.06), 0.20, 0.022);
        // Ears.
        push += blob(p, Vec3::new(0.62, 0.06, -0.06), 0.13, 0.050);
        push += blob(p, Vec3::new(0.62, 0.06, -0.06), 0.06, -0.020);

        *position = p + radial * push;
    }
}

fn sample_profile(y: f32) -> (f32, f32, f32) {
    let top = PROFILE[0].0;
    let bottom = PROFILE[PROFILE.len() - 1].0;
    let y = y.clamp(bottom, top);
    for i in 0..PROFILE.len() - 1 {
        let a = PROFILE[i];
        let b = PROFILE[i + 1];
        if y <= a.0 && y >= b.0 {
            let t = (a.0 - y) / (a.0 - b.0);
            let h = a.0 - b.0;
            return (
                hermite(t, a.1, b.1, -slope(i, 1) * h, -slope(i + 1, 1) * h),
                hermite(t, a.2, b.2, -slope(i, 2) * h, -slope(i + 1, 2) * h),
                hermite(t, a.3, b.3, -slope(i, 3) * h, -slope(i + 1, 3) * h),
            );
        }
    }
    (PROFILE[0].1, PROFILE[0].2, PROFILE[0].3)
}

fn slope(index: usize, column: usize) -> f32 {
    let last = PROFILE.len() - 1;
    let get = |i: usize| match column {
        1 => PROFILE[i].1,
        2 => PROFILE[i].2,
        _ => PROFILE[i].3,
    };
    if index == 0 || index == last {
        return 0.0;
    }
    let dy = PROFILE[index - 1].0 - PROFILE[index + 1].0;
    if dy.abs() < 1e-6 {
        return 0.0;
    }
    (get(index - 1) - get(index + 1)) / dy
}

fn hermite(t: f32, v0: f32, v1: f32, m0: f32, m1: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * v0
        + (t3 - 2.0 * t2 + t) * m0
        + (-2.0 * t3 + 3.0 * t2) * v1
        + (t3 - t2) * m1
}

/// Smooth bump near `center`. `abs(x)` keeps the shape mirror-symmetric.
fn blob(p: Vec3, center: Vec3, radius: f32, amount: f32) -> f32 {
    let center = Vec3::new(center.x.abs(), center.y, center.z);
    let sample = Vec3::new(p.x.abs(), p.y, p.z);
    let d = (sample - center).length() / radius;
    if d >= 1.0 {
        return 0.0;
    }
    let w = 1.0 - d * d;
    amount * w * w
}
