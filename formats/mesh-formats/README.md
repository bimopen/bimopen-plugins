<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Mesh formats

Takes the 3D model out to modelling, rendering and 3D printing programs, and brings meshes, solids and point clouds
into the project.

## What it does

| Format | Extensions | Import | Export |
|---|---|---|---|
| Wavefront OBJ | `.obj` | yes | yes |
| STL | `.stl` | yes, text and binary | yes, binary |
| STEP | `.stp`, `.step` | yes | yes |
| ACIS (SAT) | `.sat` | yes, flat faces | yes |
| FBX | `.fbx` | yes, binary | yes, binary |
| glTF | `.glb` | yes | no |
| USD | `.usdz`, `.usda` | yes, text layers | no |
| Point clouds | `.las`, `.laz` | yes, with colours | no |

The export takes what the 3D view shows. The import makes an imported shape of each object in the file, or one point
cloud. An imported body can then become a mass with **Mass from Import** (tab **Massing & site**).

## Use it

To export:

1. Open the 3D view and show what you want in the file.
2. Open **File > Export** and choose **OBJ…**, **STL…**, **STEP…**, **ACIS (SAT)…** or **FBX…**.
3. Give the file a name.

If another kind of view is open, the default 3D view is exported.

To import, choose the button for the file:

| File | Tab | Button |
|---|---|---|
| OBJ, STL, STEP, SAT and the other meshes | **Link and import** | **Import CAD** |
| glTF | **Massing & site**, panel **Exchange** | **Import glTF** |
| LAS, LAZ | **Link and import** | **Point cloud** |

A point cloud is linked: it remembers its file and can be reloaded.

## Formats and versions

What an export contains:

| Format | Units | Structure |
|---|---|---|
| OBJ | metres, Z up | a group per element part, named after its category and number, with its material's name |
| STL | millimetres | all the triangles together |
| STEP | millimetres | AP214, a faceted solid per element part |
| ACIS (SAT) | millimetres | one body, a lump per element part |
| FBX | centimetres, Z up | binary 7.4, a mesh per element part with its material |

How the size of an imported file is read, when the import does not name a unit:

| Format | Read as |
|---|---|
| glTF | metres, turned from Y up to Z up |
| USD, FBX | the scale and up axis written in the file |
| OBJ, STL, STEP, SAT | millimetres |
| LAS, LAZ | the coordinates in the file |

## Limits

- Everything is triangles: curved surfaces are exported as facets, and imported solids arrive as meshes.
- OBJ is exported without its `.mtl` file: materials are names only.
- No textures, in either direction. Materials and colours of imported meshes are not read.
- STEP import does not read the unit written in the file: name the unit when it is not millimetres.
- SAT import reads flat faces by their outer outline. Curved faces are left out, and holes are filled.
- glTF import reads `.glb` only, not `.gltf`, and only triangle lists.
- Binary USD (`.usdc`) and text FBX are not supported.
- FBX import uses each object's move, rotation (in XYZ order) and scale; pivots and other rotation orders are ignored.
- A point cloud is thinned to about 50,000 points.
- The STEP header carries a fixed date.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, its commands, the OBJ, STL and SAT export, the choice of reader on import |
| `src/read.rs` | the STL and OBJ readers |
| `src/scene.rs` | the glTF, USD and FBX readers |
| `src/fbx.rs` | the FBX writer |
| `src/step.rs` | the STEP writer |
| `src/step_read.rs` | the STEP reader |
| `src/cloud.rs` | the LAS and LAZ reader |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

Of the shared libraries it uses `acis`, `gltf-container` and `step-file`. Tests sit beside the readers and the FBX writer; the
BIMopen repository also tests that exported files read back, and the buttons in the program.

## Licence

AGPL-3.0-or-later.
