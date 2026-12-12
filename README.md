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

# 2. give it hand-made form
sculpt-studio humanize base.obj -o step1.obj --strength 1.0 --seed 7

# 3. measure the machine tells
sculpt-studio check step1.obj

# 4. look at it from four views
sculpt-studio preview step1.obj -o step1.png --size 480 --views 4
```

`check --json` prints the same report as one JSON object.

## Commands

| Command | What it does |
| --- | --- |
| `primitive sphere\|box\|capsule` | make a starting mesh |
| `humanize <in.obj>` | five form passes: flow, section, asymmetry, settle, micro |
| `check <in.obj>` | score and list the machine tells |
| `preview <in.obj>` | render a four view PNG sheet |
| `view` | open the interactive viewer |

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

- `src/humanize.rs` - the five form passes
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
