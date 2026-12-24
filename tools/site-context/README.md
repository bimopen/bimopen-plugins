<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Site context

Brings the surroundings of the project into the model: the buildings and roads around its location,
read from OpenStreetMap. Useful for a first massing study, a shadow check or a site plan with its
neighbours.

![Buildings and roads around a project](docs/surroundings.webp)

*Map data © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors.*

## What it does

- Buildings become masses, as tall as OpenStreetMap says.
- Roads become floors, as wide as their class. The pieces OpenStreetMap splits a street into are
  joined where they have the same width.
- Everything is placed around the project's origin, which stands for the project's location.
- Masses are switched on in the view, so the buildings show at once.
- Each building's name carries the attribution "© OpenStreetMap contributors", which is also shown
  when the command ends.
- The download runs in the background.

### Heights and widths

| Element | Value used, in order |
|---|---|
| Building height | the `height` tag; 3 m for each of `building:levels`; 6 m |
| Road width | the `width` tag; else by class, below |

| OpenStreetMap class | Width |
|---|---|
| motorway, trunk, primary | 10 m |
| secondary, tertiary | 8 m |
| residential, unclassified, living street | 6 m |
| service | 4 m |
| footway, path, cycleway, pedestrian, steps | 2 m |
| any other | 5 m |

## Use it

1. Open the **Massing & site** tab and click **Surrounding context** in the **Site** panel, next to
   **Building pad**.
2. Check the location shown in the dialog. **Location…** opens the sun settings, where it is set.
3. Set the **Radius** in metres: 200 to start with, from 10 to 2000.
4. Leave **Source (optional)** empty to ask OpenStreetMap, or give a file or a URL with a saved
   Overpass answer in JSON.
5. Press **OK**. The status line says how many buildings and roads were added.

## What is sent

With **Source** empty, the project's latitude and longitude and the radius are sent to a public
Overpass server. Two are tried in turn, until one answers:

- `overpass-api.de`
- `overpass.kumi.systems`

The request holds nothing else of the project. To send nothing, use a saved file as the source.

## Limits

- A project without a location (0, 0) is refused, unless a source is given.
- A saved answer is still placed around the project's location: set the place the data are about.
- Only OpenStreetMap *ways* are read. Buildings mapped as relations, as many with a courtyard are,
  are missing.
- Buildings are plain extrusions: no roofs, no parts of different height.
- The ground is flat: terrain heights are not read.
- North is the project's Y axis: a true north angle is not applied.
- Roads are cut at the last point of their line inside the radius. A road that crosses the circle
  without a point inside it is left out. Buildings are kept whole.
- Running the command again adds the elements again; it does not update the first ones.
- The result is as complete and exact as OpenStreetMap is in that place.

## In the code

| File | Content |
|---|---|
| `src/lib.rs` | the query, the reading of the answer, buildings and roads, the command and its dialog |
| `lang/` | the texts in 15 languages |
| `tests/osm-sample.json` | a small answer for the tests |
| `tests/osm-cagliari.json` | a real answer, 150 m around a point in Cagliari |

The tests, in `src/lib.rs`, turn both answers into buildings and roads and check the attribution,
the cut at the radius and the encoding of the query. `package.sh <output folder>` builds the
plugin's folder. The build reads the plugin interface, [`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

The code is AGPL-3.0-or-later.

Map data are © OpenStreetMap contributors, under the
[Open Database License](https://www.openstreetmap.org/copyright). This covers the data the plugin
downloads and the answer recorded in `tests/osm-cagliari.json`, whose header says so. Keep the
attribution on drawings and images made with them.
