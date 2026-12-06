// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Site plugin (API 0.1): Plant, Lawn, Hedge, Road, Path, Parking, ParkingArea, Grading.

pub mod manifest;
pub mod clear;
pub mod season;
pub mod shape;
pub mod lawn;
pub mod linear;
pub mod junction;
pub mod tree;
pub mod leaftex;
pub mod detail;
pub mod jsmath;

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
    fn host_fields(_category: String, _ty: String, _shape: String) -> String { "[]".into() }
    fn labels(_ctx: Context, _kind: String, _ty: String, _data: Vec<u8>, _v: ViewKind, _d: Detail) -> Vec<Label> { Vec::new() }
    fn symbol3(_ctx: Context, _kind: String, _ty: String, _data: Vec<u8>, _v: ViewKind, _d: Detail) -> Vec<Polyline3> { Vec::new() }
    fn regen(ctx: Context, kind: String, ty: String, data: Vec<u8>, lod: u8) -> Output {
        let pts = points(&data);
        let mut out = Output { meshes: vec![], materials: vec![], instances: vec![], outline: pts.clone() };
        if kind == "lawn" {
            let poly: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
            let z = bimopen::plugin::host::terrain_heights(&pts).first().copied().flatten().unwrap_or(0.0) as f32;
            let (tyv, inst): (serde_json::Value, serde_json::Value) = (serde_json::from_str(&ty).unwrap_or_default(), inst_of(&data));
            let num = |k: &str, t: &str, d: f64| inst[k].as_f64().or(tyv[t].as_f64()).unwrap_or(d);
            // Type: tint, wide-blade share, clover; instance: density, blade height, worn patches.
            // "Colour tint" multiplies the season's grass colour (white: as it is); the old single type's green reads as white.
            let tint = tyv["tint"].as_str().filter(|t| *t != "#4c8c33").map_or((1.0, 1.0, 1.0), hex);
            let dry = tyv["dry_colour"].as_str().map_or((0.55, 0.54, 0.36), hex);
            let (mix, clover, flowers) = (tyv["mix"].as_f64().unwrap_or(0.2) as f32, (tyv["clover"].as_f64().unwrap_or(0.0) / 100.0) as f32, tyv["wildflowers"].as_f64().unwrap_or(0.0) / 100.0);
            let worn = inst["worn"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
            // The turf patches are baked at meadow grass's 140 blades/m² and 0.16 m.
            let keep = (num("density", "density", 140.0) / 140.0).clamp(0.05, 4.0);
            let (hs, ws) = ((num("height", "blade_height", 0.16) / 0.16) as f32, tyv["blade_width"].as_f64().unwrap_or(1.0) as f32);
            // (The type's tint is already in each tuft's tint, through the base colour.)
            let grass = (1.0 - 0.2 * mix, (1.0 + 0.1 * clover).min(1.0), 1.0 - 0.2 * mix);
            out.materials.push(Material { id: "grass".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(detail_image("grass", grass)), roughness: 0.9, sways: true, casts_shadow: false });
            relief(&mut out, "grass", "grass", Some(3.0));
            // "Season mode" Manual: the chosen season's middle month.
            let month = manual_season(&inst).map_or(crate::season::month_north(ctx.month, ctx.latitude), |d| (d / 30.44).floor() as u8 + 1);
            let base = crate::lawn::lawn_colour(month);
            let base = (base.0 * tint.0, base.1 * tint.1, base.2 * tint.2);
            // The ground under the blades: the mockup's lawn texture times the season's colour (linear).
            // (×1.15 as the mockup's ground; ×1.78: its lawn rendered at 15/07 14:30, mean (121,154,88), over ours, (65,90,50).)
            let gt = [base.0, base.1, base.2].map(|c| (c.powf(2.2) * 1.15 * 1.78).min(1.0));
            out.materials.push(Material { id: "lawn-ground".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(Image { width: 512, height: 512, rgba: crate::leaftex::lawn_texture(gt), alpha_cutoff: 0.0 }), roughness: 0.95, sways: false, casts_shadow: true });
            relief(&mut out, "lawn-ground", "lawn", Some(2.5));
            out.meshes.push(mesh(format!("lawn#{}/{}/{:x}", data.len(), month, fnv(ty.as_bytes())), crate::lawn::surface(&poly), "lawn-ground"));
            for v in 0..4 { out.meshes.push(mesh(format!("turf{lod}/{v}"), crate::lawn::turf_mesh(lod, v + 1), "grass")); }
            // The lawn's ground 15 mm over the terrain, as the mockup lifts it.
            let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z + 0.015];
            out.instances.push(Instance { mesh: format!("lawn#{}/{}/{:x}", data.len(), month, fnv(ty.as_bytes())), transform: id.to_vec(), tint: (1.0, 1.0, 1.0) });
            // (As the reference's `hardD(p) > 0.02` and `paved(p)`: no grass on what covers the ground.)
            let (lo, hi) = poly.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))));
            let covers: Vec<Vec<(f64, f64)>> = bimopen::plugin::ground::covering_footprints(Point2 { x: lo.0, y: lo.1 }, Point2 { x: hi.0, y: hi.1 })
                .into_iter().map(|c| c.iter().map(|p| (p.x, p.y)).collect()).collect();
            let all: Vec<(f64, f64)> = crate::lawn::tufts(&poly, lod).into_iter().filter(|&p| !crate::lawn::covered(p, &covers, 0.02)).collect();
            let n = ((all.len() as f64) * keep.min(1.0)).round() as usize;
            let tp: Vec<Point2> = all.iter().enumerate().filter(|(i, _)| n > 0 && i * n / all.len().max(1) != (i + 1) * n / all.len().max(1)).map(|(_, &(x, y))| Point2 { x, y }).collect();
            let tz = bimopen::plugin::host::terrain_heights(&tp);
            for (i, p) in tp.iter().enumerate() {
                let zz = tz.get(i).copied().flatten().map(|v| v as f32).unwrap_or(z);
                // Four patch variants, each turned a quarter: no visible tiling.
                let (c, s) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][i % 4];
                // Worn patches take the dry colour; wildflowers and clover tint some tufts.
                let h = crate::lawn::h21(p.x * 0.37, p.y * 0.41);
                let mut tn = crate::lawn::patch_tint(base, (p.x, p.y));
                if crate::lawn::vn(p.x * 0.2, p.y * 0.2) < worn { tn = (dry.0 / 0.3, dry.1 / 0.55, dry.2 / 0.2); }
                else if h < flowers { tn = (2.6, 2.4, 1.4); }
                else if h < flowers + clover as f64 { tn = (tn.0 * 0.85, tn.1 * 1.1, tn.2 * 0.85); }
                out.instances.push(Instance { mesh: format!("turf{lod}/{}", (i / 4 + i * 7) % 4), transform: vec![c * ws, -s * ws, 0.0, p.x as f32, s * ws, c * ws, 0.0, p.y as f32, 0.0, 0.0, hs, zz], tint: (tn.0 * 1.78, tn.1 * 1.78, tn.2 * 1.78) });
            }
            return out;
        }
        if kind == "junction" {
            let v: serde_json::Value = serde_json::from_slice(&data).unwrap_or_default();
            let spec = crate::junction::Spec::from_json(&v["inst"]);
            let z = bimopen::plugin::host::terrain_heights(&[Point2 { x: spec.centre.0, y: spec.centre.1 }]).first().copied().flatten().unwrap_or(0.0);
            // What it covers of the ground: its outer paving.
            out.outline = crate::junction::cover(&spec).into_iter().map(|(x, y)| Point2 { x, y }).collect();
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
        let inst = inst_of(&data);
        // "Season mode" Manual: the chosen season's mid day, at a temperate latitude.
        let ss = match manual_season(&inst) {
            Some(doy) => crate::season::season_state(45.0, doy),
            None => crate::season::season_state(ctx.latitude, crate::season::day_of_year(ctx.year, ctx.month, ctx.day)),
        };
        if kind != "plant" {
            let pts = located(&kind, &ty, &inst, &pts);
            out.outline = pts.clone();
            return linear_regen(&kind, &ty, &data, &pts, lod, &ss, out);
        }
        let Some(sp) = species_of(&ty) else { return out };
        let z = bimopen::plugin::host::terrain_heights(&pts);
        let seed = inst["seed"].as_f64().unwrap_or(1.0).max(0.0) as u32;
        let mut parts = crate::tree::plant_parts(&sp, lod, seed, &ss);
        let tyv: serde_json::Value = serde_json::from_str(&ty).unwrap_or_default();
        let leaf_tex = plant_rows(&mut parts, &tyv, &inst, &sp.name, &ss);
        // The crown far from the eye: lodPlant's cards from FAR_D metres.
        let mut far_parts = crate::tree::plant_parts_far(&sp, seed, &ss);
        plant_rows(&mut far_parts, &tyv, &inst, &sp.name, &ss);
        let key = format!("{}#{}#{}#{}#{}#{:x}", sp.name, lod, seed, ss.d as i32, (ss.amp * 100.0) as i32, fnv(format!("{ty}{inst}").as_bytes()));
        bark_material(&mut out, crate::tree::bark_kind(&sp));
        match leaf_tex { Some((shape, serrated)) => leaf_materials_cut(&mut out, shape, serrated), None => leaf_materials(&mut out, crate::tree::js_shape(&sp.leaf)) }
        if crate::season::bounce_of(&sp) > 0.0 { leaf_bounce(&mut out, crate::season::bounce_of(&sp)); }
        out.materials.push(Material { id: "litter".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(leaf_image("leaflet")), roughness: 0.7, sways: false, casts_shadow: false });
        relief(&mut out, "litter", "leaf", Some(1.5));
        out.meshes.push(mesh(format!("{key}/trunk"), parts.bark, "bark"));
        // Fallen leaves under deciduous trees and shrubs by the season (applySeason's litter share).
        let deciduous = sp.leaf_habit == "deciduous" && matches!(sp.category.as_str(), "tree" | "shrub");
        let mut litter = false;
        if deciduous && lod < 2 {
            let rc = sp.crown.unwrap_or(4.0) / 2.0;
            let d = ss.d;
            let amt = if (255.0..=335.0).contains(&d) { (1.0 - ss.leaf).max(0.0) * 0.8 + (ss.autumn - 0.6).max(0.0) * 0.5 } else if d > 335.0 || d < 75.0 { 1.0 } else if d < 130.0 { 1.0 - (d - 75.0) / 55.0 } else { 0.0 };
            let n = (rc * rc * 22.0).min(900.0).round();
            let count = (n * amt.clamp(0.0, 1.0) * ss.amp).floor() as u32;
            if count > 0 {
                litter = true;
                out.meshes.push(mesh(format!("{key}/litter"), crate::lawn::litter_mesh(rc, count, sp.name.len() as u32), "litter"));
            }
        }
        let mut keys = leaf_meshes(&mut out, &format!("{key}/crown"), parts.leaves);
        let far_crown: Vec<Mesh> = far_parts.leaves.into_iter().enumerate().map(|(j, m)| mesh(format!("{key}/crown{j}@far"), m, &format!("leaf{}", j % 4))).collect();
        if parts.flowers.iter().any(|m| !m.inst.is_empty()) {
            petal_materials(&mut out);
            for (j, m) in parts.flowers.into_iter().enumerate().filter(|(_, m)| !m.inst.is_empty()) {
                let k = format!("{key}/flower{j}");
                out.meshes.push(mesh(k.clone(), m, &format!("petal{}", j % 4)));
                keys.push(k);
            }
        }
        if !parts.cups.inst.is_empty() {
            out.materials.push(Material { id: "cup".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(detail_image("cup", (1.0, 1.0, 1.0))), roughness: 0.7, sways: true, casts_shadow: true });
            relief(&mut out, "cup", "cup", Some(1.5));
            out.meshes.push(mesh(format!("{key}/cups"), parts.cups, "cup"));
            keys.push(format!("{key}/cups"));
        }
        if !parts.fruits.inst.is_empty() {
            // (A matte skin: roughness 0.6 times the map, never glossy.)
            out.materials.push(Material { id: "fruit".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(detail_image("fruit", (1.0, 1.0, 1.0))), roughness: 0.6, sways: true, casts_shadow: false });
            relief(&mut out, "fruit", "fruit", Some(2.0));
            out.meshes.push(mesh(format!("{key}/fruits"), parts.fruits, "fruit"));
            keys.push(format!("{key}/fruits"));
        }
        // Instance height, canopy radius, rotation; "Variation" scatters the size by the seed.
        let (h0, r0) = (sp.height.unwrap_or(1.0).max(0.01), (sp.crown.unwrap_or(1.0) / 2.0).max(0.01));
        let sz0 = inst["height"].as_f64().map_or(1.0, |h| h / h0);
        let sxy0 = inst["radius"].as_f64().map_or(1.0, |r| r / r0);
        let (sn, cs) = inst["rotation"].as_f64().unwrap_or(0.0).to_radians().sin_cos();
        let var = inst["variation"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
        // "Wind response" 0: the plant stands still.
        if inst["wind"].as_f64().is_some_and(|w| w < 0.01) { out.materials.iter_mut().for_each(|m| m.sways = false); }
        // Each part's stand-in far from the eye (the host's "@far"): the crown as lodPlant's far cards,
        // the trunk itself, the rest none.
        let parts: Vec<&Mesh> = out.meshes.iter().filter(|m| m.key.starts_with(&key)).collect();
        let crown: Vec<&Mesh> = parts.iter().copied().filter(|m| m.key.contains("/crown")).collect();
        let fars: Vec<Mesh> = parts
            .iter()
            .map(|m| match () {
                _ if m.key.ends_with("/trunk") => Mesh { key: format!("{}@far", m.key), ..(*m).clone() },
                _ if crown.iter().any(|c| c.key == m.key) => far_crown.iter().find(|f| f.key == format!("{}@far", m.key)).cloned().unwrap_or_else(|| far_of(m, &[])),
                _ => far_of(m, &[]),
            })
            .collect();
        out.meshes.extend(fars);
        for (i, p) in pts.iter().enumerate() {
            let zz = (z.get(i).copied().flatten().unwrap_or(0.0) + inst["base_offset"].as_f64().unwrap_or(0.0)) as f32;
            let j = 1.0 + (crate::lawn::h21(seed as f64 * 1.37 + i as f64 * 7.1, 3.3) - 0.5) * 0.3 * var;
            // Clear of the architecture: smaller where it would meet it, none standing in it.
            let (r, h) = (r0 * sxy0 * j, h0 * sz0 * j);
            let Some(fit) = crate::clear::plant_scale((p.x, p.y), zz as f64, r, h, &taken((p.x - r, p.y - r), (p.x + r, p.y + r))) else { continue };
            let (sxy, sz) = (sxy0 * j * fit, sz0 * j * fit);
            let t = vec![(cs * sxy) as f32, (-sn * sxy) as f32, 0.0, p.x as f32, (sn * sxy) as f32, (cs * sxy) as f32, 0.0, p.y as f32, 0.0, 0.0, sz as f32, zz];
            out.instances.push(Instance { mesh: format!("{key}/trunk"), transform: t.clone(), tint: (1.0, 1.0, 1.0) });
            if litter { out.instances.push(Instance { mesh: format!("{key}/litter"), transform: t.clone(), tint: (0.55, 0.36, 0.16) }); }
            for k in &keys { out.instances.push(Instance { mesh: k.clone(), transform: t.clone(), tint: (1.0, 1.0, 1.0) }); }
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
        let inst = inst_of(&data);
        if kind != "plant" {
            let tyv: serde_json::Value = serde_json::from_str(&ty).unwrap_or_default();
            let pts = located(&kind, &ty, &inst, &pts);
            let mut line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
            if kind == "road" {
                let parks: Vec<Vec<(f64, f64)>> = bimopen::plugin::host::regions("parking-area").into_iter().chain(bimopen::plugin::host::regions("junction")).map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect();
                if !parks.is_empty() { line = crate::linear::clip_at(&line, &parks); }
            }
            let mut lines = match kind.as_str() {
                "parking-area" => { let mut v = vec![(line.clone(), true)]; v.extend(crate::linear::area_stalls_aisle(&line, tyv["stall_width"].as_f64().unwrap_or(2.5), tyv["stall_length"].as_f64().unwrap_or(5.0), tyv["aisle"].as_f64().unwrap_or(6.0), tyv["angle"].as_f64().unwrap_or(90.0)).into_iter().map(|l| (l, false))); v }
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
                    let step = lamp_step(&tyv);
                    let has_trees = crate::season::species().iter().any(|s| s.name == tyv["tree_species"].as_str().unwrap_or("Small-leaved lime"));
                    for (i, (p, n)) in posts(&line, step, tyv["tree_spacing"].as_f64().unwrap_or(25.0)).into_iter().filter(|(i, _)| i % 2 == 0 || has_trees) {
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
        // The instance's canopy radius and height.
        let mut sp = sp;
        if let Some(r) = inst["radius"].as_f64() { sp.crown = Some(r * 2.0); }
        if let Some(h) = inst["height"].as_f64() { sp.height = Some(h); }
        let lines = match v { ViewKind::Plan | ViewKind::ThreeD => crate::shape::plan_symbol(sp.crown.unwrap_or(1.0) / 2.0, det), _ => crate::shape::side_symbol(&sp, det) };
        pts.iter().flat_map(|o| lines.iter().map(move |(l, c)| Polyline {
            points: l.iter().map(|&(x, y)| match v { ViewKind::Plan | ViewKind::ThreeD => Point2 { x: o.x + x, y: o.y + y }, _ => Point2 { x: x, y } }).collect(),
            closed: *c, fill: None, weight: 1 })).collect()
    }
}

fn color(mat: &str) -> (f32, f32, f32, f32) {
    match mat { "hedge" => (0.2, 0.4, 0.15, 1.0), "asphalt" => (0.25, 0.25, 0.27, 1.0), "sidewalk" => (0.54, 0.54, 0.53, 1.0), "joint" => (0.36, 0.36, 0.36, 1.0), "gravel" => (0.78, 0.72, 0.6, 1.0), "pole" => (0.3, 0.3, 0.32, 1.0), "verge" => (0.35, 0.55, 0.25, 1.0), "kerb" => (0.62, 0.62, 0.6, 1.0), "bay" => (0.32, 0.32, 0.34, 1.0), "pit" => (0.28, 0.2, 0.14, 1.0), "marking" => (0.95, 0.95, 0.93, 1.0), "marking-area" => (0.8, 0.8, 0.78, 1.0), "pit-Soil" => (0.29, 0.23, 0.16, 1.0), "pit-Mulch" => (0.24, 0.17, 0.12, 1.0), "pit-Grass" => (0.36, 0.5, 0.26, 1.0), "pit-Grate" => (0.17, 0.17, 0.18, 1.0), "concrete" => (0.66, 0.65, 0.62, 1.0), _ => (0.5, 0.5, 0.5, 1.0) }
}

fn linear_regen(kind: &str, ty: &str, data: &[u8], pts: &[Point2], lod: u8, ss: &crate::season::SeasonState, mut out: Output) -> Output {
    let tyv: serde_json::Value = serde_json::from_str(ty).unwrap_or_default();
    let inst = inst_of(data);
    // "Grading": following the terrain, flat at the start elevation, or sloped from start to end.
    GRADE.with(|g| *g.borrow_mut() = match inst["grade"].as_str() {
        Some(m @ ("Flat at level" | "Sloped start → end")) => {
            let z0 = inst["start_elevation"].as_f64().unwrap_or(0.0);
            Some((pts.iter().map(|p| (p.x, p.y)).collect(), z0, if m == "Flat at level" { z0 } else { inst["end_elevation"].as_f64().unwrap_or(z0) }))
        }
        _ => None,
    });
    let mut line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
    // An access road ends at the parking boundary.
    let parks: Vec<Vec<(f64, f64)>> = if kind == "road" { bimopen::plugin::host::regions("parking-area").into_iter().chain(bimopen::plugin::host::regions("junction")).map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect() } else { vec![] };
    // A road crossing a roundabout keeps both ends: the stretch inside is cut from every band.
    let jun: Vec<Vec<(f64, f64)>> = if kind == "road" { bimopen::plugin::host::regions("junction").into_iter().map(|r| r.iter().map(|p| (p.x, p.y)).collect()).collect() } else { vec![] };
    let parks: Vec<Vec<(f64, f64)>> = parks.into_iter().filter(|r| !jun.contains(r)).collect();
    let clipped = !parks.is_empty() && crate::linear::clip_at(&line, &parks).len() != line.len() || parks.iter().any(|r| line.last().is_some_and(|&p| crate::lawn::inside(p, r)));
    if !parks.is_empty() { line = crate::linear::clip_at(&line, &parks); }
    let pts: Vec<Point2> = line.iter().map(|&(x, y)| Point2 { x, y }).collect();
    let pts = &pts[..];
    let z: Vec<f64> = heights(pts).into_iter().map(|v| v.unwrap_or(0.0)).collect();
    // A hedge never goes through architecture: cut where an element crosses it, kept under
    // what is over it.
    let mut hedge_top: Option<f64> = None;
    let mut blocked: Vec<Vec<(f64, f64)>> = Vec::new();
    if kind == "hedge" && !line.is_empty() {
        let w = inst["width"].as_f64().or(tyv["width"].as_f64()).unwrap_or(0.6);
        let h = inst["height"].as_f64().or(tyv["height"].as_f64()).unwrap_or(1.5);
        let base = z.first().copied().unwrap_or(0.0) + inst["base_offset"].as_f64().unwrap_or(0.0);
        let (lo, hi) = line.iter().fold(((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))));
        let (cuts, top) = crate::clear::hedge_clear(&line, base, w, h, &taken((lo.0 - w, lo.1 - w), (hi.0 + w, hi.1 + w)));
        blocked = cuts;
        if top < h - 1e-9 { hedge_top = Some(top); }
    }
    let ring_gaps = crate::linear::inside_gaps(&line, &jun.iter().cloned().chain(blocked.iter().cloned()).collect::<Vec<_>>());
    let key = format!("{kind}#{:x}", data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)));
    let id = vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    // A hedge's own height (over its type's) shapes its body too.
    let mut bands = crate::linear::section(kind, &if kind == "hedge" && (inst["height"].is_number() || hedge_top.is_some()) {
        let mut t = tyv.clone();
        if inst["height"].is_number() { t["height"] = inst["height"].clone(); }
        if let Some(top) = hedge_top { t["height"] = serde_json::json!(top); }
        t
    } else { tyv.clone() });
    if matches!(kind, "parking-area" | "grading") {
        let surf = crate::lawn::surface(&line);
        let zz = tyv["elevation"].as_f64().unwrap_or(z.first().copied().unwrap_or(0.0)) as f32;
        let m = if kind == "grading" { "gravel" } else { "asphalt" };
        let pv = tyv["paving"].as_str().unwrap_or(if kind == "grading" { "Gravel" } else { "Asphalt" });
        out.materials.push(Material { id: m.into(), base_color: paving(pv), texture: None, image: None, roughness: 0.9, sways: false, casts_shadow: true });
        out.meshes.push(mesh(key.clone(), surf, m));
        let mut t = id.clone(); t[11] = zz + 0.02;
        out.instances.push(Instance { mesh: key.clone(), transform: t, tint: (1.0, 1.0, 1.0) });
        // Parking bays painted in the "Marking colour".
        if kind == "parking-area" {
            let f = |k: &str, d: f64| tyv[k].as_f64().unwrap_or(d);
            let ls = crate::linear::area_stalls_aisle(&line, f("stall_width", 2.5), f("stall_length", 5.0), f("aisle", 6.0), f("angle", 90.0));
            markings(&mut out, &tyv, &key, &ls, zz as f64 + 0.02);
        }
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
    // What it covers of the ground (every band: carriageway, verges, bays, kerbs, sidewalks): its outline.
    out.outline = crate::linear::cover_outline(kind, &tyv, &line).into_iter().map(|(x, y)| Point2 { x, y }).collect();
    for (i, b) in bands.drain(..).enumerate() {
        // The verge material: Grass, Gravel or Paving.
        let vm = tyv["verge_material"].as_str().unwrap_or("Grass");
        let base = match b.mat {
            "verge" => color(match vm { "Gravel" => "gravel", "Soil" => "pit-Soil", v if v.starts_with("Paving") => "sidewalk", _ => "verge" }),
            // "Paving" of the carriageway (a path's surface, a parking strip), "Sidewalk paving".
            "asphalt" | "gravel" if tyv["paving"].is_string() => paving(tyv["paving"].as_str().unwrap_or("Asphalt")),
            "sidewalk" if tyv["sidewalk_paving"].is_string() => paving(tyv["sidewalk_paving"].as_str().unwrap_or("Concrete")),
            m => color(m),
        };
        if b.mat == "hedge" {
            // Clipped foliage: its colour times leaf clumps, with their relief. (A solid body: it
            // does not sway, or the wind moves it off its place and its picking.)
            out.materials.push(Material { id: "hedge".into(), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(detail_image("hedge", (base.0, base.1, base.2))), roughness: 0.9, sways: false, casts_shadow: true });
            relief(&mut out, "hedge", "hedge", Some(4.0));
        } else {
            out.materials.push(Material { id: b.mat.into(), base_color: base, texture: None, image: None, roughness: 0.9, sways: false, casts_shadow: true });
        }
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
                    let zz = heights(&[Point2 { x, y }]).first().copied().flatten().unwrap_or(0.0) as f32 + b.h as f32;
                    out.instances.push(Instance { mesh: "sidewalk-joint".into(), transform: vec![n.1 as f32, n.0 as f32 * scale, 0.0, x as f32, -n.0 as f32, n.1 as f32 * scale, 0.0, y as f32, 0.0, 0.0, 1.0, zz], tint: (1.0, 1.0, 1.0) });
                }
            }
            let k = format!("{key}/{i}/{j}");
            // (A hedge stands at its base offset, as its sprigs do.)
            let lift = if kind == "hedge" { inst["base_offset"].as_f64().unwrap_or(0.0) } else { 0.0 };
            let pz: Vec<f64> = heights(&part.iter().map(|&(x, y)| Point2 { x, y }).collect::<Vec<_>>()).into_iter().map(|v| v.unwrap_or(0.0) + lift).collect();
            out.meshes.push(mesh(k.clone(), crate::linear::sweep(part, &pz, &b), b.mat));
            out.instances.push(Instance { mesh: k, transform: id.clone(), tint: (1.0, 1.0, 1.0) });
        }
    }
    if kind == "parking" {
        let z0 = z.first().copied().unwrap_or(0.0);
        markings(&mut out, &tyv, &key, &crate::linear::stall_lines(&tyv, &line), z0 + 0.02);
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
            // (The instance's own height, when set, over its type's.)
            if let Some(h) = inst_of(data)["height"].as_f64() { t.h = h; }
            // The instance's own width.
            if let Some(w) = inst_of(data)["width"].as_f64() { t.w = w; }
            // Top shape, clipping, leaf density, flowers and fruit from the type.
            if let Some(top) = tyv["top"].as_str() { t.top = match top { "rounded" => "rounded", "cloud" => "cloud", "informal" => "informal", _ => "flat" }; }
            if let Some(c) = tyv["clipped"].as_bool() { t.clipped = c; }
            if let Some(d) = tyv["density"].as_f64() { t.dens = d.clamp(0.1, 2.0); }
            if let Some(f) = tyv["flowers"].as_bool() { t.fl = f; }
            if let Some(f) = tyv["fruit"].as_bool() { t.fr = f; }
            // Kept clear of the architecture: under what is over it, cut where an element crosses it.
            if let Some(top) = hedge_top { t.h = t.h.min(top); }
            let full = crate::linear::stations(&line).last().copied().unwrap_or(0.0);
            let kept: Vec<Vec<(f64, f64)>> = crate::linear::minus(vec![(0.0, full)], &ring_gaps).into_iter().map(|(a, c)| crate::linear::sub(&line, a, c)).collect();
            // plan (x, y) -> generator (x, z = -y)
            let segs: Vec<([f64; 2], [f64; 2])> = kept.iter().flat_map(|l| l.windows(2).map(|s| ([s[0].0, -s[0].1], [s[1].0, -s[1].1])).collect::<Vec<_>>()).collect();
            let inst = crate::tree::build_hedge(&segs, &t, inst["seed"].as_f64().unwrap_or(11.0).max(0.0) as u32, 0, inst["base_offset"].as_f64().unwrap_or(0.0), inst["top_offset"].as_f64().unwrap_or(0.0));
            let mut leaves: [crate::shape::Mesh; 8] = std::array::from_fn(|_| crate::shape::Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] });
            let mut cc = [0.0; 3];
            for i in &inst { for k in 0..3 { cc[k] += i.o[k] / inst.len().max(1) as f64; } }
            // "Evergreen": the summer foliage the whole year.
            let summer = crate::season::season_state(45.0, 200.0);
            let look_ss = if tyv["evergreen"].as_bool().unwrap_or(false) { &summer } else { ss };
            crate::tree::leaf_instances(&mut leaves, &inst, 1.0, 1.0, cc, 0.0, &crate::tree::hedge_look(id, &t, look_ss), t.h);
            // Leaf colours 1 / 2 on alternate cards; flowers in their months and fruit in autumn as tinted sprigs.
            let r = |k: &str, d: &str| { let (a, b) = (hex(tyv[k].as_str().unwrap_or(d)), hex(d)); [a.0 / b.0, a.1 / b.1, a.2 / b.2] };
            let g = [r("leaf_colour", "#56703a"), r("leaf_colour_2", "#6b7546")];
            let row = crate::tree::SEASON_ROWS.iter().find(|r| r.0 == id);
            let bloom = t.fl && row.is_some_and(|r| r.7 > 0 && within(ss.month, r.7 as u64, r.8 as u64));
            let fruit = t.fr && matches!(ss.month, 8..=11);
            let (fc, rc) = (hex(tyv["flower_colour"].as_str().unwrap_or("#f2eee4")), hex(tyv["fruit_colour"].as_str().unwrap_or("#1e1e3a")));
            for (j, m) in leaves.iter_mut().enumerate() {
                let gj = g[j % 2];
                edit_inst(m, 2.0, &|i, c| {
                    let h = crate::lawn::h21(i as f64 * 1.913, j as f64 + 0.37);
                    if bloom && h < 0.08 { [fc.0, fc.1, fc.2] } else if fruit && h > 0.95 { [rc.0, rc.1, rc.2] } else { [c[0] * gj[0], c[1] * gj[1], c[2] * gj[2]] }
                });
            }
            leaf_materials(&mut out, crate::tree::js_shape(t.leaf));
            leaf_bounce(&mut out, 0.6);
            let keys = leaf_meshes(&mut out, &format!("{key}/leaves{lod}"), leaves);
            let zs = heights(pts);
            let z0 = zs.first().copied().flatten().unwrap_or(0.0) as f32;
            for lk in keys { out.instances.push(Instance { mesh: lk, transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, z0], tint: (1.0, 1.0, 1.0) }); }
        }
    }
    if matches!(kind, "road" | "path") && lod < 2 {
        let (seg, _) = crate::shape::segments(lod);
        let ph = pole_height(&tyv);
        let pole = crate::shape::lathe(&|_| 0.06, 0.0, ph, seg.min(8), 1, false);
        out.materials.push(Material { id: "pole".into(), base_color: color("pole"), texture: None, image: None, roughness: 0.4, sways: false, casts_shadow: true });
        out.materials.push(Material { id: "pit".into(), base_color: color("pit"), texture: None, image: None, roughness: 1.0, sways: false, casts_shadow: true });
        out.meshes.push(mesh(format!("road-light/{ph}"), pole, "pole"));
        // "Tree row species": none, or the species named (a lime when the type predates the row).
        let tree_name = tyv["tree_species"].as_str().unwrap_or("Small-leaved lime");
        let tree = crate::season::species().into_iter().find(|s| s.name == tree_name);
        let kerb_out = crate::linear::kerb_outer(&tyv);
        let (lamp_o, tree_o) = (kerb_out + f("lamp_offset", 0.5), kerb_out + f("tree_offset", 1.2));
        let pit = crate::linear::pit(&tyv);
        let step = lamp_step(&tyv);
        // They stand on the paving: a sidewalk's top, a path's surface.
        let top = crate::linear::section(kind, &tyv).last().map_or(0.15, |b| b.h) as f32;
        for (i, (p, n)) in posts(&line, step, f("tree_spacing", 25.0)).into_iter().filter(|(_, (p, _))| !jun.iter().any(|r| crate::lawn::inside(*p, r))) {
            let arr = tyv[if i % 2 == 0 { "lamp_arrangement" } else { "tree_arrangement" }].as_str().unwrap_or("Symmetric");
            for &sg in crate::linear::sides(arr, i / 2) {
                let o = if i % 2 == 0 { lamp_o } else { tree_o };
                let (x, y) = (p.0 + n.0 * o * sg, p.1 + n.1 * o * sg);
                let zz = heights(&[Point2 { x, y }]).first().copied().flatten().unwrap_or(0.0) as f32;
                // Turned with the road: the pit's sides follow the kerb.
                let t = vec![n.1 as f32, n.0 as f32, 0.0, x as f32, -n.0 as f32, n.1 as f32, 0.0, y as f32, 0.0, 0.0, 1.0, zz + top];
                if i % 2 == 0 {
                    out.instances.push(Instance { mesh: format!("road-light/{ph}"), transform: t, tint: (1.0, 1.0, 1.0) });
                } else if let Some(sp) = &tree {
                    let mut sp = sp.clone();
                    (sp.height, sp.crown) = (Some(8.0), Some(4.0));
                    // In the project's season, as the garden's plants.
                    let parts = crate::tree::plant_parts(&sp, lod, 1, ss);
                    let (trunk, crown) = (parts.bark, parts.leaves);
                    // (Its meshes by the season's day: the host keeps a mesh by its key.)
                    let st = format!("street-tree@{}", ss.d as i32);
                    if !out.meshes.iter().any(|m| m.key == format!("{st}/trunk")) {
                        leaf_materials(&mut out, crate::tree::js_shape(&sp.leaf));
                        bark_material(&mut out, crate::tree::bark_kind(&sp));
                        out.meshes.push(mesh(format!("{st}/trunk"), trunk, "bark"));
                        leaf_meshes(&mut out, &format!("{st}/crown"), crown);
                    }
                    // The tree stands on the pit's soil: the sidewalk's top less the recess.
                    let mut tp = t.clone();
                    tp[11] += 0.003;
                    let mut soil = t.clone();
                    soil[11] -= f("pit_recess", 0.05) as f32;
                    // The pit finish: soil, mulch, grass at the soil; a grate flush with the paving.
                    let fin = tyv["pit_finish"].as_str().unwrap_or("Mulch");
                    let shape_key = format!("{}-{}-{}", tyv["tree_pit"].as_str().unwrap_or("Square"), f("tree_pit_size", 1.2), f("pit_recess", 0.05));
                    let pk = format!("tree-pit/{fin}/{shape_key}");
                    let kk = format!("tree-pit/kerb/{shape_key}");
                    if !out.meshes.iter().any(|m| m.key == pk) {
                        out.materials.push(Material { id: pk.clone(), base_color: color(&format!("pit-{fin}")), texture: None, image: None, roughness: if fin == "Grate" { 0.5 } else { 1.0 }, sways: false, casts_shadow: true });
                        // Soil, mulch and grass with the reference's relief: its texture as a
                        // height map (scale 0.04), one tile per its paving scale.
                        let mut sm = crate::lawn::surface(&pit);
                        if fin != "Grate" {
                            let (k, tile) = match fin { "Grass" => ("pitgrass", 1.0), "Soil" => ("soil", 2.0), _ => ("mulch", 0.6) };
                            sm.uv.iter_mut().for_each(|u| *u /= tile);
                            out.materials.push(Material { id: format!("{pk}@bump"), base_color: (0.04, 0.0, 0.0, 1.0), texture: None, image: Some(Image { width: 256, height: 256, rgba: crate::leaftex::pave_height(k), alpha_cutoff: 0.0 }), roughness: 1.0, sways: false, casts_shadow: false });
                        }
                        out.meshes.push(mesh(pk.clone(), sm, &pk));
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
                        out.meshes.push(mesh(format!("{st}/flare"), crate::shape::root_flare(rt, (rt * 3.5).max(0.15), 11, lod), "bark"));
                    }
                    if fin == "Grate" { tp[11] = t[11] - 0.005; } else { tp[11] = soil[11] + 0.004; }
                    out.instances.push(Instance { mesh: pk.clone(), transform: tp, tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: kk, transform: t.clone(), tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: format!("{st}/flare"), transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    out.instances.push(Instance { mesh: format!("{st}/trunk"), transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    for k in out.meshes.iter().filter(|m| m.key.starts_with(&format!("{st}/crown"))).map(|m| m.key.clone()).collect::<Vec<_>>() {
                        out.instances.push(Instance { mesh: k, transform: soil.clone(), tint: (1.0, 1.0, 1.0) });
                    }
                }
            }
        }
    }
    out
}

/// What other elements take up over the plan box `lo`..`hi` (level coordinates).
fn taken(lo: (f64, f64), hi: (f64, f64)) -> Vec<crate::clear::Taken> {
    bimopen::plugin::ground::obstacles(Point2 { x: lo.0, y: lo.1 }, Point2 { x: hi.0, y: hi.1 })
        .into_iter()
        .map(|(a, b)| ([a.x, a.y, a.z], [b.x, b.y, b.z]))
        .collect()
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
    if let Some(h) = v["leaf"].as_str() { s.leaf = h.into(); }
    if let Some(h) = v["bark"].as_str() { s.bark = h.into(); }
    // Flowering rows: colour and months; months 0 mean no flowers.
    let (from, to) = (v["flower_from"].as_u64(), v["flower_to"].as_u64());
    if let (Some(a), Some(b)) = (from, to) {
        if a == 0 || b == 0 { s.flower = None; }
        else {
            let form = s.flower.as_ref().map_or("single".to_owned(), |f| f.form.clone());
            let color = v["flower_colour"].as_str().map(str::to_owned).or_else(|| s.flower.as_ref().map(|f| f.color.clone())).unwrap_or_else(|| "#ffffff".into());
            s.flower = Some(crate::season::Flower { form, color, from: a.min(12) as u8, to: b.min(12) as u8 });
        }
    } else if let (Some(c), Some(f)) = (v["flower_colour"].as_str(), s.flower.as_mut()) { f.color = c.into(); }
    Some(s)
}

thread_local! {
    /// A linear element's grading: its line and start / end elevations; none to follow the terrain.
    static GRADE: std::cell::RefCell<Option<(Vec<(f64, f64)>, f64, f64)>> = const { std::cell::RefCell::new(None) };
}

/// Ground heights under `pts`: the terrain, or the element's own grading.
fn heights(pts: &[Point2]) -> Vec<Option<f64>> {
    GRADE.with(|g| match &*g.borrow() {
        None => bimopen::plugin::host::terrain_heights(pts),
        Some((line, z0, z1)) => {
            let st = crate::linear::stations(line);
            let total = st.last().copied().unwrap_or(0.0).max(1e-9);
            pts.iter().map(|p| {
                // Station of the nearest point of the line.
                let mut best = (f64::MAX, 0.0);
                for (i, w) in line.windows(2).enumerate() {
                    let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                    let l2 = (dx * dx + dy * dy).max(1e-12);
                    let t = (((p.x - w[0].0) * dx + (p.y - w[0].1) * dy) / l2).clamp(0.0, 1.0);
                    let d = (p.x - w[0].0 - dx * t).powi(2) + (p.y - w[0].1 - dy * t).powi(2);
                    if d < best.0 { best = (d, st[i] + t * l2.sqrt()); }
                }
                Some(z0 + (z1 - z0) * best.1 / total)
            }).collect()
        }
    })
}

/// Lamp (even index) and tree (odd index) stations along `line`: lamps `2 step` apart from
/// `step / 2`, trees every `tree_step` from three quarters of it.
/// Half the lamp spacing (lamps stand at every other post); 0: no lamps (spacing 0).
fn lamp_step(tyv: &serde_json::Value) -> f64 {
    tyv["light_spacing"].as_f64().unwrap_or(25.0).max(0.0) / 2.0
}

/// The pole's height by the type's "Light pole" (a road column 8 m, a garden bollard lamp 3.5 m, else 6 m),
/// when the project has no lighting fixture of that name to stand in its place.
fn pole_height(tyv: &serde_json::Value) -> f64 {
    match tyv["light_pole"].as_str() { Some("Road column 8 m") => 8.0, Some("Garden bollard lamp 3.5 m") => 3.5, _ => 6.0 }
}

fn posts(line: &[(f64, f64)], step: f64, tree_step: f64) -> Vec<(usize, ((f64, f64), (f64, f64)))> {
    let mut v: Vec<_> = crate::linear::every(line, if step > 0.01 { step } else { f64::INFINITY }).into_iter().enumerate().filter(|(i, _)| i % 2 == 0).collect();
    let total = crate::linear::stations(line).last().copied().unwrap_or(0.0);
    let ts = tree_step.max(0.5);
    if total > ts / 4.0 { v.extend(crate::linear::every(&crate::linear::sub(line, ts / 4.0, total), ts).into_iter().enumerate().map(|(k, x)| (2 * k + 1, x))); }
    v
}

fn fnv(b: &[u8]) -> u64 { b.iter().fold(0xcbf29ce484222325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3)) }

/// Cyclic month range `a..=b`.
fn within(m: u8, a: u64, b: u64) -> bool { let (m, a, b) = (m as u64, a, b); if a <= b { (a..=b).contains(&m) } else { m >= a || m <= b } }

/// Instances (15 floats: 12 map + rgb) of `m`, kept by `keep` (a share) and recoloured by `f`.
fn edit_inst(m: &mut crate::shape::Mesh, keep: f64, f: &dyn Fn(usize, [f32; 3]) -> [f32; 3]) {
    let mut out = Vec::with_capacity(m.inst.len());
    for (i, c) in m.inst.chunks_exact(15).enumerate() {
        if crate::lawn::h21(i as f64 * 0.731, 5.17) >= keep { continue; }
        out.extend_from_slice(&c[..12]);
        out.extend(f(i, [c[12], c[13], c[14]]));
    }
    m.inst = out;
}

/// The card or fruit template scaled by (x, y, z).
fn scale_mesh(m: &mut crate::shape::Mesh, k: (f32, f32, f32)) {
    m.pos.chunks_exact_mut(3).for_each(|p| { p[0] *= k.0; p[1] *= k.1; p[2] *= k.2; });
}

/// The plant type's colour, leaf, flower and fruit rows applied to the generated parts; each acts only
/// when it differs from the species' own value. The leaf card texture to use when it changes.
fn plant_rows(parts: &mut crate::tree::Parts, ty: &serde_json::Value, inst: &serde_json::Value, name: &str, ss: &crate::season::SeasonState) -> Option<(&'static str, bool)> {
    // A type of another species compares with that species' rows (its own colours read as changed).
    let all = serde_json::from_str::<Vec<serde_json::Value>>(include_str!("species.json")).unwrap_or_default();
    let own = all.iter().find(|p| p["name"] == name).cloned().unwrap_or_default();
    let mut d = own["base"].as_str().and_then(|b| all.iter().find(|p| p["name"] == b).cloned()).unwrap_or(own.clone());
    crate::manifest::type_rows(&mut d);
    // (Its own leaf greens are already its leaves' colours.)
    for k in ["leaf_colour", "leaf_colour_2"] { if own[k].is_string() { d[k] = own[k].clone(); } }
    let changed = |k: &str| ty.get(k).is_some_and(|v| *v != d[k]);
    let num = |k: &str| ty[k].as_f64().or(d[k].as_f64()).unwrap_or(0.0);
    let ratio = |k: &str| -> [f32; 3] {
        if !changed(k) { return [1.0; 3]; }
        let (a, b) = (hex(ty[k].as_str().unwrap_or("#808080")), hex(d[k].as_str().unwrap_or("#808080")));
        [a.0 / b.0.max(0.02), a.1 / b.1.max(0.02), a.2 / b.2.max(0.02)]
    };
    let mul = |c: [f32; 3], r: [f32; 3]| [c[0] * r[0], c[1] * r[1], c[2] * r[2]];
    // Leaves: colours 1 / 2 on alternate cards, blended to the autumn ones by the season; leaf size.
    let w = ss.autumn.clamp(0.0, 1.0) as f32;
    let (g, a) = ([ratio("leaf_colour"), ratio("leaf_colour_2")], [ratio("autumn_colour"), ratio("autumn_colour_2")]);
    let ls = if changed("leaf_size") { (num("leaf_size") / d["leaf_size"].as_f64().unwrap_or(1.0).max(1e-3)) as f32 } else { 1.0 };
    for (j, m) in parts.leaves.iter_mut().enumerate() {
        let r = [0, 1, 2].map(|c| g[j % 2][c] * (1.0 - w) + a[j % 2][c] * w);
        if r != [1.0; 3] { edit_inst(m, 2.0, &|_, c| mul(c, r)); }
        if ls != 1.0 { scale_mesh(m, (ls, ls, ls)); }
    }
    // Flowers: colour, size and shape, months, density.
    let month = ss.month;
    let fl_keep = inst["flower_density"].as_f64().unwrap_or(num("flower_density")) / 100.0;
    let fl_out = (changed("flower_from") || changed("flower_to")) && !within(month, num("flower_from") as u64, num("flower_to") as u64);
    let fr = ratio("flower_colour");
    let fs = if changed("flower_size") { (num("flower_size") / d["flower_size"].as_f64().unwrap_or(1.0).max(1e-3)) as f32 } else { 1.0 };
    let shape = if changed("flower_shape") { match ty["flower_shape"].as_str().unwrap_or("") { "double" => (1.2, 1.2), "cup" => (0.9, 1.15), "bell" => (0.7, 1.3), "umbel" => (1.3, 0.7), "spike" => (0.5, 1.8), "catkin" => (0.4, 2.0), _ => (1.0, 1.0) } } else { (1.0, 1.0) };
    for m in parts.flowers.iter_mut().chain(std::iter::once(&mut parts.cups)) {
        if fl_out { m.inst.clear(); continue; }
        if fr != [1.0; 3] || fl_keep < 1.0 { edit_inst(m, fl_keep, &|_, c| mul(c, fr)); }
        if fs != 1.0 || shape != (1.0, 1.0) { scale_mesh(m, (fs * shape.0, fs * shape.1, fs * shape.0)); }
    }
    // Fruit: months, ripe / unripe colours, size and shape, count and density.
    let fm = &mut parts.fruits;
    if ["fruit_set", "fruit_drop"].iter().any(|k| changed(k)) && !within(month, num("fruit_set") as u64, num("fruit_drop") as u64) { fm.inst.clear(); }
    let count = if changed("fruit_count") { num("fruit_count") / d["fruit_count"].as_f64().unwrap_or(1.0).max(1.0) } else { 1.0 };
    let keep = count * inst["fruit_density"].as_f64().unwrap_or(num("fruit_density")) / 100.0;
    if ["ripe_colour", "unripe_colour", "fruit_ripe"].iter().any(|k| changed(k)) || keep < 1.0 {
        let ripe = within(month, num("fruit_ripe") as u64, num("fruit_drop") as u64);
        let col = hex(ty[if ripe { "ripe_colour" } else { "unripe_colour" }].as_str().unwrap_or("#808080"));
        let recolour = ["ripe_colour", "unripe_colour", "fruit_ripe"].iter().any(|k| changed(k));
        edit_inst(fm, keep, &|_, c| if recolour { [col.0, col.1, col.2] } else { c });
    }
    let fz = if changed("fruit_size") { (num("fruit_size") / d["fruit_size"].as_f64().unwrap_or(1.0).max(1e-3)) as f32 } else { 1.0 };
    let fsh = if changed("fruit_shape") { match ty["fruit_shape"].as_str().unwrap_or("") { "oblate" => (1.2, 1.2, 0.8), "ovoid" => (0.9, 0.9, 1.2), "pear" => (0.9, 0.9, 1.35), "drupe" => (1.0, 1.0, 1.1), "nut" => (0.9, 0.9, 1.0), _ => (1.0, 1.0, 1.0) } } else { (1.0, 1.0, 1.0) };
    if fz != 1.0 || fsh != (1.0, 1.0, 1.0) { scale_mesh(fm, (fz * fsh.0, fz * fsh.1, fz * fsh.2)); }
    // Leaf texture: compound leaflets, a serrated margin.
    (changed("leaflets") || changed("margin")).then(|| {
        let shape = if ty["leaflets"].as_bool().unwrap_or(false) { "leaflet" } else { crate::tree::js_shape(ty["leaf"].as_str().or(d["leaf"].as_str()).unwrap_or("ovate")) };
        (shape, ty["margin"] == "Serrated")
    })
}

/// Leaf card materials of `shape`, the margin cut in teeth when `serrated`.
fn leaf_materials_cut(out: &mut Output, shape: &str, serrated: bool) {
    let mut full = crate::leaftex::leaf_texture(shape, 512);
    if serrated {
        // Every opaque texel on the edge, in a saw pattern, becomes transparent.
        let a = |x: usize, y: usize, f: &Vec<u8>| f[(y * 512 + x) * 4 + 3] > 127;
        let src = full.clone();
        for y in 1..511 { for x in 1..511 {
            if !a(x, y, &src) { continue; }
            let edge = (1..=3).any(|r| !a(x.saturating_sub(r), y, &src) || !a((x + r).min(511), y, &src) || !a(x, y.saturating_sub(r), &src) || !a(x, (y + r).min(511), &src));
            if edge && (x + y) % 12 < 6 { full[(y * 512 + x) * 4 + 3] = 0; }
        } }
    }
    let nrm = crate::leaftex::leaf_normal(shape, 512, serrated.then_some(&full[..]));
    for q in 0..4usize {
        let rgba = quadrant(&full, q);
        out.materials.push(Material { id: format!("leaf{q}"), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(Image { width: 256, height: 256, rgba, alpha_cutoff: 0.5 }), roughness: 0.7, sways: true, casts_shadow: true });
        relief(out, &format!("leaf{q}"), "leaf", None);
        normal_material(out, &format!("leaf{q}"), quadrant(&nrm, q), 256, 256, 0.8);
    }
}

/// Quadrant `q` (256 texels) of a 512-texel card texture.
fn quadrant(full: &[u8], q: usize) -> Vec<u8> {
    let (ox, oy) = ((q % 2) * 256, (q / 2) * 256);
    (0..256).flat_map(|y| full[((oy + y) * 512 + ox) * 4..((oy + y) * 512 + ox + 256) * 4].to_vec()).collect()
}

/// Material `<id>@normal`: material `id`'s normal map, of strength `strength`.
fn normal_material(out: &mut Output, id: &str, rgba: Vec<u8>, width: u32, height: u32, strength: f32) {
    out.materials.push(Material { id: format!("{id}@normal"), base_color: (strength, 0.0, 0.0, 1.0), texture: None, image: Some(Image { width, height, rgba, alpha_cutoff: 0.0 }), roughness: 1.0, sways: false, casts_shadow: false });
}

/// The bark material of a bark `kind`, with the mockup's procedural relief (strength 1.2).
fn bark_material(out: &mut Output, kind: &str) {
    // (The mockup's barkMat: its canvas as the image, a grey factor, roughness 0.95.)
    let base_color = match kind { "green" => (0.604, 0.627, 0.502, 1.0), "white" => (0.85, 0.85, 0.83, 1.0), _ => (0.62, 0.6, 0.58, 1.0) };
    let image = Some(Image { width: 128, height: 256, rgba: crate::leaftex::bark_texture(kind), alpha_cutoff: 0.0 });
    out.materials.push(Material { id: "bark".into(), base_color, texture: None, image, roughness: 0.95, sways: false, casts_shadow: true });
    normal_material(out, "bark", crate::leaftex::bark_normal(kind), 128, 256, 1.2);
    relief(out, "bark", "bark", None);
}

/// A detail colour image of `kind` in linear colour `c` (opaque).
fn detail_image(kind: &str, c: (f32, f32, f32)) -> Image {
    let s = crate::detail::SIDE as u32;
    Image { width: s, height: s, rgba: crate::detail::texture(&crate::detail::height(kind), c), alpha_cutoff: 0.0 }
}

/// Material `id`'s relief of `kind`: its height map (`<id>@bump`, scale 0.03) and roughness
/// map (`<id>@roughness`), and with `normal` its normal map of that strength.
fn relief(out: &mut Output, id: &str, kind: &str, normal: Option<f32>) {
    let h = crate::detail::height(kind);
    let s = crate::detail::SIDE as u32;
    let side = |out: &mut Output, k: &str, r: f32, rgba: Vec<u8>| out.materials.push(Material { id: format!("{id}@{k}"), base_color: (r, 0.0, 0.0, 1.0), texture: None, image: Some(Image { width: s, height: s, rgba, alpha_cutoff: 0.0 }), roughness: 1.0, sways: false, casts_shadow: false });
    if let Some(n) = normal { normal_material(out, id, crate::detail::normal(&h, n), s, s, 1.0); }
    side(out, "bump", 0.03, crate::detail::bump(&h));
    side(out, "roughness", 1.0, crate::detail::roughness(&h));
}

/// Stall lines painted 12 cm wide, 5 mm over `z`, in the type's "Marking colour".
fn markings(out: &mut Output, tyv: &serde_json::Value, key: &str, lines: &[Vec<(f64, f64)>], z: f64) {
    if lines.is_empty() { return; }
    let c = hex(tyv["marking"].as_str().unwrap_or("#f2f2ee"));
    out.materials.push(Material { id: "marking".into(), base_color: (c.0, c.1, c.2, 1.0), texture: None, image: None, roughness: 0.6, sways: false, casts_shadow: false });
    let b = crate::linear::Band { a: -0.06, b: 0.06, h: 0.005, mat: "marking" };
    for (i, l) in lines.iter().enumerate() {
        let k = format!("{key}/mark{i}");
        out.meshes.push(mesh(k.clone(), crate::linear::sweep(l, &vec![z; l.len()], &b), "marking"));
        out.instances.push(Instance { mesh: k, transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], tint: (1.0, 1.0, 1.0) });
    }
}

/// The element's own inputs (instance parameters).
/// "Season mode" Manual: the day of the year in the middle of the chosen season.
fn manual_season(inst: &serde_json::Value) -> Option<f64> {
    (inst["season_mode"] == "Manual").then(|| match inst["season"].as_str().unwrap_or("Summer") { "Spring" => 105.0, "Autumn" => 290.0, "Winter" => 15.0, _ => 200.0 })
}

fn inst_of(data: &[u8]) -> serde_json::Value {
    serde_json::from_slice::<serde_json::Value>(data).map(|d| d["inst"].clone()).unwrap_or_default()
}

/// "Location Line": the drawn line on the centre or on a finish face; the element's centreline.
fn located(kind: &str, ty: &str, inst: &serde_json::Value, pts: &[Point2]) -> Vec<Point2> {
    let tyv: serde_json::Value = serde_json::from_str(ty).unwrap_or_default();
    let half = match kind {
        "hedge" => tyv["width"].as_f64().unwrap_or(0.6) / 2.0,
        "road" | "path" => crate::linear::kerb_outer(&tyv) + tyv["sidewalk"].as_f64().unwrap_or(1.5),
        _ => return pts.to_vec(),
    };
    let o = match inst["location"].as_str() { Some("Finish face: left") => -half, Some("Finish face: right") => half, _ => return pts.to_vec() };
    let line: Vec<(f64, f64)> = pts.iter().map(|p| (p.x, p.y)).collect();
    crate::linear::plan_offset(&line, o).into_iter().map(|(x, y)| Point2 { x, y }).collect()
}

/// A paving's colour.
fn paving(name: &str) -> (f32, f32, f32, f32) {
    match name {
        "Concrete" => (0.66, 0.65, 0.62, 1.0), "Porphyry setts" => (0.45, 0.3, 0.28, 1.0), "Gravel" => (0.78, 0.72, 0.6, 1.0),
        "Stone slabs" => (0.7, 0.68, 0.62, 1.0), "Grass pavers" => (0.45, 0.58, 0.35, 1.0), "Decking" => (0.55, 0.4, 0.27, 1.0), _ => (0.25, 0.25, 0.27, 1.0),
    }
}

fn hex(c: &str) -> (f32, f32, f32) {
    let n = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0x808080);
    (((n >> 16) & 255) as f32 / 255.0, ((n >> 8) & 255) as f32 / 255.0, (n & 255) as f32 / 255.0)
}

fn mesh(key: String, m: crate::shape::Mesh, material: &str) -> Mesh {
    Mesh { key, positions: m.pos, normals: m.nrm, uvs: m.uv, sway: m.sway, colors: m.col, instances: m.inst, indices: m.idx, material: material.into() }
}

/// Mesh `m`'s stand-in far from the eye (key `<key>@far`): 20 triangles, a ten-sided double
/// pyramid round `round` (all their instances), its normals outward, at `m`'s mean image
/// coordinate and colour; with nothing round, none (nothing drawn far away).
/// A crown part's stand-in far from the eye: its own cards in its own material (image, cut,
/// relief alike), one in three kept, each 1.7 times as big about its origin.
fn far_of(m: &Mesh, round: &[&Mesh]) -> Mesh {
    let key = format!("{}@far", m.key);
    let empty = Mesh { key: key.clone(), positions: vec![], normals: vec![], uvs: vec![], sway: vec![], colors: vec![], instances: vec![], indices: vec![], material: m.material.clone() };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut grow = |p: [f32; 3]| for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); };
    for x in round {
        let pts: Vec<[f32; 3]> = x.positions.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        if x.instances.len() >= 15 {
            for r in x.instances.chunks_exact(15) {
                for p in &pts { grow(std::array::from_fn(|k| r[k * 4] * p[0] + r[k * 4 + 1] * p[1] + r[k * 4 + 2] * p[2] + r[k * 4 + 3])); }
            }
        } else {
            pts.iter().for_each(|p| grow(*p));
        }
    }
    if lo[0] > hi[0] { return empty; }
    let c = std::array::from_fn::<f32, 3, _>(|k| (lo[k] + hi[k]) / 2.0);
    // (The cards fill the crown loosely: a little inside its box.)
    let r = std::array::from_fn::<f32, 3, _>(|k| ((hi[k] - lo[k]) / 2.0 * 0.85).max(0.01));
    let mean = |v: &[f32], n: usize| -> Vec<f32> { let count = (v.len() / n).max(1) as f32; (0..n).map(|k| v.iter().skip(k).step_by(n).sum::<f32>() / count).collect() };
    let (uv, col) = (mean(&m.uvs, 2), mean(&m.colors, 3));
    let mut f = Mesh { key, positions: vec![], normals: vec![], uvs: vec![], sway: vec![], colors: vec![], instances: vec![], indices: vec![], material: m.material.clone() };
    let mut vertex = |d: [f32; 3]| {
        let n = [d[0] / r[0], d[1] / r[1], d[2] / r[2]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        f.positions.extend([c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
        f.normals.extend(n.map(|x| x / l));
        if !m.uvs.is_empty() { f.uvs.extend(&uv); }
        if !m.colors.is_empty() { f.colors.extend(&col); }
    };
    vertex([0.0, 0.0, r[2]]);
    vertex([0.0, 0.0, -r[2]]);
    for i in 0..10 {
        let a = std::f32::consts::TAU * i as f32 / 10.0;
        vertex([r[0] * a.cos(), r[1] * a.sin(), 0.0]);
    }
    for i in 0..10u32 {
        let (a, b) = (2 + i, 2 + (i + 1) % 10);
        f.indices.extend([0, a, b, 1, b, a]);
    }
    f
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

/// The four petal card variants: materials `petal0`..`petal3`, each a quadrant.
fn petal_materials(out: &mut Output) {
    let full = crate::leaftex::leaf_texture("petal", 512);
    let nrm = crate::leaftex::leaf_normal("petal", 512, None);
    for q in 0..4usize {
        let rgba = quadrant(&full, q);
        out.materials.push(Material { id: format!("petal{q}"), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image: Some(Image { width: 256, height: 256, rgba, alpha_cutoff: 0.5 }), roughness: 0.7, sways: true, casts_shadow: true });
        relief(out, &format!("petal{q}"), "petal", None);
        normal_material(out, &format!("petal{q}"), quadrant(&nrm, q), 256, 256, 0.8);
    }
}

/// The four card variants of a leaf shape: materials `leaf0`..`leaf3`, each a quadrant.
fn leaf_materials(out: &mut Output, shape: &str) {
    let full = crate::leaftex::leaf_texture(shape, 512);
    let nrm = crate::leaftex::leaf_normal(shape, 512, None);
    for q in 0..4usize {
        let image = Some(Image { width: 256, height: 256, rgba: quadrant(&full, q), alpha_cutoff: 0.5 });
        out.materials.push(Material { id: format!("leaf{q}"), base_color: (1.0, 1.0, 1.0, 1.0), texture: None, image, roughness: 0.7, sways: true, casts_shadow: true });
        relief(out, &format!("leaf{q}"), "leaf", None);
        normal_material(out, &format!("leaf{q}"), quadrant(&nrm, q), 256, 256, 0.8);
    }
}

/// Materials `leaf0@bounce`..`leaf3@bounce`: the mockup's bounced light `b` on the leaf cards
/// (its three.js term, `b` × albedo, is π / 0.95 times its day sky's diffuse light from above).
fn leaf_bounce(out: &mut Output, b: f32) {
    for q in 0..4usize {
        out.materials.push(Material { id: format!("leaf{q}@bounce"), base_color: (b * std::f32::consts::PI / 0.95, 0.0, 0.0, 1.0), texture: None, image: None, roughness: 1.0, sways: false, casts_shadow: false });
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


#[cfg(test)]
mod bounce_tests {
    #[test]
    fn bounce_as_the_mockup() {
        let all = crate::season::species();
        let b = |n: &str| crate::season::bounce_of(all.iter().find(|s| s.name == n).unwrap());
        assert_eq!(b("Italian cypress"), 1.0);
        assert_eq!(b("English oak"), 0.0);
        assert_eq!(all.iter().filter(|s| crate::season::bounce_of(s) > 0.0).count(), all.iter().filter(|s| s.habit == "narrow" || (s.habit == "columnar" && s.category == "conifer")).count());
    }
}
