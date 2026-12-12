# Sculpt Studio

A Rust toolkit for AI agents that build 3D models. It removes the things that
make AI models look machine made: exact mirror symmetry, leftover primitives,
flat facets, one layer of noise, and detail of equal strength everywhere.

It works on the command line, so a model can call it, read the report, and
iterate without a human.

## Build

```bash
cargo build --release
```

## Use

```bash
# 1. start from a clean base
sculpt-studio primitive sphere -o base.obj --detail 48

# 2. give it hand-made form, and keep one work file from here on
sculpt-studio humanize base.obj -o work.sculpt --strength 1.0 --seed 7

# 3. paint a texture
sculpt-studio paint work.sculpt -o work.sculpt --fill '#c9a48d' \
  --gradient y,#b98a72,#e2c3ad --speckle '#8d6b57,0.35,7'

# 4. add an animation
sculpt-studio anim work.sculpt -o work.sculpt --add bend,0.45,0,1.5
sculpt-studio frames work.sculpt -o reel --count 24 --fps 24

# 5. look at it, twice, then hand it in
sculpt-studio review work.sculpt -o r1.png --size 420
sculpt-studio review work.sculpt -o r2.png --size 420
sculpt-studio submit work.sculpt
sculpt-studio export work.sculpt -o out/model.obj
```

`check --json` prints the same report as one JSON object.

## Commands

| Command | What it does |
| --- | --- |
| `primitive sphere\|box\|capsule` | make a starting mesh |
| `humanize <in>` | six form passes: flow, section, asymmetry, settle, relief, grain |
| `paint <in>` | unwrap, paint fill/gradient/brush/speckle into a texture PNG |
| `anim <in>` | add keyframes: bend, twist, wave, squash |
| `frames <in>` | write one OBJ per animation frame plus `animation.json` |
| `export <in.sculpt>` | write OBJ + MTL + texture PNG |
| `review <in>` | render a preview, score it, and record that you looked |
| `submit <in>` | fail unless the work was reviewed twice and scores 85+ |
| `check <in>` | score and list the machine tells |
| `preview <in>` | render a four view PNG sheet |
| `view` | open the interactive viewer |

Every command accepts `.obj` and `.sculpt`. Use `.sculpt` to keep the texture
and the animation together.

## What the check measures

- mirror error (perfect symmetry is a defect)
- sharp edge ratio (blockiness)
- flat edge ratio (leftover primitives)
- surface bend (plastic blob or a worked surface)
- detail evenness (stamped noise vs. chosen detail)

Every issue comes with a fix hint.

## Why it helps an AI

The tool holds the rules a human learns by hand, and it measures the result.
The AI supplies the design. The tool supplies form, and it fails the work when
the result still looks machine made.

Read [docs/AI-GUIDE.md](docs/AI-GUIDE.md) for the rules and the reading of the
report.

## Source

- `src/humanize.rs` - the six form passes
- `src/texture.rs` - unwrap, seam split, texture painting
- `src/anim.rs` - keyframes and deformation
- `src/project.rs` - the `.sculpt` save file
- `src/review.rs` - the review record and the submit gate
- `src/quality.rs` - the machine-tell report
- `src/primitive.rs` - starting meshes
- `src/preview.rs` - multi view render to PNG
- `src/render.rs` - software rasterizer
- `src/obj.rs` - OBJ read and write
- `src/mesh.rs` - mesh, normals, neighbours, subdivision, ray casting
- `src/main.rs` - command line and viewer

## Limits

The tool does not design the model. It does not judge beauty or function. It
adds form and it measures machine tells. The shape stays the job of the caller.
