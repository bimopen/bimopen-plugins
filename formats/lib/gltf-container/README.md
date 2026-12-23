<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# gltf-container

Reads and writes the container of binary glTF files (`.glb`).

- `glb(json, bin)` packs the scene description and its binary data into one file.
- `read_glb(bytes)` gives them back, or a `GltfError` that says what is wrong.
- `node_matrix(node)` gives the matrix of a node, from its `matrix` or from its translation, rotation and scale;
  `mul` combines two matrices and `IDENTITY` is the neutral one.

## Limits

- glTF 2 only, with one JSON part followed by at most one binary part.
- It does not read meshes, materials or images: that is left to the caller.
- `.gltf` files with separate data are not read.

## Used by

`mesh-formats` for the glTF import, and BIMopen's own glTF export.

## Licence

AGPL-3.0-or-later.
