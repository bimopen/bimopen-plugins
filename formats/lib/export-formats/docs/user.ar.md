<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Export formats

File ▸ Export lists one row per format; each writes the open view (3D formats: the active 3D view, else the default one).

| Row | File | What goes in |
|---|---|---|
| OBJ… | `.obj` | 3D view triangles, a group per element, materials by name; metres, Z up |
| STL… | `.stl` | 3D view triangles, binary, millimetres |
| STEP… | `.stp` | 3D view, one faceted solid per element, millimetres |
| ACIS (SAT)… | `.sat` | 3D view, one lump per element, millimetres |
| FBX… | `.fbx` | 3D view, a mesh model and material per element, for visualisation programs |
| DGN… | `.dgn` | the open plan, section or sheet: lines, shapes and texts, a level per CAD layer |
| DWFx… | `.dwfx` | every plan, section and sheet (or the ones chosen), a page each, a layer per category |
| HTML… | `.html` | every plan, section and sheet as one web page with an index |
| Room/Area Report… | `.htm` | each level's plan with its rooms and areas (number, name, area, perimeter, volume) and totals |
| gbXML… | `.xml` | rooms as energy spaces, zones by department, surfaces typed interior/exterior wall, slab, ceiling, roof |

File ▸ Print ▸ Batch Print… prints a job of projects in order, each with its own print settings, to one PDF per project, and writes `batchprint.log`. Command: `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`.

The DWG / DXF window adds: linetype scale (model space, paper space, scaled definitions), text treatment (keep appearance or editability), rooms and areas as polylines, and for 3D views polymesh or ACIS solids.
