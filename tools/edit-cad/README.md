<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Edit CAD

Edit an imported or linked DWG or DXF without leaving the project. The drawing opens in a 2D
environment with a dark background, a layer table and short typed commands; the model stays grey
underneath. A linked file is saved back, with a copy of the old one.

![A DXF drawing open in the editing environment](docs/drawing.webp)

## What it does

| Tab | Commands |
|---|---|
| **Draw** | **Line** `L`, **Polyline** `PL`, **Arc** `A`, **Circle** `C`, **Text** `T`, **Hatch** `H`, **Rectangle** `REC` |
| **Modify** | **Move** `M`, **Copy** `CO`, **Rotate** `RO`, **Mirror** `MI`, **Scale** `SC`, **Trim** `TR`, **Extend** `EX`, **Offset** `O`, **Break** `BR`, **Erase** `E`, **Stretch** `S` |
| **Clean** | **Purge unused** `RU`, **Merge layers** `UL`, **Delete duplicates** `DD`, **Flatten** `Z0`, **Join into polylines** `J`, **Texts** `TS`, **Explode blocks** `X`, **Align to project** `AL` |

Always at hand, whatever the tab:

| Panel | Commands |
|---|---|
| **Edit CAD** | **Finish edit**, **Cancel edit** |
| **Layer** | **Layer** `LA`, **Isolate**, **All on**, **Current from object** |
| **Properties** | **Properties**: colour, linetype and lineweight of the selection |
| **Utilities** | **Distance** `DI`, **ID point** `ID`, **Select all**, **Undo** `U`, **Redo** `R` |

The cleaning commands say how many objects they would change ("Objects involved") before you press
**Apply**.

| Command | Options |
|---|---|
| **Delete duplicates** | tolerance in mm (0.5) |
| **Join into polylines** | tolerance in cm (0.05), only lines of the same layer |
| **Flatten** | also blocks and texts |
| **Texts** | find, replace with, text height |
| **Merge layers** | layer to merge, target layer |
| **Align to project** | move X and Y, rotate |
| **Stretch** | the two corners of a window, move X and Y |

## Use it

1. Open a plan, a section or a detail view and select an imported or linked DWG or DXF.
2. In the contextual **Modify** tab click **Edit CAD**.
3. Draw, change and clean. Click a button or type its letters, such as `L` or `DD`.
4. Use the palette for layers and properties, described below.
5. Press **Finish edit** to keep the changes, or **Cancel edit** to drop them all.

**Finish edit** writes a linked file and keeps the old one beside it, with the extension `.bak`; then
the link is reloaded. An imported drawing changes inside the project only: no file is written.

| Key | Switches |
|---|---|
| F3 | snaps |
| F7 | grid |
| F8 | ortho |
| F9 | linear snap |
| F10 | angular snap |
| F11 | tracking |

## Properties

The palette has two views. **Layer** is a table with one row per layer:

- current, name, on, frozen, locked, colour, linetype, lineweight, plot, number of objects;
- filters by name and by *All*, *Used* or *Empty*;
- buttons: **New layer**, **Isolate** (then **End isolation**), **All on**, **Current from object**,
  **Select objects**, **Delete empty layers**.

**Properties** shows the selection's layer, colour, linetype and lineweight; the last three can also
follow the layer. With nothing selected it shows the drawing's units and counts.

| Property | Values |
|---|---|
| Linetype | Continuous, DASHED, CENTER |
| Lineweight | Default, 0.13, 0.18, 0.25, 0.35, 0.50 mm |

## Limits

- The drawing is rewritten from what was edited. Blocks come back as their objects, and polylines as
  separate lines, so the result of **Join into polylines** does not last beyond the edit.
- For the same reason **Explode blocks** has nothing left to do: the objects are already apart when
  the edit starts.
- Edited objects are 2D: their Z values and any 3D faces are not kept.
- Texts and fills keep their layer, but not a colour or a font of their own. New texts and hatches go
  on the first layer.
- Objects on hidden layers are not edited and stay as they were.
- **Properties**, **Select all** and **Select objects** work on lines and curves, not on texts or
  fills.
- **Stretch** moves the ends of straight lines, not arcs, circles or texts.
- Renaming a layer turns its name to upper case, with underscores for spaces.
- The `.bak` copy is replaced each time you finish an edit. Keep your own copy of important files.

## In the code

| File | Content |
|---|---|
| `src/lib.rs` | the commands, the editing mode with its tabs, keys and typed names |
| `src/clean.rs` | the cleaning commands and Stretch |
| `src/layers.rs` | the palette: layer table and properties |
| `icons/` | an icon for each command, and versions for the program's icon sets |
| `lang/` | the texts in 15 languages |
| `tests/clean.rs`, `tests/layers.rs` | tests of the cleaning commands and of the palette |

The drawing tools are the program's own; the plugin arranges them for CAD work.
`package.sh <output folder>` builds the plugin's folder. The build reads the plugin interface,
[`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

AGPL-3.0-or-later.
