<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# gbXML

Passes the building to energy analysis programs as gbXML, and reads their files back with the heating and cooling loads
of each space.

## What it does

**Export** has two sources:

| The project has | The file contains |
|---|---|
| an energy model | its spaces, conditioned or not, with area, volume and shell; its surfaces with their type, the spaces they separate and their openings |
| no energy model | the rooms as spaces, with number, name, area and volume; zones made from the rooms' department; surfaces worked out from the outlines of the rooms |

Both also list the building storeys with their elevation.

When the surfaces come from the rooms, they are typed like this:

| Surface | Type |
|---|---|
| wall between two rooms that share the same edge | `InteriorWall` |
| wall with a room on one side | `ExteriorWall`, unless the wall type's function says foundation or retaining (`UndergroundWall`), interior or core (`InteriorWall`) |
| floor on the lowest level | `SlabOnGrade` |
| floor on the other levels | `InteriorFloor` |
| top of a room with a room above | `Ceiling` |
| top of a room with nothing above | `Roof` |

**Import** reads the spaces (name, area, volume), their heating and cooling loads, and the surfaces with their type and
adjacent spaces.

## Use it

To export:

1. If you want the energy model in the file, create it first. Otherwise place the rooms.
2. Open **File > Export** and choose **gbXML…**.
3. Save the `.xml` file and open it in the analysis program.

To import:

1. On the **Link and import** tab, panel **Import**, choose **Import gbXML**.
2. Pick the `.xml` or `.gbxml` file. Its spaces and surfaces become the project's energy model.

## Formats and versions

| Direction | Extensions | Units |
|---|---|---|
| Export | `.xml` | gbXML 0.37, metres, square metres, cubic metres, Celsius |
| Import | `.xml`, `.gbxml` | converted to metres and watts |

Units understood on import:

| Quantity | Units |
|---|---|
| Length | metres, millimetres, centimetres, kilometres, inches, feet, yards, miles |
| Area | square metres, millimetres, centimetres, inches, feet |
| Volume | cubic metres, millimetres, centimetres, inches, feet |
| Power | watt, kilowatt, Btu per hour, thousand Btu per hour, ton of refrigeration |

A unit that is not in the list is read as metres or watts.

## Limits

- Constructions, materials, thermal properties, schedules, weather and geographic coordinates are not written.
- The building type is always `Unknown`, and the location holds only the project's name.
- From the rooms, no doors or windows are written: they need the energy model.
- From the energy model, every opening is written as `OperableWindow`, doors included.
- From the rooms, floors and tops ignore holes in the room's outline.
- Two rooms share an interior wall only when their edges match end to end.
- The import takes the outline of each surface; its openings are not read.
- When the source is the rooms, the date in the file's history is fixed, not the day of the export.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, the reader and the writer |
| `tests/read.rs` | a file in feet read in metres and watts |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

It uses none of the shared libraries. The BIMopen repository also tests the export from the rooms and from an energy
model, and the import of an exported file.

## Licence

AGPL-3.0-or-later.
