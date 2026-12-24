<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Drywall

Drywall partitions, counter-walls, linings and shaft walls as ordinary wall types. The plugin works
out the frame, boards, insulation and consumables of each wall, draws them, and offers the
quantities as schedule fields.

![A drywall partition with its frame and insulation, one board left on](docs/drywall.webp)

## What it does

- Adds 11 wall types to a new project, in the **Drywall** family. They are drawn with the Wall tool,
  so joins, doors, windows and edited profiles work as on any wall.
- Places studs at the chosen spacing, with end studs, jambs beside each door and short studs above it.
- Runs tracks along the floor, the ceiling, sloped edges, door heads and openings.
- Cuts the boards into strips, staggers their joints by layer and side, and counts the full boards
  needed, reusing offcuts.
- Counts insulation, screws, anchors, tapes and compound.
- Checks the wall's height, the board joints on the studs and the joints at the door jambs.
- Draws plan, section, elevation and 3D: the frame at medium detail, boards and insulation at fine.
  In 3D at fine detail the boards of side A cover only the last third, so the frame shows.

### Wall types

| Category | Type | Stud | Boards per side (A + B) |
|---|---|---|---|
| Partition | T1 · single 1+1 | 75 mm | 1 + 1 GKB |
| Partition | T2 · single 2+2 (default) | 75 mm | 2 + 2 GKB |
| Partition | T2F · single 2+2 fire | 75 mm | 2 + 2 GKF |
| Partition | T3 · single 3+3 | 100 mm | 3 + 3 GKF |
| Partition | TS · staggered 2+2 | 50 mm | 2 + 2 Acoustic |
| Partition | TD · double 2+2 | 50 mm | 2 + 2 GKB |
| Partition | TT · triple (middle board) | 50 mm | 2 + 2 GKB |
| Counter-wall | C1 · free-standing 2 layers | 50 mm | 2 GKB |
| Counter-wall | C2 · bracketed 1 layer | 50 mm | 1 GKI |
| Lining | P1 · lining on profiles 1 layer | 50 mm | 1 GKB |
| Shaft | S1 · shaft 2 layers one side | 75 mm | 2 GKF |

All start from 12.5 mm boards of 1200 × 2700 mm, studs every 600 mm and 60 mm of insulation.

## Use it

1. Start the **Wall** tool and choose a type of the **Drywall** family in the type selector of
   Properties. Draw the wall and place its doors.
2. Set the view's detail level to medium or fine to see the frame and the boards.
3. Select the wall. The contextual **Modify** tab has a **Drywall (plugin)** panel, described below.
4. For the quantities of the whole project, make a schedule of walls and add the fields listed
   further down.

| Button | What it does |
|---|---|
| **Grid line** | adds a stud where you click |
| **Stud** | changes the profile of a stud |
| **Segment** | removes a piece of a stud |
| **Board layout** | opens the type, where you choose the board layer drawn in elevation |
| **Insulation** | opens the type, at the cavity fill and its density |
| **Checks** | lists the checks, also for another wall height |
| **Bill of materials** | **Frame**, **Boards**, **Insulation** and **Consumables** of the wall |
| **Catalogues** | opens the **Add-In Manager** |

To choose a type by its performance, see the companion plugin *Drywall system picker*.

## Properties

Type parameters: Frames (*Single*, *Staggered*, *Double*, *Triple*), Stud profile, Stud spacing,
Justification (*Start*, *Centre*, *End*), Gap between frames, UA jambs, Board width and length (also
for side B), Board layout, Insulation thickness and density. The board layers are the wall type's own
layers: change them in its structure, on either side of the core.

## Schedule fields

| Group | Fields |
|---|---|
| Identity | Drywall system |
| Frame | Stud profiles, Studs (no.), Studs (m), Tracks (m) |
| Quantities | Boards side A (m²), Boards side B (m²), Full boards (no.), Insulation (m²), Screws (no.), Profile screws (no.), Anchors (no.), Seal tape (m), Joint tape (m), Compound (kg), Taller than the maximum height |
| Performance | Performance data, Rw (dB), EI (min), Weight (kg/m²), Maximum height, Checks |

## Limits

- **Rw, EI, weight and maximum height are indicative.** They come from simple formulas on a generic
  catalogue, and the program marks them "Generic, not tested". They do not replace a test report or
  a manufacturer's data sheet.
- No manufacturer's catalogue is included.
- Consumables use fixed rates: for example 20 screws per m² on the outer layer and 9 on the inner
  ones, an anchor every 0.8 m, 5 % extra insulation.
- Corner beads are always 0.
- The middle board of the triple frame adds to the wall's thickness, but is not in the quantities.
- **Checks** and **Bill of materials** show the first selected wall.

## In the code

| File | Content |
|---|---|
| `src/system.rs` | the systems and their catalogue |
| `src/geom.rs` | studs, tracks, board strips, and how many full boards they take |
| `src/bom.rs` | quantities, bill of materials, indicative performance, checks |
| `src/host.rs` | the drawing in plan, section, elevation and 3D |
| `src/manifest.rs`, `src/translations.json` | wall types, type parameters, the picker's dialog, translations |
| `src/tools.rs` | the commands of the **Drywall (plugin)** panel |
| `src/lib.rs` | the schedule fields and the plugin's exports |
| `docs/` | a short user guide in 15 languages |

The tests in `tests/` compare the quantities of a 4 × 2.70 m wall with a door against known values;
others are in `src/tools.rs`. `package.sh <output folder>` builds the plugin's folder, with one
WebAssembly file for the walls and one for the commands. The build reads the plugin interface,
[`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

AGPL-3.0-or-later.
