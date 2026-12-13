use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;

use glam::Vec3;

use crate::mesh::Mesh;
use crate::render::{Camera, Renderer};

/// How many samples each pixel gets on a side. 2 means four samples, so edges
/// and particle cores come out smooth instead of jagged.
const SAMPLES: usize = 2;

/// A finished tile: bloom, film curve and a box-filter downsample from the
/// large render. This is what makes a still look photographed.
fn finish(renderer: &mut Renderer, tile: usize) -> Vec<u8> {
    renderer.bloom(0.86, 0.65);
    renderer.tone();
    let big = tile * SAMPLES;
    let mut rgb = Vec::with_capacity(tile * tile * 3);
    for y in 0..tile {
        for x in 0..tile {
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for oy in 0..SAMPLES {
                for ox in 0..SAMPLES {
                    let pixel = renderer.buffer[(y * SAMPLES + oy) * big + x * SAMPLES + ox];
                    r += (pixel >> 16) & 0xFF;
                    g += (pixel >> 8) & 0xFF;
                    b += pixel & 0xFF;
                }
            }
            let n = (SAMPLES * SAMPLES) as u32;
            rgb.push((r / n) as u8);
            rgb.push((g / n) as u8);
            rgb.push((b / n) as u8);
        }
    }
    rgb
}

/// Render four orbits into one picture. The AI uses this to see what it made.
pub fn sheet(
    mesh: &Mesh,
    tile: usize,
    views: usize,
    texture: Option<&crate::texture::Texture>,
) -> (usize, usize, Vec<u8>) {
    let (min, max) = mesh.bounds();
    let center = (min + max) * 0.5;
    let diag = (max - min).length().max(1e-4);
    let views = views.clamp(1, 6);
    let width = tile * views;
    let mut rgb = vec![0u8; width * tile * 3];
    let yaws: [f32; 6] = [0.0, 35.0, 90.0, 180.0, 225.0, 270.0];

    for v in 0..views {
        let camera = Camera {
            yaw: yaws[v.min(yaws.len() - 1)].to_radians(),
            pitch: 0.10,
            distance: diag * 1.40,
            target: center,
        };
        let mut renderer = Renderer::new(tile * SAMPLES, tile * SAMPLES);
        renderer.render(mesh, &camera, false, None, texture);
        let tile_rgb = finish(&mut renderer, tile);
        for y in 0..tile {
            let src = y * tile * 3;
            let dst = (y * width + v * tile) * 3;
            rgb[dst..dst + tile * 3].copy_from_slice(&tile_rgb[src..src + tile * 3]);
        }
    }

    (width, tile, rgb)
}

/// One view, several moments, with the particles drawn over the model. This
/// is how the AI sees the effect move before it hands the model in.
pub fn fx_sheet(
    mesh: &Mesh,
    fx: &crate::particles::Particles,
    tile: usize,
    frames: usize,
    fps: f32,
    texture: Option<&crate::texture::Texture>,
) -> (usize, usize, Vec<u8>) {
    let (min, max) = mesh.bounds();
    let center = (min + max) * 0.5;
    let diag = (max - min).length().max(1e-4);
    let frames = frames.clamp(1, 8);
    let camera = Camera {
        yaw: 35f32.to_radians(),
        pitch: 0.10,
        distance: diag * 1.46,
        target: center,
    };

    let width = tile * frames;
    let mut rgb = vec![0u8; width * tile * 3];
    let mut renderer = Renderer::new(tile * SAMPLES, tile * SAMPLES);

    for f in 0..frames {
        let time = f as f32 / fps.max(1.0);
        renderer.render(mesh, &camera, false, None, texture);
        renderer.draw_dots(&camera, &fx.sample(time));
        let tile_rgb = finish(&mut renderer, tile);
        for y in 0..tile {
            let src = y * tile * 3;
            let dst = (y * width + f * tile) * 3;
            rgb[dst..dst + tile * 3].copy_from_slice(&tile_rgb[src..src + tile * 3]);
        }
    }

    (width, tile, rgb)
}

pub fn write_png(path: &Path, width: usize, height: usize, rgb: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = BufWriter::new(File::create(path)?);
    let mut encoder = png::Encoder::new(file, width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    writer
        .write_image_data(rgb)
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
    Ok(())
}

/// Fit a model into a fixed frame and return one view.
#[allow(dead_code)]
pub fn single_view(mesh: &Mesh, tile: usize, yaw_deg: f32) -> Vec<u8> {
    let (min, max) = mesh.bounds();
    let center: Vec3 = (min + max) * 0.5;
    let diag = (max - min).length().max(1e-4);
    let camera = Camera {
        yaw: yaw_deg.to_radians(),
        pitch: 0.12,
        distance: diag * 1.45,
        target: center,
    };
    let mut renderer = Renderer::new(tile, tile);
    renderer.render(mesh, &camera, false, None, None);
    let mut rgb = Vec::with_capacity(tile * tile * 3);
    for pixel in &renderer.buffer {
        rgb.push((pixel >> 16) as u8);
        rgb.push((pixel >> 8) as u8);
        rgb.push(*pixel as u8);
    }
    rgb
}
