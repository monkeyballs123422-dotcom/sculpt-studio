mod anim;
mod brush;
mod fbx;
mod form;
mod head;
mod humanize;
mod mesh;
mod noise;
mod obj;
mod particles;
mod preview;
mod primitive;
mod project;
mod quality;
mod render;
mod review;
mod texture;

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
        Some("form") => cmd_form(&args[1..]),
        Some("humanize") => cmd_humanize(&args[1..]),
        Some("unwrap") => cmd_unwrap(&args[1..]),
        Some("paint") => cmd_paint(&args[1..]),
        Some("anim") => cmd_anim(&args[1..]),
        Some("particles") | Some("fx") => cmd_particles(&args[1..]),
        Some("frames") => cmd_frames(&args[1..]),
        Some("export") => cmd_export(&args[1..]),
        Some("review") => cmd_review(&args[1..]),
        Some("submit") => cmd_submit(&args[1..]),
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
         \x20 sculpt-studio form <figure|creature|mug|vase|totem|rock> [-o model.obj] [--res 96]\n\
         \x20 sculpt-studio humanize <in> [-o out] [--strength 1.0] [--seed 7] [--clay] [--no-round]\n\
         \x20 sculpt-studio unwrap <in> [-o out.sculpt] [--method box|cylinder]\n\
         \x20 sculpt-studio paint <in> -o out.sculpt [--fill #hex] [--gradient x,#a,#b]\n\
         \x20 \x20 \x20 [--brush x,y,z,radius,#hex] [--speckle #hex,amount,scale] [--size 1024]\n\
         \x20 sculpt-studio anim <in> -o out.sculpt [--add op,amount,start,end] [--clear]\n\
         \x20 sculpt-studio particles <in> [--look fireflies] [-o out.sculpt] [--png fx.png]\n\
         \x20 \x20 \x20 [--shape shell] [--count 260] [--life 3.2] [--speed 0.1] [--size 0.03]\n\
         \x20 \x20 \x20 [--color '#ffe28c'] [--color2 '#78ffaa'] [--gravity 0.02] [--turb 0.55]\n\
         \x20 \x20 \x20 [--swirl 0.25] [--radius 1.0] [--lift 0] [--streak 0.06] [--glow 1.0]\n\
         \x20 \x20 \x20 [--seed 3] [--frames 4] [--tile 360] [--off]   looks: fireflies\n\
         \x20 \x20 \x20 embers sparks smoke\n\
         \x20 \x20 \x20 dust orbit storm bloom rain snow magic spirit vortex plasma\n\
         \x20 sculpt-studio frames <in> -o dir [--count 24] [--fps 24] [--particles]\n\
         \x20 sculpt-studio export <in.sculpt> -o model.obj | model.fbx\n\
         \x20 sculpt-studio review <in> [-o preview.png] [--size 420]\n\
         \x20 sculpt-studio submit <in>\n\
         \x20 sculpt-studio check <in> [--json]\n\
         \x20 sculpt-studio preview <in> [-o preview.png] [--size 420] [--views 4]\n\
         \x20 sculpt-studio view\n\
         \n\
         WORKFLOW\n\
         \x20 form -> humanize -> unwrap -> paint -> review -> fix -> review -> submit\n\
         \x20 a plain primitive is a start only. `form` makes a whole shape.\n\
         \x20 submit fails until the model is seen twice and the score is 85 or more.\n\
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
    let takes_value = [
        "-o", "--out", "--detail", "--strength", "--seed", "--size", "--views", "--add",
        "--texture", "--fill", "--gradient", "--brush", "--speckle", "--count", "--fps",
        "--look", "--png", "--shape", "--life", "--speed", "--color", "--color2",
        "--gravity", "--turb", "--swirl", "--radius", "--frames", "--res", "--fair",
        "--asymmetry", "--method", "--unwrap",
    ];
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

fn cmd_form(args: &[String]) -> i32 {
    let Some(kind) = positional(args) else {
        eprintln!("which form? {}", form::names());
        return 2;
    };
    let seed = opt(args, "--seed")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(7);
    let out = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| format!("{kind}.obj")),
    );
    let res = opt(args, "--res")
        .or_else(|| opt(args, "--detail"))
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(96);

    let Some(shape) = form::shape(kind, seed) else {
        eprintln!("unknown form {kind}.\nuse one of: {}", form::names());
        return 2;
    };
    let mesh = form::build(&shape, res, seed);
    let mut proj = project::Project::new(mesh);
    proj.dir = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();

    if let Err(err) = write_project(&proj, &out) {
        eprintln!("{err}");
        return 1;
    }
    println!(
        "wrote {} ({} triangles) from the {kind} form at res {res}, seed {seed}",
        out.display(),
        proj.mesh.indices.len()
    );
    let report = quality::analyze(&proj.mesh);
    println!(
        "score {} | outline variety {:.3} | surface bend {:.1}",
        report.score, report.silhouette, report.detail
    );
    println!("next: sculpt-studio humanize {} -o work.sculpt --strength 1.0", out.display());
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
    if let Some(value) = opt(args, "--fair").and_then(|v| v.parse().ok()) {
        settings.fair = value;
    }
    if let Some(value) = opt(args, "--asymmetry").and_then(|v| v.parse().ok()) {
        settings.asymmetry = value;
    }
    if flag(args, "--clay") {
        settings.clay = true;
    }
    if flag(args, "--no-round") {
        settings.round = 0.0;
        settings.settle = 0.0;
    }

    let mut proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let before = quality::analyze(&proj.mesh);
    humanize::apply(&mut proj.mesh, settings);
    let after = quality::analyze(&proj.mesh);

    if let Err(err) = write_project(&proj, &out) {
        eprintln!("{err}");
        return 1;
    }

    println!("wrote {}", out.display());
    println!("score {} -> {} | symmetry {:.3}% -> {:.3}% | bend {:.1} -> {:.1} deg",
        before.score, after.score,
        before.symmetry * 100.0, after.symmetry * 100.0,
        before.detail, after.detail);
    if !after.issues.is_empty() {
        println!("still open:");
        for issue in &after.issues {
            println!("- {issue}");
        }
    }
    0
}

fn cmd_unwrap(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let input = PathBuf::from(input);
    let out = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| default_output(&input, "uv").replace(".obj", ".sculpt")),
    );
    let name = opt(args, "--method").unwrap_or_else(|| "box".into());
    let Some(method) = texture::Unwrap::parse(&name) else {
        eprintln!("unknown unwrap method {name}. use box or cylinder");
        return 2;
    };

    let mut proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let before = quality::uv_stretch(&proj.mesh);
    let verts = proj.mesh.positions.len();
    texture::unwrap_method(&mut proj.mesh, method);
    let after = quality::uv_stretch(&proj.mesh);

    if let Err(err) = write_project(&proj, &out) {
        eprintln!("{err}");
        return 1;
    }
    let show = |v: Option<f32>| match v {
        Some(s) => format!("{s:.3}"),
        None => "none".to_string(),
    };
    println!(
        "wrote {} ({} method)",
        out.display(),
        method.name()
    );
    println!(
        "vertices {verts} -> {} | texture stretch {} -> {}",
        proj.mesh.positions.len(),
        show(before),
        show(after)
    );
    println!("next: sculpt-studio paint {} -o work.sculpt --fill '#cccccc'", out.display());
    0
}

fn cmd_check(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give a .obj file");
        return 2;
    };
    let proj = match load_project(Path::new(input)) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let report = quality::analyze(&proj.mesh);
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
    let proj = match load_project(Path::new(input)) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let out = PathBuf::from(opt(args, "-o").or_else(|| opt(args, "--out")).unwrap_or("preview.png".into()));
    let size = opt(args, "--size").and_then(|v| v.parse().ok()).unwrap_or(420);
    let views = opt(args, "--views").and_then(|v| v.parse().ok()).unwrap_or(4);

    let tex = proj.texture();
    let (width, height, rgb) = preview::sheet(&proj.mesh, size, views, tex.as_ref());
    if let Err(err) = preview::write_png(&out, width, height, &rgb) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }
    println!("wrote {} ({}x{}, {} views)", out.display(), width, height, views);
    0
}

fn is_sculpt(path: &Path) -> bool {
    path.extension()
        .map(|e| e.eq_ignore_ascii_case("sculpt"))
        .unwrap_or(false)
}

fn load_project(path: &Path) -> Result<project::Project, String> {
    if is_sculpt(path) {
        project::Project::load(path).map_err(|e| format!("could not read {}: {e}", path.display()))
    } else {
        let mesh = obj::load(path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
        let mut proj = project::Project::new(mesh);
        proj.dir = path
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf();
        Ok(proj)
    }
}

fn write_project(proj: &project::Project, path: &Path) -> Result<(), String> {
    if is_sculpt(path) {
        proj.save(path)
            .map_err(|e| format!("could not write {}: {e}", path.display()))
    } else {
        obj::export(&proj.mesh, path)
            .map_err(|e| format!("could not write {}: {e}", path.display()))
    }
}

fn all_vals(args: &[String], name: &str) -> Vec<String> {
    args.iter()
        .enumerate()
        .filter(|(_, a)| a.as_str() == name)
        .filter_map(|(i, _)| args.get(i + 1).cloned())
        .collect()
}

fn cmd_paint(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let input = PathBuf::from(input);
    let out = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| default_output(&input, "painted")),
    );
    let mut proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };

    let fill = opt(args, "--fill").and_then(|v| texture::parse_color(&v));
    let size = opt(args, "--size")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(proj.tex_size)
        .clamp(64, 4096);

    let mut tex = if let Some(path) = opt(args, "--texture") {
        match texture::Texture::load(Path::new(&path)) {
            Ok(tex) => tex,
            Err(err) => {
                eprintln!("could not read texture {path}: {err}");
                return 1;
            }
        }
    } else {
        proj.texture()
            .unwrap_or_else(|| texture::Texture::new(size, size, fill.unwrap_or([198, 176, 160])))
    };

    let mut ops = Vec::new();
    if let Some(color) = fill {
        ops.push(texture::PaintOp::Fill(color));
    }
    for value in all_vals(args, "--gradient") {
        let parts: Vec<&str> = value.split(',').collect();
        if parts.len() != 3 {
            eprintln!("gradient needs axis,#a,#b (axis is x, y or z)");
            return 2;
        }
        let axis = match parts[0].trim() {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            other => match other.parse::<usize>() {
                Ok(v) if v < 3 => v,
                _ => {
                    eprintln!("gradient axis must be x, y or z");
                    return 2;
                }
            },
        };
        let (Some(a), Some(b)) = (
            texture::parse_color(parts[1]),
            texture::parse_color(parts[2]),
        ) else {
            eprintln!("gradient colours must be hex, like #c8b0a0");
            return 2;
        };
        ops.push(texture::PaintOp::Gradient { axis, a, b });
    }
    for value in all_vals(args, "--brush") {
        let parts: Vec<&str> = value.split(',').collect();
        if parts.len() != 5 {
            eprintln!("brush needs x,y,z,radius,#hex");
            return 2;
        }
        let numbers: Vec<f32> = parts[..4].iter().filter_map(|v| v.trim().parse().ok()).collect();
        let Some(color) = texture::parse_color(parts[4]) else {
            eprintln!("brush colour must be hex");
            return 2;
        };
        if numbers.len() != 4 {
            eprintln!("brush needs 4 numbers: x,y,z,radius");
            return 2;
        }
        ops.push(texture::PaintOp::Brush {
            point: Vec3::new(numbers[0], numbers[1], numbers[2]),
            radius: numbers[3].max(1e-4),
            color,
            strength: 1.0,
        });
    }
    for value in all_vals(args, "--speckle") {
        let parts: Vec<&str> = value.split(',').collect();
        if parts.len() < 2 {
            eprintln!("speckle needs #hex,amount[,scale]");
            return 2;
        }
        let Some(color) = texture::parse_color(parts[0]) else {
            eprintln!("speckle colour must be hex");
            return 2;
        };
        let amount = parts[1].trim().parse::<f32>().unwrap_or(0.4).clamp(0.0, 1.0);
        let scale = parts
            .get(2)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .unwrap_or(6.0);
        ops.push(texture::PaintOp::Speckle {
            color,
            amount,
            scale,
            seed: 3,
        });
    }

    if ops.is_empty() {
        eprintln!("no paint op given. use --fill, --gradient, --brush or --speckle");
        return 2;
    }

    let method = opt(args, "--unwrap").unwrap_or_else(|| "cylinder".into());
    let Some(method) = texture::Unwrap::parse(&method) else {
        eprintln!("unknown unwrap method {method}. use box or cylinder");
        return 2;
    };
    let bare = proj.mesh.uvs.iter().all(|uv| uv.x == 0.0 && uv.y == 0.0);
    if bare || flag(args, "--unwrap") {
        if !bare {
            eprintln!("note: the mesh already had a UV map. it was replaced.");
        }
        texture::unwrap_method(&mut proj.mesh, method);
        println!("unwrapped: {}", method.name());
    }

    texture::paint(&proj.mesh, &mut tex, &ops);
    proj.tex_size = tex.width;
    let dir = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    proj.dir = dir.clone();
    let tex_path = dir.join(&proj.tex_name);
    if let Err(err) = tex.save(&tex_path) {
        eprintln!("could not write texture {}: {err}", tex_path.display());
        return 1;
    }

    if is_sculpt(&out) {
        if let Err(err) = proj.save(&out) {
            eprintln!("could not write {}: {err}", out.display());
            return 1;
        }
    } else if let Err(err) = obj::export_textured(&proj.mesh, &out, &proj.tex_name) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }

    let names: Vec<&str> = ops.iter().map(|op| op.name()).collect();
    println!(
        "painted {}: {} ({}x{}), texture at {}",
        out.display(),
        names.join(", "),
        tex.width,
        tex.height,
        tex_path.display()
    );
    0
}

fn cmd_anim(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let input = PathBuf::from(input);
    let out = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| default_output(&input, "animated")),
    );
    let mut proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };

    if flag(args, "--clear") {
        proj.keys.clear();
    }
    for value in all_vals(args, "--add") {
        let parts: Vec<&str> = value.split(',').collect();
        if parts.len() != 4 {
            eprintln!("add needs op,amount,start,end like bend,0.4,0,2");
            return 2;
        }
        let Some(op) = anim::Op::parse(parts[0].trim()) else {
            eprintln!("unknown op {}. use bend, twist, wave or squash", parts[0]);
            return 2;
        };
        let amount = parts[1].trim().parse::<f32>().unwrap_or(0.0);
        let start = parts[2].trim().parse::<f32>().unwrap_or(0.0);
        let end = parts[3].trim().parse::<f32>().unwrap_or(start + 1.0);
        proj.keys.push(anim::Key {
            start,
            end,
            op,
            amount,
        });
    }
    if let Some(v) = opt(args, "--fps").and_then(|v| v.parse().ok()) {
        proj.fps = v;
    }
    if let Some(v) = opt(args, "--count").and_then(|v| v.parse().ok()) {
        proj.frames = v;
    }

    let out = if is_sculpt(&out) {
        out
    } else {
        out.with_extension("sculpt")
    };
    if let Err(err) = proj.save(&out) {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }

    if proj.keys.is_empty() {
        println!("wrote {} with no keys. add one with --add bend,0.4,0,2", out.display());
    } else {
        println!("wrote {} with {} key(s), {} fps, {} frames", out.display(), proj.keys.len(), proj.fps, proj.frames);
        for key in &proj.keys {
            println!("  {:.2}s-{:.2}s {} {}", key.start, key.end, key.op.name(), key.amount);
        }
    }
    0
}

fn cmd_particles(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let input = PathBuf::from(input);
    let mut proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };

    if flag(args, "--off") {
        proj.fx = None;
    } else {
        let mut fx = proj.fx.clone().unwrap_or_default();
        if let Some(look) = opt(args, "--look") {
            match particles::preset(&look) {
                Some(found) => fx = found,
                None => {
                    eprintln!("unknown look {look}.\nuse one of: {}\nor --off to remove the effect", particles::looks());
                    return 2;
                }
            }
        }
        if let Some(value) = opt(args, "--shape") {
            match particles::Shape::parse(&value) {
                Some(shape) => fx.shape = shape,
                None => {
                    eprintln!("shape must be shell, ball, ring, line or disc");
                    return 2;
                }
            }
        }
        if let Some(v) = opt(args, "--count").and_then(|v| v.parse::<usize>().ok()) {
            fx.count = v.min(4000);
        }
        if let Some(v) = opt(args, "--life").and_then(|v| v.parse::<f32>().ok()) {
            fx.life = v.max(0.05);
        }
        if let Some(v) = opt(args, "--speed").and_then(|v| v.parse::<f32>().ok()) {
            fx.speed = v;
        }
        if let Some(v) = opt(args, "--size").and_then(|v| v.parse::<f32>().ok()) {
            fx.size = v.max(0.0005);
        }
        if let Some(v) = opt(args, "--gravity").and_then(|v| v.parse::<f32>().ok()) {
            fx.gravity = v;
        }
        if let Some(v) = opt(args, "--turb").and_then(|v| v.parse::<f32>().ok()) {
            fx.turbulence = v.max(0.0);
        }
        if let Some(v) = opt(args, "--swirl").and_then(|v| v.parse::<f32>().ok()) {
            fx.swirl = v;
        }
        if let Some(v) = opt(args, "--radius").and_then(|v| v.parse::<f32>().ok()) {
            fx.radius = v.max(0.01);
        }
        if let Some(v) = opt(args, "--lift").and_then(|v| v.parse::<f32>().ok()) {
            fx.lift = v;
        }
        if let Some(v) = opt(args, "--streak").and_then(|v| v.parse::<f32>().ok()) {
            fx.streak = v.clamp(0.0, 1.2);
        }
        if let Some(v) = opt(args, "--glow").and_then(|v| v.parse::<f32>().ok()) {
            fx.glow = v.clamp(0.0, 3.0);
        }
        if let Some(v) = opt(args, "--seed").and_then(|v| v.parse::<u32>().ok()) {
            fx.seed = v;
        }
        for key in ["--color", "--color2"] {
            if let Some(value) = opt(args, key) {
                let Some(color) = texture::parse_color(&value) else {
                    eprintln!("{key} must be hex, like #ffe28c");
                    return 2;
                };
                if key == "--color" {
                    fx.color_a = color;
                } else {
                    fx.color_b = color;
                }
            }
        }
        proj.fx = Some(fx);
    }

    let mut picture = None;
    if let Some(fx) = &proj.fx {
        let preview_flag = opt(args, "--png").or_else(|| {
            opt(args, "-o").filter(|p| p.to_ascii_lowercase().ends_with(".png"))
        });
        if preview_flag.is_some() || !flag(args, "--no-png") {
            let path = PathBuf::from(
                preview_flag.unwrap_or_else(|| default_output(&input, "fx").replace(".obj", ".png")),
            );
            let tile = opt(args, "--tile").and_then(|v| v.parse().ok()).unwrap_or(360);
            let frames = opt(args, "--frames").and_then(|v| v.parse().ok()).unwrap_or(4);
            let tex = proj.texture();
            let (width, height, rgb) =
                preview::fx_sheet(&proj.mesh, fx, tile, frames, proj.fps, tex.as_ref());
            if let Err(err) = preview::write_png(&path, width, height, &rgb) {
                eprintln!("could not write {}: {err}", path.display());
                return 1;
            }
            picture = Some(path);
        }
    }

    if let Some(out) = opt(args, "-o").or_else(|| opt(args, "--out")) {
        if !out.to_ascii_lowercase().ends_with(".png") {
            let out = PathBuf::from(out);
            let out = if out.extension().is_some() {
                out
            } else {
                out.with_extension("sculpt")
            };
            if let Err(err) = proj.save(&out) {
                eprintln!("could not write {}: {err}", out.display());
                return 1;
            }
            println!("wrote {}", out.display());
        }
    }

    match &proj.fx {
        Some(fx) => {
            println!(
                "particles: {} look, {} of them, shape {}, life {:.1}s, size {:.3}, streak {:.2}s, glow {:.2}",
                fx.look, fx.count, fx.shape.name(), fx.life, fx.size, fx.streak, fx.glow
            );
            if let Some(path) = &picture {
                println!("picture: {}", path.display());
                println!("Open it and look at the motion. Then change --count, --speed or --swirl and look again.");
            }
            println!("next: frames <in> -o reel --particles   (bakes the particles into the animation)");
        }
        None => println!("particles removed"),
    }
    0
}

fn cmd_frames(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let proj = match load_project(Path::new(input)) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    if proj.keys.is_empty() {
        eprintln!("no animation keys. add them first: anim <in> -o out.sculpt --add bend,0.4,0,2");
        return 2;
    }
    let with_fx = flag(args, "--particles");
    if with_fx && proj.fx.is_none() {
        eprintln!("this model has no particles yet. add them first:\n  sculpt-studio particles {} -o {} --look embers", input, input);
        return 2;
    }
    let dir = PathBuf::from(opt(args, "-o").or_else(|| opt(args, "--out")).unwrap_or("frames".into()));
    if let Err(err) = std::fs::create_dir_all(&dir) {
        eprintln!("could not make {}: {err}", dir.display());
        return 1;
    }
    let fps = opt(args, "--fps")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(proj.fps)
        .max(1.0);
    let count = opt(args, "--count")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(proj.frames)
        .max(1);

    for i in 0..count {
        let time = i as f32 / fps;
        let mut mesh = proj.mesh.clone();
        anim::deform(&mut mesh, &proj.keys, time);
        if with_fx {
            if let Some(fx) = &proj.fx {
                mesh.append(&fx.bake(time));
            }
        }
        let path = dir.join(format!("frame-{i:03}.obj"));
        if let Err(err) = obj::export(&mesh, &path) {
            eprintln!("could not write {}: {err}", path.display());
            return 1;
        }
    }

    let keys: Vec<String> = proj
        .keys
        .iter()
        .map(|k| {
            format!(
                "{{\"start\":{:.3},\"end\":{:.3},\"op\":\"{}\",\"amount\":{:.4}}}",
                k.start,
                k.end,
                k.op.name(),
                k.amount
            )
        })
        .collect();
    let json = format!(
        "{{\"fps\":{:.1},\"frames\":{},\"keys\":[{}]}}\n",
        fps,
        count,
        keys.join(",")
    );
    let _ = std::fs::write(dir.join("animation.json"), json);
    if let Some(fx) = &proj.fx {
        if with_fx {
            let text = format!(
                "{{\"look\":\"{}\",\"shape\":\"{}\",\"count\":{},\"life\":{:.3},\"speed\":{:.3},\"size\":{:.4},\"gravity\":{:.3},\"turbulence\":{:.3},\"swirl\":{:.3},\"radius\":{:.3},\"lift\":{:.3},\"streak\":{:.3},\"glow\":{:.3},\"seed\":{}}}\n",
                fx.look, fx.shape.name(), fx.count, fx.life, fx.speed, fx.size,
                fx.gravity, fx.turbulence, fx.swirl, fx.radius, fx.lift, fx.streak, fx.glow,
                fx.seed
            );
            let _ = std::fs::write(dir.join("particles.json"), text);
        }
    }

    println!("wrote {} frames to {} ({:.0} fps)", count, dir.display(), fps);
    println!("metadata: {}", dir.join("animation.json").display());
    if with_fx {
        println!("particles baked into every frame ({})", dir.join("particles.json").display());
    }
    0
}

fn cmd_export(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let proj = match load_project(Path::new(input)) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let out = PathBuf::from(opt(args, "-o").or_else(|| opt(args, "--out")).unwrap_or("model.obj".into()));
    let dir = out
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();

    let tex = proj.texture();
    let is_fbx = out
        .extension()
        .map(|e| e.eq_ignore_ascii_case("fbx"))
        .unwrap_or(false);
    if is_fbx {
        if let Err(err) = std::fs::create_dir_all(&dir) {
            eprintln!("could not make {}: {err}", dir.display());
            return 1;
        }
        if let Err(err) = fbx::export(&proj.mesh, &out) {
            eprintln!("could not write {}: {err}", out.display());
            return 1;
        }
        println!(
            "wrote {} ({} triangles, vertex colours)",
            out.display(),
            proj.mesh.indices.len()
        );
        if let Some(texture) = &tex {
            let tex_path = dir.join(&proj.tex_name);
            if let Err(err) = texture.save(&tex_path) {
                eprintln!("could not write texture: {err}");
                return 1;
            }
            println!(
                "texture: {} (FBX does not pack it; add it as a base colour map)",
                tex_path.display()
            );
        }
        if !proj.keys.is_empty() {
            println!("note: the animation is not in the FBX. run `frames` for the animation.");
        }
        return 0;
    }

    let result = if tex.is_some() {
        if let Err(err) = std::fs::create_dir_all(&dir) {
            eprintln!("could not make {}: {err}", dir.display());
            return 1;
        }
        if let Some(texture) = &tex {
            if let Err(err) = texture.save(&dir.join(&proj.tex_name)) {
                eprintln!("could not write texture: {err}");
                return 1;
            }
        }
        obj::export_textured(&proj.mesh, &out, &proj.tex_name)
    } else {
        obj::export(&proj.mesh, &out)
    };

    if let Err(err) = result {
        eprintln!("could not write {}: {err}", out.display());
        return 1;
    }
    println!("wrote {} ({} triangles)", out.display(), proj.mesh.indices.len());
    if tex.is_some() {
        println!("texture: {} + {}", out.with_extension("mtl").display(), dir.join(&proj.tex_name).display());
    }
    if !proj.keys.is_empty() {
        println!("note: the animation is not in the OBJ. run `frames` for the animation.");
    }
    0
}

fn cmd_review(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let input = PathBuf::from(input);
    let proj = match load_project(&input) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let size = opt(args, "--size").and_then(|v| v.parse().ok()).unwrap_or(420);
    let preview_path = PathBuf::from(
        opt(args, "-o")
            .or_else(|| opt(args, "--out"))
            .unwrap_or_else(|| default_output(&input, "preview").replace(".obj", ".png")),
    );

    let tex = proj.texture();
    let (width, height, rgb) = preview::sheet(&proj.mesh, size, 4, tex.as_ref());
    if let Err(err) = preview::write_png(&preview_path, width, height, &rgb) {
        eprintln!("could not write {}: {err}", preview_path.display());
        return 1;
    }

    let report = quality::analyze(&proj.mesh);
    let path = review::review_path(&input);
    let mut file = review::ReviewFile::load(&path);
    let count = file.entries.len() + 1;
    file.entries.push(review::Entry {
        hash: review::model_hash(&proj.mesh),
        score: report.score,
        time: review::now(),
        preview: preview_path.to_string_lossy().replace('\\', "/"),
    });
    if let Err(err) = file.save(&path) {
        eprintln!("could not write {}: {err}", path.display());
        return 1;
    }

    print!("{}", report.text());
    println!("preview: {}", preview_path.display());
    println!("review {count} saved to {}", path.display());
    println!("Now open the picture and say what is wrong with the shape. Then fix it and review again.");
    0
}

fn cmd_submit(args: &[String]) -> i32 {
    let Some(input) = positional(args) else {
        eprintln!("give an input file");
        return 2;
    };
    let path = PathBuf::from(input);
    let proj = match load_project(&path) {
        Ok(proj) => proj,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let report = quality::analyze(&proj.mesh);
    let uv = proj.mesh.uvs.iter().any(|uv| uv.x != 0.0 || uv.y != 0.0);
    let texture = proj.texture_path().exists();
    let verdict = review::judge(&path, &proj.mesh, report.score, uv, texture);
    for line in &verdict.lines {
        println!("- {line}");
    }
    if verdict.ok {
        0
    } else {
        1
    }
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
        app.renderer
            .render(&app.mesh, &app.camera, app.wireframe, app.cursor, None);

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
