<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# cad-layers

Gives each category of the model its CAD layer name.

- `cad_layer(...)`: the layer of a drawn item, from the project's own export layers if set, else from its category. Cut
  and projection lines can have layers of their own.
- `aia_layer(key, label)`: the usual AIA name of a category, such as `A-WALL` or `S-COLS`.
- `LayerStandard`: AIA, ISO 13567 or BS 1192 names (`parse`, `layer`).
- `ascii_layer(label)`: any name in capital letters and digits, safe for a layer.

## Limits

- ISO 13567 and BS 1192 names are derived from the AIA name, with a fixed presentation field.
- A category with no AIA name takes its label in the interface language, so its layer changes with the language.
- `ascii_layer` keeps the common Italian accented vowels as plain letters; other letters become `-`.

## Used by

`drawing-formats`, `dxf-write` and `cad-formats`.

## Licence

AGPL-3.0-or-later.
