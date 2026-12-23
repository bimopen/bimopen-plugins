<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Alignment

Brings road and rail alignments from a LandXML file into the project, so that a building can be placed against the route
drawn by the civil engineer.

## What it does

Reads the horizontal geometry of every alignment in the file and draws each one as a chain of model lines.

| In the file | In the project |
|---|---|
| `Line` | a straight line |
| `Curve` with a centre | short straight lines, each covering at most 5 degrees |
| `Spiral` with a `PI` point | eight straight lines along a smooth curve |
| any other element with a start and an end | a straight line between them |

Coordinates are read as LandXML writes them, north then east. At the end the command says how many alignments it drew
and their total length.

## Use it

1. Open the view where you want the lines.
2. On the **Massing & site** tab, panel **Site**, choose **Alignment from civil data**.
3. In **LandXML file**, type the path of the `.xml` file or a URL.
4. Tick **Keep the file's coordinates** to draw the alignment where the file says. Leave it off to move the start of the
   first alignment to the project origin; the others keep their distance from it.
5. Press **OK**.

Survey coordinates are often large numbers. Leave the box off unless your project already uses them.

## Limits

- **Coordinates are read as metres.** The file's `Units` are not read, so a file in feet comes in at the wrong size.
- Curves and spirals become straight segments. A spiral is an approximation drawn from its start, end and `PI` point, not
  the exact clothoid.
- A curve without a centre, or a spiral without a `PI` point, becomes one straight line.
- Only the plan geometry is drawn. The profile is read from the file but not used: the lines are flat.
- Elements whose points are given by reference instead of coordinates are skipped.
- Names, stations, surfaces, parcels and cross sections are not brought in.
- The lines are not linked to the file: run the command again after a new issue, and delete the old lines.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, the LandXML reader, the curves and spirals, and a test |
| `tests/sample.xml` | a small alignment with a line, a curve and a spiral |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

It uses none of the shared libraries. The BIMopen repository also tests the button and the dialog in the program.

## Licence

AGPL-3.0-or-later.
