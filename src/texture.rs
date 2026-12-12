use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use glam::{Vec2, Vec3};

use crate::mesh::Mesh;
use crate::noise::fbm;

pub type Rgb = [u8; 3];

pub struct Texture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<Rgb>,
}

impl Texture {
    pub fn new(width: usize, height: usize, background: Rgb) -> Self {
        Self {
            width,
            height,
            pixels: vec![background; width * height],
        }
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let decoder = png::Decoder::new(File::open(path)?);
        let mut reader = decoder
            .read_info()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut buffer = vec![0; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut buffer)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let width = info.width as usize;
        let height = info.height as usize;
        let raw = &buffer[..info.buffer_size()];
        let mut pixels = Vec::with_capacity(width * height);
        match info.color_type {
            png::ColorType::Rgb => {
                for chunk in raw.chunks_exact(3) {
                    pixels.push([chunk[0], chunk[1], chunk[2]]);
                }
            }
            png::ColorType::Rgba => {
                for chunk in raw.chunks_exact(4) {
                    pixels.push([chunk[0], chunk[1], chunk[2]]);
                }
            }
            png::ColorType::Grayscale => {
                for value in raw.iter() {
                    pixels.push([*value, *value, *value]);
                }
            }
            other => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("unsupported PNG colour type: {other:?}"),
                ))
            }
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = BufWriter::new(File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        let mut rgb = Vec::with_capacity(self.pixels.len() * 3);
        for pixel in &self.pixels {
            rgb.extend_from_slice(pixel);
        }
        writer
            .write_image_data(&rgb)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        Ok(())
    }

    fn blend(&mut self, x: usize, y: usize, color: Rgb, weight: f32) {
        if weight <= 0.0 || x >= self.width || y >= self.height {
            return;
        }
        let pixel = &mut self.pixels[y * self.width + x];
        let w = weight.clamp(0.0, 1.0);
        for k in 0..3 {
            let a = pixel[k] as f32;
            let b = color[k] as f32;
            pixel[k] = (a + (b - a) * w).round().clamp(0.0, 255.0) as u8;
        }
    }
}

pub enum PaintOp {
    Fill(Rgb),
    Brush {
        point: Vec3,
        radius: f32,
        color: Rgb,
        strength: f32,
    },
    Gradient {
        axis: usize,
        a: Rgb,
        b: Rgb,
    },
    Speckle {
        color: Rgb,
        amount: f32,
        scale: f32,
        seed: u32,
    },
}

impl PaintOp {
    pub fn name(&self) -> &'static str {
        match self {
            PaintOp::Fill(_) => "fill",
            PaintOp::Brush { .. } => "brush",
            PaintOp::Gradient { .. } => "gradient",
            PaintOp::Speckle { .. } => "speckle",
        }
    }

    fn color_at(&self, p: Vec3, bounds: (Vec3, Vec3)) -> Option<(Rgb, f32)> {
        match self {
            PaintOp::Fill(color) => Some((*color, 1.0)),
            PaintOp::Brush {
                point,
                radius,
                color,
                strength,
            } => {
                let d = p.distance(*point) / radius.max(1e-5);
                if d >= 1.0 {
                    None
                } else {
                    let w = (1.0 - d * d).powi(2);
                    Some((*color, w * strength))
                }
            }
            PaintOp::Gradient { axis, a, b } => {
                let mut t = (p[*axis] - bounds.0[*axis])
                    / (bounds.1[*axis] - bounds.0[*axis]).max(1e-5);
                t = t.clamp(0.0, 1.0);
                let s = t * t * (3.0 - 2.0 * t);
                let mix = |i: usize| {
                    (a[i] as f32 + (b[i] as f32 - a[i] as f32) * s)
                        .round()
                        .clamp(0.0, 255.0) as u8
                };
                Some(([mix(0), mix(1), mix(2)], 1.0))
            }
            PaintOp::Speckle {
                color,
                amount,
                scale,
                seed,
            } => {
                let n = fbm(p * *scale, *seed, 3) * 0.5 + 0.5;
                let w = ((n - (1.0 - amount)).max(0.0) / amount.max(1e-4)).clamp(0.0, 1.0);
                Some((*color, w))
            }
        }
    }
}

/// Cylindrical unwrap around Y. Good for bodies, heads and props.
pub fn unwrap(mesh: &mut Mesh) {
    let (min, max) = mesh.bounds();
    let height = (max.y - min.y).max(1e-5);
    let center = (min + max) * 0.5;
    for (i, p) in mesh.positions.iter().enumerate() {
        let angle = (p.z - center.z).atan2(p.x - center.x);
        let u = angle / std::f32::consts::TAU + 0.5;
        let v = (p.y - min.y) / height;
        mesh.uvs[i] = Vec2::new(u, v);
    }
    split_seam(mesh);
}

/// Triangles that cross the cylinder seam get their own copy of the
/// vertices, with u moved to the other side. Without this the texture
/// smears across the whole width of the picture.
fn split_seam(mesh: &mut Mesh) {
    let count = mesh.positions.len();
    let mut copy: Vec<Option<u32>> = vec![None; count];
    let mut added = Vec::new();

    for tri in &mut mesh.indices {
        let (ua, ub, uc) = (
            mesh.uvs[tri[0] as usize].x,
            mesh.uvs[tri[1] as usize].x,
            mesh.uvs[tri[2] as usize].x,
        );
        if ua.max(ub).max(uc) - ua.min(ub).min(uc) <= 0.5 {
            continue;
        }
        for corner in tri.iter_mut() {
            let index = *corner as usize;
            if mesh.uvs[index].x < 0.95 {
                continue;
            }
            let new_index = match copy[index] {
                Some(index) => index,
                None => {
                    let created = count as u32 + added.len() as u32;
                    let uv = Vec2::new(mesh.uvs[index].x - 1.0, mesh.uvs[index].y);
                    added.push((index, uv));
                    copy[index] = Some(created);
                    created
                }
            };
            *corner = new_index;
        }
    }

    for (source, uv) in added {
        mesh.positions.push(mesh.positions[source]);
        mesh.colors.push(mesh.colors[source]);
        mesh.uvs.push(uv);
    }
    if !mesh.positions.is_empty() {
        mesh.rebuild();
    }
}

/// Bake paint into the texture. Each texel finds its place on the model
/// and the paint ops decide its colour there.
pub fn paint(mesh: &Mesh, texture: &mut Texture, ops: &[PaintOp]) {
    let bounds = mesh.bounds();
    for tri in &mesh.indices {
        let (ia, ib, ic) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let (ua, ub, uc) = (mesh.uvs[ia], mesh.uvs[ib], mesh.uvs[ic]);
        let (pa, pb, pc) = (
            mesh.positions[ia],
            mesh.positions[ib],
            mesh.positions[ic],
        );

        let min_x = (ua.x.min(ub.x).min(uc.x).rem_euclid(1.0) * texture.width as f32)
            .floor()
            .max(0.0) as usize;
        let max_x = ((ua.x.max(ub.x).max(uc.x).rem_euclid(1.0)) * texture.width as f32)
            .ceil()
            .min(texture.width as f32 - 1.0) as usize;
        let min_y = (ua.y.min(ub.y).min(uc.y) * texture.height as f32).floor().max(0.0) as usize;
        let max_y = ((ua.y.max(ub.y).max(uc.y)) * texture.height as f32).ceil().min(texture.height as f32 - 1.0) as usize;
        let area = (ub.x - ua.x) * (uc.y - ua.y) - (ub.y - ua.y) * (uc.x - ua.x);
        if area.abs() < 1e-12 {
            continue;
        }

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let u = (x as f32 + 0.5) / texture.width as f32;
                let v = (y as f32 + 0.5) / texture.height as f32;
                let w0 = ((ub.x - u) * (uc.y - v) - (ub.y - v) * (uc.x - u)) / area;
                let w1 = ((uc.x - u) * (ua.y - v) - (uc.y - v) * (ua.x - u)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let p = pa * w0 + pb * w1 + pc * w2;
                for op in ops {
                    if let Some((color, weight)) = op.color_at(p, bounds) {
                        texture.blend(x, y, color, weight);
                    }
                }
            }
        }
    }
}

pub fn parse_color(text: &str) -> Option<Rgb> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}
