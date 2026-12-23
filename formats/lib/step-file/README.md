<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# step-file

Reads STEP text files (ISO 10303-21), the form in which both IFC and STEP models are written.

- `Step::index(bytes)` lists the entities of a file; `len`, `ids`, `class` and `of_class` look through them.
- `Step::get(id)` reads one entity's class and values; `ref_arg` follows one reference quickly.
- `Arg` is a value: reference, text, number, enumeration, list, typed value or nothing.
- `encode(text)` writes a STEP string, and `guid(value)` an IFC GlobalId.

Values are read only when asked for, which keeps memory low on large files.

## Limits

- Files up to 4 GB.
- Entities made of several classes at once are left out.
- Lists nested too deep are refused.
- It knows the syntax only: the meaning of the entities, and their geometry, are up to the caller.

## Used by

`ifc-format` for all its reading and for encoding text, and `mesh-formats` for faceted STEP solids. Tests are in `src/lib.rs`.

## Licence

AGPL-3.0-or-later.
