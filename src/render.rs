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

/// One particle on screen. Emitted by the particle system. `prev` is where the
/// same particle was a moment ago, so the dot can be drawn as a streak.
pub struct Dot {
    pub pos: Vec3,
    pub prev: Vec3,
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
        // Background: a studio gradient with a soft light behind the model and
        // a slight vignette. This is the frame the model sits in.
        let aspect0 = self.width as f32 / self.height.max(1) as f32;
        for y in 0..self.height {
            let ty = y as f32 / self.height.max(1) as f32;
            for x in 0..self.width {
                let tx = x as f32 / self.width.max(1) as f32;
                let c = Vec3::new(0.055, 0.062, 0.080).lerp(Vec3::new(0.150, 0.158, 0.196), ty);
                let dx = (tx - 0.5) * aspect0;
                let dy = ty - 0.42;
                let glow = (1.0 - (dx * dx + dy * dy).sqrt() * 1.55).max(0.0).powf(2.2);
                let vignette = 1.0 - 0.32 * (dx * dx + (ty - 0.5) * (ty - 0.5)).min(1.0);
                let pixel = pack((c + Vec3::new(0.055, 0.060, 0.082) * glow) * vignette);
                self.buffer[y * self.width + x] = pixel;
            }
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
                    // A tight highlight and a broad sheen. They make glaze, metal
                    // and skin read as a surface, not as flat paint.
                    let half = (light_a + view_dir).normalize_or_zero();
                    let spec = normal.dot(half).max(0.0).powf(48.0) * 0.18;
                    let sheen = normal.dot(half).max(0.0).powf(8.0) * 0.05;
                    let ambient = 0.22;
                    let shade = ambient + diffuse * 0.78 + fill + rim;
                    let lit = albedo * shade + Vec3::splat((spec + sheen) * (0.4 + 0.6 * albedo.length() / 1.732));

                    self.buffer[index] = pack(lit);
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

    /// Draw the particles over the model. Each dot is one streak from `prev` to
    /// `pos`, drawn as overlapping soft stamps with light added, so fast dots
    /// leave a motion trail. The depth buffer hides the dots behind the model.
    pub fn draw_dots(&mut self, camera: &Camera, dots: &[Dot]) {
        let aspect = self.width as f32 / self.height as f32;
        let view_proj = camera.projection(aspect) * camera.view();
        let focal = (self.height as f32 * 0.5) / (0.75f32 * 0.5).tan();

        let (w, h) = (self.width as f32, self.height as f32);
        let screen = move |p: Vec3| -> Option<(f32, f32, f32)> {
            let clip = view_proj * Vec4::new(p.x, p.y, p.z, 1.0);
            if clip.w <= 0.05 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            Some(((ndc.x * 0.5 + 0.5) * w, (0.5 - ndc.y * 0.5) * h, clip.w))
        };

        for dot in dots {
            let Some((bx, by, bw)) = screen(dot.pos) else {
                continue;
            };
            let (ax, ay, aw) = screen(dot.prev).unwrap_or((bx, by, bw));
            let radius = (dot.size / bw * focal).max(0.75);
            let span = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
            // One stamp every half radius. The head is the last stamp, so the
            // trail fades toward its tail.
            let steps = (span / (radius * 0.5).max(0.8)).ceil() as usize;
            let steps = steps.clamp(0, 32);

            for s in 0..=steps {
                let t = s as f32 / steps.max(1) as f32;
                let cx = ax + (bx - ax) * t;
                let cy = ay + (by - ay) * t;
                let depth = aw + (bw - aw) * t;
                // Bright head, faint tail. The energy is split over the stamps,
                // so a long trail is not brighter than a short one.
                let energy = dot.alpha * (0.18 + 0.82 * t) * 2.4 / (steps as f32 + 1.0);
                self.stamp(cx, cy, depth, radius * (0.7 + 0.35 * t), dot.color, energy);
            }
        }
    }

    /// One soft round light. The core is a smooth bell and the halo spreads
    /// wide; both add to the pixel, which is how real light behaves.
    fn stamp(&mut self, sx: f32, sy: f32, depth: f32, radius: f32, color: Vec3, energy: f32) {
        if energy <= 0.002 {
            return;
        }
        let reach = radius * 2.9 + 2.2;
        let min_x = (sx - reach).floor().max(0.0) as usize;
        let max_x = (sx + reach).ceil().min(self.width as f32 - 1.0).max(0.0) as usize;
        let min_y = (sy - reach).floor().max(0.0) as usize;
        let max_y = (sy + reach).ceil().min(self.height as f32 - 1.0).max(0.0) as usize;
        if min_x > max_x || min_y > max_y {
            return;
        }
        let inv_core = 1.0 / radius.max(1e-4);
        let inv_reach = 1.0 / reach;

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as f32 + 0.5 - sx;
                let dy = y as f32 + 0.5 - sy;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > reach {
                    continue;
                }
                let index = y * self.width + x;
                if depth > self.depth[index] + 0.02 {
                    continue;
                }
                let core = (1.0 - (dist * inv_core).min(1.0)).powf(1.4);
                let halo = (1.0 - dist * inv_reach).powf(2.8) * 0.42;
                let add = (core + halo) * energy;
                if add <= 0.001 {
                    continue;
                }
                let old = unpack(self.buffer[index]);
                self.buffer[index] = pack(old + color * add);
            }
        }
    }

    /// Add a soft glow around every bright spot, then tone map the frame. This
    /// is the step that makes sparks and embers look like film, not dots.
    pub fn bloom(&mut self, threshold: f32, strength: f32) {
        let hw = (self.width / 2).max(1);
        let hh = (self.height / 2).max(1);
        let mut small = vec![Vec3::ZERO; hw * hh];

        for y in 0..hh {
            for x in 0..hw {
                let mut sum = Vec3::ZERO;
                for oy in 0..2 {
                    for ox in 0..2 {
                        let sx = (x * 2 + ox).min(self.width - 1);
                        let sy = (y * 2 + oy).min(self.height - 1);
                        sum += unpack(self.buffer[sy * self.width + sx]);
                    }
                }
                let c = sum * 0.25;
                let luma = 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z;
                let k = ((luma - threshold) / (1.0 - threshold).max(0.01)).clamp(0.0, 1.0);
                small[y * hw + x] = c * k;
            }
        }

        // Two box blurs give a smooth wide falloff without a heavy kernel.
        for _ in 0..2 {
            let mut next = vec![Vec3::ZERO; hw * hh];
            for y in 0..hh {
                for x in 0..hw {
                    let mut sum = Vec3::ZERO;
                    for oy in -2i32..=2 {
                        for ox in -2i32..=2 {
                            let sx = (x as i32 + ox).clamp(0, hw as i32 - 1) as usize;
                            let sy = (y as i32 + oy).clamp(0, hh as i32 - 1) as usize;
                            sum += small[sy * hw + sx];
                        }
                    }
                    next[y * hw + x] = sum / 25.0;
                }
            }
            small = next;
        }

        for y in 0..self.height {
            let sy = (y / 2).min(hh - 1);
            for x in 0..self.width {
                let sx = (x / 2).min(hw - 1);
                let index = y * self.width + x;
                let c = unpack(self.buffer[index]) + small[sy * hw + sx] * strength;
                self.buffer[index] = pack(c);
            }
        }
    }

    /// Gentle film curve. Mid tones stay exactly as they are, only the hot top
    /// end rolls off, so a spark looks like light instead of a white square.
    pub fn tone(&mut self) {
        let knee = 0.75;
        for pixel in &mut self.buffer {
            let c = unpack(*pixel);
            let f = |v: f32| {
                let x = v.max(0.0);
                if x <= knee {
                    x
                } else {
                    (knee + (1.0 - knee) * (1.0 - (-(x - knee) / (1.0 - knee)).exp())).min(1.0)
                }
            };
            *pixel = pack(Vec3::new(f(c.x), f(c.y), f(c.z)));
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
