<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# IFC format

Exchanges the building model with other programs through IFC files: it writes the open project as IFC4 or IFC2x3, and
reads the storeys, spaces and elements of an IFC file for an import.

## What it does

**Export** writes one `.ifc` file with the project, its site, one building, a storey for each level, the grids and the
elements. Every element keeps the same GlobalId from one export to the next.

| In the project | In the IFC file |
|---|---|
| Walls | `IfcWall` with its axis, solid body, layers, openings, quantities and type; a curved wall is one `IfcWall` made of its pieces |
| Curtain walls | `IfcCurtainWall` made of `IfcPlate` panels (or doors and windows) and `IfcMember` mullions |
| Floors | `IfcSlab` with layers, quantities and type; a raft is a base slab |
| Ceilings and roof soffits | `IfcCovering` |
| Roofs | `IfcRoof`, with a predefined type taken from its shape; a sloped glazing is a roof made of panels and mullions |
| Doors and windows | `IfcDoor`, `IfcWindow` with operation and type, each filling its `IfcOpeningElement` |
| Openings and shafts in floors, roofs, ceilings | `IfcOpeningElement` |
| Stairs and ramps | `IfcStair` or `IfcRamp` with their flights and landings |
| Railings | `IfcRailing` |
| Columns and pillars | `IfcColumn` with material, quantities and type |
| Beams, joists, braces, chords | `IfcBeam` or `IfcMember`; a truss is an `IfcElementAssembly` |
| Pad and strip footings | `IfcFooting` |
| Rooms | `IfcSpace` with number, name, areas and volume |
| Terrain, sub-areas, building pads | `IfcGeographicElement`, `IfcSlab` |
| Furniture, casework, sanitary fixtures | `IfcFurniture`, `IfcSanitaryTerminal` |
| 3D texts, 3D lines | `IfcBuildingElementProxy`, `IfcAnnotation` |
| Imported shapes and all other elements with a 3D body | the class of their category, with a mesh |

With each element go its parameters (one property set per parameter group, named `BIMopen_` and the group), a property
set of your own if you define one, its phases, materials with their colour, and classification codes.

**Import** reads:

- storeys, with name and elevation;
- spaces, as rooms with number and name;
- every element with a body, as a shape with its class, name, GlobalId, colours, materials, property sets, quantities
  and the assembly it belongs to;
- the units of the file, metric or conversion-based (for instance feet).

## Use it

To export:

1. Open **File > Export** and choose **IFC…**.
2. In **Export IFC**, set **Name:** and **IFC version:** (IFC4 or IFC2x3).
3. Under **IFC Classes**, check the class of each category. Leave a class empty to keep that category out of the file.
4. If you need it, fill **User-Defined Property Set**: a **Set name:** and its **Parameters (comma-separated):**.
5. Press **Export…**. The version, classes and property set stay with the project.

To import:

1. On the **Link and import** tab, panel **Import**, choose **Import IFC** and pick the file.
2. Choose the **Placement**: **Auto - Origin to Origin**, **Auto - Center to Center**, or a point clicked in a plan.
3. Match the storeys of the file to the project's **Levels**, or create new ones.
4. Tick the **Classes to import**; tick `IfcSpace` to bring the spaces in as rooms.
5. If the file was imported before, choose between updating by GUID and **Import as a copy**.
6. Press **Import**. One Undo takes the whole import back.

The dialogs and the button belong to BIMopen; the reading and writing of the file is the code in this folder.

## Formats and versions

| Direction | File | Schemas |
|---|---|---|
| Export | `.ifc` (STEP text) | IFC4, IFC2x3 |
| Import | `.ifc` (STEP text) | the reader works on IFC2x3 and IFC4 entities |

The import reads extruded, revolved and swept solids, the common section profiles, faceted and advanced breps, face
sets, surface models, repeated (mapped) geometry, solid primitives and boolean results.

## Limits

Export:

- **Slanted pillars, and pillars made as components, are not yet reliable.** Check them in the receiving program.
- **Some annotation, member and footing types are still written with the wrong class.**
- Doors and windows go out as a plain panel, 6 cm thick, in the size of their opening: no frame, leaf or glass detail.
- The mapped elements are written with the IFC4 list of attributes in both versions, and a few of the classes used do not
  exist in IFC2x3. Prefer IFC4.
- Roofs, stairs, railings, beams, footings and furniture go out as faceted solids, not as editable profiles.
- Parameter values are written as text labels.
- Grids are written only when there are lines in both directions.

Import:

- Elements arrive as shapes, not as editable walls or floors; **Convert** in BIMopen turns them into native
  elements.
- Approximated: a solid cut by another solid stays whole, an intersection keeps its first solid, tapered extrusions
  keep their start profile, hollow swept tubes become solid, trimmed B-spline faces are drawn whole. An element with only
  a bounding box is drawn as that box.
- Not drawn: openings, virtual elements, annotations, grids and spatial zones.
- `.ifcxml` and `.ifczip` files are not read.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin: its two commands, `ifc-import` and `ifc-export` |
| `logic/src/ifc_read.rs` | reading a file: units, storeys, spaces, shapes, properties, materials, and the import report |
| `logic/src/ifc_geom.rs` | IFC geometry as triangle meshes |
| `logic/src/ifc_file.rs` | the exported file: header, spatial structure, grids, property sets, phases, classifications |
| `logic/src/ifc_map.rs` | the mapping of the architectural, site and imported elements |
| `logic/src/ifc_map_structure.rs` | the mapping of columns, framing and footings |
| `logic/src/ifc_write.rs` | the writer: entities, placements, solids, layer sets, GlobalIds |
| `lang/` | the plugin's language files |
| `package.sh` | builds the plugin and assembles its folder |

Of the shared libraries it uses `step-file`. The geometry tests are in `logic/src/ifc_geom.rs`; the BIMopen repository also
tests the import of a sample house and compares the export with stored files.

## Licence

AGPL-3.0-or-later.
