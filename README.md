<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# BIMopen plugins

[BIMopen](https://bimopen.it) is a BIM program for architects, engineers and builders, written in
Rust: model in plan, section, elevation and 3D, on your own computer, with your own files.

This repository holds its plugins: vegetation and site, surroundings from OpenStreetMap, drywall,
CAD editing, and the formats that exchange models with other programs.

> **The source code of BIMopen will be released soon.** The plugins come first. Watch this
> repository, or follow [bimopen.it](https://bimopen.it), to know when it is out.

## Tools and elements

| Plugin | What it does |
|---|---|
| [`vegetation`](tools/vegetation) | Plants of 80 species that follow the seasons, lawns, hedges, roads, paths, parking and grading |
| [`site-context`](tools/site-context) | The buildings and roads around the project, from OpenStreetMap |
| [`drywall`](tools/drywall) | Drywall wall types: frame, boards, insulation and consumables, counted in the schedules |
| [`drywall-picker`](tools/drywall-picker) | Choose a drywall system from a catalogue |
| [`edit-cad`](tools/edit-cad) | Edit the lines, texts and layers of imported CAD drawings |
| [`component-library`](tools/component-library) | Browse the component catalogue and load a type into the project |
| [`spacemouse`](tools/spacemouse) | Move in the view with a 3D mouse (in preparation) |

## Formats

| Plugin | What it does |
|---|---|
| [`ifc-format`](formats/ifc-format) | Open, link and export IFC 2x3 and IFC4 models |
| [`mesh-formats`](formats/mesh-formats) | Import and export meshes: OBJ, STL, glTF, USD, FBX, STEP, ACIS, LAS/LAZ |
| [`drawing-formats`](formats/drawing-formats) | Views and sheets as DWG/DXF, DGN, DWFx, HTML, SVG, PDF and images; schedules as CSV; Print |
| [`gbxml-format`](formats/gbxml-format) | Energy model import and export in gbXML |
| [`alignment`](formats/alignment) | Road and rail alignments from LandXML |
| [`dwf-markup`](formats/dwf-markup) | Bring the comments drawn on an exported DWFx back into the project |
| [`export-db`](formats/export-db) | Export the model to a SQLite database |

The libraries the formats share are in [`formats/lib`](formats/lib).

Every folder has its own README: what the plugin does, how to use it, its limits, and where to look in
the code.

## Write your own

A plugin is a folder: a `plugin.json`, a WebAssembly component, its texts, icons and assets.
BIMopen loads it when it starts, and its commands, elements and properties work beside the
built-in ones. [`samples/command-sample`](samples/command-sample) is the smallest one to start from:
it is under the MIT licence, so you can copy it into a plugin of any licence.

## Your plugin, your licence

**A plugin you write for BIMopen can have any licence you choose, closed source and commercial ones
included.** You can sell it, and you do not have to publish its source code.

BIMopen is under the AGPL, but a plugin does not fall under it only because it uses the plugin
interface and runs in BIMopen. The interface is under the Apache License 2.0, and BIMopen's licence
will carry this exception for plugins when its source code is released.

The exception is for plugins only:

- BIMopen itself, and any modified version of it, stay under the AGPL.
- The plugins in this repository are under the AGPL too, except the sample, which is under MIT. A
  plugin that copies or changes the code of the AGPL ones follows their licence.

## Status

These are the sources of the plugins under development for the next version of BIMopen. The contract
they are built against is part of the program, so **they do not build on their own yet**: they
will as soon as BIMopen's source code is out.

Contributions follow [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

The plugins in this repository are under [AGPL-3.0-or-later](LICENSE); the
[command sample](samples/command-sample) is under [MIT](samples/command-sample/LICENSE). Textures
and map data keep the licences of their sources: see
[`tools/vegetation/assets/ATTRIBUTION.md`](tools/vegetation/assets/ATTRIBUTION.md) and
[`tools/site-context/tests/ATTRIBUTION.md`](tools/site-context/tests/ATTRIBUTION.md).
