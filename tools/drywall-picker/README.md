<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Drywall system picker

Choose a drywall system by what it has to do: sound reduction, fire resistance, height. The systems
that qualify are shown as cards, and the chosen one becomes the type of the selected walls.

It works with the *Drywall* plugin, which holds the systems and draws the walls.

![The drywall systems as cards](docs/systems.webp)

## What it does

- Filters the systems by category, sound reduction, fire resistance and height.
- Shows each system as a card, with a picture of its layers, the stud profile, the thickness, Rw,
  EI, weight and maximum height.
- Gives the system to every selected wall, and adds its wall type to the project if it is missing.

| Filter | Values |
|---|---|
| **Category** | *All*, *Partition*, *Counter-wall*, *Lining*, *Shaft* |
| **Rw ≥ (dB)** | minimum sound reduction |
| **EI ≥ (min)** | minimum fire resistance |
| **Height ≥ (m)** | minimum allowed wall height |

## Use it

1. Install both plugins, *Drywall* and *Drywall system picker*.
2. Select one or more walls. They need not be drywall yet.
3. In the contextual **Modify** tab, in the **Drywall (plugin)** panel, click **Drywall system**.
4. Set the filters and click a card.
5. Press **Apply**. The message says which system was given, and to how many walls.

If the chosen card no longer passes the filters, **Apply** takes the first system that does. If none
does, the dialog says "No system with these filters."

## Limits

- The systems are the 11 generic ones of the *Drywall* plugin. No manufacturer's catalogue is
  included.
- The performance values are indicative and each card is marked "not tested". They help to compare
  systems in the early stages of a project. They do not replace a test report.
- The filters look at each system as the catalogue has it, not as changed in the project's types.

## In the code

| File | Content |
|---|---|
| `src/lib.rs` | the command: filters, choice, preview, and giving the type to the walls |
| `lang/` | the plugin's name and description in 15 languages |

The systems, the cards, their pictures and the dialog come from the `drywall` crate, which this plugin
uses as a library, so both show the same numbers. The test, in `src/lib.rs`, covers the choice with
and without filters. `package.sh <output folder>` builds the plugin's folder. The build reads the
plugin interface, [`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

AGPL-3.0-or-later.
