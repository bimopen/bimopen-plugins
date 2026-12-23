<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# Export for database

Saves the project as a SQLite file, so that you can count, filter and cross-check the model with SQL or any tool that
opens SQLite.

## What it does

Writes one `.sqlite` file, named after the project, with these tables:

| Table | Columns | Written with |
|---|---|---|
| `project` | schema version, name, number, client, address, units, location, preview | always |
| `categories` | key, label | always |
| `types` | id, uid, name, category | **Elements and types** |
| `elements` | id, uid, category, type, level, name, bounding box | **Elements and types** |
| `param_defs` | key, label, value type, unit, scope, role, group | **Parameters and values** |
| `param_values` | owner, key, value as text, number, formula | **Parameters and values** |
| `levels` | id, name, elevation | **Levels and rooms** |
| `rooms` | id, number, name, level, area, perimeter, volume | **Levels and rooms** |
| `materials` | id, name, colour | **Materials** |
| `views` | id, name, kind, scale | **Views and sheets** |
| `sheets` | id, number, name | **Views and sheets** |
| `components` | family, version, types | **Components** |
| `external_refs` | path, kind | **External references** |

With both elements and parameters in the file, there are also two ready-made queries: `v_doors` (each door with type,
level and width) and `v_quantities` (how many elements of each type).

## Use it

1. To export only some elements, select them, or open the view that shows them.
2. Open **File > Export** and choose **Database (SQLite)…**.
3. Set the options below and press **Export…**.

| Option | Choices |
|---|---|
| **Format** | **SQLite (.sqlite)** |
| **Column names** | stable keys with labels in the interface language, or **Stable keys only** |
| **Units** | **The project's (mm, m², m³)** or **SI units (m, m², m³, rad)** |
| **Content** | the tables to write; **Previews (PNG)** and **3D bounding boxes** are off at first |
| **Elements** | **Entire project**, **Selection only**, **Visible in active view** |

For example, the area of the rooms on each level:

```sql
SELECT l.name, SUM(r.area) FROM rooms r JOIN levels l ON l.id = r.level_id GROUP BY l.name;
```

## Limits

- The file is a snapshot: changes made in the database do not come back to the project.
- **Formulas (text and value)** has no effect yet: the `formula` column is always empty.
- Also always empty: `value_type` in `param_defs`, `label` in `categories`, `version` in `components`.
- The parameter keys are in Italian (for instance `Larghezza` for width), whatever the interface language. The `label` column
  gives the translated name.
- **Units** applies to the lengths among the parameters and to the room perimeters. Level elevations and bounding boxes are always
  in metres. Areas and volumes are always written as numbers in m² and m³, also when the project shows them in other units.
- Lengths of a project in feet or inches are not converted: the number stays in metres.
- **Elements** limits the elements, types, rooms and parameters. Materials, views, sheets and levels are always complete.
- The `location` column of `project` holds the building name from the project information, not coordinates.
- The preview is one picture of the whole model, not one per component.
- The tables have no primary keys or indexes. Add your own in a copy if you run heavy queries.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, its dialog, the tables and the two views |
| `src/sqlite.rs` | the writer of the SQLite file, with a small reader for the tests |
| `tests/export.rs` | a small project exported and read back, in project and SI units |
| `icons/` | the button's icon in each icon style |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

It uses none of the shared libraries. The BIMopen repository also tests the dialog and the file in the program.

## Licence

AGPL-3.0-or-later.
