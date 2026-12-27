# body_convert: a library that turns a human body model into GLB and VRM 1.0

[日本語](README.ja.md)

It converts a human body model built by [body_gen](../body_gen/README.md) into the contents (a byte array) of a GLB (glTF 2.0) or VRM 1.0 file. It is a Rust library that can also be called from C and from JavaScript in the browser. It does not touch files or the network.

```rust
use body_convert::{glb, vrm1, Meta, Options, Permission};

let bytes = glb(&model, Some("copyright notice"), &Options::default())?; // model is the result of lib.build() in body_gen
let bytes = glb(&model, None, &Options { inner: false })?;   // No notice. Do not add the underwear color
let bytes = vrm1(&model, &meta, &Options::default())?;       // meta is the name, author and terms of use. There are no defaults; you must write them
```

```sh
cargo test                                                                                   # Checks that run without the data file
cargo run --release --example convert -- ../body_gen.bin out height_cm=165 triangles=140k       # Write out.glb, out.vrm and out-skin/
cargo build --release                                                                        # libbody_convert.so for C
cargo build --release --target wasm32-unknown-unknown                                        # body_convert.wasm for the browser
```

From C, use [include/body_convert.h](include/body_convert.h). The sample is [examples/convert.c](examples/convert.c). **The C and browser builds also contain all the body_gen functions.** Do not load them together with the body_gen builds; use this one alone.

## What is included

||GLB|VRM 1.0|
|---|---|---|
|Shape, 54 humanoid bones, weights, images|Included|Included. The bones have the VRM humanoid bone names|
|36 twist helper bones (see the body_gen README)|Included. The copied twist is written in the node's `extras.twist`, with the same `source`, `rollAxis` and `weight` as below (the `weight` is negative for a `Swing`, which undoes a twist). Ordinary viewers do not drive them, so if you rotate only the upper arm bone, a shoulder raised far forward becomes thin, just as without helper bones|Included. They are not in the humanoid mapping, and the copied twist is written as a `VRMC_node_constraint` roll constraint. A `Swing`, with a negative share, cannot be written as is. The same motion is made with an aim constraint that points a bone attached to the parent of the upper arm (of the forearm, for the forearm ones) at a marker node placed directly beside the upper arm (`leftUpperArmAim`, for example), and a roll constraint below it. A supporting importer drives them by itself|
|Skin material|An ordinary matte material of the average skin color. Shading comes from the lights of the program that loads it|An anime-style material (MToon)|
|Normal maps|Included|Included. The places where the shadow is smoothed (front of the face and neck) are flattened|
|Direction for smoothing the face shadow (`shade` in body_gen)|Included as the per-point value `_SHADE` (3 direction values and a share). Ordinary viewers do not use it|The normals themselves are moved toward that direction (below)|
|Face motion|The 14 expressions of body_gen. Only the blink (`blink`) is split into `blinkLeft` and `blinkRight`. Also 4 gaze directions (`lookLeft`, for example)|Expressions with the names defined by VRM (below), plus `joy` `narrow` `raise` `smile` `soft` `wide`, kept as they are. `a` to `o`, `frown` and `worry` are called by the names `aa` `ih` `ou` `ee` `oh`, `angry` and `sad`|
|Skin settings that do not go into GLB|`matcap_files` returns them as `matcap.png`, `light_head.png` and `skin.json`. People who draw the original skin themselves use them together with `_SHADE` (see "Images and materials" in the body_gen README)|—|

Contents of the VRM expressions: happy is smiling eyes, soft eyebrows and a smile; angry is angry eyebrows; sad is troubled eyebrows; relaxed is soft eyebrows and a half smile; surprised is wide eyes and raised eyebrows. The mouth shapes `aa` `ih` `ou` `ee` `oh` are the five Japanese vowels a, i, u, e, o.

The library does not write terms of use or credit automatically. It writes only what you pass (`asset.copyright` for GLB; the same field and the VRM terms of use fields for VRM). The values needed for models made from the bundled data are in [examples/convert.rs](examples/convert.rs).

## Design decisions

- **Gaze**: The eye bones are included, but rotating them is not used. These eyes are built with a flat iris just in front of the white, so rotating them sinks the iris into the white. Instead, the iris and eye highlight are shifted along the surface of the white (3mm sideways, 3mm up, 2mm down). In VRM, the limit is reached at 30 degrees horizontally and 20 degrees vertically. Only when looking up, the bottom edge of the iris (cut straight, in the shade of the lower eyelid) is not moved, and over the 10mm above it, lower points move less. Lifting the whole iris would show the cut edge and the white below it
- **Expression shading**: Directions are recalculated from the shape after moving, and the normal changes are stored for each expression
- **VRM skin**: The original skin multiplies by a picture looked up by surface direction (MatCap). The MatCap of MToon can only add, so the darkest color of the picture becomes the base color and the rest becomes the picture to add. The second shadow step cannot be reproduced. The shadow color is applied by subtraction instead of multiplication, so edges with colors darker than average are over-subtracted and turn red. 30% of that over-subtraction is put back into the dark colors of the added picture (putting all of it back makes the edges outside the shadow too bright). **Places on the edges that are redder than the original color still remain**
- **VRM face shadow**: The original skin uses a smooth direction only for shadow calculation. MToon can have only one direction, so on the front of the face and the neck, the normals themselves are moved toward that direction, and the normal map and the normal changes of expressions in the same places are weakened by the same share. As a result, the way the sheen (MatCap) falls also becomes somewhat smoother, and the shading on the front of the face does not change when an expression is applied
- **No tangents (TANGENT) in VRM**: three-vrm 3.7.0 cannot draw MToon skin that has tangents (it causes a shader error). The official validator gives two warnings that there are no tangents

## Checks

```sh
(cd check && npm ci)
sh check/people.sh <body_gen.bin> <work folder>        # 16 people in check/people.txt × 3 meshes
```

- [check/check.mjs](check/check.mjs) runs the official glTF validator (gltf-validator), reloads the files with three.js and three-vrm, and compares the shape, expressions and poses with the numbers before conversion. The official validator does not look at the VRM and MToon parts, so check.mjs checks the list of expressions, the gaze, the material values and the images one by one

Remaining differences:

- Edge color: the difference from the original color remains on the red side. With light from behind, the second shadow step of the original skin does not appear, so the whole is brighter than the original
- When looking fully diagonally down, the iris sticks out slightly past the lower eyelid edge on the side of the inner corner. This is because the diagonal is made by adding the horizontal and vertical motions. It is not visible at half strength

Not checked:

- The appearance of the torso, arms and legs (only shape deviation and the official validator)
- The appearance of the VRM opened in anything other than three-vrm (Unity, VRChat, etc.)
