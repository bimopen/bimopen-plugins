// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Site plugin (API 0.1): Plant, Lawn, Hedge, Road, Path, Parking, ParkingArea, Grading.

pub mod manifest;
pub mod season;
pub mod shape;
pub mod lawn;
pub mod linear;
pub mod junction;
pub mod tree;
pub mod leaftex;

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
            out.materials.push(Material { id: "grass".into(), base_color: (0.3, 0.55, 0.2, 1.0), texture: None, image: None, roughness: 0.9, sways: true, casts_shadow: false });
            let base = crate::lawn::lawn_colour(crate::season::month_north(ctx.month, ctx.latitude));
            // The ground under the blades: the mockup's lawn texture times the season's colour (taken as linear).
            let gt = [base.0, base.1, base.2].map(|c| c.powf(1.0 / 2.2));
            out.materials.push(Material { id: "lawn-ground".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(Image { width: 512, height: 512, rgba: crate::leaftex::lawn_texture(gt), alpha_cutoff: 0.0 }), roughness: 0.95, sways: false, casts_shadow: true });
            out.meshes.push(mesh(format!("lawn#{}/{}", data.len(), crate::season::month_north(ctx.month, ctx.latitude)), crate::lawn::surface(&poly), "lawn-ground"));
            for v in 0..4 { out.meshes.push(mesh(format!("turf{lod}/{v}"), crate::lawn::turf_mesh(lod, v + 1), "grass")); }
            // The lawn's ground 15 mm over the terrain, as the mockup lifts it.
            let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z + 0.015];
            out.instances.push(Instance { mesh: format!("lawn#{}/{}", data.len(), crate::season::month_north(ctx.month, ctx.latitude)), transform: id.to_vec(), tint: (1.0, 1.0, 1.0) });
            let tp: Vec<Point2> = crate::lawn::tufts(&poly, lod).into_iter().map(|(x, y)| Point2 { x, y }).collect();
            let tz = bimopen::plugin::host::terrain_heights(&tp);
            for (i, p) in tp.iter().enumerate() {
                let zz = tz.get(i).copied().flatten().map(|v| v as f32).unwrap_or(z);
                // Four patch variants, each turned a quarter: no visible tiling.
                let (c, s) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][i % 4];
                out.instances.push(Instance { mesh: format!("turf{lod}/{}", (i / 4 + i * 7) % 4), transform: vec![c, -s, 0.0, p.x as f32, s, c, 0.0, p.y as f32, 0.0, 0.0, 1.0, zz], tint: crate::lawn::patch_tint(base, (p.x, p.y)) });
            }
            return out;
        }
        if kind == "junction" {
            let v: serde_json::Value = serde_json::from_slice(&data).unwrap_or_default();
            let spec = crate::junction::Spec::from_json(&v["inst"]);
            let z = bimopen::plugin::host::terrain_heights(&[Point2 { x: spec.centre.0, y: spec.centre.1 }]).first().copied().flatten().unwrap_or(0.0);
            for (i, part) in crate::junction::parts(&spec).into_iter().enumerate() {
                let k = format!("junction#{:x}/{i}", data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)));
                let mut m = crate::lawn::surface(&part.poly);
                m.pos.chunks_exact_mut(3).for_each(|p| p[2] = (z + part.h) as f32);
                out.materials.push(Material { id: part.mat.into(), base_color: color(part.mat), texture: None, image: None, roughness: 0.9, sways: false, casts_shadow: true });
                out.meshes.push(mesh(k.clone(), m, part.mat));
                out.instances.push(Instance { mesh: k, transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], tint: (1.0, 1.0, 1.0) });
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
            crate::season::Foliage::Autumn => autumn(&sp.name).unwrap_or((0.75, 0.45, 0.15)),
            crate::season::Foliage::Budding => (0.55, 0.75, 0.35),
            _ => (0.25, 0.45, 0.18),
        };
        let leaf = if crate::season::flowering(&sp, m) { sp.flower.as_ref().map(|f| hex(&f.color)).unwrap_or(leaf) } else { leaf };
        out.materials.push(Material { id: "bark".into(), base_color: (0.35, 0.27, 0.2, 1.0), texture: Some("assets/bark_brown_02_albedo.webp".into()), image: None, roughness: 0.9, sways: false, casts_shadow: true });
        leaf_materials(&mut out, crate::tree::js_shape(&sp.leaf));
        out.materials.push(Material { id: "litter".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(leaf_image("leaflet")), roughness: 0.7, sways: false, casts_shadow: false });
        out.meshes.push(mesh(format!("{key}/trunk"), trunk, "bark"));
        // Every tree: the root flare blended into its trunk, scaled with it.
        let is_tree = matches!(sp.category.as_str(), "tree" | "conifer" | "palm");
        if is_tree {
            let rt = (sp.height.unwrap_or(1.0) * 0.018).max(0.02);
            out.meshes.push(mesh(format!("{key}/flare"), crate::shape::root_flare(rt, (rt * 3.5).max(0.15), sp.name.len() as u32, lod), "bark"));
        }
        let bare = fol == crate::season::Foliage::Bare;
        // Autumn and winter: deciduous trees drop leaves on the ground under the crown.
        let litter = is_tree && sp.leaf_habit == "deciduous" && matches!(m, 10 | 11 | 12 | 1) && lod < 2;
        if litter {
            let rc = sp.crown.unwrap_or(4.0) / 2.0;
            out.meshes.push(mesh(format!("{key}/litter{m}"), crate::lawn::litter_mesh(rc, if m == 10 { 250 } else { 700 } / (lod as u32 + 1), sp.name.len() as u32), "litter"));
        }
        let crowns = if bare { vec![] } else { leaf_meshes(&mut out, &format!("{key}/crown"), crown) };
        for (i, p) in pts.iter().enumerate() {
            let zz = z.get(i).copied().flatten().unwrap_or(0.0) as f32;
            let t = vec![1.0, 0.0, 0.0, p.x as f32, 0.0, 1.0, 0.0, p.y as f32, 0.0, 0.0, 1.0, zz];
            out.instances.push(Instance { mesh: format!("{key}/trunk"), transform: t.clone(), tint: (1.0, 1.0, 1.0) });
            if is_tree { out.instances.push(Instance { mesh: format!("{key}/flare"), transform: t.clone(), tint: (1.0, 1.0, 1.0) }); }
            if litter { out.instances.push(Instance { mesh: format!("{key}/litter{m}"), transform: t.clone(), tint: (0.55, 0.36, 0.16) }); }
            for k in &crowns { out.instances.push(Instance { mesh: k.clone(), transform: t.clone(), tint: ((leaf.0 / 0.25).min(4.0) as f32, (leaf.1 / 0.45).min(4.0) as f32, (leaf.2 / 0.18).min(4.0) as f32) }); }
        }
        out
    }
    fn symbol(_ctx: Context, kind: String, ty: String, data: Vec<u8>, v: ViewKind, d: Detail) -> Vec<Polyline> {
        let pts = points(&data);
        let det = match d { Detail::Coarse => 0, Detail::Medium => 1, Detail::Fine => 2 };
        if kind == "junction" {
            let v: serde_json::Value = serde_json::from_slice(&data).unwrap_or_default();
            let spec = crate::junction::Spec::from_json(&v["inst"]);
            return crate::junction::parts(&spec).into_iter().map(|p| Polyline { points: p.poly.into_iter().map(|(x, y)| Point2 { x, y }).collect(), closed: true, fill: None, weight: 1 }).collect();
        }
        if kind == "lawn" { return vec![Polyline { points: pts, closed: true, fill: (det > 0).then_some((0.55, 0.75, 0.45)), weight: 1 }]; }
        if kind != "plant" {
            let tyv: serde_json::Value = serde_json::from_str(&ty).unwrap_or_default();
            let mut line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
            if kind == "road" {
                let parks: Vec<Vec<(f64, f64)>> = bimopen::plugin::host::regions("parking-area").into_iter().chain(bimopen::plugin::host::regions("junction")).map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect();
                if !parks.is_empty() { line = crate::linear::clip_at(&line, &parks); }
            }
            let mut lines = match kind.as_str() {
                "parking-area" => { let mut v = vec![(line.clone(), true)]; v.extend(crate::linear::area_stalls(&line, 2.5, 5.0).into_iter().map(|l| (l, false))); v }
                "grading" => vec![(line.clone(), true)],
                "road" | "path" => {
                    // Band edges, side ones cut at junctions as in 3D.
                    let others: Vec<Vec<(f64, f64)>> = if kind == "path" { vec![] } else { bimopen::plugin::host::regions("road") }.into_iter().map(|r| r.iter().map(|p| (p.x, p.y)).collect()).filter(|o: &Vec<(f64, f64)>| *o != line).collect();
                    let half = crate::linear::carriage(&tyv);
                    let rr = tyv["verge"].as_f64().unwrap_or(1.0) + tyv["parking_bay"].as_f64().unwrap_or(0.0) + tyv["kerb"].as_f64().unwrap_or(0.15) + tyv["sidewalk"].as_f64().unwrap_or(1.5);
                    let js = crate::linear::junctions(&line, &others, half);
                    let total = crate::linear::stations(&line).last().copied().unwrap_or(0.0);
                    let on = |p: (f64, f64)| others.iter().any(|o| o.windows(2).any(|w| dist_seg(p, w[0], w[1]) <= half + 0.01));
                    let (s0, s1) = (if line.first().is_some_and(|&p| on(p)) { half + rr } else { 0.0 }, if line.last().is_some_and(|&p| on(p)) { half + rr } else { 0.0 });
                    let mut v = vec![];
                    for b in crate::linear::section(&kind, &tyv) {
                        for o in [b.a, b.b] {
                            if crate::linear::is_side(&b) {
                                let side = if b.a + b.b > 0.0 { 1.0 } else { -1.0 };
                                for (a, c) in crate::linear::kept(total, &js, side, half + rr, s0, s1) { v.push((crate::linear::plan_offset(&crate::linear::sub(&line, a, c), o), false)); }
                            } else { v.push((crate::linear::plan_offset(&line, o), false)); }
                        }
                    }
                    // Lamps (small circles) and tree pits, as in 3D.
                    let kerb_out = crate::linear::kerb_outer(&tyv);
                    let (lamp_o, tree_o) = (kerb_out + tyv["lamp_offset"].as_f64().unwrap_or(0.5), kerb_out + tyv["tree_offset"].as_f64().unwrap_or(1.2));
                    let pit = crate::linear::pit(&tyv);
                    for (i, (p, n)) in crate::linear::every(&line, tyv["light_spacing"].as_f64().unwrap_or(25.0) / 2.0).into_iter().enumerate() {
                        let arr = tyv[if i % 2 == 0 { "lamp_arrangement" } else { "tree_arrangement" }].as_str().unwrap_or("Symmetric");
                        for &sg in crate::linear::sides(arr, i / 2) {
                            let o = if i % 2 == 0 { lamp_o } else { tree_o };
                            let c = (p.0 + n.0 * o * sg, p.1 + n.1 * o * sg);
                            let shape: Vec<(f64, f64)> = if i % 2 == 0 { (0..12).map(|k| { let a = k as f64 / 12.0 * std::f64::consts::TAU; (c.0 + 0.15 * a.cos(), c.1 + 0.15 * a.sin()) }).collect() }
                                else { pit.iter().map(|&(x, y)| (c.0 + x * n.1 + y * n.0, c.1 - x * n.0 + y * n.1)).collect() };
                            v.push((shape, true));
                        }
                    }
                    v
                }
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
    match mat { "hedge" => (0.2, 0.4, 0.15, 1.0), "asphalt" => (0.25, 0.25, 0.27, 1.0), "sidewalk" => (0.54, 0.54, 0.53, 1.0), "joint" => (0.36, 0.36, 0.36, 1.0), "gravel" => (0.78, 0.72, 0.6, 1.0), "pole" => (0.3, 0.3, 0.32, 1.0), "verge" => (0.35, 0.55, 0.25, 1.0), "kerb" => (0.62, 0.62, 0.6, 1.0), "bay" => (0.32, 0.32, 0.34, 1.0), "pit" => (0.28, 0.2, 0.14, 1.0), "marking" => (0.95, 0.95, 0.93, 1.0), "marking-area" => (0.8, 0.8, 0.78, 1.0), "pit-Soil" => (0.29, 0.23, 0.16, 1.0), "pit-Mulch" => (0.24, 0.17, 0.12, 1.0), "pit-Grass" => (0.36, 0.5, 0.26, 1.0), "pit-Grate" => (0.17, 0.17, 0.18, 1.0), "concrete" => (0.66, 0.65, 0.62, 1.0), _ => (0.5, 0.5, 0.5, 1.0) }
}

fn linear_regen(kind: &str, ty: &str, data: &[u8], pts: &[Point2], lod: u8, mut out: Output) -> Output {
    let tyv: serde_json::Value = serde_json::from_str(ty).unwrap_or_default();
    let mut line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
    // An access road ends at the parking boundary.
    let parks: Vec<Vec<(f64, f64)>> = if kind == "road" { bimopen::plugin::host::regions("parking-area").into_iter().chain(bimopen::plugin::host::regions("junction")).map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect() } else { vec![] };
    // A road crossing a roundabout keeps both ends: the stretch inside is cut from every band.
    let jun: Vec<Vec<(f64, f64)>> = if kind == "road" { bimopen::plugin::host::regions("junction").into_iter().map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect() } else { vec![] };
    let parks: Vec<Vec<(f64, f64)>> = parks.into_iter().filter(|r| !jun.contains(r)).collect();
    let clipped = !parks.is_empty() && crate::linear::clip_at(&line, &parks).len() != line.len() || parks.iter().any(|r| line.last().is_some_and(|&p| crate::lawn::inside(p, r)));
    if !parks.is_empty() { line = crate::linear::clip_at(&line, &parks); }
    let ring_gaps = crate::linear::inside_gaps(&line, &jun);
    let pts: Vec<Point2> = line.iter().map(|&(x, y)| Point2 { x, y }).collect();
    let pts = &pts[..];
    let z: Vec<f64> = bimopen::plugin::host::terrain_heights(pts).into_iter().map(|v| v.unwrap_or(0.0)).collect();
    let key = format!("{kind}#{:x}", data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)));
    let id = vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut bands = crate::linear::section(kind, &tyv);
    if matches!(kind, "parking-area" | "grading") {
        let surf = crate::lawn::surface(&line);
        let zz = tyv["elevation"].as_f64().unwrap_or(z.first().copied().unwrap_or(0.0)) as f32;
        let m = if kind == "grading" { "gravel" } else { "asphalt" };
        out.materials.push(Material { id: m.into(), base_color: color(m), texture: None, image: None, roughness: 0.9, sways: false, casts_shadow: true });
        out.meshes.push(mesh(key.clone(), surf, m));
        let mut t = id.clone(); t[11] = zz + 0.02;
        out.instances.push(Instance { mesh: key, transform: t, tint: (1.0, 1.0, 1.0) });
        return out;
    }
    // Junctions: the joining road cuts the other's side bands; kerbs turn in at the corners.
    let f = |k: &str, d: f64| tyv[k].as_f64().unwrap_or(d);
    let rr = f("verge", 1.0) + f("parking_bay", 0.0) + f("kerb", 0.15) + f("sidewalk", 1.5);
    let half = crate::linear::carriage(&tyv);
    let others: Vec<Vec<(f64, f64)>> = if kind == "road" { bimopen::plugin::host::regions("road").into_iter().map(|r| r.iter().map(|p| (p.x, p.y)).collect()).filter(|o: &Vec<(f64, f64)>| *o != line).collect() } else { vec![] };
    let js = crate::linear::junctions(&line, &others, half);
    let total = crate::linear::stations(&line).last().copied().unwrap_or(0.0);
    // This road's ends lying on another road: its side bands stop short of it, by its half width and the corner.
    let on_other = |p: (f64, f64)| others.iter().any(|o| !crate::linear::junctions(o, &[vec![p, (p.0 + 1e-3, p.1)]], half).is_empty() || o.windows(2).any(|w| dist_seg(p, w[0], w[1]) <= half + 0.01));
    let start_on = line.first().is_some_and(|&p| on_other(p));
    let end_on = line.last().is_some_and(|&p| on_other(p));
    let trim = half + rr;
    for (i, b) in bands.drain(..).enumerate() {
        // «Verge material»: Grass, Gravel or Paving.
        let vm = tyv["verge_material"].as_str().unwrap_or("Grass");
        let base = if b.mat == "verge" { color(match vm { "Gravel" => "gravel", "Paving" => "sidewalk", _ => "verge" }) } else { color(b.mat) };
        out.materials.push(Material { id: b.mat.into(), base_color: base, texture: None, image: None, roughness: 0.9, sways: b.mat == "hedge", casts_shadow: true });
        let parts: Vec<Vec<(f64, f64)>> = if kind == "road" && crate::linear::is_side(&b) {
            let side = if b.a + b.b > 0.0 { 1.0 } else { -1.0 };
            crate::linear::kept(total, &js, side, half + rr, if start_on { trim } else { 0.0 }, if end_on { trim } else { 0.0 }).into_iter().map(|(a, c)| crate::linear::sub(&line, a, c)).collect()
        } else { vec![line.clone()] };
        let parts: Vec<Vec<(f64, f64)>> = if ring_gaps.is_empty() { parts } else {
            let full = crate::linear::stations(&line).last().copied().unwrap_or(0.0);
            let spans = if crate::linear::is_side(&b) && kind == "road" {
                let side = if b.a + b.b > 0.0 { 1.0 } else { -1.0 };
                crate::linear::kept(full, &js, side, half + rr, if start_on { trim } else { 0.0 }, if end_on { trim } else { 0.0 })
            } else { vec![(0.0, full)] };
            crate::linear::minus(spans, &ring_gaps).into_iter().map(|(a, c)| crate::linear::sub(&line, a, c)).collect()
        };
        for (j, part) in parts.iter().enumerate() {
            // Mid-grey sidewalk slabs: a joint across every metre.
            if b.mat == "sidewalk" && lod < 2 {
                if !out.meshes.iter().any(|m| m.key == "sidewalk-joint") {
                    out.materials.push(Material { id: "joint".into(), base_color: color("joint"), texture: None, image: None, roughness: 1.0, sways: false, casts_shadow: true });
                    out.meshes.push(mesh("sidewalk-joint".into(), crate::shape::beam((-0.006, 0.0), (0.006, 0.0), 0.0, &[(-0.5, 0.0), (0.5, 0.0), (0.5, 0.002), (-0.5, 0.002)]), "joint"));
                }
                let mid = (b.a + b.b) / 2.0;
                let scale = (b.b - b.a).abs() as f32;
                for (p, n) in crate::linear::every(part, 1.0) {
                    let (x, y) = (p.0 + n.0 * mid, p.1 + n.1 * mid);
                    let zz = bimopen::plugin::host::terrain_heights(&[Point2 { x, y }]).first().copied().flatten().unwrap_or(0.0) as f32 + b.h as f32;
                    out.instances.push(Instance { mesh: "sidewalk-joint".into(), transform: vec![n.1 as f32, n.0 as f32 * scale, 0.0, x as f32, -n.0 as f32, n.1 as f32 * scale, 0.0, y as f32, 0.0, 0.0, 1.0, zz], tint: (1.0, 1.0, 1.0) });
                }
            }
            let k = format!("{key}/{i}/{j}");
            let pz: Vec<f64> = bimopen::plugin::host::terrain_heights(&part.iter().map(|&(x, y)| Point2 { x, y }).collect::<Vec<_>>()).into_iter().map(|v| v.unwrap_or(0.0)).collect();
            out.meshes.push(mesh(k.clone(), crate::linear::sweep(part, &pz, &b), b.mat));
            out.instances.push(Instance { mesh: k, transform: id.clone(), tint: (1.0, 1.0, 1.0) });
        }
    }
    // Corner kerbs at this road's ends that join another road.
    if kind == "road" && line.len() >= 2 {
        let oj = half + f("verge", 1.0) + f("parking_bay", 0.0);
        for (on, j, nxt) in [(start_on, line[0], line[1]), (end_on, line[line.len() - 1], line[line.len() - 2])] {
            if !on { continue }
            let l = ((nxt.0 - j.0).powi(2) + (nxt.1 - j.1).powi(2)).sqrt().max(1e-9);
            let e = ((nxt.0 - j.0) / l, (nxt.1 - j.1) / l);
            let n = (-e.1, e.0);
            for sg in [-1.0f64, 1.0] {
                let c = (j.0 + e.0 * (oj + rr) + n.0 * sg * (oj + rr), j.1 + e.1 * (oj + rr) + n.1 * sg * (oj + rr));
                let arc = crate::linear::corner(c, (-e.0, -e.1), (-n.0 * sg, -n.1 * sg), rr);
                let kb = crate::linear::Band { a: -0.075, b: 0.075, h: 0.18, mat: "kerb" };
                let az = vec![z.first().copied().unwrap_or(0.0); arc.len()];
                let k = format!("{key}/corner{}{sg}", if j == line[0] { 0 } else { 1 });
                out.meshes.push(mesh(k.clone(), crate::linear::sweep(&arc, &az, &kb), "kerb"));
                out.instances.push(Instance { mesh: k, transform: id.clone(), tint: (1.0, 1.0, 1.0) });
            }
        }
    }
    // The sidewalk stops with a kerb across its end where the road meets the parking.
    if kind == "road" && clipped && line.len() >= 2 {
        let (p, q) = (line[line.len() - 2], line[line.len() - 1]);
        let l = ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt().max(1e-9);
        let (dx, dy) = ((q.0 - p.0) / l, (q.1 - p.1) / l);
        let f = |k: &str, d: f64| tyv[k].as_f64().unwrap_or(d);
        let (inner, outer) = (f("width", 6.0) / 2.0 + f("verge", 1.0) + f("parking_bay", 0.0), crate::linear::sidewalk_mid(&tyv) + f("sidewalk", 1.5) / 2.0);
        let zq = z.last().copied().unwrap_or(0.0);
        for sg in [-1.0, 1.0] {
            let at = |o: f64| (q.0 - dy * o * sg, q.1 + dx * o * sg);
            let end = [at(inner), at(outer)];
            let b = crate::linear::Band { a: -0.075, b: 0.075, h: 0.18, mat: "kerb" };
            let k = format!("{key}/end{sg}");
            out.meshes.push(mesh(k.clone(), crate::linear::sweep(&end, &[zq, zq], &b), "kerb"));
            out.instances.push(Instance { mesh: k, transform: id.clone(), tint: (1.0, 1.0, 1.0) });
        }
    }
    // Lamps and trees on the sidewalk, alternating, on both sides; each tree centred in its pit.
    // Paths place lamps and trees as roads do: spacing, arrangement, offset from the edge.
    // Hedge: leafy sprigs over its sides and top, so it reads as foliage, not a box.
    if kind == "hedge" && lod < 2 {
        let tyv: serde_json::Value = serde_json::from_str(ty).unwrap_or_default();
        let id = tyv["hedge"].as_str().unwrap_or("h_privet");
        if let Some(mut t) = crate::tree::hedge_type(id).or_else(|| crate::tree::hedge_type("h_privet")) {
            if let Some(w) = tyv["width"].as_f64() { t.w = w; }
            if let Some(h) = tyv["height"].as_f64() { t.h = h; }
            // plan (x, y) -> generator (x, z = -y)
            let segs: Vec<([f64; 2], [f64; 2])> = line.windows(2).map(|s| ([s[0].0, -s[0].1], [s[1].0, -s[1].1])).collect();
            let inst = crate::tree::build_hedge(&segs, &t, 11, 0, 0.0, 0.0);
            let mut leaves: [crate::shape::Mesh; 8] = std::array::from_fn(|_| crate::shape::Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] });
            let mut cc = [0.0; 3];
            for i in &inst { for k in 0..3 { cc[k] += i.o[k] / inst.len().max(1) as f64; } }
            crate::tree::leaf_instances(&mut leaves, &inst, 1.0, 1.0, cc, 0.0, crate::tree::greens(id), t.h);
            leaf_materials(&mut out, crate::tree::js_shape(t.leaf));
            let keys = leaf_meshes(&mut out, &format!("{key}/leaves{lod}"), leaves);
            let zs = bimopen::plugin::host::terrain_heights(pts);
            let z0 = zs.first().copied().flatten().unwrap_or(0.0) as f32;
            for lk in keys { out.instances.push(Instance { mesh: lk, transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z0], tint: (1.0, 1.0, 1.0) }); }
        }
    }
    if matches!(kind, "road" | "path") && lod < 2 {
        let (seg, _) = crate::shape::segments(lod);
        let pole = crate::shape::lathe(&|_| 0.06, 0.0, 6.0, seg.min(8), 1, false);
        out.materials.push(Material { id: "pole".into(), base_color: color("pole"), texture: None, image: None, roughness: 0.4, sways: false, casts_shadow: true });
        out.materials.push(Material { id: "pit".into(), base_color: color("pit"), texture: None, image: None, roughness: 1.0, sways: false, casts_shadow: true });
        out.meshes.push(mesh("road-light".into(), pole, "pole"));
        let tree = crate::season::species().into_iter().find(|s| s.name == "Small-leaved lime");
        let kerb_out = crate::linear::kerb_outer(&tyv);
        let (lamp_o, tree_o) = (kerb_out + f("lamp_offset", 0.5), kerb_out + f("tree_offset", 1.2));
        let pit = crate::linear::pit(&tyv);
        let step = tyv["light_spacing"].as_f64().unwrap_or(25.0) / 2.0;
        // They stand on the paving: a sidewalk's top, a path's surface.
        let top = crate::linear::section(kind, &tyv).last().map_or(0.15, |b| b.h) as f32;
        for (i, (p, n)) in crate::linear::every(&line, step).into_iter().enumerate().filter(|(_, (p, _))| !jun.iter().any(|r| crate::lawn::inside(*p, r))) {
            let arr = tyv[if i % 2 == 0 { "lamp_arrangement" } else { "tree_arrangement" }].as_str().unwrap_or("Symmetric");
            for &sg in crate::linear::sides(arr, i / 2) {
                let o = if i % 2 == 0 { lamp_o } else { tree_o };
                let (x, y) = (p.0 + n.0 * o * sg, p.1 + n.1 * o * sg);
                let zz = bimopen::plugin::host::terrain_heights(&[Point2 { x, y }]).first().copied().flatten().unwrap_or(0.0) as f32;
                // Turned with the road: the pit's sides follow the kerb.
                let t = vec![n.1 as f32, n.0 as f32, 0.0, x as f32, -n.0 as f32, n.1 as f32, 0.0, y as f32, 0.0, 0.0, 1.0, zz + top];
                if i % 2 == 0 {
                    out.instances.push(Instance { mesh: "road-light".into(), transform: t, tint: (1.0, 1.0, 1.0) });
                } else if let Some(sp) = &tree {
                    let mut sp = sp.clone();
                    (sp.height, sp.crown) = (Some(8.0), Some(4.0));
                    let (trunk, crown) = crate::shape::plant_meshes(&sp, lod);
                    if !out.meshes.iter().any(|m| m.key == "street-tree/trunk") {
                        leaf_materials(&mut out, crate::tree::js_shape(&sp.leaf));
                        out.materials.push(Material { id: "bark".into(), base_color: (0.35, 0.27, 0.2, 1.0), texture: None, image: None, roughness: 0.9, sways: false, casts_shadow: true });
                        out.meshes.push(mesh("street-tree/trunk".into(), trunk, "bark"));
                        leaf_meshes(&mut out, "street-tree/crown", crown);
                    }
                    // The tree stands on the pit's soil: the sidewalk's top less the recess.
                    let mut tp = t.clone();
                    tp[11] += 0.003;
                    let mut soil = t.clone();
                    soil[11] -= f("pit_recess", 0.05) as f32;
                    // «Pit finish»: soil, mulch, grass at the soil; a grate flush with the paving.
                    let fin = tyv["pit_finish"].as_str().unwrap_or("Mulch");
                    let shape_key = format!("{}-{}-{}", tyv["tree_pit"].as_str().unwrap_or("Square"), f("tree_pit_size", 1.2), f("pit_recess", 0.05));
                    let pk = format!("tree-pit/{fin}/{shape_key}");
                    let kk = format!("tree-pit/kerb/{shape_key}");
                    if !out.meshes.iter().any(|m| m.key == pk) {
                        out.materials.push(Material { id: pk.clone(), base_color: color(&format!("pit-{fin}")), texture: None, image: None, roughness: if fin == "Grate" { 0.5 } else { 1.0 }, sways: false, casts_shadow: true });
                        out.meshes.push(mesh(pk.clone(), crate::lawn::surface(&pit), &pk));
                        // The 9 cm bevelled concrete kerb round the pit, its top flush with the paving.
                        let rec = f("pit_recess", 0.05);
                        let prof = crate::shape::kerb_profile(rec + 0.013);
                        let mut k = crate::shape::Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] };
                        for i in 0..pit.len() {
                            let (a, b) = (pit[i], pit[(i + 1) % pit.len()]);
                            let e = crate::shape::beam(b, a, 0.0, &prof);
                            let base = k.sway.len() as u32;
                            k.pos.extend(e.pos); k.nrm.extend(e.nrm); k.uv.extend(e.uv); k.sway.extend(e.sway);
                            k.idx.extend(e.idx.iter().map(|x| x + base));
                        }
                        out.materials.push(Material { id: "pit-kerb".into(), base_color: color("concrete"), texture: None, image: None, roughness: 0.8, sways: false, casts_shadow: true });
                        out.meshes.push(mesh(kk.clone(), k, "pit-kerb"));
                        // Root flare blended into the trunk, standing on the soil.
                        let rt = (8.0f64 * 0.018).max(0.02);
                        out.meshes.push(mesh("street-tree/flare".into(), crate::shape::root_flare(rt, (rt * 3.5).max(0.15), 11, lod), "bark"));
                    }
                    if fin == "Grate" { tp[11] = t[11] - 0.005; } else { tp[11] = soil[11] + 0.004; }
                    out.instances.push(Instance { mesh: pk.clone(), transform: tp, tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: kk, transform: t.clone(), tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: "street-tree/flare".into(), transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: "street-tree/trunk".into(), transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    for k in out.meshes.iter().filter(|m| m.key.starts_with("street-tree/crown")).map(|m| m.key.clone()).collect::<Vec<_>>() {
                        out.instances.push(Instance { mesh: k, transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    }
                }
            }
        }
    }
    out
}

fn dist_seg(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    ((p.0 - a.0 - dx * t).powi(2) + (p.1 - a.1 - dy * t).powi(2)).sqrt()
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

/// First autumn colour of the species (the mockup's AUTUMN table).
fn autumn(name: &str) -> Option<(f64, f64, f64)> {
    let n = name.to_lowercase();
    const T: [(&str, &str); 9] = [("cherry", "#d0702a"), ("red maple", "#c0302a"), ("maple", "#d8b040"), ("oak", "#8a6a30"), ("beech", "#b8743a"),
        ("birch", "#d8c040"), ("ginkgo", "#e8c838"), ("lime", "#c8a840"), ("plane", "#a08040")];
    if n.contains("laurel") || n.contains("holm") || n.contains("cork") { return None; }
    T.iter().find(|(k, _)| n.contains(k)).map(|(_, c)| hex(c))
}

fn hex(c: &str) -> (f64, f64, f64) {
    let n = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0x406030);
    (((n >> 16) & 255) as f64 / 255.0, ((n >> 8) & 255) as f64 / 255.0, (n & 255) as f64 / 255.0)
}

fn mesh(key: String, m: crate::shape::Mesh, material: &str) -> Mesh {
    Mesh { key, positions: m.pos, normals: m.nrm, uvs: m.uv, sway: m.sway, colors: m.col, instances: m.inst, indices: m.idx, material: material.into() }
}

fn points(data: &[u8]) -> Vec<Point2> {
    let v: serde_json::Value = serde_json::from_slice(data).unwrap_or_default();
    v["pts"].as_array().into_iter().flatten()
        .filter_map(|p| Some(Point2 { x: p[0].as_f64()?, y: p[1].as_f64()? })).collect()
}

/// A leaf shape's card texture (512 texels, cut at alpha 0.5 as the mockup's alphaTest).
fn leaf_image(shape: &str) -> Image {
    Image { width: 512, height: 512, rgba: crate::leaftex::leaf_texture(shape, 512), alpha_cutoff: 0.5 }
}

/// The four card variants of a leaf shape: materials `leaf0`..`leaf3`, each a quadrant.
fn leaf_materials(out: &mut Output, shape: &str) {
    let full = crate::leaftex::leaf_texture(shape, 512);
    for q in 0..4usize {
        let (ox, oy) = ((q % 2) * 256, (q / 2) * 256);
        let rgba: Vec<u8> = (0..256).flat_map(|y| full[((oy + y) * 512 + ox) * 4..((oy + y) * 512 + ox + 256) * 4].to_vec()).collect();
        let image = Some(Image { width: 256, height: 256, rgba, alpha_cutoff: 0.5 });
        out.materials.push(Material { id: format!("leaf{q}"), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image, roughness: 0.7, sways: true, casts_shadow: true });
    }
}

/// The card templates with instances, as meshes `{base}{j}`; their keys.
fn leaf_meshes(out: &mut Output, base: &str, leaves: [crate::shape::Mesh; 8]) -> Vec<String> {
    let mut keys = vec![];
    for (j, m) in leaves.into_iter().enumerate().filter(|(_, m)| !m.inst.is_empty()) {
        let k = format!("{base}{j}");
        out.meshes.push(mesh(k.clone(), m, &format!("leaf{}", j % 4)));
        keys.push(k);
    }
    keys
}

export!(Site);
}

