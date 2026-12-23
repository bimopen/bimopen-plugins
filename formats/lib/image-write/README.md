<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# image-write

Writes image files from pixels.

| Function | File |
|---|---|
| `png_rgba(w, h, rgba)` | PNG with transparency |
| `jpeg(w, h, rgb, quality)` | baseline JPEG, quality 1 to 100, full colour resolution |
| `bmp(w, h, rgb)` | 24-bit BMP |
| `tiff(w, h, rgb)` | uncompressed RGB TIFF |

Rows go from top to bottom.

## Limits

- It writes only: no image is read.
- 8 bits per channel; transparency only in PNG, whose pixels must be premultiplied by their opacity.
- No resolution setting, colour profile or other metadata can be passed.

## Used by

`drawing-formats` for **Export Image**, and BIMopen's own rendering. A test of the file headers is in `src/lib.rs`.

## Licence

AGPL-3.0-or-later.
