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
sculpt-studio form creature -o base.obj --res 96 --seed 5
sculpt-studio humanize base.obj -o work.sculpt --strength 0.9 --seed 7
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

## Start with a whole shape

Do not start from a sphere or a box. `form` makes a whole body out of soft
parts that blend into one skin: a chest, a limb, a horn, a mouth. The result
has a real outline from the first try, and no blocky joins.

```bash
sculpt-studio form figure -o base.obj --res 96
```

Forms: `figure`, `creature`, `mug`, `vase`, `totem`, `rock`.

- `--res` is the mesh density, 24 to 160. Use 96 for a normal shape and 140
  for a small face or fine fingers.
- `--seed` moves the small lumps. Try two seeds and keep the better outline.
- The form is a block out, not the answer. Run `humanize`, look at the preview,
  then change the form by hand.

A plain `primitive` is still there for a test. If you use it, `humanize`
rounds its hard folds, but it will stay a sphere or a box inside.

## Texture

A cylinder unwrap on a round shape gives a stretched ring and a smeared
pattern. Use the box unwrap for props, cups, rocks and anything with mostly
flat faces:

```bash
sculpt-studio unwrap work.sculpt -o work.sculpt --method box
sculpt-studio paint work.sculpt -o work.sculpt --fill '#e7dcc6'
```

Use a cylinder only for a long body with one clear seam. `check` reports
texture stretch, and the score drops above 0.55. If the number is high, unwrap
again. Do not paint over a stretched map and call it done.

## The gate

`submit` is the point of the tool. It refuses the model until all of these
are true:

- the latest review points at the exact current model, by fingerprint
- that exact model was reviewed at least twice
- the review record holds at least two different versions of this file
- the preview picture linked to the review still exists
- the mesh has a UV map, and a texture picture sits next to it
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
| flat sheets | under 20% | part of the surface inside one large flat sheet |
| outline variety | 0.05 and up | how much the outline changes between views |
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
`bloom`, `rain`, `snow`, `magic`, `spirit`, `vortex`, `plasma`. Use `--off` to
remove the effect. `--shape` picks where particles are born: `shell`, `ball`,
`ring`, `line` or `disc`. `--gravity` with a negative number makes them rise.
`--turb` bends the paths, `--swirl` turns them around the model, `--seed`
gives a different set of paths.

After every change, open the `--png` strip and look at it. Check these points:

1. Do the particles sit in the space around the form, not inside it?
2. Is the count right for the size of the model? Too many reads as a cloud,
   not as particles.
3. Does the motion have one clear direction, or is it noise everywhere?
4. Do the particles hide any part of the model you want seen?
5. Is the trail right for the speed? `--streak` sets it. A slow drift wants
   no trail; a spark wants a short one.
6. Is the glow in the right place? Light should gather where the effect is
   brightest, not wash the whole frame.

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

`humanize` runs four finish passes. They make the mesh better. They do not
roughen it:

0. Fair: one smoothing step forward and one back. Jitter and lumps go, the
   size and the shape stay. A rough mesh becomes clean.
1. Round: hard folds soften, so no edge reads as a machine cut.
2. Settle: flat areas relax, sharp areas stay.
3. Asymmetry: the two sides drift apart by a small amount.

`--clay` adds hand marks on top: slow waves, sections that are not circles,
and tool marks. It is off by default. Turn it on for pottery, stone or a rough
prop. Leave it off for a clean, well made model. The check reports surface
jitter, and a scruffy surface loses points.

`paint` unwraps the model in a cylinder around Y, splits the seam, and bakes
colour into a PNG. `anim` stores keyframes of bend, twist, wave and squash;
`frames` writes the animation out as one OBJ per frame with a JSON timeline.

`--strength` sets the size of the passes. `0.4` is a light touch, `1.0` is
normal. With `--clay`, `2.0` gives a rough, hand-built look. Above 2.0 the form
falls apart.

`--fair N` sets how hard the mesh is cleaned (0 to 6 rounds). `--no-round`
keeps every fold as it is, for metal and cut stone.

## Worked example

```text
$ sculpt-studio primitive sphere -o ball.obj --detail 48
$ sculpt-studio check ball.obj
score: 56/100
symmetry error: 0.0000% of size
surface bend: 4.5 degrees
outline variety: 0.000
issues:
- Mirror symmetry is exact...
- Detail is spread perfectly evenly...
- The outline is a smooth blob from every side...

$ sculpt-studio form creature -o base.obj --res 96
score 100 | outline variety 0.360 | surface bend 6.6

$ sculpt-studio humanize base.obj -o work.sculpt --strength 0.9 --seed 5
score 100 -> 100 | symmetry 0.299% -> 0.359% | bend 6.6 -> 6.7 deg

$ sculpt-studio check work.sculpt
score: 100/100
flat edges: 0.0%
outline variety: 0.350
issues: none
```

A ball scores low even after `humanize`, because the outline is still a ball.
The numbers say the surface is clean; they do not give the shape a design.
Look at the preview and fix what the numbers cannot see: the shape itself, the
silhouette, the proportions.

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

A face needs more care than a body. At `--res 96` one cell is about two
percent of the head, so a nose or an eyelid becomes soft. Use `--res 140` for a
head, then check the front view before you add anything else.
