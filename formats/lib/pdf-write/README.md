<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# pdf-write

Writes vector PDF files, version 1.4.

- `Page::new(width_mm, height_mm)` starts a page.
- `Page::path` adds a line or an outline, `Page::image` a picture, `Page::op` any other drawing instruction. Positions are
  in metres on the paper, from the bottom left corner.
- `document(pages, title)` gives the finished file.
- `n(value)` writes a number the PDF way, and `PT_PER_M` converts metres to PDF points.

## Limits

- No text or fonts: callers draw letters as outlines, so the text of the file cannot be searched.
- Drawing instructions are not compressed; pictures use simple run-length compression.
- RGB colours only. No links, bookmarks, PDF layers or encryption.

## Used by

`drawing-formats` for PDF and Print, and BIMopen's own PDF drawing.

## Licence

AGPL-3.0-or-later.
