// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Vector PDF, written directly (PDF 1.4, uncompressed): pages of paths, fills and raster
//! images in paper metres (origin bottom-left, y up).

use bimopen_geom::V2;
use std::fmt::Write as _;

/// Points per metre of paper.
pub const PT_PER_M: f64 = 1000.0 / 25.4 * 72.0;
/// A page.
pub struct Page {
    pub width_mm: f64,
    pub height_mm: f64,
    content: String,
    /// Raster images drawn on the page: width, height, RGB samples.
    images: Vec<(u32, u32, Vec<u8>)>,
}

/// A number as PDF writes it.
pub fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

impl Page {
    pub fn new(width_mm: f64, height_mm: f64) -> Self {
        Self { width_mm, height_mm, content: String::from("1 J 1 j\n"), images: Vec::new() }
    }

    fn pt(p: V2) -> String {
        format!("{} {}", n(p.x * PT_PER_M), n(p.y * PT_PER_M))
    }

    /// A path through `pts`, closed or not (stroke or fill it after).
    pub fn path(&mut self, pts: &[V2], close: bool) {
        for (i, p) in pts.iter().enumerate() {
            let _ = writeln!(self.content, "{} {}", Self::pt(*p), if i == 0 { "m" } else { "l" });
        }
        if close {
            self.content.push_str("h\n");
        }
    }

    /// Raw content operators.
    pub fn op(&mut self, s: &str) {
        self.content.push_str(s);
    }

    /// Draws a raster image (RGB samples, `w` × `h`) over the rectangle `lo`–`hi` (paper
    /// metres).
    pub fn image(&mut self, w: u32, h: u32, rgb: Vec<u8>, lo: V2, hi: V2) {
        let k = self.images.len();
        let size = hi - lo;
        let _ = writeln!(self.content, "q {} 0 0 {} {} cm /Im{k} Do Q", n(size.x * PT_PER_M), n(size.y * PT_PER_M), Self::pt(lo));
        self.images.push((w, h, rgb));
    }
}

/// A PDF string: plain when ASCII, otherwise UTF-16 with its byte-order mark.
fn pdf_string(s: &str) -> String {
    if s.is_ascii() {
        format!("({})", s.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)"))
    } else {
        let mut hex = String::from("<FEFF");
        for u in s.encode_utf16() {
            let _ = write!(hex, "{u:04X}");
        }
        hex + ">"
    }
}

/// The PDF file of `pages`.
pub fn document(pages: &[Page], title: &str) -> Vec<u8> {
    let mut objects: Vec<String> = Vec::new();
    // 1 catalog, 2 page tree, 3 info, then a page and its content per page, then the images.
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 4 + 2 * i)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
    objects.push(format!("<< /Title {} /Producer (BIMopen) >>", pdf_string(title)));
    let mut images: Vec<Vec<u8>> = Vec::new();
    let first_image = 4 + 2 * pages.len();
    for (i, p) in pages.iter().enumerate() {
        let (w, h) = (p.width_mm / 25.4 * 72.0, p.height_mm / 25.4 * 72.0);
        let xobjects: Vec<String> = (0..p.images.len()).map(|k| format!("/Im{k} {} 0 R", first_image + images.len() + k)).collect();
        let resources = if xobjects.is_empty() { "<< >>".to_string() } else { format!("<< /XObject << {} >> >>", xobjects.join(" ")) };
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents {} 0 R /Resources {resources} >>", n(w), n(h), 5 + 2 * i));
        objects.push(format!("<< /Length {} >>\nstream\n{}endstream", p.content.len(), p.content));
        for (iw, ih, rgb) in &p.images {
            let data = run_length(rgb);
            let mut obj = format!(
                "<< /Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /RunLengthDecode /Length {} >>\nstream\n",
                data.len()
            )
            .into_bytes();
            obj.extend(data);
            obj.extend(b"\nendstream");
            images.push(obj);
        }
    }
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).into_bytes());
    }
    for (k, o) in images.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", first_image + k).into_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let total = objects.len() + images.len();
    let mut tail = String::new();
    let xref = out.len();
    let _ = write!(tail, "xref\n0 {}\n0000000000 65535 f \n", total + 1);
    for o in offsets {
        let _ = writeln!(tail, "{o:010} 00000 n ");
    }
    let _ = write!(tail, "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", total + 1);
    out.extend(tail.into_bytes());
    out
}

/// PDF's RunLengthDecode: runs of a repeated byte (drawings are mostly paper) and literal
/// stretches, ended by 128.
fn run_length(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4);
    let mut i = 0;
    while i < data.len() {
        let mut run = 1;
        while i + run < data.len() && run < 128 && data[i + run] == data[i] {
            run += 1;
        }
        if run >= 2 {
            out.push((257 - run) as u8);
            out.push(data[i]);
            i += run;
            continue;
        }
        let start = i;
        let mut len = 0;
        while i < data.len() && len < 128 && !(i + 1 < data.len() && data[i + 1] == data[i]) {
            i += 1;
            len += 1;
        }
        if len == 0 {
            i += 1;
            len = 1;
        }
        out.push((len - 1) as u8);
        out.extend_from_slice(&data[start..start + len]);
    }
    out.push(128);
    out
}

