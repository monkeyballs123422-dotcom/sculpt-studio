use std::collections::HashMap;

use glam::{Vec2, Vec3};

#[derive(Clone)]
pub struct Mesh {
    pub positions: Vec<Vec3>,
    pub colors: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<[u32; 3]>,
    pub normals: Vec<Vec3>,
    pub neighbors: Vec<Vec<u32>>,
}

impl Mesh {
    pub fn new(positions: Vec<Vec3>, indices: Vec<[u32; 3]>) -> Self {
        let count = positions.len();
        let colors = vec![Vec3::new(0.82, 0.67, 0.57); count];
        let uvs = vec![Vec2::ZERO; count];
        let mut mesh = Self {
            positions,
            colors,
            uvs,
            indices,
            normals: Vec::new(),
            neighbors: Vec::new(),
        };
        mesh.rebuild();
        mesh
    }

    pub fn rebuild(&mut self) {
        self.compute_normals();
        self.build_neighbors();
    }

    pub fn compute_normals(&mut self) {
        let mut sums = vec![Vec3::ZERO; self.positions.len()];
        for tri in &self.indices {
            let a = self.positions[tri[0] as usize];
            let b = self.positions[tri[1] as usize];
            let c = self.positions[tri[2] as usize];
            let face = (b - a).cross(c - a);
            for &i in tri {
                sums[i as usize] += face;
            }
        }
        for normal in &mut sums {
            *normal = normal.normalize_or_zero();
        }
        self.normals = sums;
    }

    pub fn build_neighbors(&mut self) {
        let mut lists: Vec<Vec<u32>> = vec![Vec::new(); self.positions.len()];
        for tri in &self.indices {
            for k in 0..3 {
                let a = tri[k];
                let b = tri[(k + 1) % 3];
                lists[a as usize].push(b);
                lists[b as usize].push(a);
            }
        }
        for list in &mut lists {
            list.sort_unstable();
            list.dedup();
        }
        self.neighbors = lists;
    }

    /// Add another mesh to this one. Used to bake particle geometry into a
    /// frame.
    pub fn append(&mut self, other: &Mesh) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.colors.extend_from_slice(&other.colors);
        self.uvs.extend_from_slice(&other.uvs);
        for tri in &other.indices {
            self.indices
                .push([base + tri[0], base + tri[1], base + tri[2]]);
        }
        self.rebuild();
    }

    /// Split every triangle into four. New vertices sit at edge midpoints.
    pub fn subdivide(&mut self) {
        let mut midpoints: HashMap<(u32, u32), u32> = HashMap::new();
        let mut positions = self.positions.clone();
        let mut colors = self.colors.clone();
        let mut uvs = self.uvs.clone();
        let mut triangles = Vec::with_capacity(self.indices.len() * 4);

        fn midpoint(
            a: u32,
            b: u32,
            positions: &mut Vec<Vec3>,
            colors: &mut Vec<Vec3>,
            uvs: &mut Vec<Vec2>,
            midpoints: &mut HashMap<(u32, u32), u32>,
        ) -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&index) = midpoints.get(&key) {
                return index;
            }
            let index = positions.len() as u32;
            positions.push((positions[a as usize] + positions[b as usize]) * 0.5);
            colors.push((colors[a as usize] + colors[b as usize]) * 0.5);
            uvs.push((uvs[a as usize] + uvs[b as usize]) * 0.5);
            midpoints.insert(key, index);
            index
        }

        for tri in &self.indices {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            let ab = midpoint(a, b, &mut positions, &mut colors, &mut uvs, &mut midpoints);
            let bc = midpoint(b, c, &mut positions, &mut colors, &mut uvs, &mut midpoints);
            let ca = midpoint(c, a, &mut positions, &mut colors, &mut uvs, &mut midpoints);
            triangles.push([a, ab, ca]);
            triangles.push([b, bc, ab]);
            triangles.push([c, ca, bc]);
            triangles.push([ab, bc, ca]);
        }

        self.positions = positions;
        self.colors = colors;
        self.uvs = uvs;
        self.indices = triangles;
        self.rebuild();
    }

    #[allow(dead_code)]
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for p in &self.positions {
            min = min.min(*p);
            max = max.max(*p);
        }
        (min, max)
    }

    /// Closest triangle hit along a ray. Returns (distance, point, normal).
    pub fn raycast(&self, origin: Vec3, direction: Vec3) -> Option<(f32, Vec3, Vec3)> {
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for tri in &self.indices {
            let a = self.positions[tri[0] as usize];
            let b = self.positions[tri[1] as usize];
            let c = self.positions[tri[2] as usize];
            if let Some(t) = ray_triangle(origin, direction, a, b, c) {
                if t > 0.0 && best.map_or(true, |(bt, _, _)| t < bt) {
                    let mut normal = self.normals[tri[0] as usize]
                        + self.normals[tri[1] as usize]
                        + self.normals[tri[2] as usize];
                    normal = normal.normalize_or_zero();
                    best = Some((t, origin + direction * t, normal));
                }
            }
        }
        best
    }
}

fn ray_triangle(origin: Vec3, direction: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let edge1 = b - a;
    let edge2 = c - a;
    let pvec = direction.cross(edge2);
    let det = edge1.dot(pvec);
    if det.abs() < 1e-8 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = origin - a;
    let u = tvec.dot(pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(edge1);
    let v = direction.dot(qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = edge2.dot(qvec) * inv_det;
    if t > 1e-5 {
        Some(t)
    } else {
        None
    }
}

/// A smooth sphere grid. Rings run from pole to pole.
pub fn uv_sphere(rings: usize, segments: usize) -> Mesh {
    let mut positions = Vec::with_capacity((rings + 1) * segments);
    for i in 0..=rings {
        let theta = std::f32::consts::PI * (i as f32 / rings as f32);
        let y = theta.cos();
        let r = theta.sin();
        for j in 0..segments {
            let phi = std::f32::consts::TAU * (j as f32 / segments as f32);
            positions.push(Vec3::new(r * phi.sin(), y, r * phi.cos()));
        }
    }

    let idx = |i: usize, j: usize| -> u32 { (i * segments + j % segments) as u32 };
    let mut indices = Vec::with_capacity(rings * segments * 2);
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

    Mesh::new(positions, indices)
}
