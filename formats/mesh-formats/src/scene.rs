// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The scene formats the plugin imports (glTF binary, USD, binary FBX): one object per node or
//! model with its triangles in metres, Z up.

use bimopen_geom::V3;
use serde_json::Value;

type M4 = [f64; 16];

use bimopen_gltf_container::{IDENTITY, mul, node_matrix};

fn apply(m: &M4, p: [f64; 3]) -> V3 {
    let q = |r: usize| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r];
    V3::new(q(0), q(1), q(2))
}

/// The objects of a `.glb`: (name, triangles in metres, Z up).
pub fn read_glb_objects(b: &[u8]) -> Result<Vec<(String, Vec<[V3; 3]>)>, String> {
    let (g, bin) = bimopen_gltf_container::read_glb(b).map_err(|e| format!("{e:?}"))?;
    let nodes = g["nodes"].as_array().cloned().unwrap_or_default();
    let accessor = |i: u64| -> Option<(Vec<f64>, usize)> {
        let a = &g["accessors"][i as usize];
        let v = &g["bufferViews"][a["bufferView"].as_u64()? as usize];
        let start = v["byteOffset"].as_u64().unwrap_or(0) as usize + a["byteOffset"].as_u64().unwrap_or(0) as usize;
        let n = a["count"].as_u64()? as usize;
        let comps = match a["type"].as_str()? {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => return None,
        };
        let (size, read): (usize, fn(&[u8]) -> f64) = match a["componentType"].as_u64()? {
            5126 => (4, |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64),
            5125 => (4, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64),
            5123 => (2, |s| u16::from_le_bytes([s[0], s[1]]) as f64),
            5121 => (1, |s| s[0] as f64),
            _ => return None,
        };
        let stride = v["byteStride"].as_u64().map(|s| s as usize).unwrap_or(size * comps);
        let mut out = Vec::with_capacity(n * comps);
        for k in 0..n {
            for c in 0..comps {
                let o = start + k * stride + c * size;
                out.push(read(bin.get(o..o + size)?));
            }
        }
        Some((out, comps))
    };
    let mesh_tris = |mesh: u64, m: &M4, out: &mut Vec<[V3; 3]>| {
        for p in g["meshes"][mesh as usize]["primitives"].as_array().into_iter().flatten() {
            if p["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let Some((pos, 3)) = p["attributes"]["POSITION"].as_u64().and_then(accessor) else { continue };
            let pt = |i: usize| {
                let v = apply(m, [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]);
                V3::new(v.x, -v.z, v.y)
            };
            let idx: Vec<usize> = match p["indices"].as_u64().and_then(accessor) {
                Some((ix, 1)) => ix.into_iter().map(|i| i as usize).collect(),
                _ => (0..pos.len() / 3).collect(),
            };
            out.extend(idx.chunks_exact(3).filter(|t| t.iter().all(|i| i * 3 + 2 < pos.len())).map(|t| [pt(t[0]), pt(t[1]), pt(t[2])]));
        }
    };
    fn leaf(n: &Value) -> bool {
        n["children"].as_array().is_none_or(|c| c.is_empty())
    }
    let mut out = Vec::new();
    let roots: Vec<u64> =
        g["scenes"][g["scene"].as_u64().unwrap_or(0) as usize]["nodes"].as_array().map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    let mut stack: Vec<(u64, M4)> = roots.into_iter().map(|r| (r, IDENTITY)).collect();
    while let Some((i, parent)) = stack.pop() {
        let Some(n) = nodes.get(i as usize) else { continue };
        let m = mul(&parent, &node_matrix(n));
        let kids: Vec<u64> = n["children"].as_array().map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
        let parts = !kids.is_empty()
            && kids.iter().all(|k| nodes.get(*k as usize).is_some_and(|c| leaf(c) && c["mesh"].is_u64() && c["name"].as_str().is_none_or(str::is_empty)));
        if n["mesh"].is_u64() && kids.is_empty() || parts {
            let mut tris = Vec::new();
            if let Some(mesh) = n["mesh"].as_u64() {
                mesh_tris(mesh, &m, &mut tris);
            }
            for k in &kids {
                let c = &nodes[*k as usize];
                mesh_tris(c["mesh"].as_u64().unwrap_or(0), &mul(&m, &node_matrix(c)), &mut tris);
            }
            if !tris.is_empty() {
                out.push((n["name"].as_str().unwrap_or("").to_string(), tris));
            }
            continue;
        }
        stack.extend(kids.into_iter().rev().map(|k| (k, m)));
    }
    out.reverse();
    Ok(out)
}

/// A prim of a text USD layer.
#[derive(Default)]
struct Prim {
    kind: String,
    ty: String,
    name: String,
    parent: Option<usize>,
    children: Vec<usize>,
    xform: Option<M4>,
    reference: Option<String>,
    points: Vec<f64>,
    counts: Vec<usize>,
    indices: Vec<usize>,
}

fn usd_numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).filter_map(|t| t.parse().ok()).collect()
}

/// The objects of a text USD layer: (name, triangles in metres, Z up).
pub fn read_usda_objects(text: &str) -> Result<Vec<(String, Vec<[V3; 3]>)>, String> {
    let mut prims = vec![Prim::default()];
    let (mut stack, mut pending): (Vec<usize>, Option<usize>) = (vec![0], None);
    let (mut up_y, mut scale) = (false, 1.0);
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = ["def ", "class ", "over "].iter().find_map(|k| t.strip_prefix(k).map(|r| (k.trim(), r))) {
            let (kind, rest) = rest;
            let q = rest.find('"').ok_or("USD")?;
            let name = rest[q + 1..].split('"').next().unwrap_or("").to_string();
            let parent = *stack.last().ok_or("USD")?;
            prims.push(Prim { kind: kind.into(), ty: rest[..q].trim().into(), name, parent: Some(parent), ..Default::default() });
            let id = prims.len() - 1;
            prims[parent].children.push(id);
            pending = Some(id);
            continue;
        }
        if t == "{" || t.ends_with(") {") {
            stack.push(pending.take().ok_or("USD")?);
            continue;
        }
        if t == "}" {
            stack.pop().ok_or("USD")?;
            continue;
        }
        let cur = pending.or_else(|| stack.last().copied()).unwrap_or(0);
        let value = |t: &str| t.split_once('=').map(|(_, v)| v.trim().to_string()).unwrap_or_default();
        if t.starts_with("upAxis") {
            up_y = value(t).contains('Y');
        } else if t.starts_with("metersPerUnit") {
            scale = value(t).parse().unwrap_or(1.0);
        } else if t.contains("xformOp:transform =") {
            prims[cur].xform = usd_numbers(&value(t)).try_into().ok();
        } else if t.contains("references =") {
            prims[cur].reference = value(t).split(['<', '>']).nth(1).map(str::to_string);
        } else if t.starts_with("point3f[] points") {
            prims[cur].points = usd_numbers(&value(t));
        } else if t.starts_with("int[] faceVertexCounts") {
            prims[cur].counts = usd_numbers(&value(t)).into_iter().map(|v| v as usize).collect();
        } else if t.starts_with("int[] faceVertexIndices") {
            prims[cur].indices = usd_numbers(&value(t)).into_iter().map(|v| v as usize).collect();
        }
    }
    let path_of = |path: &str| -> Option<usize> {
        let mut at = 0;
        for part in path.trim_start_matches('/').split('/') {
            at = *prims[at].children.iter().find(|c| prims[**c].name == part)?;
        }
        Some(at)
    };
    // A prim's triangles (its meshes, its references' and its children's) under matrix `m`.
    fn tris(prims: &[Prim], refs: &dyn Fn(&str) -> Option<usize>, i: usize, m: &M4, depth: usize, out: &mut Vec<[V3; 3]>) {
        let p = &prims[i];
        let m = p.xform.map(|x| mul(m, &x)).unwrap_or(*m);
        if p.ty == "Mesh" {
            let pt = |k: usize| p.points.get(k * 3..k * 3 + 3).map(|c| apply(&m, [c[0], c[1], c[2]]));
            let mut at = 0;
            for &n in &p.counts {
                let face: Vec<V3> = p.indices.get(at..at + n).unwrap_or(&[]).iter().filter_map(|k| pt(*k)).collect();
                at += n;
                out.extend((1..face.len().saturating_sub(1)).map(|k| [face[0], face[k], face[k + 1]]));
            }
        }
        let referenced = p.reference.as_deref().and_then(refs).filter(|_| depth < 8);
        for c in p.children.iter().copied().chain(referenced.into_iter().flat_map(|r| prims[r].children.clone())) {
            tris(prims, refs, c, &m, depth + 1, out);
        }
    }
    let part = |c: usize| prims[c].children.is_empty() && (prims[c].ty == "Mesh" || prims[c].reference.is_some());
    let mut out = Vec::new();
    let mut walk: Vec<(usize, M4)> = prims[0].children.iter().rev().filter(|c| prims[**c].kind == "def").map(|c| (*c, IDENTITY)).collect();
    while let Some((i, parent)) = walk.pop() {
        let p = &prims[i];
        let object = (p.ty == "Mesh" && p.children.is_empty()) || (!p.children.is_empty() && p.children.iter().all(|c| part(*c)));
        if object {
            let mut t = Vec::new();
            tris(&prims, &path_of, i, &parent, 0, &mut t);
            let fix = |v: V3| if up_y { V3::new(v.x, -v.z, v.y) * scale } else { v * scale };
            if !t.is_empty() {
                out.push((p.name.replace('_', " "), t.into_iter().map(|t| t.map(fix)).collect()));
            }
            continue;
        }
        let m = p.xform.map(|x| mul(&parent, &x)).unwrap_or(parent);
        walk.extend(p.children.iter().rev().filter(|c| prims[**c].kind == "def").map(|c| (*c, m)));
    }
    Ok(out)
}

/// The objects of a `.usdz` (its first text layer) or a `.usda`.
pub fn read_usd_objects(b: &[u8], name: &str) -> Result<Vec<(String, Vec<[V3; 3]>)>, String> {
    if name.to_ascii_lowercase().ends_with(".usda") {
        return read_usda_objects(&String::from_utf8_lossy(b));
    }
    let entries = bimopen_zip::read(b).map_err(|e| e.to_string())?;
    let layer = entries.iter().find(|e| e.name.ends_with(".usda")).ok_or_else(|| "binary USD (usdc) is not supported".to_string())?;
    read_usda_objects(&String::from_utf8_lossy(&layer.bytes))
}

/// A property of a binary FBX node.
#[derive(Clone, Debug)]
enum FbxProp {
    Num(f64),
    Str(Vec<u8>),
    Nums(Vec<f64>),
}

impl FbxProp {
    fn num(&self) -> Option<f64> {
        if let FbxProp::Num(v) = self { Some(*v) } else { None }
    }
    fn text(&self) -> String {
        match self {
            FbxProp::Str(b) => String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(&[])).into_owned(),
            _ => String::new(),
        }
    }
}

struct FbxNode {
    name: String,
    props: Vec<FbxProp>,
    kids: Vec<FbxNode>,
}

impl FbxNode {
    fn kid(&self, name: &str) -> Option<&FbxNode> {
        self.kids.iter().find(|k| k.name == name)
    }
    fn nums(&self, name: &str) -> Vec<f64> {
        match self.kid(name).and_then(|k| k.props.first()) {
            Some(FbxProp::Nums(v)) => v.clone(),
            _ => Vec::new(),
        }
    }
    /// A `Properties70` value: its numbers.
    fn p70(&self, name: &str) -> Vec<f64> {
        self.kid("Properties70")
            .into_iter()
            .flat_map(|p| &p.kids)
            .find(|p| p.props.first().is_some_and(|n| n.text() == name))
            .map(|p| p.props[4..].iter().filter_map(FbxProp::num).collect())
            .unwrap_or_default()
    }
}

fn fbx_nodes(b: &[u8], mut at: usize, end: usize, wide: bool, depth: usize) -> Result<(Vec<FbxNode>, usize), String> {
    let bad = || "FBX".to_string();
    let u = |i: usize, w: bool| -> Result<u64, String> {
        Ok(if w {
            u64::from_le_bytes(b.get(i..i + 8).ok_or_else(bad)?.try_into().map_err(|_| bad())?)
        } else {
            u32::from_le_bytes(b.get(i..i + 4).ok_or_else(bad)?.try_into().map_err(|_| bad())?) as u64
        })
    };
    let mut out = Vec::new();
    let w = if wide { 8 } else { 4 };
    while at + 3 * w < end && depth < 64 {
        let (node_end, n_props) = (u(at, wide)? as usize, u(at + w, wide)? as usize);
        let name_len = *b.get(at + 3 * w).ok_or_else(bad)? as usize;
        if node_end == 0 {
            return Ok((out, at + 3 * w + 1));
        }
        let name = String::from_utf8_lossy(b.get(at + 3 * w + 1..at + 3 * w + 1 + name_len).ok_or_else(bad)?).into_owned();
        let mut i = at + 3 * w + 1 + name_len;
        let mut props = Vec::with_capacity(n_props);
        for _ in 0..n_props {
            let t = *b.get(i).ok_or_else(bad)?;
            i += 1;
            let scalar = |i: usize, n: usize| b.get(i..i + n).ok_or_else(bad);
            let p = match t {
                b'Y' => (FbxProp::Num(i16::from_le_bytes(scalar(i, 2)?.try_into().unwrap()) as f64), 2),
                b'C' => (FbxProp::Num(scalar(i, 1)?[0] as f64), 1),
                b'I' => (FbxProp::Num(i32::from_le_bytes(scalar(i, 4)?.try_into().unwrap()) as f64), 4),
                b'F' => (FbxProp::Num(f32::from_le_bytes(scalar(i, 4)?.try_into().unwrap()) as f64), 4),
                b'D' => (FbxProp::Num(f64::from_le_bytes(scalar(i, 8)?.try_into().unwrap())), 8),
                b'L' => (FbxProp::Num(i64::from_le_bytes(scalar(i, 8)?.try_into().unwrap()) as f64), 8),
                b'S' | b'R' => {
                    let n = u(i, false)? as usize;
                    (FbxProp::Str(scalar(i + 4, n)?.to_vec()), 4 + n)
                }
                b'f' | b'd' | b'l' | b'i' | b'b' => {
                    let (count, enc, len) = (u(i, false)? as usize, u(i + 4, false)?, u(i + 8, false)? as usize);
                    let raw = scalar(i + 12, len)?;
                    let data = if enc == 1 { miniz_oxide::inflate::decompress_to_vec_zlib(raw).map_err(|_| bad())? } else { raw.to_vec() };
                    let size = match t {
                        b'd' | b'l' => 8,
                        b'b' => 1,
                        _ => 4,
                    };
                    let v = (0..count)
                        .filter_map(|k| data.get(k * size..k * size + size))
                        .map(|c| match t {
                            b'f' => f32::from_le_bytes(c.try_into().unwrap()) as f64,
                            b'd' => f64::from_le_bytes(c.try_into().unwrap()),
                            b'l' => i64::from_le_bytes(c.try_into().unwrap()) as f64,
                            b'i' => i32::from_le_bytes(c.try_into().unwrap()) as f64,
                            _ => c[0] as f64,
                        })
                        .collect();
                    (FbxProp::Nums(v), 12 + len)
                }
                _ => return Err(bad()),
            };
            props.push(p.0);
            i += p.1;
        }
        let kids = if i < node_end { fbx_nodes(b, i, node_end, wide, depth + 1)?.0 } else { Vec::new() };
        out.push(FbxNode { name, props, kids });
        at = node_end;
    }
    Ok((out, at))
}

/// A model's local matrix from its Lcl Translation, Rotation (XYZ, degrees) and Scaling.
fn fbx_local(m: &FbxNode) -> M4 {
    let v3 = |n: &str, d: f64| {
        let v = m.p70(n);
        if v.len() >= 3 { [v[0], v[1], v[2]] } else { [d; 3] }
    };
    let (t, r, s) = (v3("Lcl Translation", 0.0), v3("Lcl Rotation", 0.0), v3("Lcl Scaling", 1.0));
    let rot = |axis: usize, deg: f64| {
        let (sn, c) = deg.to_radians().sin_cos();
        let mut m = IDENTITY;
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        m[a * 4 + a] = c;
        m[a * 4 + b] = sn;
        m[b * 4 + a] = -sn;
        m[b * 4 + b] = c;
        m
    };
    let tm = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t[0], t[1], t[2], 1.0];
    let sm = [s[0], 0.0, 0.0, 0.0, 0.0, s[1], 0.0, 0.0, 0.0, 0.0, s[2], 0.0, 0.0, 0.0, 0.0, 1.0];
    mul(&tm, &mul(&rot(2, r[2]), &mul(&rot(1, r[1]), &mul(&rot(0, r[0]), &sm))))
}

/// The mesh models of a binary FBX: (name, triangles in metres, Z up).
pub fn read_fbx_objects(b: &[u8]) -> Result<Vec<(String, Vec<[V3; 3]>)>, String> {
    if b.get(0..21) != Some(b"Kaydara FBX Binary  \0") {
        return Err("text FBX is not supported".to_string());
    }
    let version = u32::from_le_bytes(b.get(23..27).ok_or("FBX")?.try_into().map_err(|_| "FBX")?);
    let (top, _) = fbx_nodes(b, 27, b.len(), version >= 7500, 0)?;
    let find = |n: &str| top.iter().find(|x| x.name == n);
    let settings = find("GlobalSettings");
    let setting = |n: &str, d: f64| settings.and_then(|s| s.p70(n).first().copied()).unwrap_or(d);
    let (scale, up) = (setting("UnitScaleFactor", 1.0) / 100.0, setting("UpAxis", 1.0) as i64);
    let objects = find("Objects").map(|o| o.kids.iter().collect::<Vec<_>>()).unwrap_or_default();
    let id = |n: &FbxNode| n.props.first().and_then(FbxProp::num).unwrap_or(-1.0) as i64;
    let by_id: std::collections::HashMap<i64, &FbxNode> = objects.iter().map(|n| (id(n), *n)).collect();
    // Object-to-object links: child → parent.
    let links: Vec<(i64, i64)> = find("Connections")
        .into_iter()
        .flat_map(|c| &c.kids)
        .filter(|c| c.props.first().is_some_and(|p| p.text() == "OO"))
        .filter_map(|c| Some((c.props.get(1)?.num()? as i64, c.props.get(2)?.num()? as i64)))
        .collect();
    let parent_of = |c: i64| links.iter().find(|l| l.0 == c && by_id.get(&l.1).is_some_and(|n| n.name == "Model")).map(|l| l.1);
    let mut out = Vec::new();
    for g in objects.iter().filter(|n| n.name == "Geometry") {
        let (verts, poly) = (g.nums("Vertices"), g.nums("PolygonVertexIndex"));
        for model in links.iter().filter(|l| l.0 == id(g)).filter_map(|l| by_id.get(&l.1).filter(|n| n.name == "Model")) {
            let mut m = fbx_local(model);
            let mut p = parent_of(id(model));
            for _ in 0..32 {
                let Some(pm) = p.and_then(|p| by_id.get(&p)) else { break };
                m = mul(&fbx_local(pm), &m);
                p = parent_of(id(pm));
            }
            let pt = |k: usize| {
                let v = apply(&m, [*verts.get(k * 3)?, *verts.get(k * 3 + 1)?, *verts.get(k * 3 + 2)?]) * scale;
                Some(if up == 1 { V3::new(v.x, -v.z, v.y) } else { v })
            };
            let (mut tris, mut face) = (Vec::new(), Vec::new());
            for &k in &poly {
                let (k, last) = if k < 0.0 { ((-k - 1.0) as usize, true) } else { (k as usize, false) };
                face.extend(pt(k));
                if last {
                    tris.extend((1..face.len().saturating_sub(1)).map(|j| [face[0], face[j], face[j + 1]]));
                    face.clear();
                }
            }
            if !tris.is_empty() {
                out.push((model.props.get(1).map(FbxProp::text).unwrap_or_default(), tris));
            }
        }
    }
    Ok(out)
}
