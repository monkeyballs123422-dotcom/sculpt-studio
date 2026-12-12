mod brush;
mod head;
mod mesh;
mod obj;
mod render;

use glam::Vec3;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::path::PathBuf;
use std::time::Instant;

use brush::{Brush, Stroke};
use mesh::Mesh;
use render::{Camera, Renderer};

const WIDTH: usize = 1280;
const HEIGHT: usize = 800;

struct App {
    camera: Camera,
    renderer: Renderer,
    mesh: Mesh,
    brush: Brush,
    radius: f32,
    strength: f32,
    symmetry: bool,
    wireframe: bool,
    paint_color: usize,
    undo: Vec<(Vec<Vec3>, Vec<Vec3>)>,
    need_ray: bool,
    cursor: Option<(f32, f32, f32)>,
    title: String,
    was_sculpting: bool,
}

const PAINT_COLORS: [Vec3; 6] = [
    Vec3::new(0.82, 0.67, 0.57),
    Vec3::new(0.95, 0.78, 0.70),
    Vec3::new(0.72, 0.50, 0.40),
    Vec3::new(0.93, 0.30, 0.32),
    Vec3::new(0.24, 0.26, 0.32),
    Vec3::new(0.98, 0.95, 0.92),
];

impl App {
    fn new() -> Self {
        Self {
            camera: Camera::default(),
            renderer: Renderer::new(WIDTH, HEIGHT),
            mesh: head::base_head(40, 48),
            brush: Brush::Draw,
            radius: 0.16,
            strength: 1.0,
            symmetry: true,
            wireframe: false,
            paint_color: 3,
            undo: Vec::new(),
            need_ray: true,
            cursor: None,
            title: String::new(),
            was_sculpting: false,
        }
    }

    fn snapshot(&mut self) {
        self.undo.push((self.mesh.positions.clone(), self.mesh.colors.clone()));
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
    }

    fn reset(&mut self) {
        self.snapshot();
        self.mesh = head::base_head(40, 48);
    }

    fn update_title(&mut self, fps: f32) {
        let title = format!(
            "Sculpt Studio | brush: {} | size {:.2} | strength {:.2} | symmetry {} | tris {} | {:.0} fps",
            self.brush.name(),
            self.radius,
            self.strength,
            if self.symmetry { "on" } else { "off" },
            self.mesh.indices.len(),
            fps
        );
        self.title = title;
    }
}

fn main() {
    let mut app = App::new();
    let mut window = match Window::new(
        "Sculpt Studio",
        WIDTH,
        HEIGHT,
        WindowOptions {
            resize: true,
            ..WindowOptions::default()
        },
    ) {
        Ok(window) => window,
        Err(err) => {
            eprintln!("Could not open a window: {err}");
            std::process::exit(1);
        }
    };
    window.limit_update_rate(Some(std::time::Duration::from_micros(16_667)));

    println!("Sculpt Studio");
    println!("Left drag: sculpt    Right drag: orbit    Middle drag: pan    Wheel: zoom");
    println!("1-6 or B: brush      [ ] size    - = strength    C: paint colour");
    println!("S: symmetry   W: wireframe   D: subdivide   U: undo   E: export OBJ   R: reset   Esc: quit");

    let mut last = Instant::now();
    let mut fps = 60.0;
    let mut last_mouse: Option<(f32, f32)> = None;

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let (width, height) = window.get_size();
        if width == 0 || height == 0 || !window.is_active() {
            window.update();
            continue;
        }
        app.renderer.resize(width, height);

        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32().clamp(0.001, 0.1);
        last = now;
        fps = fps * 0.9 + (1.0 / dt) * 0.1;

        // --- keyboard ---
        for (key, index) in [
            (Key::Key1, 0),
            (Key::Key2, 1),
            (Key::Key3, 2),
            (Key::Key4, 3),
            (Key::Key5, 4),
            (Key::Key6, 5),
        ] {
            if window.is_key_pressed(key, KeyRepeat::No) {
                app.brush = Brush::ALL[index];
            }
        }
        if window.is_key_pressed(Key::B, KeyRepeat::No) {
            app.brush = app.brush.next();
        }
        if window.is_key_down(Key::LeftBracket) {
            app.radius = (app.radius * 0.97).max(0.02);
        }
        if window.is_key_down(Key::RightBracket) {
            app.radius = (app.radius * 1.03).min(0.8);
        }
        if window.is_key_down(Key::Minus) {
            app.strength = (app.strength - 0.02 * 60.0 * dt).max(0.05);
        }
        if window.is_key_down(Key::Equal) {
            app.strength = (app.strength + 0.02 * 60.0 * dt).min(2.0);
        }
        if window.is_key_pressed(Key::S, KeyRepeat::No) {
            app.symmetry = !app.symmetry;
            app.need_ray = true;
        }
        if window.is_key_pressed(Key::W, KeyRepeat::No) {
            app.wireframe = !app.wireframe;
        }
        if window.is_key_pressed(Key::C, KeyRepeat::No) {
            app.paint_color = (app.paint_color + 1) % PAINT_COLORS.len();
            app.brush = Brush::Paint;
        }
        if window.is_key_pressed(Key::D, KeyRepeat::No) {
            app.snapshot();
            app.mesh.subdivide();
        }
        if window.is_key_pressed(Key::U, KeyRepeat::No) {
            if let Some((positions, colors)) = app.undo.pop() {
                app.mesh.positions = positions;
                app.mesh.colors = colors;
                app.mesh.rebuild();
            }
        }
        if window.is_key_pressed(Key::R, KeyRepeat::No) {
            app.reset();
        }
        if window.is_key_pressed(Key::E, KeyRepeat::No) {
            let path = PathBuf::from("exports/model.obj");
            match obj::export(&app.mesh, &path) {
                Ok(()) => println!("Exported {}", path.display()),
                Err(err) => eprintln!("Export failed: {err}"),
            }
        }

        // --- mouse ---
        let mouse = window.get_mouse_pos(MouseMode::Discard);
        if let Some((mx, my)) = mouse {
            let (right, middle, left) =
                (MouseButton::Right, MouseButton::Middle, MouseButton::Left);
            let orbit = window.get_mouse_down(right);
            let pan = window.get_mouse_down(middle);
            let sculpt = window.get_mouse_down(left);

            let (dx, dy) = last_mouse
                .map(|(px, py)| (mx - px, my - py))
                .unwrap_or((0.0, 0.0));
            if orbit || pan {
                if orbit {
                    app.camera.yaw -= dx * 0.008;
                    app.camera.pitch = (app.camera.pitch + dy * 0.008).clamp(-1.4, 1.4);
                } else {
                    let eye = app.camera.eye();
                    let forward = (app.camera.target - eye).normalize_or_zero();
                    let right_dir = forward.cross(Vec3::Y).normalize_or_zero();
                    let up = right_dir.cross(forward);
                    let scale = app.camera.distance * 0.0015;
                    app.camera.target += right_dir * -dx * scale + up * dy * scale;
                }
            }

            if let Some((_, scroll)) = window.get_scroll_wheel() {
                app.camera.distance = (app.camera.distance * (1.0 - scroll * 0.06)).clamp(0.9, 8.0);
                app.need_ray = true;
            }

            let (origin, direction) = app.camera.ray(mx, my, width as u32, height as u32);
            let hit = app.mesh.raycast(origin, direction);

            if sculpt && !app.was_sculpting {
                app.snapshot();
            }
            app.was_sculpting = sculpt;

            if sculpt {
                if let Some((_, point, normal)) = hit {
                    let color = PAINT_COLORS[app.paint_color];
                    let stroke = Stroke {
                        brush: app.brush,
                        point,
                        normal,
                        radius: app.radius,
                        amount: app.strength * 0.45,
                        color,
                    };
                    brush::apply(&mut app.mesh, &stroke);
                    if app.symmetry {
                        let mirrored = Stroke {
                            brush: app.brush,
                            point: Vec3::new(-point.x, point.y, point.z),
                            normal: Vec3::new(-normal.x, normal.y, normal.z),
                            radius: app.radius,
                            amount: app.strength * 0.45,
                            color,
                        };
                        brush::apply(&mut app.mesh, &mirrored);
                    }
                }
            }

            app.cursor = hit.map(|(_, point, _)| {
                let eye = app.camera.eye();
                let dist = eye.distance(point);
                let half_height = (0.75f32 * 0.5).tan() * dist;
                let px = app.radius / half_height.max(1e-4) * height as f32 * 0.5;
                (mx, my, px.max(3.0))
            });
        }

        last_mouse = window.get_mouse_pos(MouseMode::Discard);

        app.update_title(fps);
        let _ = window.set_title(&app.title);

        app.renderer.render(&app.mesh, &app.camera, app.wireframe, app.cursor);
        if window
            .update_with_buffer(&app.renderer.buffer, width, height)
            .is_err()
        {
            break;
        }
    }
}


