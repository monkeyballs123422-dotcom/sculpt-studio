use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use glam::Vec3;

use crate::mesh::Mesh;

/// Write the model as Wavefront OBJ with vertex colours as extra columns
/// (the `v x y z r g b` form that Blender and MeshLab read).
pub fn export(mesh: &Mesh, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = BufWriter::new(File::create(path)?);
    writeln!(out, "# Sculpt Studio export")?;
    writeln!(out, "o sculpt")?;
    for (p, c) in mesh.positions.iter().zip(mesh.colors.iter()) {
        writeln!(
            out,
            "v {:.6} {:.6} {:.6} {:.4} {:.4} {:.4}",
            p.x, p.y, p.z, c.x, c.y, c.z
        )?;
    }
    for n in &mesh.normals {
        writeln!(out, "vn {:.6} {:.6} {:.6}", n.x, n.y, n.z)?;
    }
    for tri in &mesh.indices {
        let a = tri[0] + 1;
        let b = tri[1] + 1;
        let c = tri[2] + 1;
        writeln!(out, "f {a}//{a} {b}//{b} {c}//{c}")?;
    }
    out.flush()
}

/// Read a Wavefront OBJ. Positions and faces are enough for the toolkit.
pub fn load(path: &Path) -> io::Result<Mesh> {
    let text = fs::read_to_string(path)?;
    let mut positions = Vec::new();

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("v") {
            continue;
        }
        let x = parts.next().and_then(|v| v.parse::<f32>().ok());
        let y = parts.next().and_then(|v| v.parse::<f32>().ok());
        let z = parts.next().and_then(|v| v.parse::<f32>().ok());
        if let (Some(x), Some(y), Some(z)) = (x, y, z) {
            positions.push(Vec3::new(x, y, z));
        }
    }
    if positions.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the file has no vertex lines (v x y z)",
        ));
    }

    let mut indices = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("f") {
            continue;
        }
        let face: Vec<u32> = parts
            .filter_map(|token| {
                let index = token.split('/').next()?;
                let value: i64 = index.parse().ok()?;
                if value > 0 {
                    Some((value - 1) as u32)
                } else {
                    Some((positions.len() as i64 + value) as u32)
                }
            })
            .filter(|i| (*i as usize) < positions.len())
            .collect();
        for k in 2..face.len() {
            indices.push([face[0], face[k - 1], face[k]]);
        }
    }

    Ok(Mesh::new(positions, indices))
}
