use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use glam::Vec2;

use crate::anim::{Key, Op};
use crate::mesh::Mesh;
use crate::texture::Texture;

/// One project file holds the mesh, the animation and the texture name.
/// The format is plain text, so an AI can open and read it.
pub struct Project {
    pub mesh: Mesh,
    pub keys: Vec<Key>,
    pub tex_name: String,
    pub tex_size: usize,
    pub fps: f32,
    pub frames: usize,
    pub dir: PathBuf,
}

impl Project {
    pub fn new(mesh: Mesh) -> Self {
        Self {
            mesh,
            keys: Vec::new(),
            tex_name: "texture.png".to_string(),
            tex_size: 1024,
            fps: 24.0,
            frames: 24,
            dir: PathBuf::from("."),
        }
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(path)?;
        let mut lines = text.lines();
        let header = lines.next().unwrap_or("");
        if !header.starts_with("SCULPT") {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "not a .sculpt file"));
        }

        let mut project = Project::new(Mesh::new(vec![], vec![]));
        let (mut count_v, mut count_f) = (0usize, 0usize);
        let mut positions: Vec<glam::Vec3> = Vec::new();
        let mut colors: Vec<glam::Vec3> = Vec::new();
        let mut uvs: Vec<Vec2> = Vec::new();
        let mut indices: Vec<[u32; 3]> = Vec::new();

        // Header lines first, then the mesh block.
        while let Some(line) = lines.next() {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("tex") => project.tex_name = parts.next().unwrap_or("texture.png").to_string(),
                Some("size") => project.tex_size = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1024),
                Some("anim") => {
                    project.fps = parts.next().and_then(|v| v.parse().ok()).unwrap_or(24.0);
                    project.frames = parts.next().and_then(|v| v.parse().ok()).unwrap_or(24);
                }
                Some("mesh") => {
                    count_v = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    count_f = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
                    break;
                }
                _ => {}
            }
        }

        let mut keys = Vec::new();
        for line in lines {
            let mut parts = line.split_whitespace();
            match parts.next() {
                Some("v") => {
                    let values: Vec<f32> = parts.filter_map(|v| v.parse().ok()).collect();
                    if values.len() >= 3 {
                        positions.push(glam::Vec3::new(values[0], values[1], values[2]));
                        colors.push(if values.len() >= 6 {
                            glam::Vec3::new(values[3], values[4], values[5])
                        } else {
                            glam::Vec3::new(0.82, 0.67, 0.57)
                        });
                        uvs.push(if values.len() >= 8 {
                            Vec2::new(values[6], values[7])
                        } else {
                            Vec2::ZERO
                        });
                    }
                }
                Some("f") => {
                    let face: Vec<u32> = parts.filter_map(|v| v.parse().ok()).collect();
                    if face.len() >= 3 {
                        indices.push([face[0], face[1], face[2]]);
                    }
                }
                Some("key") => {
                    let values: Vec<&str> = parts.collect();
                    if values.len() >= 3 {
                        if let Some(op) = Op::parse(values[2]) {
                            keys.push(Key {
                                start: values[0].parse().unwrap_or(0.0),
                                end: values[1].parse().unwrap_or(0.0),
                                op,
                                amount: values[3].parse().unwrap_or(0.0),
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        if positions.len() != count_v || indices.len() != count_f {
            eprintln!(
                "warning: header says {count_v} vertices and {count_f} faces, the file has {} and {}",
                positions.len(),
                indices.len()
            );
        }

        let mut mesh = Mesh::new(positions, indices);
        mesh.colors = colors;
        mesh.uvs = uvs;
        mesh.rebuild();
        project.mesh = mesh;
        project.keys = keys;
        project.dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf();
        Ok(project)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = String::new();
        out.push_str("SCULPT 1\n");
        out.push_str(&format!("tex {}\n", self.tex_name));
        out.push_str(&format!("size {}\n", self.tex_size));
        out.push_str(&format!("anim {} {}\n", self.fps, self.frames));
        out.push_str(&format!(
            "mesh {} {}\n",
            self.mesh.positions.len(),
            self.mesh.indices.len()
        ));
        for i in 0..self.mesh.positions.len() {
            let p = self.mesh.positions[i];
            let c = self.mesh.colors[i];
            let uv = self.mesh.uvs[i];
            out.push_str(&format!(
                "v {:.6} {:.6} {:.6} {:.4} {:.4} {:.4} {:.5} {:.5}\n",
                p.x, p.y, p.z, c.x, c.y, c.z, uv.x, uv.y
            ));
        }
        for tri in &self.mesh.indices {
            out.push_str(&format!("f {} {} {}\n", tri[0], tri[1], tri[2]));
        }
        for key in &self.keys {
            out.push_str(&format!(
                "key {} {} {} {}\n",
                key.start,
                key.end,
                key.op.name(),
                key.amount
            ));
        }
        let mut file = fs::File::create(path)?;
        file.write_all(out.as_bytes())
    }

    pub fn texture_path(&self) -> PathBuf {
        self.dir.join(&self.tex_name)
    }

    pub fn texture(&self) -> Option<Texture> {
        let path = self.texture_path();
        if path.exists() {
            Texture::load(&path).ok()
        } else {
            None
        }
    }
}
