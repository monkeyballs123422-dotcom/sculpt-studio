# Sculpt Studio

A 3D sculpting studio in Rust. It makes human-looking base models that you can
push, pull, smooth and paint.

This is the first working version: one window, one mesh, six brushes. It is a
foundation for the bigger tool set listed at the bottom.

## Run

```bash
cargo run --release
```

The first build takes a few minutes. After that the app opens a window with a
procedural head.

## Controls

| Action | Control |
| --- | --- |
| Sculpt | Left drag |
| Orbit the camera | Right drag |
| Pan the camera | Middle drag |
| Zoom | Mouse wheel |
| Pick brush | `1`-`6` or `B` |
| Brush size | `[` and `]` |
| Brush strength | `-` and `=` |
| Toggle symmetry | `S` |
| Toggle wireframe | `W` |
| Next paint colour | `C` |
| Subdivide the mesh (4x detail) | `D` |
| Undo | `U` |
| Export `exports/model.obj` | `E` |
| New head | `R` |
| Quit | `Esc` |

## What is inside

- `src/mesh.rs` — indexed triangle mesh, vertex normals, neighbour lists,
  midpoint subdivision, ray casting against the surface.
- `src/head.rs` — the base head. A sphere is shaped by soft symmetric blobs for
  the skull, jaw, brow, nose, lips, chin and ears.
- `src/brush.rs` — draw, carve, smooth, pinch, flatten and paint.
- `src/render.rs` — software rasterizer with a z-buffer, three-point lighting,
  wireframe overlay and a brush cursor.
- `src/obj.rs` — Wavefront OBJ export with vertex colours.

## Status

- Symmetric sculpting works on the base head.
- Painting writes colour per vertex, so it needs no texture coordinates yet.
- There is no undo history across many steps (40 snapshots), no file save yet.

## Next steps

1. Texture painting with UV unwrap and PNG export.
2. Save and load `.sculpt` project files.
3. Loop subdivision and multiresolution detail layers.
4. Skinning and animation: armature, keyframes, glTF export.
5. Reference images on the back planes (front, side) for face proportions.
