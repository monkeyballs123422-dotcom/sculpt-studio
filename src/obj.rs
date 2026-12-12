use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;

use crate::mesh::Mesh;

/// Write the model as Wavefront OBJ with vertex colors as extra columns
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
