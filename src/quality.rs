use std::collections::HashMap;

use glam::Vec3;

use crate::mesh::Mesh;

/// Measures the things that make a model look machine made.
pub struct Report {
    pub triangles: usize,
    pub vertices: usize,
    /// Mean mirror error, divided by model size. 0 = perfect mirror.
    pub symmetry: f32,
    /// Part of the edges with a sharp fold (blocky).
    pub sharp_edges: f32,
    /// Part of the surface inside a large flat patch.
    pub flat_edges: f32,
    /// Size of the medium detail, divided by model size.
    pub detail: f32,
    /// How evenly the detail is spread over the model.
    pub even_detail: f32,
    /// How much the outline changes from different sides. A ball is near 0.
    pub silhouette: f32,
    pub score: i32,
    pub issues: Vec<String>,
}

pub fn analyze(mesh: &Mesh) -> Report {
    let (min, max) = mesh.bounds();
    let size = (max - min).length().max(1e-4);
    let center = (min + max) * 0.5;

    let symmetry = symmetry_error(mesh, size, center);
    let (sharp_edges, flat_edges) = edge_spread(mesh);
    let (detail, even_detail) = detail_energy(mesh);
    let silhouette = outline_variety(mesh);

    let mut score: i32 = 100;
    let mut issues = Vec::new();

    if symmetry < 0.0008 {
        score -= 18;
        issues.push(
            "Mirror symmetry is exact. Real work is never exact: use `humanize` or break one side."
                .to_string(),
        );
    } else if symmetry > 0.04 {
        score -= 12;
        issues.push("The two sides differ too much. Check for a broken mirror or a bad merge.".to_string());
    }

    if sharp_edges > 0.22 {
        score -= 20;
        issues.push(format!(
            "{:.0}% of the edges are sharp folds. This reads as blocks. Bevel them or add a section between them.",
            sharp_edges * 100.0
        ));
    }

    if flat_edges > 0.20 {
        score -= 16;
        issues.push(format!(
            "{:.0}% of the surface sits in a flat sheet. This reads as an untouched primitive. Bend the sheets or cut them.",
            flat_edges * 100.0
        ));
    }

    if detail < 4.0 {
        score -= 22;
        issues.push("The surface barely bends anywhere. It looks like a plastic blob. Add medium form.".to_string());
    } else if detail > 40.0 && mesh.indices.len() > 2000 {
        score -= 10;
        issues.push("The surface is very rough for its vertex spacing. Reduce the noise or smooth it.".to_string());
    }

    if even_detail < 0.18 {
        score -= 12;
        issues.push("Detail is spread perfectly evenly. Modulate it: some areas calm, some busy.".to_string());
    }

    if silhouette < 0.02 {
        score -= 14;
        issues.push(
            "The outline is a smooth blob from every side. Add a limb, a horn, a taper or a cut: try `form`."
                .to_string(),
        );
    }

    if mesh.indices.len() < 400 {
        score -= 10;
        issues.push("Low triangle count. Facets will show. Subdivide before you judge the shape.".to_string());
    }

    Report {
        triangles: mesh.indices.len(),
        vertices: mesh.positions.len(),
        symmetry,
        sharp_edges,
        flat_edges,
        detail,
        even_detail,
        silhouette,
        score: score.clamp(0, 100),
        issues,
    }
}

impl Report {
    pub fn text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "score: {}/100\ntriangles: {}\nvertices: {}\nsymmetry error: {:.4}% of size\nsharp edges: {:.1}%\nflat edges: {:.1}%\nsurface bend: {:.1} degrees\ndetail evenness: {:.2}\noutline variety: {:.3}\n",
            self.score,
            self.triangles,
            self.vertices,
            self.symmetry * 100.0,
            self.sharp_edges * 100.0,
            self.flat_edges * 100.0,
            self.detail,
            self.even_detail,
            self.silhouette
        ));
        if self.issues.is_empty() {
            out.push_str("issues: none\n");
        } else {
            out.push_str("issues:\n");
            for issue in &self.issues {
                out.push_str(&format!("- {issue}\n"));
            }
        }
        out
    }

    pub fn json(&self) -> String {
        let issues = self
            .issues
            .iter()
            .map(|i| format!("\"{}\"", i.replace('"', "'")))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"score\":{},\"triangles\":{},\"vertices\":{},\"symmetry\":{:.6},\"sharp_edges\":{:.6},\"flat_edges\":{:.6},\"detail\":{:.6},\"even_detail\":{:.6},\"silhouette\":{:.6},\"issues\":[{}]}}",
            self.score,
            self.triangles,
            self.vertices,
            self.symmetry,
            self.sharp_edges,
            self.flat_edges,
            self.detail,
            self.even_detail,
            self.silhouette,
            issues
        )
    }
}

fn symmetry_error(mesh: &Mesh, size: f32, center: Vec3) -> f32 {
    let cell = size / 64.0;
    let mut grid: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
    for (i, p) in mesh.positions.iter().enumerate() {
        grid.entry(cell_of(*p, cell)).or_default().push(i as u32);
    }

    let mut total = 0.0;
    let mut count = 0.0;
    for p in &mesh.positions {
        let mirrored = Vec3::new(2.0 * center.x - p.x, p.y, p.z);
        let base = cell_of(mirrored, cell);
        let mut best = f32::MAX;
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&(base.0 + dx, base.1 + dy, base.2 + dz)) {
                        for &index in list {
                            let d = mesh.positions[index as usize].distance(mirrored);
                            if d < best {
                                best = d;
                            }
                        }
                    }
                }
            }
        }
        if best < f32::MAX {
            total += best;
            count += 1.0;
        }
    }
    if count == 0.0 {
        1.0
    } else {
        total / count / size
    }
}

fn cell_of(p: Vec3, cell: f32) -> (i32, i32, i32) {
    (
        (p.x / cell).floor() as i32,
        (p.y / cell).floor() as i32,
        (p.z / cell).floor() as i32,
    )
}

fn edge_spread(mesh: &Mesh) -> (f32, f32) {
    let mut edges: HashMap<(u32, u32), Vec<Vec3>> = HashMap::new();
    for tri in &mesh.indices {
        let a = mesh.positions[tri[0] as usize];
        let b = mesh.positions[tri[1] as usize];
        let c = mesh.positions[tri[2] as usize];
        let normal = (b - a).cross(c - a).normalize_or_zero();
        for k in 0..3 {
            let (i, j) = (tri[k], tri[(k + 1) % 3]);
            let key = if i < j { (i, j) } else { (j, i) };
            edges.entry(key).or_default().push(normal);
        }
    }

    let mut sharp = 0.0;
    let mut total = 0.0;
    for normals in edges.values() {
        if normals.len() != 2 {
            continue;
        }
        total += 1.0;
        let angle = normals[0].dot(normals[1]).clamp(-1.0, 1.0).acos().to_degrees();
        if angle > 40.0 {
            sharp += 1.0;
        }
    }

    let sharp_ratio = if total > 0.0 { sharp / total } else { 1.0 };
    (sharp_ratio, planar_patches(mesh))
}

/// Part of the surface that sits in one big sheet with one normal direction.
/// A cube is all sheets, a sculpted form is almost none. Mesh density does not
/// change the answer.
fn planar_patches(mesh: &Mesh) -> f32 {
    let faces = mesh.indices.len();
    if faces == 0 {
        return 0.0;
    }
    let mut normals = Vec::with_capacity(faces);
    let mut areas = Vec::with_capacity(faces);
    for tri in &mesh.indices {
        let a = mesh.positions[tri[0] as usize];
        let b = mesh.positions[tri[1] as usize];
        let c = mesh.positions[tri[2] as usize];
        let cross = (b - a).cross(c - a);
        areas.push(cross.length() * 0.5);
        normals.push(cross.normalize_or_zero());
    }
    let total: f32 = areas.iter().sum();
    if total <= 1e-9 {
        return 0.0;
    }

    let mut edges: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    for (face, tri) in mesh.indices.iter().enumerate() {
        for k in 0..3 {
            let (i, j) = (tri[k], tri[(k + 1) % 3]);
            let key = if i < j { (i, j) } else { (j, i) };
            edges.entry(key).or_default().push(face as u32);
        }
    }

    let mut seen = vec![false; faces];
    let mut big = 0.0;
    for start in 0..faces {
        if seen[start] {
            continue;
        }
        let normal = normals[start];
        let mut stack = vec![start as u32];
        seen[start] = true;
        let mut area = 0.0;
        while let Some(current) = stack.pop() {
            area += areas[current as usize];
            let tri = mesh.indices[current as usize];
            for k in 0..3 {
                let (i, j) = (tri[k], tri[(k + 1) % 3]);
                let key = if i < j { (i, j) } else { (j, i) };
                if let Some(list) = edges.get(&key) {
                    for &next in list {
                        let next = next as usize;
                        if !seen[next] && normals[next].dot(normal) > 0.9995 {
                            seen[next] = true;
                            stack.push(next as u32);
                        }
                    }
                }
            }
        }
        if area / total > 0.03 {
            big += area;
        }
    }
    big / total
}

/// How much the outline changes from side to side, front to back and top to
/// bottom. A sphere reads the same from every side, so it scores near zero.
fn outline_variety(mesh: &Mesh) -> f32 {
    let views = [(0usize, 1usize), (0, 2), (2, 1)];
    let mut total = 0.0;
    let mut used = 0.0;
    for (a, b) in views {
        let count = mesh.positions.len().max(1) as f32;
        let mut cu = 0.0;
        let mut cv = 0.0;
        for p in &mesh.positions {
            cu += p[a];
            cv += p[b];
        }
        cu /= count;
        cv /= count;

        let mut bins = [0.0f32; 36];
        for p in &mesh.positions {
            let du = p[a] - cu;
            let dv = p[b] - cv;
            let radius = (du * du + dv * dv).sqrt();
            let angle = dv.atan2(du);
            let bin = ((((angle + std::f32::consts::PI) / std::f32::consts::TAU) * 36.0)
                .floor() as usize)
                .min(35);
            if radius > bins[bin] {
                bins[bin] = radius;
            }
        }

        let filled: Vec<f32> = bins.iter().copied().filter(|r| *r > 1e-6).collect();
        if filled.len() < 24 {
            continue;
        }
        let mean = filled.iter().sum::<f32>() / filled.len() as f32;
        if mean < 1e-6 {
            continue;
        }
        let var = filled
            .iter()
            .map(|r| (r / mean - 1.0).powi(2))
            .sum::<f32>()
            / filled.len() as f32;
        total += var.sqrt();
        used += 1.0;
    }
    if used == 0.0 {
        0.0
    } else {
        total / used
    }
}

fn detail_energy(mesh: &Mesh) -> (f32, f32) {
    let (min, max) = mesh.bounds();
    let center = (min + max) * 0.5;
    let mut residual = vec![0.0f32; mesh.positions.len()];
    let mut total = 0.0;

    // How far the surface bends between a vertex and its ring, in degrees.
    // A plastic blob bends a little, a worked surface bends a lot.
    for i in 0..mesh.positions.len() {
        let neighbors = &mesh.neighbors[i];
        if neighbors.is_empty() {
            continue;
        }
        let normal = mesh.normals[i];
        let mut worst: f32 = 0.0;
        for &n in neighbors {
            let angle = normal.dot(mesh.normals[n as usize]).clamp(-1.0, 1.0).acos().to_degrees();
            worst = worst.max(angle);
        }
        residual[i] = worst;
        total += worst;
    }
    let mean = total / mesh.positions.len().max(1) as f32;

    // Detail per octant. A hand leaves some areas calm and some busy.
    let mut bins = [0.0f32; 8];
    let mut counts = [0.0f32; 8];
    for (i, p) in mesh.positions.iter().enumerate() {
        let octant = ((p.x > center.x) as usize)
            | (((p.y > center.y) as usize) << 1)
            | (((p.z > center.z) as usize) << 2);
        bins[octant] += residual[i];
        counts[octant] += 1.0;
    }
    let means: Vec<f32> = bins
        .iter()
        .zip(counts.iter())
        .filter(|(_, c)| **c > 10.0)
        .map(|(b, c)| b / c)
        .collect();
    if means.len() < 2 {
        return (mean, 0.0);
    }
    let avg = means.iter().sum::<f32>() / means.len() as f32;
    let var = means.iter().map(|m| (m - avg).powi(2)).sum::<f32>() / means.len() as f32;
    let even = if avg > 1e-8 { var.sqrt() / avg } else { 0.0 };
    (mean, even)
}
