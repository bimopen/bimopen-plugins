<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Vegetation

Plants, lawns, hedges, roads, paths, parking and grading for the site around a building. Plants
follow the project's date and latitude: they leaf out, flower, bear fruit, turn colour and drop
their leaves.

![A garden drawn with the plugin](docs/garden.webp)

## What it does

| Command | How it is placed | What you get |
|---|---|---|
| **Plant** | a click | a tree, shrub, palm, climber, grass, succulent or flower, chosen by type |
| **Lawn** | a sketched outline | ground with grass tufts, wildflowers, clover and worn patches |
| **Hedge** | a line, like a wall | a hedge of one of 20 looks, with a flat, rounded, cloud or informal top |
| **Road** | a line | carriageway, parking bays, verges, kerbs, sidewalks, lamps and rows of trees in pits |
| **Path** | a line | the same parts at the scale of a garden path or driveway |
| **Roadside Parking** | a line | a parking strip with its stalls marked: parallel, angled or herringbone |
| **Parking Area** | a sketched outline | a paved area with rows of stalls and aisles |
| **Grading** | a sketched outline | a flat area at a set elevation, with its paving |
| **Junction** | two or more selected roads | a junction of those roads, with an optional roundabout |
| **Wind** | an on/off button | plants sway in 3D views |

Elements work together:

- Plants keep clear of the building. A crown that would meet a wall, or a balcony above it, makes
  the plant smaller; a plant whose trunk would stand inside an element is not drawn.
- Hedges are cut where a wall crosses them and lowered under a slab.
- Grass does not grow on roads, paths, parking, floors and pads.
- A road that ends on another cuts its verges and sidewalks and turns the kerbs at the corners.
  A road that reaches a parking area stops at its edge.

### Plant types

83 types: 80 species and three varieties.

| Group | Types |
|---|---|
| Trees (35) | English oak, European beech, silver birch, small-leaved lime, London plane, field maple, red maple, horse chestnut, common ash, Lombardy poplar, weeping willow, ornamental cherry, ginkgo, walnut, common fig, hornbeam, jacaranda, orange, mandarin, apple, pear, plum, apricot, peach, persimmon, pomegranate, olive (also old gnarled and young), holm oak, cork oak, carob, lemon, southern magnolia, strawberry tree |
| Conifers (9) | European larch, Italian cypress (also clipped as a column), stone pine, Atlas cedar, Norway spruce, silver fir, Scots pine, yew |
| Palms and banana (6) | date, Canary Island, Mexican fan, dwarf fan and coconut palm, banana |
| Shrubs (10) | bay laurel, boxwood, oleander, photinia, pittosporum, hydrangea, shrub rose, viburnum, myrtle, rosemary |
| Hedge plants (3) | cherry laurel, privet, box |
| Climbers (5) | ivy, wisteria, bougainvillea, star jasmine, Virginia creeper |
| Grasses (5) | miscanthus, fountain grass, feather grass, blue fescue, pampas grass |
| Succulents (5) | agave, aloe, yucca, echeveria, cordyline |
| Flowers (5) | lavender, salvia, agapanthus, iris, daylily |

There are also 8 lawn types, 4 road types, 5 path types, 5 parking strips and 2 parking areas.

## Use it

1. Open the **Massing & site** tab and find the **Vegetation** panel.
2. Click **Plant**, choose a type in Properties, and click in the view.
3. For a road, path, hedge or roadside parking, click the points of the line and press Enter.
4. For a lawn, parking area or grading, sketch the outline, then **Finish Edit Mode**.
5. Select two or more roads and click **Junction** in the **Roads** panel. Set the lanes and the
   options, check the preview, and press **OK**. **Edit Junction…** opens it again.
6. To see another season, change the date in **Sun Settings**, or set **Season mode** to *Manual*
   on the element and choose the **Season**.

## Properties

| Element | Type | Instance |
|---|---|---|
| Plant | habit, mature height and crown spread, bark; leaf shape, margin, size, summer and autumn colours; flower shape, size, colour, months and density; fruit shape, size, count, colours, months and density | Height, Canopy radius, Rotation, Base Offset, Variation, Seed, Season mode, Season, Wind response, Flower density, Fruit density |
| Lawn | wide-blade share, blade width and height, density, wildflowers, clover, colour tint, dry colour | Density, Blade height, Worn / dry patches, Season mode, Season |
| Hedge | species (look), height, width, top shape, clipped, leaf density, flowers, fruit, evergreen, colours | Location Line, Width, Height, Base Offset, Top Offset, Seed, Season mode, Season |
| Road, Path | width, paving, parking bays, verge and its material, kerb, sidewalk and its paving, lamp and tree spacing, offset and arrangement, tree species, tree pits | Location Line, Grading (*Follow terrain*, *Flat at level*, *Sloped start → end*), Start elevation, End elevation |
| Roadside Parking | stall length and depth, angle, paving, marking colour, herringbone | |
| Parking Area | stall width and length, angle, aisle, paving, marking colour, elevation | |
| Grading | elevation, paving | |
| Junction | | lanes of the main and joining roads, roundabout, islands, left-turn lane, acceleration and deceleration lanes, pedestrian crossings |

**Seed** gives each plant its own shape, and the same seed gives the same shape each time.
**Variation** scatters its size. Pavings are asphalt, concrete, porphyry setts, gravel, stone slabs,
grass pavers and decking.

## Limits

- Seasons are computed from the date and the latitude, shifted by half a year in the southern
  hemisphere, and fade out toward the equator. Local climate and altitude do not count.
- Junction dimensions are fixed: 3.5 m lanes, 3 m special lanes, 6 m corners, 20 m tapers, and a
  roundabout of 26, 32 or 45 m. They are for layout, not a check against a road standard.
- Trees in road and path rows are 8 m high with a 4 m crown, whatever their species.
- Parking areas and gradings are flat. Pavings are plain colours, without a pattern.
- In elevations and sections, roads, paths, parking and hedges have a simplified outline.
- Hedges do not sway in the wind.

## In the code

| File | Content |
|---|---|
| `src/lib.rs` | the plugin's exports: geometry, materials and 2D symbols of each element |
| `src/manifest.rs`, `src/manifest.json`, `src/species.json` | commands, parameters, types and translations |
| `src/tree.rs`, `src/shape.rs` | plants and hedges: trunks, branches, crowns, flowers, fruit, symbols |
| `src/season.rs` | the state of a species on a day of the year at a latitude |
| `src/leaftex.rs`, `src/detail.rs` | leaf, bark and ground images, made by code |
| `src/lawn.rs`, `src/linear.rs`, `src/junction.rs` | lawns; roads, paths, hedges and parking; junctions |
| `src/clear.rs` | keeping plants and hedges clear of the building |
| `src/jsmath.rs` | a power function with reproducible rounding |
| `assets/`, `thumbs/`, `icons/`, `lang/` | textures, plant pictures, icons, name and description in 15 languages |

The tests are at the end of the source files. `package.sh <output folder>` builds the plugin's
folder. The build reads the plugin interface, [`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

AGPL-3.0-or-later. The textures in `assets/` are CC0 1.0, from ambientCG and Poly Haven: each file
and its source are listed in [`assets/ATTRIBUTION.md`](assets/ATTRIBUTION.md).
