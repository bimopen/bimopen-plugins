<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# DWF markup

Closes the review loop on a DWFx: the comments and clouds drawn on an exported file come back into the project on their
own sheets and views, and can be written back into a copy of the file once edited.

## What it does

| Command | Result |
|---|---|
| **Import DWF markup** | each comment becomes a text note and each drawn mark a revision cloud, in the view or sheet of its page |
| **Save DWF markup** | the text notes and revision clouds of those views replace the markups in a copy of the DWFx |

Positions are converted between the page and the view, so a remark lands where the reviewer put it.

## Use it

1. Export the drawings: **File > Export > DWFx…**. This row comes from the `drawing-formats` plugin.
2. Have the file reviewed and marked up.
3. On the **Link and import** tab, panel **Markup DWF**, choose **Import DWF markup**, pick the reviewed file in **DWFx
   file** and press **OK**.
4. Work through the notes and clouds in the project: edit, move, add or delete them.
5. To send an answer, choose **Save DWF markup**, pick the same DWFx, press **OK** and save the copy.

## Formats and versions

The plugin works on `.dwfx` files exported by BIMopen. They hold a small list of pages and views that tells which page
belongs to which view, and at what scale. Markups are recognised as page layers (canvases) whose name begins with `Markup`.

## Limits

- A DWFx made by another program is refused, because it has no such list. So is the older `.dwf` format.
- Markups stored in any other way than a `Markup` layer on the page are not found.
- A drawn mark of any shape comes back as a rectangular cloud around it.
- Only the text and position of a comment are read: no colour, font, size, author, date or status.
- Importing the same file twice brings the markups in twice.
- **Save DWF markup** writes all the notes and clouds of the exported views, not only the ones that came from a review.
  The markups that were in the file are replaced.
- Saved clouds are plain outlines, using the first outline of each cloud. Saved comments carry no font, so how they are shown
  depends on the viewer.
- The markups refer to the views of the project that made the file. In another project they may land in the wrong view.

## In the code

| File | What it holds |
|---|---|
| `src/lib.rs` | the plugin, the reading of the markups and the writing back |
| `tests/markup.rs` | markups read from a small DWFx, edited, written back and read again |
| `lang/` | the texts in 15 languages |
| `package.sh` | builds the plugin and assembles its folder |

It uses none of the shared libraries; the files it reads are written by `drawing-formats`. The BIMopen repository also
tests the import from the ribbon.

## Licence

AGPL-3.0-or-later.
