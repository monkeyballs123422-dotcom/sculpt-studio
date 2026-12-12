use glam::{Mat4, Vec3, Vec4};

use crate::mesh::Mesh;

pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            distance: 3.2,
            target: Vec3::new(0.0, 0.0, 0.0),
        }
    }
}

impl Camera {
    pub fn eye(&self) -> Vec3 {
        let dir = Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        );
        self.target + dir * self.distance
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn projection(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(0.75, aspect.max(0.01), 0.05, 100.0)
    }

    /// Ray through a screen pixel.
    pub fn ray(&self, x: f32, y: f32, width: u32, height: u32) -> (Vec3, Vec3) {
        let aspect = width as f32 / height as f32;
        let inv = (self.projection(aspect) * self.view()).inverse();
        let ndc = Vec4::new(
            2.0 * x / width as f32 - 1.0,
            1.0 - 2.0 * y / height as f32,
            0.0,
            1.0,
        );
        let far = inv * ndc;
        let point = far / far.w;
        let origin = self.eye();
        (origin, (point.truncate() - origin).normalize_or_zero())
    }
}

struct Projected {
    x: f32,
    y: f32,
    z: f32,
}

/// One particle on screen. Emitted by the particle system.
pub struct Dot {
    pub pos: Vec3,
    pub color: Vec3,
    pub size: f32,
    pub alpha: f32,
}

pub struct Renderer {
    pub buffer: Vec<u32>,
    pub depth: Vec<f32>,
    pub width: usize,
    pub height: usize,
}

impl Renderer {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            buffer: vec![0; width * height],
            depth: vec![f32::MAX; width * height],
            width,
            height,
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if width == self.width && height == self.height {
            return;
        }
        self.width = width;
        self.height = height;
        self.buffer = vec![0; width * height];
        self.depth = vec![f32::MAX; width * height];
    }

    pub fn render(
        &mut self,
        mesh: &Mesh,
        camera: &Camera,
        wireframe: bool,
        cursor: Option<(f32, f32, f32)>,
        texture: Option<&crate::texture::Texture>,
    ) {
        // Background: soft vertical gradient.
        for y in 0..self.height {
            let t = y as f32 / self.height.max(1) as f32;
            let c = Vec3::new(0.06, 0.07, 0.09).lerp(Vec3::new(0.16, 0.17, 0.21), t);
            let pixel = pack(c);
            let row = &mut self.buffer[y * self.width..(y + 1) * self.width];
            row.fill(pixel);
        }
        self.depth.fill(f32::MAX);

        let aspect = self.width as f32 / self.height as f32;
        let view_proj = camera.projection(aspect) * camera.view();
        let eye = camera.eye();
        let light_a = Vec3::new(-0.45, 0.55, 0.70).normalize();
        let light_b = Vec3::new(0.60, -0.25, -0.40).normalize();

        let project = |p: Vec3| -> Option<Projected> {
            let clip = view_proj * Vec4::new(p.x, p.y, p.z, 1.0);
            if clip.w <= 0.02 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            Some(Projected {
                x: (ndc.x * 0.5 + 0.5) * self.width as f32,
                y: (0.5 - ndc.y * 0.5) * self.height as f32,
                z: clip.w,
            })
        };

        for tri in &mesh.indices {
            let ia = tri[0] as usize;
            let ib = tri[1] as usize;
            let ic = tri[2] as usize;
            let a = mesh.positions[ia];
            let b = mesh.positions[ib];
            let c = mesh.positions[ic];

            let (Some(pa), Some(pb), Some(pc)) = (project(a), project(b), project(c)) else {
                continue;
            };

            // Back faces turn the other way on screen, so this is an exact cull.
            let area = (pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x);
            if area >= -1e-6 {
                continue;
            }

            let min_x = pa.x.min(pb.x).min(pc.x).floor().max(0.0) as usize;
            let max_x = pa.x.max(pb.x).max(pc.x).ceil().min(self.width as f32 - 1.0).max(0.0) as usize;
            let min_y = pa.y.min(pb.y).min(pc.y).floor().max(0.0) as usize;
            let max_y = pa.y.max(pb.y).max(pc.y).ceil().min(self.height as f32 - 1.0).max(0.0) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let px = x as f32 + 0.5;
                    let py = y as f32 + 0.5;
                    let w0 = ((pb.x - px) * (pc.y - py) - (pb.y - py) * (pc.x - px)) / area;
                    let w1 = ((pc.x - px) * (pa.y - py) - (pc.y - py) * (pa.x - px)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }

                    // Perspective correct depth and attributes.
                    let b0 = w0 / pa.z;
                    let b1 = w1 / pb.z;
                    let b2 = w2 / pc.z;
                    let sum = b0 + b1 + b2;
                    if sum <= 1e-9 {
                        continue;
                    }
                    let depth = 1.0 / sum;
                    let index = y * self.width + x;
                    if depth >= self.depth[index] {
                        continue;
                    }
                    self.depth[index] = depth;

                    let normal = (mesh.normals[ia] * b0 + mesh.normals[ib] * b1 + mesh.normals[ic] * b2)
                        .normalize_or_zero();
                    let base =
                        (mesh.colors[ia] * b0 + mesh.colors[ib] * b1 + mesh.colors[ic] * b2) / sum;
                    let albedo = match texture {
                        Some(tex) => {
                            let uv = (mesh.uvs[ia] * b0 + mesh.uvs[ib] * b1 + mesh.uvs[ic] * b2) / sum;
                            let u = (uv.x.rem_euclid(1.0) * tex.width as f32) as usize;
                            let v = ((1.0 - uv.y.rem_euclid(1.0)) * tex.height as f32) as usize;
                            let pixel = tex.pixels[v.min(tex.height - 1) * tex.width + u.min(tex.width - 1)];
                            Vec3::new(pixel[0] as f32, pixel[1] as f32, pixel[2] as f32) / 255.0
                        }
                        None => base,
                    }
                    .clamp(Vec3::ZERO, Vec3::ONE);

                    // Wrapped light: no hard terminator, so no false crease.
                    let diffuse = (normal.dot(light_a) * 0.5 + 0.5).powf(1.7);
                    let fill = (normal.dot(light_b) * 0.5 + 0.5).powf(2.2) * 0.25;
                    let position = (a * b0 + b * b1 + c * b2) / sum;
                    let view_dir = (eye - position).normalize_or_zero();
                    let rim = (1.0 - normal.dot(view_dir).max(0.0)).powf(3.0) * 0.35;
                    let ambient = 0.22;
                    let shade = ambient + diffuse * 0.78 + fill + rim;

                    self.buffer[index] = pack(albedo * shade);
                }
            }
        }

        if wireframe {
            let color = pack(Vec3::new(0.12, 0.55, 0.62));
            let mut segments: Vec<[(f32, f32); 2]> = Vec::new();
            for tri in &mesh.indices {
                let points: Vec<Projected> = tri
                    .iter()
                    .filter_map(|&i| project(mesh.positions[i as usize]))
                    .collect();
                if points.len() == 3 {
                    for k in 0..3 {
                        let a = &points[k];
                        let b = &points[(k + 1) % 3];
                        segments.push([(a.x, a.y), (b.x, b.y)]);
                    }
                }
            }
            for [a, b] in segments {
                self.line(a.0, a.1, b.0, b.1, color);
            }
        }

        if let Some((cx, cy, radius)) = cursor {
            let color = pack(Vec3::new(0.95, 0.80, 0.35));
            let steps = 72;
            let mut previous: Option<(f32, f32)> = None;
            for i in 0..=steps {
                let angle = std::f32::consts::TAU * i as f32 / steps as f32;
                let p = (cx + angle.cos() * radius, cy + angle.sin() * radius);
                if let Some(prev) = previous {
                    self.line(prev.0, prev.1, p.0, p.1, color);
                }
                previous = Some(p);
            }
        }
    }

    /// Draw soft dots over the model. The depth buffer keeps the dots that sit
    /// behind the model hidden, so the glow wraps around the form.
    pub fn draw_dots(&mut self, camera: &Camera, dots: &[Dot]) {
        let aspect = self.width as f32 / self.height as f32;
        let view_proj = camera.projection(aspect) * camera.view();
        let focal = (self.height as f32 * 0.5) / (0.75f32 * 0.5).tan();

        for dot in dots {
            let clip = view_proj * Vec4::new(dot.pos.x, dot.pos.y, dot.pos.z, 1.0);
            if clip.w <= 0.05 {
                continue;
            }
            let ndc = clip.truncate() / clip.w;
            let sx = (ndc.x * 0.5 + 0.5) * self.width as f32;
            let sy = (0.5 - ndc.y * 0.5) * self.height as f32;
            let radius = (dot.size / clip.w * focal).max(0.8);
            let glow = (radius * 2.2).max(2.0);
            let reach = radius + glow;
            let min_x = (sx - reach).floor().max(0.0) as usize;
            let max_x = (sx + reach).ceil().min(self.width as f32 - 1.0).max(0.0) as usize;
            let min_y = (sy - reach).floor().max(0.0) as usize;
            let max_y = (sy + reach).ceil().min(self.height as f32 - 1.0).max(0.0) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let dx = x as f32 + 0.5 - sx;
                    let dy = y as f32 + 0.5 - sy;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist > reach {
                        continue;
                    }
                    let index = y * self.width + x;
                    if clip.w > self.depth[index] + 0.01 {
                        continue;
                    }
                    let core = (1.0 - (dist / radius).min(1.0)).powf(0.6);
                    let halo = (1.0 - (dist / reach).min(1.0)).powf(2.5) * 0.55;
                    let alpha = ((core + halo) * dot.alpha).min(1.0);
                    if alpha <= 0.002 {
                        continue;
                    }
                    let old = unpack(self.buffer[index]);
                    self.buffer[index] = pack(old * (1.0 - alpha) + (dot.color * 1.35).min(Vec3::ONE) * alpha);
                }
            }
        }
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let steps = dx.max(dy).max(1.0) as usize;
        for i in 0..=steps.min(4096) {
            let t = i as f32 / steps.max(1) as f32;
            let x = (x0 + (x1 - x0) * t).round();
            let y = (y0 + (y1 - y0) * t).round();
            if x < 0.0 || y < 0.0 || x >= self.width as f32 || y >= self.height as f32 {
                continue;
            }
            let index = y as usize * self.width + x as usize;
            self.buffer[index] = color;
        }
    }
}

fn pack(color: Vec3) -> u32 {
    let to_byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    0xFF00_0000 | (to_byte(color.x) << 16) | (to_byte(color.y) << 8) | to_byte(color.z)
}

fn unpack(pixel: u32) -> Vec3 {
    Vec3::new(
        ((pixel >> 16) & 0xFF) as f32 / 255.0,
        ((pixel >> 8) & 0xFF) as f32 / 255.0,
        (pixel & 0xFF) as f32 / 255.0,
    )
}
