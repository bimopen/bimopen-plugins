// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The readers of the formats the plugin imports: (object name, triangles) in the file's units.

/// A named object and its triangles.
type NamedTris = (String, Vec<[[f64; 3]; 3]>);

/// The STL objects of a file: (name, triangles).
pub fn read_stl(b: &[u8]) -> Result<Vec<NamedTris>, String> {
    let ascii = b.starts_with(b"solid") && std::str::from_utf8(b).is_ok_and(|t| t.contains("facet"));
    if ascii {
        let t = std::str::from_utf8(b).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        let mut cur: Option<(String, Vec<[[f64; 3]; 3]>)> = None;
        let mut v = Vec::new();
        for l in t.lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            match w.first().copied() {
                Some("solid") => cur = Some((w[1..].join(" "), Vec::new())),
                Some("vertex") if w.len() >= 4 => {
                    let n: Vec<f64> = w[1..4].iter().filter_map(|x| x.parse().ok()).collect();
                    if n.len() != 3 {
                        return Err(format!("bad vertex: {l}"));
                    }
                    v.push([n[0], n[1], n[2]]);
                }
                Some("endloop") => {
                    if v.len() == 3 {
                        cur.get_or_insert_with(Default::default).1.push([v[0], v[1], v[2]]);
                    }
                    v.clear();
                }
                Some("endsolid") => out.extend(cur.take()),
                _ => {}
            }
        }
        out.extend(cur);
        return Ok(out);
    }
    if b.len() < 84 {
        return Err("file too short".into());
    }
    let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
    if b.len() < 84 + n * 50 {
        return Err("truncated binary STL".into());
    }
    let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f64;
    let tris = (0..n)
        .map(|i| {
            let o = 84 + i * 50 + 12;
            [0, 1, 2].map(|k| [f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8)])
        })
        .collect();
    Ok(vec![(String::new(), tris)])
}

/// The OBJ objects of a file (`o`/`g`): (name, triangles), polygons fanned.
pub fn read_obj(b: &[u8]) -> Result<Vec<NamedTris>, String> {
    let t = String::from_utf8_lossy(b);
    let mut vs: Vec<[f64; 3]> = Vec::new();
    let mut out: Vec<(String, Vec<[[f64; 3]; 3]>)> = vec![(String::new(), Vec::new())];
    for l in t.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.first().copied() {
            Some("v") if w.len() >= 4 => {
                let n: Vec<f64> = w[1..4].iter().filter_map(|x| x.parse().ok()).collect();
                if n.len() != 3 {
                    return Err(format!("bad vertex: {l}"));
                }
                vs.push([n[0], n[1], n[2]]);
            }
            Some("o") | Some("g") => out.push((w[1..].join(" "), Vec::new())),
            Some("f") if w.len() >= 4 => {
                let idx: Result<Vec<[f64; 3]>, String> = w[1..]
                    .iter()
                    .map(|x| {
                        let i: i64 = x.split('/').next().unwrap_or("").parse().map_err(|_| format!("bad face: {l}"))?;
                        let k = if i < 0 { vs.len() as i64 + i } else { i - 1 };
                        vs.get(k as usize).copied().ok_or_else(|| format!("bad face index: {l}"))
                    })
                    .collect();
                let p = idx?;
                let tris = &mut out.last_mut().expect("one").1;
                for k in 1..p.len() - 1 {
                    tris.push([p[0], p[k], p[k + 1]]);
                }
            }
            _ => {}
        }
    }
    out.retain(|o| !o.1.is_empty());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stl_ascii_binary_and_obj_are_read() {
        let a = b"solid cube\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1000 0 0\nvertex 0 1000 0\nendloop\nendfacet\nendsolid cube\n";
        assert_eq!(read_stl(a).unwrap()[0].1.len(), 1);
        let mut bin = vec![0u8; 80];
        bin.extend(1u32.to_le_bytes());
        bin.extend([0u8; 12]);
        for p in [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]] {
            for c in p {
                bin.extend(c.to_le_bytes());
            }
        }
        bin.extend([0u8; 2]);
        assert_eq!(read_stl(&bin).unwrap()[0].1[0][1], [1.0, 0.0, 0.0]);
        let obj = b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\no quad\nf 1 2 3 4\n";
        let r = read_obj(obj).unwrap();
        assert_eq!((r[0].0.as_str(), r[0].1.len()), ("quad", 2));
    }
}
