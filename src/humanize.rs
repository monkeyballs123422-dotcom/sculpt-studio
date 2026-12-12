use glam::Vec3;

use crate::mesh::Mesh;
use crate::noise::{fbm, noise};

/// Settings for the pass that removes "machine made" smoothness and symmetry.
#[derive(Clone, Copy)]
pub struct Humanize {
    pub strength: f32,
    pub seed: u32,
    /// How much the left and right sides may differ. Humans are never exact.
    pub asymmetry: f32,
    /// How much the sections may stray from a circle.
    pub section: f32,
    /// Large, flowing surface waves.
    pub flow: f32,
    /// Small surface relief.
    pub micro: f32,
    /// Removes the plastic feel by relaxing only flat regions.
    pub settle: f32,
    /// Softens hard folds, so no edge reads as a machine cut.
    pub round: f32,
}

impl Default for Humanize {
    fn default() -> Self {
        Self {
            strength: 1.0,
            seed: 7,
            asymmetry: 0.5,
            section: 1.0,
            flow: 1.0,
            micro: 1.0,
            settle: 1.0,
            round: 1.0,
        }
    }
}

pub fn apply(mesh: &mut Mesh, settings: Humanize) {
    let (min, max) = mesh.bounds();
    let size = (max - min).length().max(1e-4);
    let center = (min + max) * 0.5;
    let s = settings.strength.max(0.0);
    let seed = settings.seed;

    // 0. Round: a hard fold becomes a soft one. Soft places stay, so the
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
                let weight = (0.34 * settings.round * s * (sharp / 55.0).min(1.0)).min(0.85);
                mesh.positions[i] = before[i].lerp(average, weight);
            }
        }
        mesh.rebuild();
    }

    // 1. Flow: slow waves that follow the surface. A hand pulls the form.
    for position in &mut mesh.positions {
        let p = (*position - center) / size;
        let wave = fbm(p * 2.4, seed, 3);
        let dir = mesh_radial(*position - center);
        *position += dir * wave * size * 0.024 * s * settings.flow;
    }

    // 2. Section: no cross-section stays a perfect circle.
    // The lobe count is a whole number, so the shape has no seam.
    let lobes = 3.0 + (seed % 3) as f32;
    let phase = (seed % 17) as f32 * 0.37;
    for position in &mut mesh.positions {
        let d = *position - center;
        let angle = d.z.atan2(d.x);
        let wobble = (angle * lobes + phase).sin() * 0.3
            + (angle * (lobes + 2.0) - phase).sin() * 0.15;
        let level = 1.0 + wobble * 0.022 * s * settings.section;
        *position = center + Vec3::new(d.x * level, d.y, d.z * level);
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

    // 4. Settle: relax flat regions, keep the sharp parts the artist wanted.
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

    // 5. Relief: medium waves, the marks a tool leaves on the surface.
    for position in &mut mesh.positions {
        let p = (*position - center) / size;
        let mask = (fbm(p * 2.2, seed + 47, 2) * 0.5 + 0.5).clamp(0.0, 1.0);
        let relief = fbm(p * 7.0, seed + 71, 3);
        let dir = mesh_radial(*position - center);
        *position += dir * relief * size * 0.010 * s * settings.micro * (0.15 + mask);
    }

    // 6. Grain: fine relief with unequal strength across the surface,
    // so the detail does not look like stamped noise.
    for position in &mut mesh.positions {
        let p = (*position - center) / size;
        let mask = (noise(p * 3.0, seed + 47) * 0.5 + 0.5).powi(2);
        let grain = fbm(p * 22.0, seed + 59, 2);
        let dir = mesh_radial(*position - center);
        *position += dir * grain * size * 0.0026 * s * settings.micro * (0.2 + mask);
    }

    mesh.rebuild();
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
