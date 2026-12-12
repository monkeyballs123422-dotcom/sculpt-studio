# Guide for AI models

You are an AI model. You make 3D models. Most models you make look machine
made. This guide and this tool fix that.

## Why AI models look machine made

1. Perfect mirror symmetry. A hand-made model is never exact.
2. Primitive shapes that stay primitive: a plain sphere, a plain box, a plain
   cylinder, a perfect circle in the profile.
3. One layer of detail only. Real work has large form, medium form, and fine
   texture, and each layer is weaker than the one before.
4. Detail spread everywhere with the same strength. A hand leaves areas calm.
5. Flat, coplanar faces and hard folds that read as blocks.
6. No gesture. Every section is upright and level, so the model has no flow.
7. Edges that are either razor sharp or completely round, and nothing between.
8. Proportions from a formula instead of from looking.

## The pipeline

```bash
sculpt-studio primitive sphere -o base.obj --detail 48
sculpt-studio humanize base.obj -o work.sculpt --strength 1.0 --seed 7
sculpt-studio paint work.sculpt -o work.sculpt --fill '#c9a48d' \
  --gradient y,#b98a72,#e2c3ad --speckle '#8d6b57,0.35,7' --size 1024
sculpt-studio anim work.sculpt -o work.sculpt --add bend,0.45,0,1.5
sculpt-studio particles work.sculpt -o work.sculpt --look embers --png fx.png
sculpt-studio frames work.sculpt -o reel --count 24 --fps 24 --particles
sculpt-studio review work.sculpt -o r1.png --size 420
sculpt-studio review work.sculpt -o r2.png --size 420
sculpt-studio submit work.sculpt
```

Then look at the picture, read the report, fix the file in place, and run
again. Do not call a model done until the score is 85 or more, no issue is
left, and `submit` accepts it.

## The gate

`submit` is the point of the tool. It refuses the model until all of these
are true:

- the latest review points at the exact current model, by fingerprint
- that exact model was reviewed at least twice
- the review record holds at least two different versions of this file
- the preview picture linked to the review still exists
- the score is 85 or more

So the work cannot be handed in unseen, and it cannot be a first try. Edit the
same work file in place: pass `-o work.sculpt` on every step. If you rename
the model, its review record starts again.

After `review`, open the PNG. Write down three faults you can see. Fix them.
Review again. The numbers do not see a bad silhouette, a pinched loop, or a
face that reads wrong.

## How to read the report

| Field | Good range | Meaning |
| --- | --- | --- |
| score | 85 and up | the total, 100 is best |
| symmetry | 0.1% to 2% | mirror error as part of the model size |
| sharp edges | under 15% | part of edges that fold hard |
| flat edges | under 30% | part of vertices inside a flat face |
| surface bend | 5 to 35 degrees | how much the surface turns between one vertex and its ring |
| detail evenness | 0.2 and up | how uneven the detail is |

A score of 100 with symmetry 0.000 means the model is a perfect mirror. That
is a defect, not a success.

## Particles

The effect must fit the model. A calm figure does not want a storm. Pick a look
and then tune three things at most:

```bash
sculpt-studio particles work.sculpt -o work.sculpt --look embers \
  --count 260 --speed 0.35 --size 0.022
```

Looks: `fireflies`, `embers`, `sparks`, `smoke`, `dust`, `orbit`, `storm`,
`bloom`. Use `--off` to remove the effect. `--shape` picks where particles are
born: `shell`, `ball`, `ring`, `line` or `disc`. `--gravity` with a negative
number makes them rise. `--turb` bends the paths, `--swirl` turns them around
the model, `--seed` gives a different set of paths.

After every change, open the `--png` strip and look at it. Check these points:

1. Do the particles sit in the space around the form, not inside it?
2. Is the count right for the size of the model? Too many reads as a cloud,
   not as particles.
3. Does the motion have one clear direction, or is it noise everywhere?
4. Do the particles hide any part of the model you want seen?

`frames --particles` bakes the particles into the animation frames as real
geometry, so any game engine or 3D tool can open them.

## Rules to follow while you model

1. Break the mirror. Move one side a little: an eye, a cheek, a chunk of a
   limb. Use `humanize` with `asymmetry`, or shift a part by hand.
2. Never leave a primitive. Add a cut, a bend, a taper, or a dent to every
   primitive before you add anything else.
3. Build form from large to small. Large gesture, then medium planes, then
   fine surface. Never start with fine noise.
4. Keep some calm areas. Leave one fifth of the model almost smooth.
5. Bend the flow. Nothing should be level or upright for its whole length.
6. Round the hard folds and sharpen the soft ones. A pure cube edge and a pure
   round tube are both machine tells.
7. Vary thickness. A limb that is the same width at both ends is a machine
   part, not a limb.
8. Use uneven section shapes. A section that is a perfect circle reads as
   extruded, not sculpted.
9. Check from four views. A model that reads from the front can be flat from
   the side.
10. Fix and check again. One pass of `humanize` gives form. Two passes with
    different seeds give more. Three passes make mud.

## What the tool adds for you

`humanize` runs six passes, in the order a hand works:

1. Flow: slow surface waves so the form is not perfectly still.
2. Section: cross-sections drift away from perfect circles.
3. Asymmetry: the two sides drift apart by a small amount.
4. Settle: flat areas relax, sharp areas stay.
5. Relief: medium waves, the marks a tool leaves.
6. Grain: fine relief with uneven strength, so it is not stamped.

`paint` unwraps the model in a cylinder around Y, splits the seam, and bakes
colour into a PNG. `anim` stores keyframes of bend, twist, wave and squash;
`frames` writes the animation out as one OBJ per frame with a JSON timeline.

Each pass has a strength. `--strength 0.4` is a light touch, `1.0` is a normal
hand, `2.0` is a rough, hand-built look. Above 2.0 the form falls apart.

## Worked example

```text
$ sculpt-studio primitive box -o box.obj --detail 24

$ sculpt-studio check box.obj
score: 54/100
symmetry error: 0.0000% of size
flat edges: 68.8%
surface bend: 35.3 degrees
issues:
- Mirror symmetry is exact...
- 69% of the edges are flat...

$ sculpt-studio humanize box.obj -o box2.obj --strength 1.0
score 54 -> 88 | symmetry 0.0000% -> 0.4228% | flat edges -> 26.6%

$ sculpt-studio check box2.obj
score: 88/100
issues: none
```

Now the model has a hand-made read. Look at the preview and fix what the
numbers cannot see: the shape itself, the silhouette, the proportions.

## Hand the model over

```bash
sculpt-studio export work.sculpt -o out/model.fbx
sculpt-studio export work.sculpt -o out/model.obj
```

The FBX is binary 7.4 and holds the mesh, normals, UVs, vertex colours and one
material. Blender, Maya, Unity and Unreal open it. It does not pack the
texture: the PNG is written next to the FBX, so add it as a base colour map.
The OBJ comes with an MTL and the PNG.

## What this tool cannot do

It does not invent a design. It does not judge beauty. It gives form and it
measures machine tells. The shape is still your job.
