// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A minimal SQLite 3 file writer: tables of rows (rowid tables, no indexes) and views, written
//! once in one pass. Any SQLite tool opens the result; nothing here reads or updates a file.

/// A value of a column.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// `NULL`.
    Null,
    /// An integer.
    Int(i64),
    /// A floating-point number.
    Real(f64),
    /// UTF-8 text.
    Text(String),
    /// Bytes.
    Blob(Vec<u8>),
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Cell::Text(s.to_string())
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Cell::Text(s)
    }
}
impl From<i64> for Cell {
    fn from(v: i64) -> Self {
        Cell::Int(v)
    }
}
impl From<f64> for Cell {
    fn from(v: f64) -> Self {
        Cell::Real(v)
    }
}
impl<T: Into<Cell>> From<Option<T>> for Cell {
    fn from(v: Option<T>) -> Self {
        v.map_or(Cell::Null, Into::into)
    }
}

/// A table: its name, its `CREATE TABLE` statement (no `PRIMARY KEY` or `UNIQUE`: no index is
/// written) and its rows (rowids 1, 2, …).
pub struct Table {
    /// Its name.
    pub name: String,
    /// Its `CREATE TABLE` statement.
    pub sql: String,
    /// Its rows.
    pub rows: Vec<Vec<Cell>>,
}

/// The page size of the files written.
pub const PAGE: usize = 4096;

fn varint(out: &mut Vec<u8>, v: u64) {
    if v > 0x00ff_ffff_ffff_ffff {
        let mut b = [0u8; 9];
        b[8] = v as u8;
        let mut x = v >> 8;
        for i in (0..8).rev() {
            b[i] = (x as u8 & 0x7f) | 0x80;
            x >>= 7;
        }
        out.extend_from_slice(&b);
        return;
    }
    let mut tmp = Vec::with_capacity(9);
    let mut x = v;
    loop {
        tmp.push((x & 0x7f) as u8);
        x >>= 7;
        if x == 0 {
            break;
        }
    }
    for (i, b) in tmp.iter().rev().enumerate() {
        out.push(if i + 1 < tmp.len() { b | 0x80 } else { *b });
    }
}

/// A row as a record: the header of serial types, then the values.
pub fn record(row: &[Cell]) -> Vec<u8> {
    let mut types = Vec::new();
    let mut body = Vec::new();
    for c in row {
        match c {
            Cell::Null => varint(&mut types, 0),
            Cell::Int(0) => varint(&mut types, 8),
            Cell::Int(1) => varint(&mut types, 9),
            Cell::Int(v) => {
                varint(&mut types, 6);
                body.extend_from_slice(&v.to_be_bytes());
            }
            Cell::Real(v) => {
                varint(&mut types, 7);
                body.extend_from_slice(&v.to_be_bytes());
            }
            Cell::Text(s) => {
                varint(&mut types, 2 * s.len() as u64 + 13);
                body.extend_from_slice(s.as_bytes());
            }
            Cell::Blob(b) => {
                varint(&mut types, 2 * b.len() as u64 + 12);
                body.extend_from_slice(b);
            }
        }
    }
    // The header's size counts itself (one byte, or two past 127).
    let mut n = types.len() + 1;
    let mut size = Vec::new();
    varint(&mut size, n as u64);
    if size.len() > 1 {
        n = types.len() + 2;
        size.clear();
        varint(&mut size, n as u64);
    }
    let mut out = size;
    out.extend(types);
    out.extend(body);
    out
}

/// The pages of the file being written, page 1 first (left for the schema's root).
struct Pages(Vec<Vec<u8>>);

impl Pages {
    fn add(&mut self, page: Vec<u8>) -> u32 {
        self.0.push(page);
        self.0.len() as u32
    }
    fn reserve(&mut self) -> u32 {
        self.add(vec![0; PAGE])
    }
}

/// A leaf cell: the payload's local part, its overflow chain written to `pages`.
fn leaf_cell(pages: &mut Pages, rowid: i64, payload: &[u8]) -> Vec<u8> {
    let u = PAGE;
    let x = u - 35;
    let p = payload.len();
    let mut cell = Vec::new();
    varint(&mut cell, p as u64);
    varint(&mut cell, rowid as u64);
    if p <= x {
        cell.extend_from_slice(payload);
        return cell;
    }
    let m = (u - 12) * 32 / 255 - 23;
    let k = m + (p - m) % (u - 4);
    let local = if k <= x { k } else { m };
    cell.extend_from_slice(&payload[..local]);
    // The rest in pages of 4 bytes of link and U − 4 of data, written last to first.
    let chunks: Vec<&[u8]> = payload[local..].chunks(u - 4).collect();
    let mut next = 0u32;
    for c in chunks.iter().rev() {
        let mut page = vec![0u8; PAGE];
        page[..4].copy_from_slice(&next.to_be_bytes());
        page[4..4 + c.len()].copy_from_slice(c);
        next = pages.add(page);
    }
    cell.extend_from_slice(&next.to_be_bytes());
    cell
}

/// A b-tree page of `kind` (0x0D leaf, 0x05 interior) holding `cells`, `start` bytes in (100 on
/// page 1), the rightmost child for an interior page.
fn page(kind: u8, cells: &[Vec<u8>], start: usize, right: Option<u32>) -> Vec<u8> {
    let mut p = vec![0u8; PAGE];
    let head = if right.is_some() { 12 } else { 8 };
    let mut end = PAGE;
    let mut ptrs = Vec::new();
    for c in cells {
        end -= c.len();
        p[end..end + c.len()].copy_from_slice(c);
        ptrs.push(end as u16);
    }
    p[start] = kind;
    p[start + 3..start + 5].copy_from_slice(&(cells.len() as u16).to_be_bytes());
    p[start + 5..start + 7].copy_from_slice(&((end % 65536) as u16).to_be_bytes());
    if let Some(r) = right {
        p[start + 8..start + 12].copy_from_slice(&r.to_be_bytes());
    }
    for (i, ptr) in ptrs.iter().enumerate() {
        let at = start + head + 2 * i;
        p[at..at + 2].copy_from_slice(&ptr.to_be_bytes());
    }
    p
}

/// Splits cells into pages that fit (`room` bytes for the first, which may be page 1).
fn fill(cells: Vec<(i64, Vec<u8>)>, head: usize, room_first: usize) -> Vec<Vec<(i64, Vec<u8>)>> {
    let mut out: Vec<Vec<(i64, Vec<u8>)>> = vec![Vec::new()];
    let mut used = head;
    for c in cells {
        let room = if out.len() == 1 { room_first } else { PAGE };
        if used + c.1.len() + 2 > room && !out.last().is_some_and(Vec::is_empty) {
            out.push(Vec::new());
            used = head;
        }
        used += c.1.len() + 2;
        out.last_mut().expect("one").push(c);
    }
    out
}

/// Writes the b-tree of `rows` and returns its root page; `root` puts the root on that page
/// (page 1, 100 bytes in, for the schema).
fn tree(pages: &mut Pages, rows: &[Vec<u8>], root: Option<u32>) -> u32 {
    let start = |pg: u32| if pg == 1 { 100 } else { 0 };
    let cells: Vec<(i64, Vec<u8>)> = rows.iter().enumerate().map(|(i, r)| (i as i64 + 1, leaf_cell(pages, i as i64 + 1, r))).collect();
    let root_room = root.map_or(PAGE, |r| PAGE - start(r));
    // The leaves; if they fit on the root's page, that is the whole tree.
    let leaves = fill(cells.clone(), 8, root_room);
    if leaves.len() == 1 {
        let at = root.unwrap_or_else(|| pages.reserve());
        let cells: Vec<Vec<u8>> = leaves[0].iter().map(|c| c.1.clone()).collect();
        pages.0[at as usize - 1] = page(0x0D, &cells, start(at), None);
        return at;
    }
    let leaves = fill(cells, 8, PAGE);
    let mut level: Vec<(i64, u32)> = Vec::new();
    for l in &leaves {
        let cells: Vec<Vec<u8>> = l.iter().map(|c| c.1.clone()).collect();
        let at = pages.add(page(0x0D, &cells, 0, None));
        level.push((l.last().expect("not empty").0, at));
    }
    // Interior levels until one page holds them.
    loop {
        let cells: Vec<(i64, Vec<u8>)> = level
            .iter()
            .map(|(key, child)| {
                let mut c = child.to_be_bytes().to_vec();
                varint(&mut c, *key as u64);
                (*key, c)
            })
            .collect();
        let groups = fill(cells.clone(), 12, root_room);
        if groups.len() == 1 {
            let at = root.unwrap_or_else(|| pages.reserve());
            let (last, rest) = level.split_last().expect("children");
            let cells: Vec<Vec<u8>> = cells[..rest.len()].iter().map(|c| c.1.clone()).collect();
            pages.0[at as usize - 1] = page(0x05, &cells, start(at), Some(last.1));
            return at;
        }
        let groups = fill(cells, 12, PAGE);
        let mut next = Vec::new();
        let mut i = 0;
        for g in &groups {
            let children = &level[i..i + g.len()];
            i += g.len();
            let (last, rest) = children.split_last().expect("children");
            let cells: Vec<Vec<u8>> = g[..rest.len()].iter().map(|c| c.1.clone()).collect();
            let at = pages.add(page(0x05, &cells, 0, Some(last.1)));
            next.push((last.0, at));
        }
        level = next;
    }
}

/// The file: `tables` with their rows and `views` (name, `CREATE VIEW` statement).
pub fn write(tables: &[Table], views: &[(String, String)]) -> Vec<u8> {
    let mut pages = Pages(Vec::new());
    pages.reserve();
    let mut schema: Vec<Vec<u8>> = Vec::new();
    for t in tables {
        let rows: Vec<Vec<u8>> = t.rows.iter().map(|r| record(r)).collect();
        let root = tree(&mut pages, &rows, None);
        schema.push(record(&["table".into(), t.name.as_str().into(), t.name.as_str().into(), Cell::Int(root as i64), t.sql.as_str().into()]));
    }
    for (name, sql) in views {
        schema.push(record(&["view".into(), name.as_str().into(), name.as_str().into(), Cell::Int(0), sql.as_str().into()]));
    }
    tree(&mut pages, &schema, Some(1));
    let n = pages.0.len() as u32;
    let h = &mut pages.0[0];
    h[..16].copy_from_slice(b"SQLite format 3\0");
    h[16..18].copy_from_slice(&(PAGE as u16).to_be_bytes());
    h[18] = 1;
    h[19] = 1;
    h[21] = 64;
    h[22] = 32;
    h[23] = 32;
    h[24..28].copy_from_slice(&1u32.to_be_bytes());
    h[28..32].copy_from_slice(&n.to_be_bytes());
    h[40..44].copy_from_slice(&1u32.to_be_bytes());
    h[44..48].copy_from_slice(&4u32.to_be_bytes());
    h[56..60].copy_from_slice(&1u32.to_be_bytes());
    h[92..96].copy_from_slice(&1u32.to_be_bytes());
    h[96..100].copy_from_slice(&3_045_000u32.to_be_bytes());
    pages.0.concat()
}

/// Reads the tables back (name and rows), for tests and the preview: a reader of the files
/// [`write()`] makes only.
pub fn read_tables(bytes: &[u8]) -> Vec<(String, String, Vec<Vec<Cell>>)> {
    let schema = read_tree(bytes, 1);
    schema
        .into_iter()
        .map(|r| {
            let text = |c: &Cell| if let Cell::Text(s) = c { s.clone() } else { String::new() };
            let root = if let Cell::Int(n) = r[3] { n as u32 } else { 0 };
            let rows = if root > 0 { read_tree(bytes, root) } else { Vec::new() };
            (text(&r[1]), text(&r[0]), rows)
        })
        .collect()
}

fn get_varint(b: &[u8], at: &mut usize) -> u64 {
    let mut v = 0u64;
    for i in 0..9 {
        let c = b[*at];
        *at += 1;
        if i == 8 {
            return (v << 8) | c as u64;
        }
        v = (v << 7) | (c & 0x7f) as u64;
        if c & 0x80 == 0 {
            break;
        }
    }
    v
}

fn read_tree(bytes: &[u8], pg: u32) -> Vec<Vec<Cell>> {
    let base = (pg as usize - 1) * PAGE;
    let p = &bytes[base..base + PAGE];
    let start = if pg == 1 { 100 } else { 0 };
    let kind = p[start];
    let n = u16::from_be_bytes([p[start + 3], p[start + 4]]) as usize;
    let head = if kind == 0x05 { 12 } else { 8 };
    let mut out = Vec::new();
    for i in 0..n {
        let at = start + head + 2 * i;
        let mut c = u16::from_be_bytes([p[at], p[at + 1]]) as usize;
        if kind == 0x05 {
            let child = u32::from_be_bytes([p[c], p[c + 1], p[c + 2], p[c + 3]]);
            out.extend(read_tree(bytes, child));
            continue;
        }
        let size = get_varint(p, &mut c) as usize;
        get_varint(p, &mut c);
        let u = PAGE;
        let x = u - 35;
        let payload = if size <= x {
            p[c..c + size].to_vec()
        } else {
            let m = (u - 12) * 32 / 255 - 23;
            let k = m + (size - m) % (u - 4);
            let local = if k <= x { k } else { m };
            let mut v = p[c..c + local].to_vec();
            let mut next = u32::from_be_bytes([p[c + local], p[c + local + 1], p[c + local + 2], p[c + local + 3]]);
            while next != 0 && v.len() < size {
                let o = (next as usize - 1) * PAGE;
                let take = (size - v.len()).min(u - 4);
                v.extend_from_slice(&bytes[o + 4..o + 4 + take]);
                next = u32::from_be_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
            }
            v
        };
        out.push(parse_record(&payload));
    }
    if kind == 0x05 {
        let right = u32::from_be_bytes([p[start + 8], p[start + 9], p[start + 10], p[start + 11]]);
        out.extend(read_tree(bytes, right));
    }
    out
}

fn parse_record(b: &[u8]) -> Vec<Cell> {
    let mut at = 0;
    let hsize = get_varint(b, &mut at) as usize;
    let mut types = Vec::new();
    while at < hsize {
        types.push(get_varint(b, &mut at));
    }
    let mut at = hsize;
    types
        .into_iter()
        .map(|t| match t {
            0 => Cell::Null,
            8 => Cell::Int(0),
            9 => Cell::Int(1),
            6 => {
                let v = i64::from_be_bytes(b[at..at + 8].try_into().expect("8"));
                at += 8;
                Cell::Int(v)
            }
            7 => {
                let v = f64::from_be_bytes(b[at..at + 8].try_into().expect("8"));
                at += 8;
                Cell::Real(v)
            }
            t if t >= 13 && t % 2 == 1 => {
                let n = ((t - 13) / 2) as usize;
                let s = String::from_utf8_lossy(&b[at..at + n]).into_owned();
                at += n;
                Cell::Text(s)
            }
            t => {
                let n = ((t.max(12) - 12) / 2) as usize;
                let v = b[at..at + n].to_vec();
                at += n;
                Cell::Blob(v)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varints_as_sqlite_writes_them() {
        let enc = |v| {
            let mut o = Vec::new();
            varint(&mut o, v);
            o
        };
        assert_eq!(enc(0), [0]);
        assert_eq!(enc(127), [127]);
        assert_eq!(enc(128), [0x81, 0]);
        assert_eq!(enc(300), [0x82, 0x2c]);
        let mut at = 0;
        assert_eq!(get_varint(&enc(1 << 40), &mut at), 1 << 40);
    }

    #[test]
    fn many_rows_and_a_large_blob_read_back() {
        let rows: Vec<Vec<Cell>> = (0..5000).map(|i| vec![Cell::Int(i), Cell::Text(format!("riga {i}")), Cell::Real(i as f64 / 3.0)]).collect();
        let blob = (0..20_000u32).map(|i| (i % 251) as u8).collect::<Vec<_>>();
        let t = vec![
            Table { name: "a".into(), sql: "CREATE TABLE a (n INTEGER, s TEXT, r REAL)".into(), rows: rows.clone() },
            Table { name: "b".into(), sql: "CREATE TABLE b (png BLOB)".into(), rows: vec![vec![Cell::Blob(blob.clone())]] },
        ];
        let bytes = write(&t, &[("v".into(), "CREATE VIEW v AS SELECT n FROM a".into())]);
        assert_eq!(bytes.len() % PAGE, 0);
        let back = read_tables(&bytes);
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].2, rows);
        assert_eq!(back[1].2[0][0], Cell::Blob(blob));
        assert_eq!((back[2].0.as_str(), back[2].1.as_str()), ("v", "view"));
    }
}
