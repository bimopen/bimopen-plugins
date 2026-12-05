// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The cleaning commands on a drawing as the host hands it (`layers`, `items` with `layer`,
//! `shape`, `curve`, `pts`, `z`): each returns how many objects it changed.

use serde_json::{Value, json};

fn items(d: &mut Value) -> &mut Vec<Value> {
    if !d["items"].is_array() {
        d["items"] = json!([]);
    }
    d["items"].as_array_mut().expect("array")
}

fn layers(d: &Value) -> Vec<String> {
    d["layers"].as_array().into_iter().flatten().map(|l| l["name"].as_str().unwrap_or("").to_owned()).collect()
}

fn layer_of(it: &Value) -> u64 {
    it["layer"].as_u64().unwrap_or(0)
}

/// Keeps the layers `keep` says, the objects' layers renumbered; how many went.
fn keep_layers(d: &mut Value, keep: &[bool]) -> usize {
    let mut map = Vec::new();
    let mut next = 0u64;
    for k in keep {
        map.push(next);
        next += u64::from(*k);
    }
    for it in items(d) {
        let l = layer_of(it) as usize;
        it["layer"] = json!(map.get(l).copied().unwrap_or(0));
    }
    let old = d["layers"].as_array().cloned().unwrap_or_default();
    let kept: Vec<Value> = old.iter().zip(keep).filter(|(_, k)| **k).map(|(l, _)| l.clone()).collect();
    let gone = old.len() - kept.len();
    d["layers"] = json!(kept);
    gone
}

/// `Purge unused`: the layers no object is on (layer 0 stays).
pub fn purge_layers(d: &mut Value) -> usize {
    let names = layers(d);
    let used: Vec<bool> = (0..names.len()).map(|i| d["items"].as_array().into_iter().flatten().any(|it| layer_of(it) as usize == i)).collect();
    let keep: Vec<bool> = names.iter().zip(&used).map(|(n, u)| *u || n == "0").collect();
    keep_layers(d, &keep)
}

/// `Merge layers`: the objects of `source` moved to `target`, `source` taken away.
pub fn merge_layers(d: &mut Value, source: &str, target: &str) -> usize {
    let names = layers(d);
    let (Some(s), Some(t)) = (names.iter().position(|n| n == source), names.iter().position(|n| n == target)) else { return 0 };
    if s == t {
        return 0;
    }
    let mut moved = 0;
    for it in items(d) {
        if layer_of(it) as usize == s {
            it["layer"] = json!(t);
            moved += 1;
        }
    }
    let keep: Vec<bool> = (0..names.len()).map(|i| i != s).collect();
    keep_layers(d, &keep);
    moved
}

fn pt(v: &Value) -> (f64, f64) {
    (v["x"].as_f64().unwrap_or(0.0), v["y"].as_f64().unwrap_or(0.0))
}

fn near(a: (f64, f64), b: (f64, f64), tol: f64) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) <= tol
}

/// A line's ends, if the object is a line.
fn line(it: &Value) -> Option<((f64, f64), (f64, f64))> {
    (it["shape"] == "curve" && it["curve"]["shape"] == "line").then(|| (pt(&it["curve"]["a"]), pt(&it["curve"]["b"])))
}

fn same(a: &Value, b: &Value, tol: f64) -> bool {
    match (line(a), line(b)) {
        (Some((p, q)), Some((r, s))) => (near(p, r, tol) && near(q, s, tol)) || (near(p, s, tol) && near(q, r, tol)),
        _ => {
            let strip = |v: &Value| {
                let mut v = v.clone();
                v.as_object_mut().map(|o| o.remove("z"));
                v
            };
            strip(a) == strip(b)
        }
    }
}

/// The objects lying on an earlier one of the same layer (within `tol` metres).
pub fn duplicates(d: &Value, tol: f64) -> Vec<usize> {
    let all = d["items"].as_array().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for (i, it) in all.iter().enumerate() {
        if all[..i].iter().enumerate().any(|(j, o)| !out.contains(&j) && layer_of(o) == layer_of(it) && same(o, it, tol)) {
            out.push(i);
        }
    }
    out
}

/// `Delete duplicates`.
pub fn delete_duplicates(d: &mut Value, tol: f64) -> usize {
    let dup = duplicates(d, tol);
    let mut i = 0;
    items(d).retain(|_| {
        i += 1;
        !dup.contains(&(i - 1))
    });
    dup.len()
}

/// `Flatten`: every object at Z 0.
pub fn flatten(d: &mut Value) -> usize {
    flatten_on(d, true)
}

/// As [`flatten`]; `texts` false leaves the texts' Z.
pub fn flatten_on(d: &mut Value, texts: bool) -> usize {
    let mut n = 0;
    for it in items(d).iter_mut().filter(|it| texts || it["shape"] != "text") {
        if it["z"].as_array().is_some_and(|z| z.iter().any(|v| v.as_f64().unwrap_or(0.0).abs() > 1e-12)) {
            n += 1;
        }
        if let Some(o) = it.as_object_mut() {
            o.remove("z");
        }
    }
    n
}

/// `Join into polylines`: chains of lines of one layer meeting end to end become polylines.
pub fn join_polylines(d: &mut Value, tol: f64) -> usize {
    join_polylines_on(d, tol, true)
}

/// As [`join_polylines`]; `same_layer` false joins across layers.
pub fn join_polylines_on(d: &mut Value, tol: f64, same_layer: bool) -> usize {
    let all = d["items"].as_array().cloned().unwrap_or_default();
    let mut used = vec![false; all.len()];
    let mut made = Vec::new();
    for i in 0..all.len() {
        let Some((a, b)) = line(&all[i]).filter(|_| !used[i]) else { continue };
        let mut pts = vec![a, b];
        let mut joined = 1;
        let mut grew = true;
        while grew {
            grew = false;
            for j in 0..all.len() {
                if used[j] || j == i || (same_layer && layer_of(&all[j]) != layer_of(&all[i])) {
                    continue;
                }
                let Some((p, q)) = line(&all[j]) else { continue };
                let (first, last) = (pts[0], *pts.last().expect("two"));
                let add = if near(last, p, tol) {
                    Some((false, q))
                } else if near(last, q, tol) {
                    Some((false, p))
                } else if near(first, q, tol) {
                    Some((true, p))
                } else if near(first, p, tol) {
                    Some((true, q))
                } else {
                    None
                };
                if let Some((front, x)) = add {
                    if front {
                        pts.insert(0, x)
                    } else {
                        pts.push(x)
                    }
                    used[j] = true;
                    joined += 1;
                    grew = true;
                }
            }
        }
        if joined > 1 {
            used[i] = true;
            let closed = near(pts[0], *pts.last().expect("two"), tol);
            if closed {
                pts.pop();
            }
            let mut it = all[i].clone();
            if let Some(o) = it.as_object_mut() {
                o.remove("curve");
                o.remove("z");
            }
            it["shape"] = json!("polyline");
            it["pts"] = json!(pts.iter().map(|p| json!({ "x": p.0, "y": p.1 })).collect::<Vec<_>>());
            it["closed"] = json!(closed);
            made.push(it);
        }
    }
    let n = made.len();
    let kept: Vec<Value> = all.into_iter().zip(&used).filter(|(_, u)| !**u).map(|(v, _)| v).chain(made).collect();
    d["items"] = json!(kept);
    n
}

/// `Texts`: find and replace, and every text `height` (m) when given.
pub fn texts(d: &mut Value, find: &str, replace: &str, height: Option<f64>) -> usize {
    let mut n = 0;
    for it in items(d) {
        if it["shape"] != "text" {
            continue;
        }
        let mut changed = false;
        if let Some(t) = it["text"].as_str().filter(|t| !find.is_empty() && t.contains(find)) {
            it["text"] = json!(t.replace(find, replace));
            changed = true;
        }
        if let Some(h) = height.filter(|h| *h > 0.0 && (it["height"].as_f64().unwrap_or(0.0) - h).abs() > 1e-12) {
            it["height"] = json!(h);
            changed = true;
        }
        n += usize::from(changed);
    }
    n
}

/// A layer shown or hidden.
pub fn layer_visible(d: &mut Value, layer: &str, visible: bool) -> usize {
    let mut n = 0;
    for l in d["layers"].as_array_mut().into_iter().flatten() {
        if l["name"] == layer {
            l["visible"] = json!(visible);
            n += 1;
        }
    }
    n
}

/// `Stretch`: the line and polyline ends inside the window (project metres; `cad` the file's
/// placement) moved by `by`; the rest of each line stays. How many ends moved.
pub fn stretch(d: &mut Value, cad: &Value, a: (f64, f64), b: (f64, f64), by: (f64, f64)) -> usize {
    let o = (cad["origin"]["x"].as_f64().unwrap_or(0.0), cad["origin"]["y"].as_f64().unwrap_or(0.0));
    let ang = cad["angle"].as_f64().unwrap_or(0.0);
    let k = cad["scale"].as_f64().unwrap_or(1.0).max(1e-9);
    let (s, c) = ang.sin_cos();
    let place = |p: (f64, f64)| (o.0 + (p.0 * c - p.1 * s) * k, o.1 + (p.0 * s + p.1 * c) * k);
    // The move in the file's frame.
    let (sb, cb) = (-ang).sin_cos();
    let mv = ((by.0 * cb - by.1 * sb) / k, (by.0 * sb + by.1 * cb) / k);
    let (lo, hi) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
    let inside = |p: (f64, f64)| {
        let q = place(p);
        q.0 >= lo.0 && q.0 <= hi.0 && q.1 >= lo.1 && q.1 <= hi.1
    };
    let mut n = 0;
    let mut shift = |v: &mut Value| {
        let p = pt(v);
        if inside(p) {
            *v = json!({ "x": p.0 + mv.0, "y": p.1 + mv.1 });
            n += 1;
        }
    };
    for it in items(d) {
        if it["shape"] == "curve" && it["curve"]["shape"] == "line" {
            shift(&mut it["curve"]["a"]);
            shift(&mut it["curve"]["b"]);
        } else if it["shape"] == "polyline" {
            for p in it["pts"].as_array_mut().into_iter().flatten() {
                shift(p);
            }
        }
    }
    n
}
