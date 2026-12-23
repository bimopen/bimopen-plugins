<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# export-formats

Two outputs built into BIMopen: the room and area report, and the printing of several projects in a row.

- **Room/Area Report** (`logic/src/report.rs`): an `.htm` page with the plan of each level, its rooms (number, name, area,
  perimeter, volume), its areas by scheme, and totals. It is a row of **File > Export**.
- **Batch Print…** (`logic/src/batch.rs`, `ui/src/lib.rs`): prints a list of projects to one PDF each, and keeps a log.
  It is on the **File > Print** page, and is also the command `batchprint`.

Each project prints a named view/sheet set; without one its sheets, and without sheets the plan of every level.

## Limits

- The report uses square and cubic metres with two decimals, whatever the project's units. Levels with no rooms and no areas
  are skipped.
- Batch Print needs the `drawing-formats` plugin, which writes the PDF.
- The other export formats are not here: see `mesh-formats`, `drawing-formats`, `gbxml-format` and `ifc-format`.

## Used by

BIMopen itself, as a built-in tool. The user page is `docs/user.md`, in 15 languages; tests are in `logic/tests/formats.rs`.

## Licence

AGPL-3.0-or-later.
