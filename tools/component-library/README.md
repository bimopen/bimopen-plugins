<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

# Component library

Browse a catalogue of parametric components, look at them in 3D, and load the type you need into the
project, ready to place.

## What it does

- Shows the catalogue as cards, each with a picture, its category and its number of types.
- Searches names, categories, types and keywords. The keywords are in several languages, so you can
  search in yours.
- Filters by category and by author, with the number of components in each.
- Sorts by name, category or number of types.
- Shows the chosen component in detail: a 3D preview you can orbit, pan and zoom, its plan symbol,
  and its types with their width, depth and height.
- Downloads a component only when you load it, in the language of the interface where the catalogue
  has it, and keeps the file on your computer.
- Asks what to overwrite when you load again a component already loaded.

## Use it

1. Open the **Link and import** tab and click **Component library**, next to **Load component**.
2. Choose the source at the top: **BIMopen catalogue** or **My folders**.
3. Type in **Search component or type (any language)**, or click a category or an author on the left.
4. Click a card, then a type in the column on the right.
5. Press **Load into project**. The **Component** tool starts with that type: click in the view to
   place it.

If the component was already loaded, choose **Overwrite the existing version** or **Overwrite the
existing version and its parameter values**.

| Part of the dialog | What it shows |
|---|---|
| Left | categories and authors, with counts; **Refresh** for the catalogue |
| Middle | the cards; "✓ in project" on those already loaded |
| Right | the 3D preview, the name, the **Plan symbol**, the types |
| Bottom | the file, and whether it is already in the project |

## The catalogue

A catalogue is a folder or a web address with a `catalog.json` and the component files (`.bco`) it
names. The public address in the code is `https://bimopen.it/`. To use your own, set the environment
variable `BIMOPEN_CATALOG` to its folder or address before starting the program.

For each component, `catalog.json` gives:

| Field | Meaning |
|---|---|
| `id`, `name`, `family` | its identifier, its full name and the name on the card |
| `categoryName`, `manufacturer` | the category and the author |
| `file`, `files` | the component file, and one for each language |
| `types` | name, `width`, `depth` and `height` in metres; `parts`, the coloured triangles of the picture |
| `keywords` | search words, by language |

## Limits

- The catalogue needs a network connection, unless it is a local folder.
- The 3D preview appears only when the component's file is on your computer: after it was downloaded
  once, or from a local catalogue. Until then you see the picture and the plan symbol.
- **My folders** lists the catalogue's components you have downloaded or loaded. **Add folder…** adds
  a name to the list, but the files in that folder are not read yet.
- **Refresh** shows the number of components, but does not read the catalogue again: that happens
  when the plugin is loaded again.
- "✓ in project" covers the components loaded with this plugin since it started, not those already
  in the file.
- The pictures and the plan symbol are those of the component's first type.

## In the code

| File | Content |
|---|---|
| `src/lib.rs` | reading the catalogue, search and filters, the dialog, loading a type |
| `src/library_keywords.json` | what common objects are called in 15 languages, for the search |
| `src/translations.json` | the dialog's texts in the other languages |
| `lang/` | the plugin's name and description in 15 languages |
| `icons/` | the button's icon, for the program's icon sets |

The tests, in `src/lib.rs`, cover the search in several languages, the filters, the sorting, **My
folders** and the overwrite question. `package.sh <output folder>` builds the plugin's folder. The
build reads the plugin interface, [`plugin.wit`](../../crates/plugin/api/wit/plugin.wit).

## Licence

The code is AGPL-3.0-or-later. The components of a catalogue are not part of this plugin.
