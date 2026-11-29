// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Site plugin (API 0.1): Plant, Lawn, Hedge, Road, Path, Parking, ParkingArea, Grading.

pub mod manifest;
pub mod season;
pub mod shape;
pub mod lawn;
pub mod linear;

#[cfg(target_arch = "wasm32")]
mod guest {
wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "plugin" });

use exports::bimopen::plugin::element::Guest;
use bimopen::plugin::types::*;

struct Site;


impl Guest for Site {
    fn manifest() -> String { crate::manifest::manifest() }
    fn create(kind: String, _ty: String, inst: String, points: Vec<Point2>) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "kind": kind, "inst": serde_json::from_str::<serde_json::Value>(&inst).unwrap_or_default(),
            "pts": points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>() })).unwrap_or_default()
    }
    fn upgrade(_kind: String, _schema: u32, data: Vec<u8>) -> Vec<u8> { data }
    fn regen(ctx: Context, kind: String, ty: String, data: Vec<u8>, lod: u8) -> Output {
        let pts = points(&data);
        let mut out = Output { meshes: vec![], materials: vec![], instances: vec![], outline: pts.clone() };
        if kind == "lawn" {
            let poly: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
            let z = bimopen::plugin::host::terrain_heights(&pts).first().copied().flatten().unwrap_or(0.0) as f32;
            out.materials.push(Material { id: "grass".into(), base_color: (0.3, 0.55, 0.2, 1.0), texture: None, roughness: 0.9, vegetation: true });
            out.meshes.push(mesh(format!("lawn#{}", data.len()), crate::lawn::surface(&poly), "grass"));
            out.meshes.push(mesh("tuft".into(), crate::lawn::tuft_mesh(), "grass"));
            let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z];
            out.instances.push(Instance { mesh: format!("lawn#{}", data.len()), transform: id.to_vec(), tint: (0.32, 0.55, 0.22) });
            let tp: Vec<Point2> = crate::lawn::tufts(&poly, lod).into_iter().map(|(x, y)| Point2 { x, y }).collect();
            let tz = bimopen::plugin::host::terrain_heights(&tp);
            for (i, p) in tp.iter().enumerate() {
                let zz = tz.get(i).copied().flatten().map(|v| v as f32).unwrap_or(z);
                out.instances.push(Instance { mesh: "tuft".into(), transform: vec![1.0, 0.0, 0.0, p.x as f32, 0.0, 1.0, 0.0, p.y as f32, 0.0, 0.0, 1.0, zz], tint: (0.28, 0.5, 0.2) });
            }
            return out;
        }
        if kind != "plant" { return linear_regen(&kind, &ty, &data, &pts, lod, out); }
        let Some(sp) = species_of(&ty) else { return out };
        let m = crate::season::month_north(ctx.month, ctx.latitude);
        let fol = crate::season::foliage(&sp, m);
        let z = bimopen::plugin::host::terrain_heights(&pts);
        let (trunk, crown) = crate::shape::plant_meshes(&sp, lod);
        let key = format!("{}#{}", sp.name, lod);
        let leaf = match fol {
            crate::season::Foliage::Autumn => (0.75, 0.45, 0.15),
            crate::season::Foliage::Budding => (0.55, 0.75, 0.35),
            _ => (0.25, 0.45, 0.18),
        };
        let leaf = if crate::season::flowering(&sp, m) { sp.flower.as_ref().map(|f| hex(&f.color)).unwrap_or(leaf) } else { leaf };
        out.materials.push(Material { id: "bark".into(), base_color: (0.35, 0.27, 0.2, 1.0), texture: Some("assets/bark_brown_02_albedo.webp".into()), roughness: 0.9, vegetation: false });
        out.materials.push(Material { id: "leaf".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, roughness: 0.7, vegetation: true });
        out.meshes.push(mesh(format!("{key}/trunk"), trunk, "bark"));
        let bare = fol == crate::season::Foliage::Bare;
        if !bare { out.meshes.push(mesh(format!("{key}/crown"), crown, "leaf")); }
        for (i, p) in pts.iter().enumerate() {
            let zz = z.get(i).copied().flatten().unwrap_or(0.0) as f32;
            let t = vec![1.0, 0.0, 0.0, p.x as f32, 0.0, 1.0, 0.0, p.y as f32, 0.0, 0.0, 1.0, zz];
            out.instances.push(Instance { mesh: format!("{key}/trunk"), transform: t.clone(), tint: (1.0, 1.0, 1.0) });
            if !bare { out.instances.push(Instance { mesh: format!("{key}/crown"), transform: t, tint: (leaf.0 as f32, leaf.1 as f32, leaf.2 as f32) }); }
        }
        out
    }
    fn symbol(_ctx: Context, kind: String, ty: String, data: Vec<u8>, v: ViewKind, d: Detail) -> Vec<Polyline> {
        let pts = points(&data);
        let det = match d { Detail::Coarse => 0, Detail::Medium => 1, Detail::Fine => 2 };
        if kind == "lawn" { return vec![Polyline { points: pts, closed: true, fill: (det > 0).then_some((0.55, 0.75, 0.45)), weight: 1 }]; }
        if kind != "plant" {
            let tyv: serde_json::Value = serde_json::from_str(&ty).unwrap_or_default();
            let line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
            let mut lines = match kind.as_str() {
                "parking-area" => { let mut v = vec![(line.clone(), true)]; v.extend(crate::linear::area_stalls(&line, 2.5, 5.0).into_iter().map(|l| (l, false))); v }
                "grading" => vec![(line.clone(), true)],
                k => crate::linear::plan(k, &tyv, &line),
            };
            if !matches!(v, ViewKind::Plan | ViewKind::ThreeD) {
                // Side views: the cross-section's top at each point (height above the line).
                let h = crate::linear::section(&kind, &tyv).iter().map(|b| b.h).fold(0.0, f64::max);
                lines = vec![(vec![(-0.5, 0.0), (-0.5, h), (0.5, h), (0.5, 0.0)], false)];
                return pts.first().map(|_| lines.iter().map(|(l, c)| Polyline { points: l.iter().map(|&(x, y)| Point2 { x, y }).collect(), closed: *c, fill: None, weight: 1 }).collect()).unwrap_or_default();
            }
            return lines.into_iter().map(|(l, c)| Polyline { points: l.into_iter().map(|(x, y)| Point2 { x, y }).collect(), closed: c, fill: None, weight: 1 }).collect();
        }
        let Some(sp) = species_of(&ty) else { return vec![] };
        let lines = match v { ViewKind::Plan | ViewKind::ThreeD => crate::shape::plan_symbol(sp.crown.unwrap_or(1.0) / 2.0, det), _ => crate::shape::side_symbol(&sp, det) };
        pts.iter().flat_map(|o| lines.iter().map(move |(l, c)| Polyline {
            points: l.iter().map(|&(x, y)| match v { ViewKind::Plan | ViewKind::ThreeD => Point2 { x: o.x + x, y: o.y + y }, _ => Point2 { x: x, y } }).collect(),
            closed: *c, fill: None, weight: 1 })).collect()
    }
}

fn color(mat: &str) -> (f32, f32, f32, f32) {
    match mat { "hedge" => (0.2, 0.4, 0.15, 1.0), "asphalt" => (0.25, 0.25, 0.27, 1.0), "sidewalk" => (0.7, 0.68, 0.64, 1.0), "gravel" => (0.78, 0.72, 0.6, 1.0), "pole" => (0.3, 0.3, 0.32, 1.0), _ => (0.5, 0.5, 0.5, 1.0) }
}

fn linear_regen(kind: &str, ty: &str, data: &[u8], pts: &[Point2], lod: u8, mut out: Output) -> Output {
    let tyv: serde_json::Value = serde_json::from_str(ty).unwrap_or_default();
    let line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
    let z: Vec<f64> = bimopen::plugin::host::terrain_heights(pts).into_iter().map(|v| v.unwrap_or(0.0)).collect();
    let key = format!("{kind}#{:x}", data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)));
    let id = vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut bands = crate::linear::section(kind, &tyv);
    if matches!(kind, "parking-area" | "grading") {
        let surf = crate::lawn::surface(&line);
        let zz = tyv["elevation"].as_f64().unwrap_or(z.first().copied().unwrap_or(0.0)) as f32;
        let m = if kind == "grading" { "gravel" } else { "asphalt" };
        out.materials.push(Material { id: m.into(), base_color: color(m), texture: None, roughness: 0.9, vegetation: false });
        out.meshes.push(mesh(key.clone(), surf, m));
        let mut t = id.clone(); t[11] = zz + 0.02;
        out.instances.push(Instance { mesh: key, transform: t, tint: (1.0, 1.0, 1.0) });
        return out;
    }
    for (i, b) in bands.drain(..).enumerate() {
        let k = format!("{key}/{i}");
        out.materials.push(Material { id: b.mat.into(), base_color: color(b.mat), texture: None, roughness: 0.9, vegetation: b.mat == "hedge" });
        out.meshes.push(mesh(k.clone(), crate::linear::sweep(&line, &z, &b), b.mat));
        out.instances.push(Instance { mesh: k, transform: id.clone(), tint: (1.0, 1.0, 1.0) });
    }
    if kind == "road" && lod < 2 {
        let (seg, _) = crate::shape::segments(lod);
        let pole = crate::shape::lathe(&|_| 0.06, 0.0, 6.0, seg.min(8), 1, false);
        out.materials.push(Material { id: "pole".into(), base_color: color("pole"), texture: None, roughness: 0.4, vegetation: false });
        out.meshes.push(mesh("road-light".into(), pole, "pole"));
        let off = tyv["width"].as_f64().unwrap_or(6.0) / 2.0 + 0.5;
        for (p, n) in crate::linear::every(&line, tyv["light_spacing"].as_f64().unwrap_or(25.0)) {
            let (x, y) = (p.0 + n.0 * off, p.1 + n.1 * off);
            out.instances.push(Instance { mesh: "road-light".into(), transform: vec![1.0, 0.0, 0.0, x as f32, 0.0, 1.0, 0.0, y as f32, 0.0, 0.0, 1.0, 0.15], tint: (1.0, 1.0, 1.0) });
        }
    }
    out
}

fn species_of(ty: &str) -> Option<crate::season::Species> {
    let v: serde_json::Value = serde_json::from_str(ty).ok()?;
    let n = v["species"].as_str()?;
    let mut s = crate::season::species().into_iter().find(|s| s.name == n)?;
    if let Some(h) = v["height"].as_f64() { s.height = Some(h); }
    if let Some(c) = v["crown"].as_f64() { s.crown = Some(c); }
    if let Some(h) = v["habit"].as_str() { s.habit = h.into(); }
    if let Some(h) = v["leaf_habit"].as_str() { s.leaf_habit = h.into(); }
    Some(s)
}

fn hex(c: &str) -> (f64, f64, f64) {
    let n = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0x406030);
    (((n >> 16) & 255) as f64 / 255.0, ((n >> 8) & 255) as f64 / 255.0, (n & 255) as f64 / 255.0)
}

fn mesh(key: String, m: crate::shape::Mesh, material: &str) -> Mesh {
    Mesh { key, positions: m.pos, normals: m.nrm, uvs: m.uv, sway: m.sway, indices: m.idx, material: material.into() }
}

fn points(data: &[u8]) -> Vec<Point2> {
    let v: serde_json::Value = serde_json::from_slice(data).unwrap_or_default();
    v["pts"].as_array().into_iter().flatten()
        .filter_map(|p| Some(Point2 { x: p[0].as_f64()?, y: p[1].as_f64()? })).collect()
}

export!(Site);
}
