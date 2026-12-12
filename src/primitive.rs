use std::collections::HashMap;

use glam::Vec3;

use crate::mesh::Mesh;

pub fn sphere(radius: f32, rings: usize, segments: usize) -> Mesh {
    let mut mesh = crate::mesh::uv_sphere(rings.max(6), segments.max(3));
    for p in &mut mesh.positions {
        *p *= radius;
    }
    mesh.rebuild();
    mesh
}

/// A box with a grid on every face, welded at the shared edges.
pub fn boxy(size: f32, divisions: usize) -> Mesh {
    let n = divisions.max(1);
    let mut positions: Vec<Vec3> = Vec::new();
    let mut indices: Vec<[u32; 3]> = Vec::new();
    let mut lookup: HashMap<(i64, i64, i64), u32> = HashMap::new();

    let mut vertex = |p: Vec3, positions: &mut Vec<Vec3>| -> u32 {
        let key = (
            (p.x * 100_000.0).round() as i64,
            (p.y * 100_000.0).round() as i64,
            (p.z * 100_000.0).round() as i64,
        );
        if let Some(&index) = lookup.get(&key) {
            return index;
        }
        let index = positions.len() as u32;
        positions.push(p);
        lookup.insert(key, index);
        index
    };

    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let u_axis = (axis + 1) % 3;
            let v_axis = (axis + 2) % 3;
            let mut grid = Vec::with_capacity((n + 1) * (n + 1));
            for i in 0..=n {
                for j in 0..=n {
                    let mut p = Vec3::ZERO;
                    p[axis] = sign * size * 0.5;
                    p[u_axis] = (i as f32 / n as f32 - 0.5) * size;
                    p[v_axis] = (j as f32 / n as f32 - 0.5) * size;
                    grid.push(vertex(p, &mut positions));
                }
            }
            for i in 0..n {
                for j in 0..n {
                    let a = grid[i * (n + 1) + j];
                    let b = grid[(i + 1) * (n + 1) + j];
                    let c = grid[(i + 1) * (n + 1) + j + 1];
                    let d = grid[i * (n + 1) + j + 1];
                    if sign > 0.0 {
                        indices.push([a, b, d]);
                        indices.push([b, c, d]);
                    } else {
                        indices.push([a, d, b]);
                        indices.push([b, d, c]);
                    }
                }
            }
        }
    }

    Mesh::new(positions, indices)
}

/// A capsule along Y with a rounded cap on both ends.
pub fn capsule(radius: f32, height: f32, rings: usize, segments: usize) -> Mesh {
    let cap = (rings / 3).max(3);
    let body = (rings / 3).max(2);
    let half = (height * 0.5).max(0.0);
    let mut positions = Vec::new();
    let mut rows: Vec<f32> = Vec::new();

    for i in 1..=cap {
        let t = i as f32 / cap as f32;
        let angle = std::f32::consts::FRAC_PI_2 * t;
        rows.push(-half - radius * angle.cos());
        let r = radius * angle.sin();
        push_ring(&mut positions, r, rows[rows.len() - 1], segments);
    }
    for i in 1..=body {
        let y = -half + 2.0 * half * (i as f32 / (body + 1) as f32);
        push_ring(&mut positions, radius, y, segments);
    }
    for i in 0..cap {
        let t = i as f32 / cap as f32;
        let angle = std::f32::consts::FRAC_PI_2 * (1.0 - t);
        rows.push(half + radius * angle.cos());
        let r = radius * angle.sin().max(1e-4);
        push_ring(&mut positions, r, rows[rows.len() - 1], segments);
    }

    let row_count = rows.len();
    let mut indices = Vec::with_capacity(row_count * segments * 2);
    for i in 0..row_count - 1 {
        for j in 0..segments {
            let a = (i * segments + j) as u32;
            let b = ((i + 1) * segments + j) as u32;
            let c = ((i + 1) * segments + (j + 1) % segments) as u32;
            let d = (i * segments + (j + 1) % segments) as u32;
            indices.push([a, b, d]);
            indices.push([b, c, d]);
        }
    }

    // Caps.
    let bottom = positions.len() as u32;
    positions.push(Vec3::new(0.0, -half - radius, 0.0));
    let top = positions.len() as u32;
    positions.push(Vec3::new(0.0, half + radius, 0.0));
    for j in 0..segments as u32 {
        let next = (j + 1) % segments as u32;
        indices.push([next, j, bottom]);
        let last = ((row_count - 1) as u32) * segments as u32;
        indices.push([last + j, last + next, top]);
    }

    Mesh::new(positions, indices)
}

fn push_ring(positions: &mut Vec<Vec3>, radius: f32, y: f32, segments: usize) {
    for j in 0..segments {
        let angle = std::f32::consts::TAU * j as f32 / segments as f32;
        positions.push(Vec3::new(angle.cos() * radius, y, angle.sin() * radius));
    }
}
