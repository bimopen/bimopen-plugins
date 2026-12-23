<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# text-write

Writes the rows of a schedule as delimited text, such as CSV.

- `TextExport` holds the options: the delimiter, the qualifier, and whether all heading rows and the group rows are wanted.
- `TextExport::text(rows)` gives the whole text; `line` and `field` give a part of it.
- `Qualifier` says how texts are quoted: only when needed, always double, always single, or never.

The default is a semicolon, with quotes only when needed.

## Limits

- `all_headings` and `group_rows` are only carried here: the caller prepares the rows accordingly.
- With no qualifier, a delimiter inside a text is not protected.
- Lines end with a line feed, and no byte-order mark is written.

## Used by

`drawing-formats` for **Export Schedule**, and BIMopen's own schedules.

## Licence

AGPL-3.0-or-later.
