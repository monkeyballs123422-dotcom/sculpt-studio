use glam::Vec3;

use crate::mesh::Mesh;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Brush {
    Draw,
    Carve,
    Smooth,
    Pinch,
    Flatten,
    Paint,
}

impl Brush {
    pub const ALL: [Brush; 6] = [
        Brush::Draw,
        Brush::Carve,
        Brush::Smooth,
        Brush::Pinch,
        Brush::Flatten,
        Brush::Paint,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Brush::Draw => "Draw",
            Brush::Carve => "Carve",
            Brush::Smooth => "Smooth",
            Brush::Pinch => "Pinch",
            Brush::Flatten => "Flatten",
            Brush::Paint => "Paint",
        }
    }

    pub fn next(self) -> Brush {
        let i = Brush::ALL.iter().position(|b| *b == self).unwrap_or(0);
        Brush::ALL[(i + 1) % Brush::ALL.len()]
    }
}

pub struct Stroke {
    pub brush: Brush,
    pub point: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub amount: f32,
    pub color: Vec3,
}

pub fn apply(mesh: &mut Mesh, stroke: &Stroke) {
    let r2 = stroke.radius * stroke.radius;
    let before = mesh.positions.clone();

    for i in 0..mesh.positions.len() {
        let p = before[i];
        let d2 = p.distance_squared(stroke.point);
        if d2 > r2 {
            continue;
        }
        let d = d2.sqrt() / stroke.radius;
        let falloff = 1.0 - d * d;
        let w = falloff * falloff * stroke.amount;

        match stroke.brush {
            Brush::Draw => {
                mesh.positions[i] = p + mesh.normals[i] * stroke.radius * w * 0.35;
            }
            Brush::Carve => {
                mesh.positions[i] = p - mesh.normals[i] * stroke.radius * w * 0.35;
            }
            Brush::Smooth => {
                let neighbors = &mesh.neighbors[i];
                if neighbors.is_empty() {
                    continue;
                }
                let mut sum = Vec3::ZERO;
                for &n in neighbors {
                    sum += before[n as usize];
                }
                let average = sum / neighbors.len() as f32;
                let k = (w * 1.5).clamp(0.0, 1.0);
                mesh.positions[i] = p.lerp(average, k);
            }
            Brush::Pinch => {
                let to_point = stroke.point - p;
                let k = (w * 0.8).clamp(0.0, 0.9);
                mesh.positions[i] = p + to_point * k;
            }
            Brush::Flatten => {
                let above = (p - stroke.point).dot(stroke.normal);
                mesh.positions[i] = p - stroke.normal * above * (w * 1.2).clamp(0.0, 1.0);
            }
            Brush::Paint => {
                let k = falloff.clamp(0.0, 1.0) * stroke.amount.min(1.0);
                mesh.colors[i] = mesh.colors[i].lerp(stroke.color, k);
            }
        }
    }

    mesh.compute_normals();
}

/// Grow a feature: pull vertices near the point toward one direction.
#[allow(dead_code)]
pub fn grab(mesh: &mut Mesh, center: Vec3, direction: Vec3, radius: f32, amount: f32) {
    let r2 = radius * radius;
    for i in 0..mesh.positions.len() {
        let p = mesh.positions[i];
        let d2 = p.distance_squared(center);
        if d2 > r2 {
            continue;
        }
        let d = d2.sqrt() / radius;
        let w = (1.0 - d * d).powi(2);
        mesh.positions[i] = p + direction * amount * w;
    }
    mesh.compute_normals();
}
