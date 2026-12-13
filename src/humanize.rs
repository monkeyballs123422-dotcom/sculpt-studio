use glam::Vec3;

use crate::mesh::Mesh;
use crate::noise::{fbm, noise};

/// The finish passes. By default they make the model *better*: the surface is
/// faired, folds are softened and the sides drift a little apart. They do not
/// add noise. `clay` adds the tool marks of hand work on top, and it is off by
/// default because a noisy surface reads as cheap.
#[derive(Clone, Copy)]
pub struct Humanize {
    pub strength: f32,
    pub seed: u32,
    /// How much the left and right sides may differ.
    pub asymmetry: f32,
    /// How much the sections stray from a circle. Part of `clay`.
    pub section: f32,
    /// Large, flowing surface waves. Part of `clay`.
    pub flow: f32,
    /// Small surface relief. Part of `clay`.
    pub micro: f32,
    /// Removes the plastic feel by relaxing only flat regions.
    pub settle: f32,
    /// Softens hard folds, so no edge reads as a machine cut.
    pub round: f32,
    /// Fairing: removes jitter and keeps the shape. This is what turns a rough
    /// AI mesh into a clean one. Off means the surface stays as it is.
    pub fair: f32,
    /// Hand-work texture: waves, uneven sections and tool marks.
    pub clay: bool,
}

impl Default for Humanize {
    fn default() -> Self {
        Self {
            strength: 1.0,
            seed: 7,
            asymmetry: 0.35,
            section: 1.0,
            flow: 1.0,
            micro: 1.0,
            settle: 1.0,
            round: 1.0,
            fair: 1.0,
            clay: false,
        }
    }
}

pub fn apply(mesh: &mut Mesh, settings: Humanize) {
    // A UV seam splits one point into two. Both copies must move together, or
    // the surface opens a crack along the seam.
    let rep = weld_rep(mesh);

    let (min, max) = mesh.bounds();
    let size = (max - min).length().max(1e-4);
    let center = (min + max) * 0.5;
    let s = settings.strength.max(0.0);
    let seed = settings.seed;

    // 0. Fair: a clean surface first, before any detail. Taubin smoothing
    // (a positive step then a negative one) takes out jitter and keeps the
    // size, so a rough mesh becomes smooth and does not shrink.
    if settings.fair > 0.0 {
        let rounds = ((3.0 * settings.fair * s).round() as usize).clamp(1, 6);
        for _ in 0..rounds {
            smooth_step(mesh, 0.50);
            smooth_step(mesh, -0.53);
        }
        mesh.rebuild();
    }

    // 1. Round: a hard fold becomes a soft one. Soft places stay, so the
    // detail the artist added is kept.
    if settings.round > 0.0 {
        for _ in 0..2 {
            let before = mesh.positions.clone();
            let normals = mesh.normals.clone();
            for i in 0..before.len() {
                let neighbors = &mesh.neighbors[i];
                if neighbors.len() < 3 {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                let mut sharp: f32 = 0.0;
                for &n in neighbors {
                    sum += before[n as usize];
                    let angle = normals[i]
                        .dot(normals[n as usize])
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                    sharp = sharp.max(angle);
                }
                let average = sum / neighbors.len() as f32;
                let weight = (0.30 * settings.round * s * (sharp / 55.0).min(1.0)).min(0.62);
                mesh.positions[i] = before[i].lerp(average, weight);
            }
        }
        mesh.rebuild();
    }

    // 2. Settle: relax flat regions, keep the sharp parts the artist wanted.
    if settings.settle > 0.0 {
        for _ in 0..2 {
            let before = mesh.positions.clone();
            for i in 0..mesh.positions.len() {
                let neighbors = &mesh.neighbors[i];
                if neighbors.is_empty() {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                for &n in neighbors {
                    sum += before[n as usize];
                }
                let average = sum / neighbors.len() as f32;
                let delta = average - before[i];
                // Flat places move a lot, curved places hardly at all.
                let flat = 1.0 / (1.0 + delta.length() / (size * 0.002));
                let w = 0.22 * settings.settle * flat * s;
                mesh.positions[i] = before[i] + delta * w;
            }
        }
    }

    // Keep the copies of a split point together after the smoothing passes.
    if settings.fair > 0.0 || settings.round > 0.0 || settings.settle > 0.0 {
        sync(mesh, &rep);
    }

    // 3. Asymmetry: the two sides drift apart, like a real hand would do.
    // The weight falls to zero on the midline, so there is no crease.
    for position in &mut mesh.positions {
        let p = (*position - center) / size;
        let drift = fbm(p * Vec3::new(3.1, 2.2, 2.7), seed + 31, 2);
        let amount = size * 0.006 * s * settings.asymmetry;
        let weight = (p.x * 4.0).clamp(-1.0, 1.0);
        position.x += drift * amount * weight;
        position.y += drift * amount * 0.2 * weight.abs();
    }

    // 4. Clay: hand-work texture. Only when asked for, and only as much as
    // the strength says.
    if settings.clay {
        // Slow waves that follow the surface.
        for position in &mut mesh.positions {
            let p = (*position - center) / size;
            let wave = fbm(p * 2.4, seed, 3);
            let dir = mesh_radial(*position - center);
            *position += dir * wave * size * 0.012 * s * settings.flow;
        }

        // No cross-section stays a perfect circle. The lobe count is a whole
        // number, so the shape has no seam.
        let lobes = 3.0 + (seed % 3) as f32;
        let phase = (seed % 17) as f32 * 0.37;
        for position in &mut mesh.positions {
            let d = *position - center;
            let angle = d.z.atan2(d.x);
            let wobble = (angle * lobes + phase).sin() * 0.3
                + (angle * (lobes + 2.0) - phase).sin() * 0.15;
            let level = 1.0 + wobble * 0.012 * s * settings.section;
            *position = center + Vec3::new(d.x * level, d.y, d.z * level);
        }

        // Medium waves, the marks a tool leaves on the surface.
        for position in &mut mesh.positions {
            let p = (*position - center) / size;
            let mask = (fbm(p * 2.2, seed + 47, 2) * 0.5 + 0.5).clamp(0.0, 1.0);
            let relief = fbm(p * 7.0, seed + 71, 3);
            let dir = mesh_radial(*position - center);
            *position += dir * relief * size * 0.005 * s * settings.micro * (0.15 + mask);
        }

        // Fine marks with unequal strength across the surface.
        for position in &mut mesh.positions {
            let p = (*position - center) / size;
            let mask = (noise(p * 3.0, seed + 47) * 0.5 + 0.5).powi(2);
            let grain = fbm(p * 22.0, seed + 59, 2);
            let dir = mesh_radial(*position - center);
            *position += dir * grain * size * 0.0016 * s * settings.micro * (0.2 + mask);
        }
    }

    mesh.rebuild();
}

/// Which points share a place in space. A UV seam gives two indices to one
/// point, and this finds them again.
fn weld_rep(mesh: &Mesh) -> Vec<usize> {
    let (min, max) = mesh.bounds();
    let cell = ((max - min).length() * 1e-6).max(1e-7);
    let inv = 1.0 / cell;
    let mut seen: std::collections::HashMap<(i64, i64, i64), usize> =
        std::collections::HashMap::new();
    let mut rep = vec![0usize; mesh.positions.len()];
    for (i, p) in mesh.positions.iter().enumerate() {
        let key = (
            (p.x * inv).round() as i64,
            (p.y * inv).round() as i64,
            (p.z * inv).round() as i64,
        );
        rep[i] = *seen.entry(key).or_insert(i);
    }
    rep
}

/// Put every copy of a split point back on the same place: the average of the
/// copies. This closes seam cracks after a smoothing pass.
fn sync(mesh: &mut Mesh, rep: &[usize]) {
    let mut sums: Vec<Vec3> = vec![Vec3::ZERO; mesh.positions.len()];
    let mut counts: Vec<f32> = vec![0.0; mesh.positions.len()];
    for i in 0..mesh.positions.len() {
        let r = rep[i];
        sums[r] += mesh.positions[i];
        counts[r] += 1.0;
    }
    for i in 0..mesh.positions.len() {
        let r = rep[i];
        if counts[r] > 0.0 {
            mesh.positions[i] = sums[r] / counts[r];
        }
    }
    mesh.rebuild();
}

/// One Laplacian step. A negative factor pushes points the other way, which is
/// how Taubin smoothing keeps the size of the model.
fn smooth_step(mesh: &mut Mesh, factor: f32) {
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
        mesh.positions[i] = before[i] + (average - before[i]) * factor;
    }
}

/// Direction to push a point away from the model axis.
fn mesh_radial(d: Vec3) -> Vec3 {
    let axis = Vec3::new(d.x, d.y * 0.35, d.z);
    if axis.length() > 1e-6 {
        axis.normalize()
    } else {
        Vec3::Y
    }
}
