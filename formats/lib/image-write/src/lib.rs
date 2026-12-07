// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Raster image files from pixels: PNG, BMP (24-bit), TIFF (baseline, uncompressed RGB) and
//! JPEG (baseline, 4:4:4), for «Export Image».

/// A 24-bit Windows bitmap.
pub fn bmp(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut out = Vec::with_capacity(size as usize);
    out.extend(b"BM");
    out.extend(size.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(54u32.to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend((h as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(24u16.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((row * h).to_le_bytes());
    out.extend(2835u32.to_le_bytes());
    out.extend(2835u32.to_le_bytes());
    out.extend([0u8; 8]);
    // Rows bottom-up, BGR, padded to four bytes.
    for y in (0..h).rev() {
        let line = &rgb[(y * w * 3) as usize..((y + 1) * w * 3) as usize];
        for p in line.chunks(3) {
            out.extend([p[2], p[1], p[0]]);
        }
        out.extend(std::iter::repeat_n(0u8, (row - w * 3) as usize));
    }
    out
}

/// A baseline TIFF: one strip of uncompressed RGB.
pub fn tiff(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(b"II*\0");
    let data_at = 8u32;
    let data_len = w * h * 3;
    let ifd_at = data_at + data_len + (data_len & 1);
    out.extend(ifd_at.to_le_bytes());
    out.extend(&rgb[..data_len as usize]);
    if data_len & 1 == 1 {
        out.push(0);
    }
    // Entries: tag, type (3 short, 4 long), count, value.
    let bits_at = ifd_at + 2 + 11 * 12 + 4;
    let entries: [(u16, u16, u32, u32); 11] = [
        (256, 4, 1, w),
        (257, 4, 1, h),
        (258, 3, 3, bits_at),
        (259, 3, 1, 1),
        (262, 3, 1, 2),
        (273, 4, 1, data_at),
        (277, 3, 1, 3),
        (278, 4, 1, h),
        (279, 4, 1, data_len),
        (284, 3, 1, 1),
        (296, 3, 1, 1),
    ];
    out.extend((entries.len() as u16).to_le_bytes());
    for (tag, ty, count, value) in entries {
        out.extend(tag.to_le_bytes());
        out.extend(ty.to_le_bytes());
        out.extend(count.to_le_bytes());
        if ty == 3 && count == 1 {
            out.extend((value as u16).to_le_bytes());
            out.extend([0u8; 2]);
        } else {
            out.extend(value.to_le_bytes());
        }
    }
    out.extend(0u32.to_le_bytes());
    for _ in 0..3 {
        out.extend(8u16.to_le_bytes());
    }
    out
}

// ---- JPEG -------------------------------------------------------------------------------------

const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29,
    22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
const LUMA_Q: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109,
    103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];
const CHROMA_Q: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
];
// The standard Huffman tables (ITU T.81, K.3): code counts by length, then the values.
const DC_LUMA: ([u8; 16], &[u8]) = ([0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
const DC_CHROMA: ([u8; 16], &[u8]) = ([0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
const AC_LUMA: ([u8; 16], &[u8]) = (
    [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d],
    &[
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23,
        0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a,
        0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94,
        0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2,
        0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8,
        0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
);
const AC_CHROMA: ([u8; 16], &[u8]) = (
    [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77],
    &[
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1,
        0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28,
        0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63,
        0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92,
        0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9,
        0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7,
        0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ],
);

/// The code and length of each value of a Huffman table.
fn codes(t: &([u8; 16], &[u8])) -> [(u16, u8); 256] {
    let mut out = [(0u16, 0u8); 256];
    let (mut code, mut k) = (0u16, 0usize);
    for (len, &n) in t.0.iter().enumerate() {
        for _ in 0..n {
            out[t.1[k] as usize] = (code, len as u8 + 1);
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    out
}

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, code: u16, len: u8) {
        self.acc = (self.acc << len) | code as u32;
        self.n += len as u32;
        while self.n >= 8 {
            let b = (self.acc >> (self.n - 8)) as u8;
            self.out.push(b);
            if b == 0xff {
                self.out.push(0);
            }
            self.n -= 8;
        }
        self.acc &= (1 << self.n) - 1;
    }
    fn flush(&mut self) {
        if self.n > 0 {
            let pad = 8 - self.n as u8;
            self.put((1 << pad) - 1, pad);
        }
    }
}

/// The bits of a coefficient: its size category and the value's bits.
fn category(v: i32) -> (u8, u16) {
    let a = v.unsigned_abs();
    let size = 32 - a.leading_zeros();
    let bits = if v < 0 { (v - 1) as u32 & ((1 << size) - 1) } else { v as u32 };
    (size as u8, bits as u16)
}

fn quant(base: &[u8; 64], quality: u8) -> [u8; 64] {
    let q = quality.clamp(1, 100) as i32;
    let s = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let mut out = [0u8; 64];
    for (o, b) in out.iter_mut().zip(base) {
        *o = ((*b as i32 * s + 50) / 100).clamp(1, 255) as u8;
    }
    out
}

/// A baseline JPEG (YCbCr, no subsampling) at `quality` (1–100).
pub fn jpeg(w: u32, h: u32, rgb: &[u8], quality: u8) -> Vec<u8> {
    let (ql, qc) = (quant(&LUMA_Q, quality), quant(&CHROMA_Q, quality));
    let mut out = vec![0xff, 0xd8, 0xff, 0xe0, 0, 16, b'J', b'F', b'I', b'F', 0, 1, 1, 0, 0, 1, 0, 1, 0, 0];
    for (id, q) in [(0u8, &ql), (1u8, &qc)] {
        out.extend([0xff, 0xdb, 0, 67, id]);
        out.extend(ZIGZAG.iter().map(|&z| q[z]));
    }
    out.extend([0xff, 0xc0, 0, 17, 8, (h >> 8) as u8, h as u8, (w >> 8) as u8, w as u8, 3, 1, 0x11, 0, 2, 0x11, 1, 3, 0x11, 1]);
    for (class_id, t) in [(0x00u8, &DC_LUMA), (0x10, &AC_LUMA), (0x01, &DC_CHROMA), (0x11, &AC_CHROMA)] {
        let len = 2 + 1 + 16 + t.1.len();
        out.extend([0xff, 0xc4, (len >> 8) as u8, len as u8, class_id]);
        out.extend(t.0);
        out.extend(t.1);
    }
    out.extend([0xff, 0xda, 0, 12, 3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);
    let (dcl, acl, dcc, acc) = (codes(&DC_LUMA), codes(&AC_LUMA), codes(&DC_CHROMA), codes(&AC_CHROMA));
    let mut bits = Bits { out: Vec::new(), acc: 0, n: 0 };
    let mut prev = [0i32; 3];
    // The cosines of the 8-point DCT.
    let mut cos = [[0f32; 8]; 8];
    for (x, row) in cos.iter_mut().enumerate() {
        for (u, c) in row.iter_mut().enumerate() {
            *c = (((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI) / 16.0).cos();
        }
    }
    for by in (0..h).step_by(8) {
        for bx in (0..w).step_by(8) {
            let mut blocks = [[0f32; 64]; 3];
            for y in 0..8 {
                for x in 0..8 {
                    let (px, py) = ((bx + x).min(w - 1), (by + y).min(h - 1));
                    let i = ((py * w + px) * 3) as usize;
                    let (r, g, b) = (rgb[i] as f32, rgb[i + 1] as f32, rgb[i + 2] as f32);
                    let k = (y * 8 + x) as usize;
                    blocks[0][k] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                    blocks[1][k] = -0.168_736 * r - 0.331_264 * g + 0.5 * b;
                    blocks[2][k] = 0.5 * r - 0.418_688 * g - 0.081_312 * b;
                }
            }
            for (c, block) in blocks.iter().enumerate() {
                let q = if c == 0 { &ql } else { &qc };
                let mut coef = [0i32; 64];
                // Separable: down the columns, then along the rows.
                let mut cols = [0f32; 64];
                for v in 0..8 {
                    for x in 0..8 {
                        cols[v * 8 + x] = (0..8).map(|y| block[y * 8 + x] * cos[y][v]).sum();
                    }
                }
                for v in 0..8 {
                    for u in 0..8 {
                        let s: f32 = (0..8).map(|x| cols[v * 8 + x] * cos[x][u]).sum();
                        let (cu, cv) = (if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 }, if v == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 });
                        let d = 0.25 * cu * cv * s;
                        coef[v * 8 + u] = (d / q[v * 8 + u] as f32).round() as i32;
                    }
                }
                let (dc, ac) = if c == 0 { (&dcl, &acl) } else { (&dcc, &acc) };
                let diff = coef[0] - prev[c];
                prev[c] = coef[0];
                let (size, v) = category(diff);
                bits.put(dc[size as usize].0, dc[size as usize].1);
                if size > 0 {
                    bits.put(v, size);
                }
                let mut run = 0;
                for &z in &ZIGZAG[1..] {
                    let x = coef[z];
                    if x == 0 {
                        run += 1;
                        continue;
                    }
                    while run > 15 {
                        bits.put(ac[0xf0].0, ac[0xf0].1);
                        run -= 16;
                    }
                    let (size, v) = category(x);
                    let sym = (run << 4) as usize | size as usize;
                    bits.put(ac[sym].0, ac[sym].1);
                    bits.put(v, size);
                    run = 0;
                }
                if run > 0 {
                    bits.put(ac[0].0, ac[0].1);
                }
            }
        }
    }
    bits.flush();
    out.extend(bits.out);
    out.extend([0xff, 0xd9]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_have_their_headers() {
        let rgb: Vec<u8> = (0..10 * 7).flat_map(|i| [(i * 3) as u8, 128, 255 - i as u8]).collect();
        let b = bmp(10, 7, &rgb);
        assert!(b.starts_with(b"BM") && b.len() == 54 + 32 * 7);
        let t = tiff(10, 7, &rgb);
        assert!(t.starts_with(b"II*\0"));
        let j = jpeg(10, 7, &rgb, 90);
        assert!(j.starts_with(&[0xff, 0xd8]) && j.ends_with(&[0xff, 0xd9]));
    }
}

/// A PNG of RGBA pixels (`w × h`, rows top to bottom, premultiplied as tiny-skia keeps them).
pub fn png_rgba(w: u32, h: u32, rgba: Vec<u8>) -> Result<Vec<u8>, String> {
    let size = tiny_skia::IntSize::from_wh(w, h).ok_or("empty image")?;
    tiny_skia::Pixmap::from_vec(rgba, size).ok_or("wrong size")?.encode_png().map_err(|e| e.to_string())
}
