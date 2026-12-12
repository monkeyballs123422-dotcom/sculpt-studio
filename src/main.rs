mod brush;
mod head;
mod humanize;
mod mesh;
mod noise;
mod obj;
mod preview;
mod primitive;
mod quality;
mod render;

use std::path::{Path, PathBuf};
use std::time::Instant;

use glam::Vec3;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};

use brush::{Brush, Stroke};
use mesh::Mesh;
use render::{Camera, Renderer};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let status = match args.first().map(String::as_str) {
        None | Some("view") => {
            viewer();
            0
        }
        Some("primitive") => cmd_primitive(&args[1..]),
        Some("humanize") => cmd_humanize(&args[1..]),
        Some("check") => cmd_check(&args[1..]),
        Some("preview") => cmd_preview(&args[1..]),
        Some("help") | Some("--help") | Some("-h") => {
            print_help();
            0
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n");
            print_help();
            2
        }
    };
    std::process::exit(status);
}

fn print_help() {
    println!(
        "Sculpt Studio - a toolkit for AI agents that build 3D models.\n\
         \n\
         USAGE\n\
         \x20 sculpt-studio primitive <sphere|box|capsule> [-o model.obj] [--detail N]\n\
         \x20 sculpt-studio humanize <in.obj> [-o out.obj] [--strength 1.0] [--seed 7]\n\
         \x20 sculpt-studio check <in.obj> [--json]\n\
         \x20 sculpt-studio preview <in.obj> [-o preview.png] [--size 420] [--views 4]\n\
         \x20 sculpt-studio view\n\
         \n\
         WORKFLOW\n\
         \x20 primitive -> humanize -> check -> preview -> fix -> check again\n\
         \n\
         Read docs/AI-GUIDE.md before you model."
    );
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn positional(args: &[String]) -> Option<&str> {
    let takes_value = ["-o", "--out", "--detail", "--strength", "--seed", "--size", "--views"];
    let mut skip_next = false;
    for arg in args {
        if skip_next {
            skip_next = false;
            continue;
        }
        if takes_value.contains(&arg.as_str()) {
            skip_next = true;
            continue;
        }
        if arg.starts_with('-') {
            continue;
        }
        return Some(arg);
    }
    None
}

fn cmd_primitive(args: &[String]) -> i32 {
    let Some(kind) = positional(args) else {
        eprintln!("which primitive? sphere, box or capsule");
        return 2;
    };
    let out = PathBuf::from(opt(args, "-o").or_else(|| opt(args, "--out")).unwrap_or("model.obj".into()));
    let detail = opt(args, "--detail")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(32);

    let mesh = match kind {
        "sphere" => primitive::sphere(1.0, detail.max(8), (detail * 2).max(12)),
        "box" => primitive::boxy(1.4, (detail / 4).max(2)),
        "capsule" => primitive::capsule(0.5, 1.2, (detail * 2).max(16), (detail * 2).max(24)),
        other => {
            eprintln!("unknown primitive: {other}");
            return 2;
        }
    };

    if let Err(err) = obj::export(&mesh, &out) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }
    println!("wrote {} ({} triangles)", out.display(), mesh.indices.len());
    println!("next: sculpt-studio humanize {} -o humanized.obj", out.display());
    if kind == "box" {
        println!("note: a plain box is the most machine-looking shape. Humanize it, then add form.");
    }
    0
}

fn cmd_humanize(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input .obj file");
        return 2;
    };
    let input = PathBuf::from(input);
    let out = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| default_output(&input, "humanized")),
    );
    let mut settings = humanize::Humanize::default();
    if let Some(value) = opt(args, "--strength").and_then(|v| v.parse().ok()) {
        settings.strength = value;
    }
    if let Some(value) = opt(args, "--seed").and_then(|v| v.parse().ok()) {
        settings.seed = value;
    }

    let mut mesh = match obj::load(&input) {
        Ok(mesh) => mesh,
        Err(err) => {
            eprintln!("could not read {}: {err}", input.display());
            return 1;
        }
    };
    let before = quality::analyze(&mesh);
    humanize::apply(&mut mesh, settings);
    let after = quality::analyze(&mesh);

    if let Err(err) = obj::export(&mesh, &out) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }

    println!("wrote {}", out.display());
    println!("score {} -> {} | symmetry {:.4}% -> {:.4}% | detail {:.4}% -> {:.4}%",
        before.score, after.score,
        before.symmetry * 100.0, after.symmetry * 100.0,
        before.detail * 100.0, after.detail * 100.0);
    if !after.issues.is_empty() {
        println!("still open:");
        for issue in &after.issues {
            println!("- {issue}");
        }
    }
    0
}

fn cmd_check(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give a .obj file");
        return 2;
    };
    let mesh = match obj::load(Path::new(input)) {
        Ok(mesh) => mesh,
        Err(err) => {
            eprintln!("could not read {input}: {err}");
            return 1;
        }
    };
    let report = quality::analyze(&mesh);
    if flag(args, "--json") {
        println!("{}", report.json());
    } else {
        print!("{}", report.text());
    }
    0
}

fn cmd_preview(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give a .obj file");
        return 2;
    };
    let mesh = match obj::load(Path::new(input)) {
        Ok(mesh) => mesh,
        Err(err) => {
            eprintln!("could not read {input}: {err}");
            return 1;
        }
    };
    let out = PathBuf::from(opt(args, "-o").or_else(|| opt(args, "--out")).unwrap_or("preview.png".into()));
    let size = opt(args, "--size").and_then(|v| v.parse().ok()).unwrap_or(420);
    let views = opt(args, "--views").and_then(|v| v.parse().ok()).unwrap_or(4);

    let (width, height, rgb) = preview::sheet(&mesh, size, views);
    if let Err(err) = preview::write_png(&out, width, height, &rgb) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }
    println!("wrote {} ({}x{}, {} views)", out.display(), width, height, views);
    0
}

fn default_output(input: &Path, suffix: &str) -> String {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "model".into());
    format!("{stem}-{suffix}.obj")
}

// ---------------------------------------------------------------------------
// Interactive viewer
// ---------------------------------------------------------------------------

const WIDTH: usize = 1280;
const HEIGHT: usize = 800;

const PAINT_COLORS: [Vec3; 6] = [
    Vec3::new(0.82, 0.67, 0.57),
    Vec3::new(0.95, 0.78, 0.70),
    Vec3::new(0.72, 0.50, 0.40),
    Vec3::new(0.93, 0.30, 0.32),
    Vec3::new(0.24, 0.26, 0.32),
    Vec3::new(0.98, 0.95, 0.92),
];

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
    cursor: Option<(f32, f32, f32)>,
    was_sculpting: bool,
}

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
            wireframe: true,
            paint_color: 3,
            undo: Vec::new(),
            cursor: None,
            was_sculpting: false,
        }
    }

    fn snapshot(&mut self) {
        self.undo.push((self.mesh.positions.clone(), self.mesh.colors.clone()));
        if self.undo.len() > 40 {
            self.undo.remove(0);
        }
    }
}

fn viewer() {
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
            eprintln!("could not open a window: {err}");
            return;
        }
    };
    window.limit_update_rate(Some(std::time::Duration::from_micros(16_667)));

    println!("Sculpt Studio viewer");
    println!("Left drag: sculpt   Right drag: orbit   Middle drag: pan   Wheel: zoom");
    println!("1-6 or B: brush   [ ] size   - = strength   C: paint colour");
    println!("S: symmetry   W: wireframe   D: subdivide   U: undo   E: export   R: reset   Esc: quit");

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
            app.strength = (app.strength - 1.2 * dt).max(0.05);
        }
        if window.is_key_down(Key::Equal) {
            app.strength = (app.strength + 1.2 * dt).min(2.0);
        }
        if window.is_key_pressed(Key::S, KeyRepeat::No) {
            app.symmetry = !app.symmetry;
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
            app.snapshot();
            app.mesh = head::base_head(40, 48);
        }
        if window.is_key_pressed(Key::E, KeyRepeat::No) {
            let path = PathBuf::from("exports/model.obj");
            match obj::export(&app.mesh, &path) {
                Ok(()) => println!("exported {}", path.display()),
                Err(err) => eprintln!("export failed: {err}"),
            }
        }

        if let Some((mx, my)) = window.get_mouse_pos(MouseMode::Discard) {
            let orbit = window.get_mouse_down(MouseButton::Right);
            let pan = window.get_mouse_down(MouseButton::Middle);
            let sculpt = window.get_mouse_down(MouseButton::Left);
            let (dx, dy) = last_mouse.map(|(px, py)| (mx - px, my - py)).unwrap_or((0.0, 0.0));

            if orbit {
                app.camera.yaw -= dx * 0.008;
                app.camera.pitch = (app.camera.pitch + dy * 0.008).clamp(-1.4, 1.4);
            } else if pan {
                let eye = app.camera.eye();
                let forward = (app.camera.target - eye).normalize_or_zero();
                let right = forward.cross(Vec3::Y).normalize_or_zero();
                let up = right.cross(forward);
                let scale = app.camera.distance * 0.0015;
                app.camera.target += right * -dx * scale + up * dy * scale;
            }

            if let Some((_, scroll)) = window.get_scroll_wheel() {
                app.camera.distance = (app.camera.distance * (1.0 - scroll * 0.06)).clamp(0.9, 8.0);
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
                        brush::apply(
                            &mut app.mesh,
                            &Stroke {
                                brush: app.brush,
                                point: Vec3::new(-point.x, point.y, point.z),
                                normal: Vec3::new(-normal.x, normal.y, normal.z),
                                radius: app.radius,
                                amount: app.strength * 0.45,
                                color,
                            },
                        );
                    }
                }
            }

            app.cursor = hit.map(|(_, point, _)| {
                let eye = app.camera.eye();
                let half = (0.75f32 * 0.5).tan() * eye.distance(point);
                let px = app.radius / half.max(1e-4) * height as f32 * 0.5;
                (mx, my, px.max(3.0))
            });
        }

        last_mouse = window.get_mouse_pos(MouseMode::Discard);
        app.renderer.render(&app.mesh, &app.camera, app.wireframe, app.cursor);

        let title = format!(
            "Sculpt Studio | {} | size {:.2} | strength {:.2} | symmetry {} | tris {} | {:.0} fps",
            app.brush.name(),
            app.radius,
            app.strength,
            if app.symmetry { "on" } else { "off" },
            app.mesh.indices.len(),
            fps
        );
        let _ = window.set_title(&title);

        if window
            .update_with_buffer(&app.renderer.buffer, width, height)
            .is_err()
        {
            break;
        }
    }
}
