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
# 1. start from a whole form, not a primitive
sculpt-studio form creature -o base.obj --res 96

# 2. give it hand-made form, and keep one work file from here on
sculpt-studio humanize base.obj -o work.sculpt --strength 0.9 --seed 7

# 3. paint a texture
sculpt-studio paint work.sculpt -o work.sculpt --fill '#c9a48d' \
  --gradient y,#b98a72,#e2c3ad --speckle '#8d6b57,0.35,7'

# 4. add an animation and particles
sculpt-studio anim work.sculpt -o work.sculpt --add bend,0.45,0,1.5
sculpt-studio particles work.sculpt -o work.sculpt --look embers --png fx.png
sculpt-studio frames work.sculpt -o reel --count 24 --fps 24 --particles

# 5. look at it, twice, then hand it in
sculpt-studio review work.sculpt -o r1.png --size 420
sculpt-studio review work.sculpt -o r2.png --size 420
sculpt-studio submit work.sculpt
sculpt-studio export work.sculpt -o out/model.obj
sculpt-studio export work.sculpt -o out/model.fbx
```

`check --json` prints the same report as one JSON object.

## Commands

| Command | What it does |
| --- | --- |
| `form <figure\|creature\|vase\|totem\|rock>` | make a whole shape from soft parts that merge into one skin |
| `primitive sphere\|box\|capsule` | make a plain starting mesh |
| `humanize <in>` | seven form passes: round, flow, section, asymmetry, settle, relief, grain |
| `paint <in>` | unwrap, paint fill/gradient/brush/speckle into a texture PNG |
| `anim <in>` | add keyframes: bend, twist, wave, squash |
| `particles <in>` | add a particle effect: a look, or one setting at a time |
| `frames <in>` | write one OBJ per animation frame plus `animation.json` |
| `export <in.sculpt>` | write OBJ + MTL + texture PNG, or a binary FBX |
| `review <in>` | render a preview, score it, and record that you looked |
| `submit <in>` | fail unless the work was reviewed twice and scores 85+ |
| `check <in>` | score and list the machine tells |
| `preview <in>` | render a four view PNG sheet |
| `view` | open the interactive viewer |

Every command accepts `.obj` and `.sculpt`. Use `.sculpt` to keep the texture
and the animation together.

## Form

A sphere with noise on it still reads as a sphere. `form` builds a whole
shape instead: parts such as a chest, a limb or a horn are mixed into one soft
surface, then cut into a mesh. The parts blend, so there is no open join and
no leftover primitive.

```bash
sculpt-studio form figure -o base.obj --res 96 --seed 3
```

| Form | What it gives you |
| --- | --- |
| `figure` | a standing person: head, chest, waist, arms, legs |
| `creature` | a four legged animal: body, head, snout, ears, horns, tail |
| `vase` | a turned pot with a mouth and a foot |
| `totem` | a carved post: stacked lobes with a twist |
| `rock` | a big lump with cuts in it |

`--res` sets how fine the mesh is (24 to 160, 96 is normal). More detail costs
more time and makes a bigger file. `--seed` changes the small lumps.

A form is a block out. It has the right outline from the first try, and it is
not blocky and not a perfect circle. It still needs `humanize` for hand detail,
and it still needs you to look at it and fix the shape.

![creature form, humanized and painted](examples/form-creature.png)

## Particles

A whole effect is one word:

```bash
sculpt-studio particles work.sculpt -o work.sculpt --look sparks --png fx.png
```

Looks: `fireflies`, `embers`, `sparks`, `smoke`, `dust`, `orbit`, `storm`,
`bloom`. Each look sets the shape, the count, the life, the speed, the two
colours, gravity, turbulence and swirl. Change any of them on the same command:

```bash
sculpt-studio particles work.sculpt -o work.sculpt --look orbit \
  --count 500 --speed 0.4 --size 0.02 --color '#ffe8a0' --swirl 2.0
```

| Flag | Meaning |
| --- | --- |
| `--shape shell\|ball\|ring\|line\|disc` | where the particles start |
| `--count N` | how many, up to 4000 |
| `--life S` | how long one particle lives, in seconds |
| `--speed S` | how far it moves per second, in model units |
| `--size S` | dot size in model units |
| `--color`, `--color2` | colour at birth and at death |
| `--gravity G` | down pull; a negative number makes them rise |
| `--turb` | how much noise bends the path |
| `--swirl` | spin around the model |
| `--radius` | size of the start shape |
| `--seed N` | a different set of random paths |
| `--off` | remove the effect |

![storm particles around a painted sphere](examples/particles.png)

`--png` writes a strip of frames so you can look at the motion. The settings
are saved in the `.sculpt` file. `frames --particles` bakes the particles into
the animation as real geometry, and writes `particles.json` next to it.

## What the check measures

- mirror error (perfect symmetry is a defect)
- sharp edge ratio (blockiness)
- flat sheet ratio (leftover primitives; a cube is all sheet, a sculpt is none)
- surface bend (plastic blob or a worked surface)
- detail evenness (stamped noise vs. chosen detail)
- outline variety (a ball reads the same from every side; a made shape does not)

Every issue comes with a fix hint.

## Why it helps an AI

The tool holds the rules a human learns by hand, and it measures the result.
The AI supplies the design. The tool supplies form, and it fails the work when
the result still looks machine made.

Read [docs/AI-GUIDE.md](docs/AI-GUIDE.md) for the rules and the reading of the
report.

## Source

- `src/form.rs` - soft part shapes and the isosurface cut
- `src/humanize.rs` - the seven form passes
- `src/texture.rs` - unwrap, seam split, texture painting
- `src/anim.rs` - keyframes and deformation
- `src/particles.rs` - the particle system
- `src/fbx.rs` - binary FBX 7.4 write
- `src/project.rs` - the `.sculpt` save file
- `src/review.rs` - the review record and the submit gate
- `src/quality.rs` - the machine-tell report
- `src/primitive.rs` - starting meshes
- `src/preview.rs` - multi view render to PNG
- `src/render.rs` - software rasterizer
- `src/obj.rs` - OBJ read and write
- `src/mesh.rs` - mesh, normals, neighbours, subdivision, ray casting
- `src/main.rs` - command line and viewer

## License

MIT. See [LICENSE](LICENSE).

## Limits

The tool does not design the model. It does not judge beauty or function. It
adds form and it measures machine tells. The shape stays the job of the caller.

The FBX holds the mesh, the normals, the UVs, the vertex colours and one
material. It does not pack the texture: the PNG is written next to the FBX, so
add it as a base colour map. It does not hold the animation. Baked particle
frames go out as OBJ files from `frames --particles`.
