// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Procedural plants: generate_plant, build_plant, build_hedge, lod_plant, bare_branches, photo_leaf.
//! Generators work Y up (x, y, z); output meshes are Z up via (x, -z, y).

use crate::season::Species;
use crate::shape::Mesh;
use std::f64::consts::PI;

type V = [f64; 3];
fn v3(x: f64, y: f64, z: f64) -> V { [x, y, z] }
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: V, k: f64) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn len(a: V) -> f64 { dot(a, a).sqrt() }
fn norm(a: V) -> V { let l = len(a); if l == 0.0 { a } else { mul(a, 1.0 / l) } }
fn lerp(a: V, b: V, t: f64) -> V { add(a, mul(sub(b, a), t)) }
fn d2(a: V, b: V) -> f64 { let d = sub(a, b); dot(d, d) }
/// Rotation of `v` about unit `a` by `ang` (right-handed).
fn axis_angle(v: V, a: V, ang: f64) -> V {
    let (c, s) = (ang.cos(), ang.sin());
    add(add(mul(v, c), mul(cross(a, v), s)), mul(a, dot(a, v) * (1.0 - c)))
}
fn fract(x: f64) -> f64 { x - x.floor() }
fn h21(x: f64, y: f64) -> f64 {
    let (mut px, mut py) = (fract(x * 123.34), fract(y * 456.21));
    let d = px * (px + 45.32) + py * (py + 45.32);
    px += d; py += d;
    fract(px * py)
}
fn sstep(a: f64, b: f64, x: f64) -> f64 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

/// Seeded mulberry32 in [0,1).
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self { Rng(seed) }
    pub fn f(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f64 / 4294967296.0
    }
}

/// Centripetal Catmull-Rom curve with arc-length tables of 200 divisions.
struct Curve { p: Vec<V>, lengths: Vec<f64> }
impl Curve {
    fn new(p: Vec<V>) -> Self {
        let mut c = Curve { p, lengths: vec![] };
        let mut l = vec![0.0];
        let mut last = c.point(0.0);
        let mut sum = 0.0;
        for i in 1..=200 { let cur = c.point(i as f64 / 200.0); sum += d2(cur, last).sqrt(); l.push(sum); last = cur; }
        c.lengths = l;
        c
    }
    fn point(&self, t: f64) -> V {
        let pts = &self.p;
        let l = pts.len();
        let p = (l - 1) as f64 * t;
        let mut ip = p.floor() as usize;
        let mut w = p - ip as f64;
        if w == 0.0 && ip == l - 1 { ip = l - 2; w = 1.0; }
        let p0 = if ip > 0 { pts[ip - 1] } else { add(sub(pts[0], pts[1]), pts[0]) };
        let p1 = pts[ip];
        let p2 = pts[(ip + 1) % l];
        let p3 = if ip + 2 < l { pts[ip + 2] } else { add(sub(pts[l - 1], pts[l - 2]), pts[l - 1]) };
        let mut dt0 = crate::jsmath::pow(d2(p0, p1), 0.25);
        let mut dt1 = crate::jsmath::pow(d2(p1, p2), 0.25);
        let mut dt2 = crate::jsmath::pow(d2(p2, p3), 0.25);
        if dt1 < 1e-4 { dt1 = 1.0; }
        if dt0 < 1e-4 { dt0 = dt1; }
        if dt2 < 1e-4 { dt2 = dt1; }
        let mut o = [0.0; 3];
        for k in 0..3 {
            let (x0, x1, x2, x3) = (p0[k], p1[k], p2[k], p3[k]);
            let t1 = ((x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1) * dt1;
            let t2 = ((x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2) * dt1;
            let (c0, c1, c2, c3) = (x1, t1, -3.0 * x1 + 3.0 * x2 - 2.0 * t1 - t2, 2.0 * x1 - 2.0 * x2 + t1 + t2);
            o[k] = c0 + c1 * w + c2 * w * w + c3 * w * w * w;
        }
        o
    }
    fn length(&self) -> f64 { *self.lengths.last().unwrap() }
    fn u_to_t(&self, u: f64) -> f64 {
        let a = &self.lengths;
        let il = a.len();
        let target = u * a[il - 1];
        let (mut low, mut high) = (0i64, il as i64 - 1);
        while low <= high {
            let i = low + (high - low) / 2;
            let c = a[i as usize] - target;
            if c < 0.0 { low = i + 1; } else if c > 0.0 { high = i - 1; } else { high = i; break; }
        }
        let i = high.max(0) as usize;
        if a[i] == target { return i as f64 / (il - 1) as f64; }
        let (lb, la) = (a[i], a[(i + 1).min(il - 1)]);
        let seg = la - lb;
        (i as f64 + if seg > 0.0 { (target - lb) / seg } else { 0.0 }) / (il - 1) as f64
    }
    fn point_at(&self, u: f64) -> V { self.point(self.u_to_t(u)) }
    fn tangent(&self, t: f64) -> V {
        let (t1, t2) = ((t - 0.0001).max(0.0), (t + 0.0001).min(1.0));
        norm(sub(self.point(t2), self.point(t1)))
    }
    fn tangent_at(&self, u: f64) -> V { self.tangent(self.u_to_t(u)) }
    /// Frenet frames (normals, binormals) by parallel transport.
    fn frames(&self, segs: usize) -> (Vec<V>, Vec<V>) {
        let tg: Vec<V> = (0..=segs).map(|i| self.tangent_at(i as f64 / segs as f64)).collect();
        let mut mn = f64::MAX;
        let (tx, ty, tz) = (tg[0][0].abs(), tg[0][1].abs(), tg[0][2].abs());
        let mut nrm = [0.0; 3];
        if tx <= mn { mn = tx; nrm = [1.0, 0.0, 0.0]; }
        if ty <= mn { mn = ty; nrm = [0.0, 1.0, 0.0]; }
        if tz <= mn { nrm = [0.0, 0.0, 1.0]; }
        let v = norm(cross(tg[0], nrm));
        let mut ns = vec![cross(tg[0], v)];
        let mut bs = vec![cross(tg[0], ns[0])];
        for i in 1..=segs {
            let mut n = ns[i - 1];
            let v = cross(tg[i - 1], tg[i]);
            if len(v) > f64::EPSILON {
                let v = norm(v);
                let th = dot(tg[i - 1], tg[i]).clamp(-1.0, 1.0).acos();
                n = axis_angle(n, v, th);
            }
            bs.push(cross(tg[i], n));
            ns.push(n);
        }
        (ns, bs)
    }
}

// Reference preset tables: id, en, cat, habit, h, r, leaf, ls0, leaflen (0 = none), flower, bark.
/// A preset species row.
pub type SpRow = (&'static str, &'static str, &'static str, &'static str, f64, f64, &'static str, f64, f64, bool, &'static str);
pub const SP_ROWS: &[SpRow] = &[
    ("oak", "English oak", "tree", "spreading", 16.0, 7.0, "lobed", 0.42, 0.1, false, "brown"),
    ("beech", "European beech", "tree", "round", 20.0, 7.0, "oval", 0.36, 0.08, false, "grey"),
    ("birch", "Silver birch", "tree", "weeping", 15.0, 3.6, "oval", 0.3, 0.05, false, "white"),
    ("lime", "Small-leaved lime", "tree", "round", 18.0, 6.5, "heart", 0.38, 0.06, true, "grey"),
    ("plane", "London plane", "tree", "spreading", 22.0, 8.0, "palmate", 0.48, 0.18, false, "plane"),
    ("maple", "Field maple", "tree", "round", 10.0, 4.5, "palmate", 0.36, 0.07, false, "brown"),
    ("redmaple", "Red maple", "tree", "round", 14.0, 5.0, "palmate", 0.36, 0.09, false, "grey"),
    ("chestnut", "Horse chestnut", "tree", "round", 20.0, 7.0, "palmate", 0.5, 0.2, true, "brown"),
    ("ash", "Common ash", "tree", "round", 20.0, 6.0, "narrow", 0.34, 0.3, false, "grey"),
    ("poplar", "Lombardy poplar", "tree", "columnar", 25.0, 2.2, "heart", 0.28, 0.07, false, "grey"),
    ("willow", "Weeping willow", "tree", "weeping", 12.0, 6.0, "narrow", 0.32, 0.1, false, "brown"),
    ("cherry", "Ornamental cherry", "tree", "spreading", 8.0, 4.0, "oval", 0.32, 0.1, true, "cherry"),
    ("ginkgo", "Ginkgo", "tree", "columnar", 18.0, 4.0, "fan", 0.28, 0.06, false, "grey"),
    ("walnut", "Walnut", "tree", "spreading", 18.0, 8.0, "narrow", 0.38, 0.35, false, "grey"),
    ("fig", "Common fig", "tree", "spreading", 6.0, 4.0, "palmate", 0.46, 0.2, false, "grey"),
    ("hornbeam", "Hornbeam", "tree", "round", 15.0, 5.0, "oval", 0.3, 0.08, false, "grey"),
    ("jacaranda", "Jacaranda", "tree", "umbrella", 12.0, 6.0, "scale", 0.36, 0.3, true, "grey"),
    ("orange", "Orange tree", "tree", "round", 5.0, 2.2, "oval", 0.3, 0.1, true, "grey"),
    ("mandarin", "Mandarin", "tree", "round", 4.0, 2.0, "oval", 0.26, 0.07, true, "grey"),
    ("apple", "Apple tree", "tree", "spreading", 6.0, 3.5, "oval", 0.3, 0.08, true, "brown"),
    ("pear", "Pear tree", "tree", "columnar", 8.0, 2.8, "oval", 0.3, 0.07, true, "brown"),
    ("plum", "Plum tree", "tree", "round", 6.0, 3.0, "oval", 0.26, 0.07, true, "cherry"),
    ("apricot", "Apricot tree", "tree", "round", 6.0, 3.2, "heart", 0.3, 0.08, true, "cherry"),
    ("peach", "Peach tree", "tree", "spreading", 5.0, 3.0, "narrow", 0.3, 0.12, true, "cherry"),
    ("persimmon", "Persimmon", "tree", "round", 8.0, 4.0, "oval", 0.36, 0.14, true, "grey"),
    ("pomegranate", "Pomegranate", "tree", "round", 4.0, 2.0, "narrow", 0.22, 0.06, true, "grey"),
    ("olive", "Olive", "tree", "spreading", 7.0, 4.0, "narrow", 0.28, 0.06, true, "olive"),
    ("holmoak", "Holm oak", "tree", "round", 15.0, 6.0, "oval", 0.26, 0.05, false, "grey"),
    ("corkoak", "Cork oak", "tree", "spreading", 12.0, 6.0, "oval", 0.26, 0.05, false, "cork"),
    ("carob", "Carob", "tree", "round", 10.0, 5.0, "round", 0.3, 0.15, false, "grey"),
    ("lemon", "Lemon tree", "tree", "round", 4.5, 2.0, "oval", 0.3, 0.1, true, "grey"),
    ("magnolia", "Southern magnolia", "tree", "round", 14.0, 5.0, "oval", 0.5, 0.2, true, "grey"),
    ("arbutus", "Strawberry tree", "tree", "round", 6.0, 3.0, "oval", 0.28, 0.08, true, "cherry"),
    ("larch", "European larch", "conifer", "conical", 25.0, 4.0, "needle", 0.45, 0.03, false, "brown"),
    ("cypress", "Italian cypress", "conifer", "narrow", 18.0, 1.3, "scale", 0.4, 0.003, false, "brown"),
    ("stonepine", "Stone pine", "conifer", "umbrella", 18.0, 7.0, "needle", 0.5, 0.15, false, "pine"),
    ("cedar", "Atlas cedar", "conifer", "layered", 25.0, 8.0, "needle", 0.5, 0.03, false, "grey"),
    ("spruce", "Norway spruce", "conifer", "conical", 25.0, 4.0, "needle", 0.5, 0.02, false, "brown"),
    ("fir", "Silver fir", "conifer", "conical", 28.0, 4.5, "needle", 0.5, 0.025, false, "grey"),
    ("scotspine", "Scots pine", "conifer", "umbrella", 20.0, 5.0, "needle", 0.5, 0.06, false, "pine"),
    ("yew", "Yew", "conifer", "round", 8.0, 3.0, "needle", 0.32, 0.025, false, "brown"),
    ("datepalm", "Date palm", "palm", "pinnate", 15.0, 4.5, "frond", 1.0, 0.35, false, "palm"),
    ("canarypalm", "Canary Island palm", "palm", "pinnate", 12.0, 5.5, "frond", 1.0, 0.4, false, "palm"),
    ("washingtonia", "Mexican fan palm", "palm", "fan", 20.0, 2.5, "fan", 1.0, 0.9, false, "palm"),
    ("chamaerops", "Dwarf fan palm", "palm", "fanclump", 2.5, 1.5, "fan", 1.0, 0.5, false, "palm"),
    ("coconut", "Coconut palm", "palm", "pinnate", 18.0, 5.0, "frond", 1.0, 0.8, false, "palm"),
    ("banana", "Banana", "palm", "banana", 4.0, 2.0, "broad", 1.0, 2.0, false, "green"),
    ("laurel", "Bay laurel", "shrub", "dome", 4.0, 1.6, "oval", 0.2, 0.0, false, "grey"),
    ("boxwood", "Boxwood", "shrub", "dome", 1.0, 0.7, "round", 0.12, 0.0, false, "brown"),
    ("oleander", "Oleander", "shrub", "dome", 3.0, 1.6, "narrow", 0.24, 0.0, true, "grey"),
    ("photinia", "Photinia", "shrub", "dome", 3.0, 1.4, "oval", 0.2, 0.0, false, "brown"),
    ("pittosporum", "Pittosporum", "shrub", "dome", 2.5, 1.4, "oval", 0.18, 0.0, true, "grey"),
    ("hydrangea", "Hydrangea", "shrub", "dome", 1.4, 1.1, "oval", 0.26, 0.0, true, "brown"),
    ("rose", "Shrub rose", "shrub", "cane", 1.3, 0.8, "compound", 0.2, 0.0, true, "brown"),
    ("viburnum", "Viburnum", "shrub", "dome", 3.0, 1.5, "oval", 0.22, 0.0, true, "grey"),
    ("myrtle", "Myrtle", "shrub", "dome", 2.0, 1.0, "oval", 0.13, 0.0, true, "brown"),
    ("rosemary", "Rosemary", "shrub", "dome", 1.0, 0.7, "needle", 0.18, 0.0, true, "brown"),
    ("laurelhedge", "Cherry laurel hedge", "hedge", "hedge", 2.0, 2.5, "oval", 0.22, 0.15, false, "brown"),
    ("privet", "Privet hedge", "hedge", "hedge", 1.8, 2.5, "oval", 0.15, 0.05, true, "brown"),
    ("boxhedge", "Box hedge", "hedge", "hedge", 0.6, 2.0, "round", 0.11, 0.02, false, "brown"),
    ("ivy", "Ivy", "climber", "climber", 3.0, 1.2, "palmate", 0.16, 0.0, false, "green"),
    ("wisteria", "Wisteria", "climber", "climber", 3.5, 1.5, "narrow", 0.2, 0.0, true, "grey"),
    ("bougainvillea", "Bougainvillea", "climber", "climber", 3.0, 1.4, "oval", 0.18, 0.0, true, "brown"),
    ("jasmine", "Star jasmine", "climber", "climber", 2.5, 1.2, "oval", 0.14, 0.0, true, "green"),
    ("vcreeper", "Virginia creeper", "climber", "climber", 3.5, 1.5, "palmate", 0.22, 0.0, false, "brown"),
    ("miscanthus", "Miscanthus", "grass", "clump", 1.8, 0.7, "blade", 1.0, 0.0, true, "green"),
    ("pennisetum", "Fountain grass", "grass", "clump", 0.9, 0.6, "blade", 1.0, 0.0, true, "green"),
    ("stipa", "Feather grass", "grass", "clump", 0.7, 0.4, "blade", 1.0, 0.0, true, "green"),
    ("festuca", "Blue fescue", "grass", "clump", 0.3, 0.25, "blade", 1.0, 0.0, true, "green"),
    ("pampas", "Pampas grass", "grass", "clump", 2.8, 1.2, "blade", 1.0, 0.0, true, "green"),
    ("agave", "Agave", "succulent", "rosette", 1.4, 1.2, "thick", 1.0, 0.0, false, "green"),
    ("aloe", "Aloe", "succulent", "rosette", 0.8, 0.6, "thick", 1.0, 0.0, true, "green"),
    ("yucca", "Yucca", "succulent", "yucca", 3.0, 1.0, "thick", 1.0, 0.0, true, "grey"),
    ("echeveria", "Echeveria", "succulent", "rosette", 0.2, 0.2, "thick", 1.0, 0.0, false, "green"),
    ("cordyline", "Cordyline", "succulent", "yucca", 4.0, 1.2, "thick", 1.0, 0.0, false, "grey"),
    ("lavender", "Lavender", "flower", "mound", 0.6, 0.5, "narrow", 0.12, 0.0, true, "brown"),
    ("salvia", "Salvia", "flower", "mound", 0.6, 0.4, "oval", 0.1, 0.0, true, "green"),
    ("agapanthus", "Agapanthus", "flower", "clump", 0.8, 0.5, "blade", 1.0, 0.0, true, "green"),
    ("iris", "Iris", "flower", "clump", 0.7, 0.35, "blade", 1.0, 0.0, true, "green"),
    ("daylily", "Daylily", "flower", "clump", 0.8, 0.5, "blade", 1.0, 0.0, true, "green"),
];
// id, h, w, top, look, leaf, dens, clipped, flower, fruit
/// A hedge type row: its id, then `HedgeType`'s fields in order.
pub type HedgeRow = (&'static str, f64, f64, &'static str, &'static str, &'static str, f64, bool, bool, bool);
pub const HEDGE_ROWS: &[HedgeRow] = &[
    ("h_laurel", 2.0, 0.9, "flat", "laurelhedge", "oval", 1.0, true, true, true),
    ("h_privet", 1.8, 0.7, "flat", "privet", "narrow", 1.0, true, true, true),
    ("h_box", 0.8, 0.5, "rounded", "boxhedge", "round", 1.0, true, false, false),
    ("h_yew", 2.0, 0.9, "flat", "yew", "needle", 1.0, true, false, true),
    ("h_beech", 1.8, 0.6, "flat", "beech", "oval", 0.9, true, false, false),
    ("h_hornbeam", 1.8, 0.6, "flat", "hornbeam", "oval", 0.9, true, false, false),
    ("h_photinia", 1.8, 0.8, "rounded", "photinia", "oval", 0.95, true, true, false),
    ("h_pittosporum", 1.6, 0.7, "rounded", "pittosporum", "oval", 0.95, true, true, false),
    ("h_holly", 2.0, 0.8, "flat", "laurel", "oval", 0.95, true, false, true),
    ("h_leylandii", 3.0, 1.2, "flat", "cypress", "scale", 1.0, true, false, false),
    ("h_thuja", 2.2, 0.9, "flat", "cypress", "scale", 1.0, true, false, false),
    ("h_lavender", 0.6, 0.6, "cloud", "lavender", "narrow", 0.85, false, true, false),
    ("h_rosemary", 0.8, 0.6, "informal", "rosemary", "narrow", 0.85, false, true, false),
    ("h_myrtle", 1.4, 0.7, "rounded", "myrtle", "oval", 0.95, true, true, true),
    ("h_oleander", 2.2, 1.0, "informal", "oleander", "narrow", 0.85, false, true, false),
    ("h_pyracantha", 1.8, 0.7, "rounded", "photinia", "oval", 0.9, true, true, true),
    ("h_hawthorn", 1.8, 1.0, "informal", "hornbeam", "lobed", 0.8, false, true, true),
    ("h_bamboo", 3.2, 0.8, "informal", "miscanthus", "narrow", 0.85, false, false, false),
    ("h_escallonia", 1.6, 0.7, "rounded", "myrtle", "oval", 0.95, true, true, false),
    ("h_wild", 2.2, 1.4, "informal", "hornbeam", "oval", 0.75, false, true, true),
];

/// A preset species (the reference SPECIES entry).
#[derive(Clone)]
pub struct Sp { pub id: &'static str, pub cat: &'static str, pub habit: &'static str, pub h: f64, pub r: f64, pub leaf: &'static str, pub ls: f64, pub ls_def: f64, pub ls0: f64, pub fl: bool, pub bark: &'static str, pub fshape: &'static str, pub fsize: f64 }

pub fn sp_by_name(en: &str) -> Option<Sp> {
    SP_ROWS.iter().find(|r| r.1 == en || r.0 == en).map(|r| {
        let ll = if r.8 > 0.0 { r.8 } else { (r.7 * 0.38 * 1000.0).round() / 1000.0 };
        let (fshape, fsize) = match r.0 { "rose" => ("double", 0.08), "magnolia" => ("cup", 0.2), "iris" => ("cup", 0.09), "hydrangea" => ("umbel", 0.15), "chestnut" => ("spike", 0.2), "lime" => ("umbel", 0.05), _ => ("", 0.0) };
        Sp { id: r.0, cat: r.2, habit: r.3, h: r.4, r: r.5, leaf: r.6, ls: ll, ls_def: ll, ls0: r.7, fl: r.9, bark: r.10, fshape, fsize }
    })
}

fn card_ratio(leaf: &str) -> f64 { match leaf { "palmate" => 0.234, "compound" => 0.29, _ => 0.18 } }
fn card_size(t: &Sp) -> f64 {
    let c = t.cat;
    if c == "conifer" || c == "palm" || matches!(t.leaf, "needle" | "scale" | "frond") { return t.ls0 * (t.ls / if t.ls_def != 0.0 { t.ls_def } else { t.ls }); }
    t.ls / card_ratio(t.leaf) / 2.1
}

/// A leaf: a crossed sprig at `p` of size `s`, or a directed card from `p` along `dir`.
#[derive(Clone)]
pub enum Leaf { Pt { p: V, s: f64 }, Card { p: V, dir: V, len: f64, wid: f64, tw: f64 } }
impl Leaf {
    fn p(&self) -> V { match self { Leaf::Pt { p, .. } | Leaf::Card { p, .. } => *p } }
    fn p_mut(&mut self) -> &mut V { match self { Leaf::Pt { p, .. } | Leaf::Card { p, .. } => p } }
}

/// Instance placement input (the reference plant record).
pub struct Plant { pub height: f64, pub radius: f64, pub variation: f64, pub seed: u32 }

pub struct Gen { pub pos: Vec<f64>, pub rad: Vec<f64>, pub uvs: Vec<f64>, pub idx: Vec<u32>, pub idx_m: Vec<u32>, pub leaves: Vec<Leaf>, pub flowers: Vec<Leaf>, pub cups: Vec<(V, V, f64)>, pub fruits: Vec<FruitPt>, pub dry: Vec<Leaf>, pub h: f64, pub sp: Sp }

/// A fruit: position, size, random 0..1, on the ground.
#[derive(Clone)]
pub struct FruitPt { pub p: V, pub s: f64, pub v: f64, pub ground: bool }

struct G<'a> { pos: Vec<f64>, rad: Vec<f64>, uvs: Vec<f64>, idx: Vec<u32>, idx_m: Vec<u32>, leaves: Vec<Leaf>, flowers: Vec<Leaf>, cups: Vec<(V, V, f64)>, dry: Vec<Leaf>, crown: Vec<V>, r: Rng, ph: f64, h0: f64, ls: f64, sp: &'a Sp }

impl G<'_> {
    fn seg(&mut self, a: V, b: V, r0: f64, r1: f64, lobe0: f64) {
        let ph = self.ph;
        let dir = sub(b, a);
        let l = len(dir);
        let dir = norm(dir);
        let up = if dir[1].abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) };
        let u = norm(cross(dir, up));
        let v = cross(dir, u);
        let base = (self.pos.len() / 3) as u32;
        let n: u32 = if r0 > 0.12 { 12 } else if r0 > 0.03 { 8 } else { 5 };
        for ring in 0..2 {
            let c = if ring == 1 { b } else { a };
            for i in 0..=n {
                let t = i as f64 / n as f64 * PI * 2.0;
                let r = if ring == 1 { r1 } else { r0 } * (1.0 + 0.07 * (3.0 * t + ph).sin() + 0.04 * (5.0 * t + ph * 2.0).sin() + if ring == 1 { 0.0 } else { lobe0 } * (4.0 * t + ph).sin().max(0.0));
                let d = add(mul(u, t.cos()), mul(v, t.sin()));
                self.pos.extend(add(c, mul(d, r)));
                self.rad.push(if ring == 1 { r1 } else { r0 });
                self.uvs.extend([i as f64 / n as f64 * (r0 * 6.0).max(1.0), if ring == 1 { l } else { 0.0 } / 1.2 + a[1] / 1.2]);
            }
        }
        for i in 0..n {
            let q = [base + i, base + n + 1 + i, base + i + 1, base + i + 1, base + n + 1 + i, base + n + 2 + i];
            self.idx.extend(q);
            if r0 > self.h0 * 0.009 { self.idx_m.extend(q); }
        }
    }
    /// One continuous swept tube along a Catmull-Rom spline.
    fn tube(&mut self, p: Vec<V>, rr: &[f64], lobe0: f64) {
        if p.len() < 2 { return; }
        let np = p.len();
        let curve = Curve::new(p);
        let l = curve.length();
        let m = 4usize.max(40usize.min((l / 0.25).ceil() as usize + np * 2));
        let (fns, fbs) = curve.frames(m);
        let n: u32 = if rr[0] > 0.12 { 14 } else if rr[0] > 0.04 { 9 } else { 6 };
        let base = (self.pos.len() / 3) as u32;
        let ph = self.ph;
        for k in 0..=m {
            let u = k as f64 / m as f64;
            let c = curve.point_at(u);
            let fi = u * (rr.len() - 1) as f64;
            let i0 = fi.min(rr.len() as f64 - 1.001).floor() as usize;
            let tt = fi - i0 as f64;
            let rad = rr[i0] * (1.0 - tt) + rr[(i0 + 1).min(rr.len() - 1)] * tt;
            let (nn, bb) = (fns[k], fbs[k]);
            for i in 0..=n {
                let t = i as f64 / n as f64 * PI * 2.0;
                let r = rad * (1.0 + 0.06 * (3.0 * t + ph).sin() + 0.035 * (5.0 * t + ph * 2.0).sin() + lobe0 * (1.0 - u * l / 0.6).max(0.0) * (4.0 * t + ph).sin().max(0.0));
                self.pos.extend(add(c, mul(add(mul(nn, t.cos()), mul(bb, t.sin())), r)));
                self.rad.push(rad);
                self.uvs.extend([i as f64 / n as f64 * (rad * 8.0).round().max(1.0), u * l / 1.2]);
            }
        }
        let is_m = rr[0] > self.h0 * 0.009;
        for k in 0..m as u32 {
            for i in 0..n {
                let a0 = base + k * (n + 1) + i;
                let a1 = a0 + n + 1;
                let q = [a0, a1, a0 + 1, a0 + 1, a1, a1 + 1];
                self.idx.extend(q);
                if is_m { self.idx_m.extend(q); }
            }
        }
    }
    fn leaf(&mut self, q: V) { let s = self.ls * 2.1 * (0.85 + self.r.f() * 0.3); self.leaves.push(Leaf::Pt { p: q, s }); }
    fn card(&mut self, q: V, dir: V, l: f64, wid: f64, tw: f64) { self.leaves.push(Leaf::Card { p: q, dir: norm(dir), len: l, wid, tw }); }
    fn flower(&mut self, q: V, s: f64) {
        if self.sp.fshape == "double" || self.sp.fshape == "cup" {
            let dx = self.r.f() - 0.5;
            let d = norm(v3(dx, 1.5, self.r.f() - 0.5));
            let cs = (if self.sp.fsize > 0.0 { self.sp.fsize } else { 0.08 }) * (0.85 + self.r.f() * 0.3);
            self.cups.push((q, d, cs));
        } else {
            let s = if self.sp.fsize > 0.0 { self.sp.fsize * 2.2 } else if s > 0.0 { s } else { (self.ls * 0.9).max(0.12) };
            self.flowers.push(Leaf::Pt { p: q, s });
        }
    }
    fn rf(&mut self) -> f64 { self.r.f() }
    /// Recursive forking shrub stem with leaf clusters at the tips.
    fn branch_s(&mut self, a: V, dir: V, l: f64, r: f64, depth: u32) {
        let b = add(a, mul(dir, l));
        self.seg(a, b, r, r * 0.7, 0.0);
        if depth == 0 {
            for _ in 0..9 {
                let t = self.rf();
                let o = v3(self.rf() - 0.5, self.rf() - 0.5, self.rf() - 0.5);
                self.leaf(add(lerp(a, b, t), mul(o, l * 1.1)));
            }
            if self.sp.fl && self.rf() < 0.6 { let fs = if self.sp.habit == "mound" { 0.12 } else { (self.ls * 1.3).max(0.16) }; self.flower(add(b, v3(0.0, 0.05, 0.0)), fs); }
            return;
        }
        let mut i = 0;
        while i < 2 + if self.rf() < 0.5 { 1 } else { 0 } {
            let ax = norm(v3(self.rf() - 0.5, 0.0, self.rf() - 0.5));
            let ang = 0.5 + self.rf() * 0.4;
            let nd = norm(axis_angle(dir, ax, ang));
            self.branch_s(b, nd, l * 0.72, r * 0.66, depth - 1);
            i += 1;
        }
    }
}

fn env_of(id: &str, habit: &str) -> &'static str {
    match id {
        "oak" | "plane" | "walnut" | "chestnut" | "holmoak" | "corkoak" | "carob" => "dome",
        "beech" | "lime" | "hornbeam" | "maple" | "redmaple" | "ash" | "persimmon" | "magnolia" | "orange" | "mandarin" | "lemon" | "arbutus" => "ovoid",
        "birch" | "pear" | "ginkgo" => "cone",
        "poplar" => "column", "willow" => "weeping", "jacaranda" => "umbrella",
        "cherry" | "apple" | "peach" | "apricot" | "plum" => "vase",
        "olive" | "fig" | "pomegranate" => "irregular",
        _ => match habit { "umbrella" => "umbrella", "columnar" => "column", "weeping" => "weeping", _ => "ovoid" },
    }
}

struct Node { p: V, par: i64, kids: Vec<usize>, r: f64 }

/// The generator's full turn, 6.28 (not 2π), so angles match its output; 6.283 where it writes that.
const TURN: f64 = 628.0 / 100.0;
const TURN_FINE: f64 = 6283.0 / 1000.0;

/// The plant generator: bark tubes and leaf list for one preset species and instance.
pub fn generate_plant(sp: &Sp, p: &Plant) -> Gen {
    let r = Rng::new((p.seed as f64 * 7919.0 + 1.0) as i64 as u32);
    let ph = (p.seed % 97) as f64 / 97.0 * TURN;
    let mut g = G { pos: vec![], rad: vec![], uvs: vec![], idx: vec![], idx_m: vec![], leaves: vec![], flowers: vec![], cups: vec![], dry: vec![], crown: vec![], r, ph, h0: 0.0, ls: card_size(sp), sp };
    let h = p.height * (1.0 + (g.rf() - 0.5) * p.variation * 0.4);
    g.h0 = h;
    let ra = p.radius;
    let ls = g.ls;
    let kind_tree = ["spreading", "round", "columnar", "weeping", "umbrella"].contains(&sp.habit) && sp.cat != "shrub";
    if kind_tree {
        let sh = env_of(sp.id, sp.habit);
        let cbk = match sh { "dome" => 0.28, "ovoid" => 0.3, "cone" => 0.18, "column" => 0.08, "weeping" => 0.3, "vase" => 0.3, "umbrella" => 0.55, _ => 0.25 };
        let (w, ht) = (ra, h);
        let cb = ht * cbk * (0.9 + g.rf() * 0.2);
        let vn3 = |x: f64, y: f64, z: f64| 0.5 + 0.5 * (x * 1.7 + ph).sin() * (y * 1.3 + ph * 2.0).sin() * (z * 1.9 + ph * 3.0).sin();
        let in_env = |x: f64, y: f64, z: f64| -> bool {
            let yn = (y - cb) / (ht - cb);
            let r = x.hypot(z) / w;
            if !(0.0..=1.0).contains(&yn) { return false; }
            match sh {
                "dome" => r * r + ((yn - 0.42) / 0.6).powi(2) < 1.0 && yn > 0.05,
                "ovoid" => (r / 0.95).powi(2) + ((yn - 0.45) / 0.55).powi(2) < 1.0,
                "cone" => r < 0.15 + 0.95 * crate::jsmath::pow(1.0 - yn, 0.9) * (yn * 4.0).min(1.0),
                "column" => r < 0.9 * (PI * (yn * 1.05).min(1.0)).sin() * 0.85 + 0.05,
                "weeping" => r * r + ((yn - 0.5) / 0.55).powi(2) < 1.0 && !(r < 0.35 && yn < 0.5),
                "vase" => r < 0.25 + 0.8 * crate::jsmath::pow(yn, 0.65) && r * r + ((yn - 0.55) / 0.55).powi(2) < 1.15 && yn > 0.08,
                "umbrella" => r * r + ((yn - 0.5) / 0.5).powi(2) < 1.0 && yn > 0.25,
                _ => r * r + ((yn - 0.45) / 0.6).powi(2) < 1.0 && vn3(x * 0.6, y * 0.6, z * 0.6) > 0.38,
            }
        };
        let npt = (240.0 + w * ht * 3.0).round() as usize;
        let mut pts: Vec<V> = vec![];
        let mut guard = 0;
        while pts.len() < npt && { let c = guard < npt * 40; guard += 1; c } {
            let x = (g.rf() * 2.0 - 1.0) * w;
            let y = cb + g.rf() * (ht - cb);
            let z = (g.rf() * 2.0 - 1.0) * w;
            if in_env(x, y, z) { pts.push(v3(x, y, z)); }
        }
        let dd = (ht / if sh == "column" { 55.0 } else { 34.0 }).max(0.15);
        let (di, dk) = (ht * 0.55, dd * 1.7);
        let lj = if sh == "irregular" { 0.5 } else { 0.12 };
        let lx = (g.rf() - 0.5) * lj;
        let lean = norm(v3(lx, 1.0, (g.rf() - 0.5) * lj));
        let mut q = v3(0.0, -0.15, 0.0);
        let mut nodes = vec![Node { p: q, par: -1, kids: vec![], r: 0.0 }];
        fn push(nodes: &mut Vec<Node>, p: V, par: usize) -> usize { nodes.push(Node { p, par: par as i64, kids: vec![], r: 0.0 }); let i = nodes.len() - 1; nodes[par].kids.push(i); i }
        let scaf: Option<(usize, f64)> = match sh { "vase" => Some((4, 0.5)), "irregular" => Some((3, 0.9)), "dome" => Some((4, 1.15)), "ovoid" => Some((3, 0.6)), "umbrella" => Some((4, 0.9)), "weeping" => Some((3, 0.7)), _ => None };
        let stop_y = if scaf.is_some() { cb * 0.8 } else { cb };
        while q[1] < stop_y { let nq = add(q, mul(lean, dd)); let l = nodes.len() - 1; push(&mut nodes, nq, l); q = nq; }
        if let Some((ns, s1)) = scaf {
            let top = nodes.len() - 1;
            for k in 0..ns {
                let t = k as f64 / ns as f64 * TURN_FINE + g.rf() * 0.8;
                let mut d = norm(v3(t.cos() * s1, 1.0, t.sin() * s1));
                let mut pi = top;
                for _ in 0..4 { d[1] += 0.05; d = norm(d); let np = add(nodes[pi].p, mul(d, dd)); pi = push(&mut nodes, np, pi); }
            }
        }
        let trop = v3(0.0, match sh { "weeping" => -0.35, "column" | "cone" => 0.35, "vase" => 0.25, "umbrella" => 0.05, _ => 0.08 }, 0.0);
        for _ in 0..90 {
            if pts.is_empty() { break; }
            let mut acc: Vec<(usize, V)> = vec![];
            let mut i = pts.len();
            while i > 0 {
                i -= 1;
                let (mut best, mut bd) = (usize::MAX, di * di);
                for (n, nd) in nodes.iter().enumerate() { let e = d2(nd.p, pts[i]); if e < bd { bd = e; best = n; } }
                if best == usize::MAX { continue; }
                if bd < dk * dk { pts.remove(i); continue; }
                let v = norm(sub(pts[i], nodes[best].p));
                match acc.iter_mut().find(|a| a.0 == best) { Some(a) => a.1 = add(a.1, v), None => acc.push((best, v)) }
            }
            if acc.is_empty() { break; }
            for (n, v) in acc { let d = norm(add(norm(v), trop)); let np = add(nodes[n].p, mul(d, dd)); push(&mut nodes, np, n); }
        }
        // unreached attraction points: a short twig from the nearest node
        for pp in pts {
            let (mut best, mut bd) = (0, 1e9);
            for (n, nd) in nodes.iter().enumerate() { let e = d2(nd.p, pp); if e < bd { bd = e; best = n; } }
            let mut pi = best;
            let steps = 6usize.min((bd.sqrt() / dd).ceil() as usize);
            let a0 = nodes[best].p;
            for k in 1..=steps { pi = push(&mut nodes, lerp(a0, pp, k as f64 / steps as f64), pi); }
        }
        // pipe model radii, trunk flare
        let r_tip = (ht * 0.0011).max(0.006);
        let exp = 2.3;
        for i in (0..nodes.len()).rev() {
            nodes[i].r = if nodes[i].kids.is_empty() { r_tip } else { crate::jsmath::pow(nodes[i].kids.iter().map(|&k| crate::jsmath::pow(nodes[k].r, exp)).sum::<f64>(), 1.0 / exp) };
        }
        let rs = (ht * 0.028).max(0.08) / nodes[0].r.max(0.01);
        for n in nodes.iter_mut() { n.r = (n.r * (rs * 1.3).min(1.0)).max(0.005); }
        nodes[0].r *= 1.35;
        // chains -> tubes, thickest child continues the chain
        fn emit(g: &mut G, nodes: &[Node], start: usize, olive: bool) {
            let (mut p, mut rr) = (vec![], vec![]);
            let mut i = start;
            if nodes[i].par >= 0 { p.push(nodes[nodes[i].par as usize].p); rr.push(nodes[i].r * 1.05); }
            loop {
                let n = &nodes[i];
                p.push(n.p); rr.push(n.r);
                if n.kids.is_empty() { break; }
                let mut ks = n.kids.clone();
                ks.sort_by(|a, b| nodes[*b].r.total_cmp(&nodes[*a].r));
                for &k in &ks[1..] { emit(g, nodes, k, olive); }
                i = ks[0];
            }
            if p.len() >= 2 { g.tube(p, &rr, if start == 0 && olive { 0.25 } else { 0.0 }); }
        }
        emit(&mut g, &nodes, 0, sp.bark == "olive");
        // leaf clusters at twigs, hanging strands for weeping species
        let lc = if sh == "weeping" { 8 } else { 16 };
        let lr = match sh { "column" => 7.0, "cone" => 4.0, _ => 2.2 };
        for n in &nodes {
            if n.r > r_tip * lr || n.p[1] < cb * 0.9 { continue; }
            let tip = n.kids.is_empty();
            let m = if tip { lc } else { (lc as f64 * 0.4).ceil() as usize };
            for _ in 0..m {
                let o = v3(g.rf() - 0.5, (g.rf() - 0.5) * 0.8, g.rf() - 0.5);
                g.leaf(add(n.p, mul(o, dd * 2.2)));
            }
            if tip && (sh == "weeping" || sp.habit == "weeping") {
                let mut wp = n.p;
                let l = if sh == "weeping" { 5 + (g.rf() * 6.0).floor() as usize } else { 4 + (g.rf() * 4.0).floor() as usize };
                for _ in 0..l {
                    let wx = (g.rf() - 0.5) * 0.08;
                    wp = add(wp, v3(wx, -dd * 0.9, (g.rf() - 0.5) * 0.08));
                    for _ in 0..4 {
                        let o = v3(g.rf() - 0.5, (g.rf() - 0.5) * 0.5, g.rf() - 0.5);
                        g.leaf(add(wp, mul(o, 0.3)));
                    }
                }
            }
            if tip && sp.fl && g.rf() < 0.45 {
                let o = v3(g.rf() - 0.5, g.rf() * 0.3, g.rf() - 0.5);
                g.flower(add(n.p, mul(o, 0.5)), 0.0);
            }
        }
    } else if sp.cat == "conifer" {
        let r0 = (h * 0.022).max(0.08);
        if sp.habit == "narrow" {
            g.tube(vec![v3(0.0, -0.2, 0.0), v3(0.0, 0.0, 0.0), v3(0.0, h * 0.5, 0.0), v3(0.0, h * 0.97, 0.0)], &[r0 * 1.5, r0 * 1.4, r0 * 0.7, 0.02], 0.3);
            for _ in 0..900 {
                let y = h * (0.05 + 0.93 * crate::jsmath::pow(g.rf(), 0.85));
                let prof = ((y / h * 1.2 + 0.08).min(1.0) * PI * 0.95).sin() * ra * if y / h < 0.15 { y / h / 0.15 } else { 1.0 };
                let a = g.rf() * TURN;
                let rr = prof * g.rf().sqrt();
                g.leaf(v3(a.cos() * rr, y, a.sin() * rr));
            }
        } else {
            let hb = sp.habit;
            let base = if hb == "umbrella" { 0.62 } else if hb == "layered" { 0.18 } else { 0.12 };
            {
                let th = h * if hb == "umbrella" { 0.85 } else { 0.98 };
                let mut lp = vec![v3(0.0, -0.2, 0.0), v3(0.0, 0.0, 0.0)];
                let j = if hb == "umbrella" { 0.3 } else { 0.05 };
                for k in 1..=5 { let x = (g.rf() - 0.5) * j; let z = (g.rf() - 0.5) * j; lp.push(v3(x, th * k as f64 / 5.0, z)); }
                g.tube(lp, &[r0 * 1.6, r0 * 1.5, r0 * 1.15, r0 * 0.9, r0 * 0.6, r0 * 0.32, 0.02], 0.35);
            }
            let whorls = if hb == "umbrella" { 7 } else if hb == "layered" { 9 } else { 22 };
            for w in 0..whorls {
                let tt = w as f64 / whorls as f64;
                let y = h * (base + if hb == "umbrella" { 0.28 } else { 0.82 } * tt);
                let l = if hb == "umbrella" { ra * (0.55 + 0.45 * (tt * PI).sin()) + 0.5 } else if hb == "layered" { ra * (1.0 - tt * 0.75) * (0.8 + g.rf() * 0.4) } else { ra * (1.0 - tt) * (0.9 + g.rf() * 0.2) + 0.25 };
                let nb = if hb == "layered" { 7 } else { 6 };
                for k in 0..nb {
                    let t = k as f64 / nb as f64 * PI * 2.0 + w as f64 * 0.7 + g.rf() * 0.5;
                    let droop = match hb { "conical" => -0.28, "layered" => 0.02, _ => 0.25 };
                    let d = norm(v3(t.cos(), droop, t.sin()));
                    let a = v3(0.0, y, 0.0);
                    let b = add(a, mul(d, l));
                    let rb = (r0 * 0.22 * (1.0 - tt) + 0.012).min(0.05);
                    let m1 = add(lerp(a, b, 0.55), v3(0.0, l * 0.04, 0.0));
                    let tip = add(b, v3(0.0, match hb { "conical" => -l * 0.12, "layered" => -l * 0.03, _ => 0.0 }, 0.0));
                    g.tube(vec![sub(a, mul(d, rb * 2.0)), a, m1, tip], &[rb * 0.8, rb * 1.15, rb * 0.6, 0.006], 0.0);
                    let n = (l * match hb { "layered" => 9.0, "umbrella" => 12.0, _ => 6.0 }).ceil() as usize;
                    for _ in 0..n {
                        let u = 0.2 + g.rf() * 0.8;
                        let o = v3((g.rf() - 0.5) * 0.8, (g.rf() - 0.3) * if hb == "layered" { 0.25 } else { 0.5 }, (g.rf() - 0.5) * 0.8);
                        g.leaf(add(lerp(a, b, u), mul(o, (l * 0.35).max(0.4))));
                    }
                }
            }
        }
    } else if sp.cat == "palm" {
        if sp.habit == "banana" {
            for _ in 0..3 {
                let ox = (g.rf() - 0.5) * 0.6;
                let o = v3(ox, 0.0, (g.rf() - 0.5) * 0.6);
                let hh = h * (0.45 + g.rf() * 0.2);
                g.seg(o, add(o, v3(0.0, hh, 0.0)), 0.1, 0.07, 0.0);
                for f in 0..6 {
                    let a = f as f64 / 6.0 * TURN + g.rf();
                    let d = v3(a.cos() * 0.7, 0.6 + g.rf() * 0.3, a.sin() * 0.7);
                    let tw = g.rf() * 0.4;
                    g.card(add(o, v3(0.0, hh * 0.9, 0.0)), d, h * 0.5, 0.55, tw);
                }
            }
        } else {
            let clumps = if sp.habit == "fanclump" { 4 } else { 1 };
            for _ in 0..clumps {
                let o = if clumps > 1 { let x = (g.rf() - 0.5) * 0.8; let z = (g.rf() - 0.5) * 0.8; v3(x, 0.0, z) } else { v3(0.0, 0.0, 0.0) };
                let hh = if clumps > 1 { h * (0.3 + g.rf() * 0.4) } else { h * 0.9 };
                let mut q = o;
                let bj = if sp.id == "coconut" { 0.5 } else { 0.12 };
                let bx = (g.rf() - 0.5) * bj;
                let mut bend = norm(v3(bx, 1.0, (g.rf() - 0.5) * bj));
                let r0 = if sp.habit == "fan" { 0.32 } else if sp.id == "canarypalm" { 0.45 } else { 0.28 };
                {
                    let (mut tp, mut tr) = (vec![add(q, v3(0.0, -0.2, 0.0)), q], vec![r0 * 1.35, r0 * 1.25]);
                    for k in 0..8 {
                        let nq = add(q, mul(bend, hh / 8.0));
                        tp.push(nq); tr.push(r0 * (1.0 - (k + 1) as f64 * 0.045)); q = nq;
                        bend[1] += if sp.id == "coconut" { 0.06 } else { 0.02 }; bend = norm(bend);
                    }
                    g.tube(tp, &tr, 0.0);
                }
                let nf = match sp.habit { "pinnate" => 48, "fan" => 30, _ => 14 };
                g.crown.push(q);
                for f in 0..nf {
                    let a = f as f64 * 2.399 + g.rf() * 0.3;
                    let el = if sp.habit == "pinnate" { if f < 2 { -0.35 - g.rf() * 0.2 } else { 0.05 + g.rf() * 0.85 } } else { g.rf() * 1.2 - 0.2 };
                    let d = v3(a.cos() * el.cos(), el.sin(), a.sin() * el.cos());
                    if sp.habit == "pinnate" {
                        let old = f < 2;
                        let l = ra * (0.85 + g.rf() * 0.3) * if old { 0.9 } else { 1.0 };
                        let mut pts = vec![add(q, v3(0.0, -0.1, 0.0))];
                        let (mut pq, mut dd) = (q, d);
                        if !old { dd[1] = dd[1].max(0.2); dd = norm(dd); }
                        for _ in 0..6 { pq = add(pq, mul(dd, l / 6.0)); pts.push(pq); dd[1] -= if old { 0.3 } else { 0.085 }; dd = norm(dd); }
                        g.tube(pts.clone(), &[0.07, 0.05, 0.04, 0.03, 0.022, 0.014, 0.006], 0.0);
                        let curve = Curve::new(pts);
                        let nl = 64;
                        for k in 5..nl {
                            let u = k as f64 / nl as f64;
                            let c = curve.point_at(u);
                            let tg = curve.tangent_at(u);
                            let side = norm(cross(tg, v3(0.0, 1.0, 0.0)));
                            let ll = (0.35 + 0.55 * (u * PI).sin()) * l * 0.3;
                            for sd in [-1.0, 1.0] {
                                let dir = norm(add(add(mul(tg, 0.35), mul(side, sd)), v3(0.0, 0.45, 0.0)));
                                let lf = Leaf::Card { p: c, dir, len: ll, wid: ll * 0.13, tw: sd * 0.3 };
                                if old { g.dry.push(lf) } else { g.leaves.push(lf) }
                            }
                        }
                    } else {
                        let l = if sp.habit == "fan" { 1.0 } else { 0.6 } * ra * 0.55;
                        let stem = add(q, mul(d, l));
                        g.tube(vec![add(q, v3(0.0, -0.1, 0.0)), add(lerp(q, stem, 0.5), v3(0.0, l * 0.08, 0.0)), stem], &[0.05, 0.035, 0.02], 0.0);
                        g.card(stem, v3(d[0], d[1] + 0.3, d[2]), ra * 0.55, ra * 0.75, 0.0);
                    }
                }
                if sp.habit == "fan" {
                    for _ in 0..30 {
                        let a = g.rf() * TURN;
                        let y = -0.4 - g.rf() * 1.6;
                        g.card(add(q, v3(0.0, y, 0.0)), v3(a.cos() * 0.3, -1.0, a.sin() * 0.3), 1.3, 1.0, 0.0);
                    }
                }
            }
        }
    } else if sp.habit == "hedge" {
        let lh = ra;
        let wd = (0.25 + h * 0.15).min(0.6);
        for i in 0..(lh * 3.0).ceil() as usize {
            let x = -lh + i as f64 / 3.0 * 2.0;
            let bx = x + (g.rf() - 0.5) * 0.2;
            let bz = (g.rf() - 0.5) * 0.2;
            g.seg(v3(x, 0.0, 0.0), v3(bx, h * 0.7, bz), 0.03, 0.015, 0.0);
        }
        let n = (lh * 2.0 * h * wd * 260.0 * crate::jsmath::pow(0.18 / ls, 1.6)).ceil();
        for _ in 0..(n.min(4500.0) as usize) {
            let x = (g.rf() * 2.0 - 1.0) * lh;
            let y = 0.1 + g.rf() * (h - 0.1);
            let z = (g.rf() * 2.0 - 1.0) * wd;
            let shell = g.rf() < 0.75;
            let zz = if shell { z.signum() * wd * (0.85 + g.rf() * 0.25) } else { z };
            g.leaf(v3(if shell { x } else { x * 0.9 }, y, zz));
            if sp.fl && g.rf() < 0.05 { let fy = h * (0.6 + g.rf() * 0.4); g.flower(v3(x, fy, z.signum() * wd), 0.0); }
        }
        for _ in 0..(1500f64.min(n * 0.3).ceil() as usize) {
            let x = (g.rf() * 2.0 - 1.0) * lh;
            let y = h * (0.95 + g.rf() * 0.08);
            let z = (g.rf() * 2.0 - 1.0) * wd;
            g.leaf(v3(x, y, z));
        }
    } else if sp.habit == "climber" {
        let wc = ra;
        for _ in 0..4 {
            let mut q = v3((g.rf() - 0.5) * 0.4, 0.0, 0.05);
            for k in 0..10 {
                let mut nq = add(q, v3((g.rf() - 0.5) * wc * 0.5, h / 10.0, 0.0));
                nq[0] = nq[0].clamp(-wc, wc);
                g.seg(q, nq, 0.03 - k as f64 * 0.002, 0.028 - k as f64 * 0.002, 0.0);
                q = nq;
            }
        }
        let n = 3500usize.min((wc * 2.0 * h * 240.0 * crate::jsmath::pow(0.16 / ls, 1.5)).ceil() as usize);
        for _ in 0..n {
            let y = g.rf() * h;
            let x = (g.rf() * 2.0 - 1.0) * wc * (0.3 + y / h).min(1.0);
            let z = 0.06 + g.rf() * 0.3;
            g.leaf(v3(x, y, z));
            if sp.fl && g.rf() < 0.08 { let fz = 0.3 + g.rf() * 0.15; g.flower(v3(x, y, fz), ls * 1.6); }
        }
    } else if sp.habit == "clump" {
        let flw = sp.cat == "flower";
        let n = if sp.fl && flw { 22 } else { 40 };
        for _ in 0..n {
            let a = g.rf() * TURN;
            let tilt = 0.15 + g.rf() * 0.55;
            let d = v3(a.cos() * tilt, 1.0, a.sin() * tilt);
            let px = (g.rf() - 0.5) * ra * 0.3;
            let pz = (g.rf() - 0.5) * ra * 0.3;
            let l = h * (0.55 + g.rf() * 0.5) * if flw { 0.7 } else { 1.0 };
            let tw = g.rf();
            g.card(v3(px, 0.0, pz), d, l, (h * 0.12).max(0.08), tw);
        }
        if sp.fl {
            let ns = if sp.cat == "grass" { 10 } else { 6 };
            for _ in 0..ns {
                let tx = (g.rf() - 0.5) * ra * 0.5;
                let ty = h * (0.9 + g.rf() * 0.3);
                let tz = (g.rf() - 0.5) * ra * 0.5;
                let top = v3(tx, ty, tz);
                g.seg(v3(top[0] * 0.3, 0.0, top[2] * 0.3), top, 0.008, 0.005, 0.0);
                if sp.cat == "grass" { g.flowers.push(Leaf::Card { p: top, dir: norm(v3(top[0], 1.0, top[2])), len: h * 0.35, wid: h * 0.12, tw: 0.0 }); } else { g.flower(top, 0.16); }
            }
        }
    } else if sp.habit == "rosette" || sp.habit == "yucca" {
        let mut base = v3(0.0, 0.0, 0.0);
        if sp.habit == "yucca" {
            let th = h * 0.7;
            let mut q = v3(0.0, -0.15, 0.0);
            let (mut tp, mut tr) = (vec![q], vec![0.17]);
            for k in 0..6 { let x = (g.rf() - 0.5) * 0.12; let z = (g.rf() - 0.5) * 0.12; let nq = add(q, v3(x, th / 6.0, z)); tp.push(nq); tr.push(0.15 - k as f64 * 0.012); q = nq; }
            g.tube(tp, &tr, 0.0);
            base = q;
        }
        let n = if sp.habit == "yucca" { 40 } else if sp.id == "echeveria" { 24 } else { 26 };
        for i in 0..n {
            let a = i as f64 * 2.399;
            let el = 0.25 + (i as f64 / n as f64) * 1.0;
            let d = v3(a.cos() * el.cos(), el.sin(), a.sin() * el.cos());
            let l = if sp.habit == "yucca" { 0.8 } else { ra * 1.0 } * (1.0 - i as f64 / n as f64 * 0.5);
            g.card(add(base, v3(0.0, 0.02, 0.0)), d, l, l * if sp.id == "echeveria" { 0.6 } else { 0.18 }, 0.0);
        }
        if sp.fl {
            let top = add(base, v3(0.0, h * if sp.habit == "yucca" { 0.5 } else { 1.2 }, 0.0));
            g.seg(base, top, 0.02, 0.01, 0.0);
            for _ in 0..10 { let o = v3((g.rf() - 0.5) * 0.3, -g.rf() * 0.6, (g.rf() - 0.5) * 0.3); g.flower(add(top, o), 0.15); }
        }
    } else if sp.habit == "cane" {
        for _ in 0..9 {
            let a0 = g.rf() * TURN;
            let mut q = v3(a0.cos() * 0.08, 0.0, a0.sin() * 0.08);
            let mut d = norm(v3(a0.cos() * 0.25, 1.0, a0.sin() * 0.25));
            for _ in 0..6 {
                d = norm(add(d, v3(a0.cos() * 0.08, -0.05, a0.sin() * 0.08)));
                let nq = add(q, mul(d, h / 6.0 * (0.8 + g.rf() * 0.4)));
                g.seg(q, nq, 0.012, 0.009, 0.0);
                for _ in 0..3 { let t = g.rf(); let o = v3(g.rf() - 0.5, g.rf() * 0.2, g.rf() - 0.5); g.leaf(add(lerp(q, nq, t), mul(o, 0.25))); }
                q = nq;
            }
            if sp.fl { let cs = 0.07 + g.rf() * 0.03; g.cups.push((add(q, v3(0.0, 0.03, 0.0)), d, cs)); }
            for _ in 0..2 {
                let o = v3((g.rf() - 0.5) * 0.3, -g.rf() * 0.3, (g.rf() - 0.5) * 0.3);
                let dx = g.rf() - 0.5;
                let dd = norm(v3(dx, 1.0, g.rf() - 0.5));
                let cs = 0.06 + g.rf() * 0.03;
                g.cups.push((add(q, o), dd, cs));
            }
        }
    } else {
        let stems = if sp.habit == "mound" { 9 } else { 6 };
        for k in 0..stems {
            let t = k as f64 / stems as f64 * TURN + g.rf();
            g.branch_s(v3(0.0, 0.0, 0.0), norm(v3(t.cos() * 0.5, 1.0, t.sin() * 0.5)), h * 0.4, 0.025, 3);
        }
    }
    // fit the generated form to the preset/instance height and spread
    if sp.habit != "hedge" && sp.habit != "climber" {
        let (mut max_r, mut max_y) = (0.01f64, 0.01f64);
        for l in &g.leaves { let p = l.p(); max_r = max_r.max(p[0].hypot(p[2])); max_y = max_y.max(p[1]); }
        let kx = (ra / max_r).clamp(0.7, 1.5);
        let ky = (h / max_y).clamp(0.7, 1.5);
        if sp.cat != "palm" && !matches!(sp.habit, "clump" | "rosette" | "yucca") {
            for v in g.pos.chunks_mut(3) { v[0] *= kx; v[1] *= ky; v[2] *= kx; }
            for l in g.leaves.iter_mut() { let p = l.p_mut(); p[0] *= kx; p[1] *= ky; p[2] *= kx; }
            for l in g.flowers.iter_mut() { let p = l.p_mut(); p[0] *= kx; p[1] *= ky; p[2] *= kx; }
        }
    }
    {
        let n0 = g.flowers.len();
        for i in 0..n0 {
            let mut f = g.flowers[i].clone();
            let o = v3(g.rf() - 0.5, g.rf() - 0.5, g.rf() - 0.5);
            *f.p_mut() = add(f.p(), mul(o, 0.25));
            g.flowers.push(f);
        }
        let c0 = g.cups.len();
        for i in 0..c0 {
            let mut c = g.cups[i];
            let o = v3(g.rf() - 0.5, g.rf() * 0.2, g.rf() - 0.5);
            c.0 = add(c.0, mul(o, 0.3));
            g.cups.push(c);
        }
    }
    let mut fruits = vec![];
    if let (Some(fr), false) = (fruit_of(sp.id), g.leaves.is_empty()) {
        let n = fr.6;
        let mut i = 0.0;
        while i < n * 2.0 {
            let p = if !g.crown.is_empty() && sp.cat == "palm" {
                let k = (i / (n / 2.0)).floor() * 1.7;
                let x = k.cos() * 0.6 + (g.rf() - 0.5) * 0.35;
                let y = -0.6 - g.rf() * 0.9;
                let z = k.sin() * 0.6 + (g.rf() - 0.5) * 0.35;
                add(g.crown[0], v3(x, y, z))
            } else { let j = (g.rf() * g.leaves.len() as f64).floor() as usize; g.leaves[j].p() };
            let o = v3((g.rf() - 0.5) * 0.2, -0.05 - g.rf() * 0.1, (g.rf() - 0.5) * 0.2);
            let s = fr.2 * (0.85 + g.rf() * 0.3);
            fruits.push(FruitPt { p: add(p, o), s, v: g.rf(), ground: false });
            i += 1.0;
        }
        let mut i = 0.0;
        while i < n * 0.25 {
            let a = g.rf() * TURN;
            let r = g.rf().sqrt() * ra * 0.9;
            let s = fr.2 * (0.85 + g.rf() * 0.3);
            fruits.push(FruitPt { p: v3(a.cos() * r, 0.15 + fr.2 * 0.45, a.sin() * r), s, v: g.rf(), ground: true });
            i += 1.0;
        }
    }
    Gen { pos: g.pos, rad: g.rad, uvs: g.uvs, idx: g.idx, idx_m: g.idx_m, leaves: g.leaves, flowers: g.flowers, cups: g.cups, fruits, dry: g.dry, h, sp: sp.clone() }
}

/// One placed leaf card: origin and basis columns (x, y, z) of its instance matrix; `dir` = base-anchored card.
#[derive(Clone)]
pub struct Inst { pub o: V, pub c: [V; 3], pub dir: bool }

/// Instance matrices of a leaf list (random sprig orientation from `rng(count)`).
pub fn inst_mesh(list: &[Leaf], count: u32) -> Vec<Inst> {
    let mut r = Rng::new(if count == 0 { 1 } else { count });
    list.iter().map(|l| match *l {
        Leaf::Card { p, dir, len: ln, wid, tw } => {
            let up = dir;
            let mut side = v3(-up[2], 0.0, up[0]);
            if dot(side, side) < 1e-4 { side = v3(1.0, 0.0, 0.0); }
            side = axis_angle(norm(side), up, tw);
            let n = norm(cross(side, up));
            Inst { o: p, c: [mul(side, wid), mul(up, ln), n], dir: true }
        }
        Leaf::Pt { p, s } => {
            let (x, y, z) = (r.f() * PI, r.f() * PI * 2.0, r.f() * PI);
            let sx = s * (0.9 + r.f() * 0.2);
            let sz = s * (0.9 + r.f() * 0.2);
            let (a, b, c, d, e, f) = (x.cos(), x.sin(), y.cos(), y.sin(), z.cos(), z.sin());
            let (ae, af, be, bf) = (a * e, a * f, b * e, b * f);
            let c0 = v3(c * e, af + be * d, bf - ae * d);
            let c1 = v3(-c * f, ae - bf * d, be + af * d);
            let c2 = v3(d, -b * c, a * c);
            Inst { o: p, c: [mul(c0, sx), mul(c1, s), mul(c2, sz)], dir: false }
        }
    }).collect()
}

pub struct Built { pub fl: Vec<Inst>, pub cups: Vec<(V, V, f64)>, pub fruits: Vec<FruitPt>, pub bark_pos: Vec<f64>, pub bark_rad: Vec<f64>, pub bark_uv: Vec<f64>, pub idx: Vec<u32>, pub idx_m: Vec<u32>, pub im: Vec<Inst>, pub clump: Vec<Inst>, pub dry: Vec<Inst>, pub cc: V, pub n: usize, pub h: f64, pub imp: (f64, f64), pub tall: bool }

/// The placed plant: bark (all and main branches), leaf, far-clump and dry-frond instances, impostor size.
pub fn build_plant(sp: &Sp, p: &Plant) -> Built {
    let g = generate_plant(sp, p);
    let mut cc = [0.0; 3];
    for l in &g.leaves { cc = add(cc, l.p()); }
    if !g.leaves.is_empty() { cc = mul(cc, 1.0 / g.leaves.len() as f64); }
    let im = inst_mesh(&g.leaves, p.seed);
    let cl: Vec<Leaf> = g.leaves.iter().enumerate().filter(|(i, _)| i % 4 == 0).map(|(_, l)| match *l {
        Leaf::Card { p, dir, len, wid, tw } => Leaf::Card { p, dir, len: len * 2.6, wid: wid * 2.6, tw },
        Leaf::Pt { p, s } => Leaf::Pt { p, s: s * 2.9 },
    }).collect();
    let clump = inst_mesh(&cl, p.seed + 3);
    let dry = inst_mesh(&g.dry, p.seed + 9);
    let tall = matches!(sp.cat, "tree" | "conifer" | "palm");
    let fl = inst_mesh(&g.flowers, p.seed + 1);
    Built { fl, cups: g.cups.clone(), fruits: g.fruits.clone(), n: g.leaves.len() + g.flowers.len(), imp: (p.radius * 2.2, g.h * 1.05), bark_pos: g.pos, bark_rad: g.rad, bark_uv: g.uvs, idx: g.idx, idx_m: g.idx_m, im, clump, dry, cc, h: g.h, tall }
}

/// Distance state of a plant: leaf keep/size, which bark, clump and impostor blend.
#[derive(Debug, Clone, Copy)]
pub struct LodState { pub band: usize, pub keep: f64, pub sz: f64, pub bark_full: bool, pub im: bool, pub clump_keep: f64, pub clump: bool, pub visible: bool, pub imp: bool, pub imp_fade: f64 }

pub fn lod_plant(n: usize, tall: bool, d: f64) -> LodState {
    const FW: f64 = 5.0;
    let band = if d < 15.0 { 0 } else if d < 35.0 { 1 } else if d < 70.0 { 2 } else if d < 150.0 { 3 } else { 4 };
    let few = n < 500;
    let k1 = if few { 0.0 } else { sstep(15.0 - FW / 2.0, 15.0 + FW / 2.0, d) };
    let k2 = if few { 0.0 } else { sstep(35.0 - FW / 2.0, 35.0 + FW / 2.0, d) };
    let keep = 1.0 - 0.55 * k1 - 0.25 * k2;
    let sz = 1.0 + 0.45 * k1 + 0.75 * k2;
    let bark_full = d < 70.0;
    let t3 = sstep(70.0 - FW, 70.0 + FW, d);
    let t4 = sstep(150.0 - FW * 2.0, 150.0 + FW * 2.0, d);
    let small = !tall;
    let keep2 = keep * (1.0 - t3);
    LodState { band, keep: keep2, sz, bark_full, im: keep2 > 0.001, clump_keep: t3 * (1.0 - t4), clump: t3 > 0.0 && t4 < 1.0 && !(small && d > 150.0), visible: t4 < 1.0 && !(small && d > 150.0), imp: !small && t4 > 0.0, imp_fade: t4 }
}

/// Atlas cell (x, y in 3 x 2) of the photographic broad leaf.
pub fn photo_leaf(r: &mut Rng) -> (u32, u32) { let k = (r.f() * 6.0).floor() as u32; (k % 3, k / 3) }

/// Bare-tree elevation strokes (x0, y0, x1, y1), y up.
pub fn bare_branches(x0: f64, base: f64, h: f64, w: f64, seed: u32, fine: bool) -> Vec<[f64; 4]> {
    let mut r = Rng::new(seed);
    let tr = h * 0.35;
    let mut d = vec![[x0, base, x0, base + tr]];
    fn br(d: &mut Vec<[f64; 4]>, r: &mut Rng, x: f64, y: f64, a: f64, l: f64, dep: u32) {
        let (x1, y1) = (x + a.sin() * l, y + a.cos() * l);
        d.push([x, y, x1, y1]);
        if dep > 0 { for i in [-1.0, 1.0] { let da = i * (0.35 + r.f() * 0.3); br(d, r, x1, y1, a + da, l * 0.72, dep - 1); } }
    }
    for i in 0..3 { br(&mut d, &mut r, x0, base + tr, (i as f64 - 1.0) * 0.5 * (w / h * 1.4), h * 0.28, if fine { 4 } else { 3 }); }
    d
}

// ---------- Hedge (linear element) ----------
fn vn2(x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let a = ((i * 127.1).sin() * 43758.5453) % 1.0;
    let b = (((i + 1.0) * 127.1).sin() * 43758.5453) % 1.0;
    let u = f * f * (3.0 - 2.0 * f);
    (a + (b - a) * u).abs()
}
pub fn hedge_profile(top: &str, v: f64, w: f64) -> f64 {
    match top {
        "rounded" => w / 2.0 * (1.0 - ((v - 0.6).max(0.0) / 0.4).powi(2)).max(0.0).sqrt(),
        "cloud" => w / 2.0 * if v < 0.55 { 1.0 } else { (1.0 - ((v - 0.55) / 0.45).powi(2)).max(0.0).sqrt() },
        "informal" => w / 2.0 * (0.75 + 0.25 * (v * 3.1).sin()) * if v > 0.85 { (1.0 - (v - 0.85) / 0.15).max(0.0).sqrt() } else { 1.0 },
        _ => w / 2.0 * if v > 0.97 { 0.92 } else { 1.0 },
    }
}
/// Points along a straight segment (plan x, z) every `step`.
fn seg_pts(a: [f64; 2], b: [f64; 2], step: f64) -> Vec<[f64; 2]> {
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let n = 1usize.max((l / step).ceil() as usize);
    (0..=n).map(|i| [a[0] + (b[0] - a[0]) * i as f64 / n as f64, a[1] + (b[1] - a[1]) * i as f64 / n as f64]).collect()
}
struct HP { x: f64, z: f64, tx: f64, tz: f64 }
fn hedge_path(segs: &[([f64; 2], [f64; 2])], off: f64, step: f64) -> Vec<HP> {
    let mut out = vec![];
    for (si, s) in segs.iter().enumerate() {
        let p = seg_pts(s.0, s.1, step);
        for i in 0..p.len() {
            if si > 0 && i == 0 { continue; }
            let (q, r) = (p[(i + 1).min(p.len() - 1)], p[i.saturating_sub(1)]);
            let (mut tx, mut tz) = (q[0] - r[0], q[1] - r[1]);
            let l = { let l = tx.hypot(tz); if l == 0.0 { 1.0 } else { l } };
            tx /= l; tz /= l;
            out.push(HP { x: p[i][0] - tz * off, z: p[i][1] + tx * off, tx, tz });
        }
    }
    out
}
pub struct HedgeType { pub h: f64, pub w: f64, pub top: &'static str, pub look: &'static str, pub leaf: &'static str, pub dens: f64, pub clipped: bool, pub fl: bool, pub fr: bool }
pub fn hedge_type(id: &str) -> Option<HedgeType> {
    HEDGE_ROWS.iter().find(|r| r.0 == id).map(|r| HedgeType { h: r.1, w: r.2, top: r.3, look: r.4, leaf: r.5, dens: r.6, clipped: r.7, fl: r.8, fr: r.9 })
}
/// Hedge leaves along plan segments (x, z), Y up, ground at 0; `loc` -1 left, 0 centre, 1 right.
pub fn build_hedge(segs: &[([f64; 2], [f64; 2])], t: &HedgeType, seed: u32, loc: i32, base_off: f64, top_off: f64) -> Vec<Inst> {
    let mut r = Rng::new(seed.wrapping_mul(131).wrapping_add(7));
    // The base offset raises the hedge (its body does the same); its height stays the type's.
    let h = (t.h + top_off).max(0.2);
    let off = match loc { -1 => t.w / 2.0, 1 => -t.w / 2.0, _ => 0.0 };
    let path = hedge_path(segs, off, 0.22);
    let ll = SP_ROWS.iter().find(|s| s.0 == t.look).map(|s| s.8).filter(|&v| v > 0.0).unwrap_or(0.06);
    let ls = if matches!(t.leaf, "needle" | "scale" | "frond") { 0.3 } else { ll / card_ratio(t.leaf) / 2.1 };
    let mut leaves: Vec<Leaf> = vec![];
    let cloud_ph = r.f() * 6.0;
    let sd = seed as f64;
    for (i, q) in path.iter().enumerate() {
        let (nx, nz) = (-q.tz, q.tx);
        let y0 = base_off;
        let wob = if t.top == "informal" { 0.75 + 0.5 * vn2(i as f64 * 0.13 + sd) } else { 1.0 };
        let hh = h * if t.top == "informal" { 0.85 + 0.3 * vn2(i as f64 * 0.07 + sd * 3.0) } else { 1.0 } * if t.top == "cloud" { 0.9 + 0.1 * (i as f64 * 0.35 + cloud_ph).sin() } else { 1.0 };
        let n_per = (if t.clipped { 30.0 } else { 22.0 } * t.dens * (2.0 * hh + t.w) * 0.75).round() as usize;
        for _ in 0..n_per {
            let v = crate::jsmath::pow(r.f(), 0.8);
            let hw = hedge_profile(t.top, v, t.w * wob);
            let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
            let shell = if t.clipped { 0.08 } else { 0.3 };
            let mut d = hw - r.f() * shell;
            if r.f() < 0.25 { d = r.f() * hw; }
            if !t.clipped && r.f() < 0.12 { d = hw + r.f() * 0.25; }
            let along = (r.f() - 0.5) * 0.22;
            let s = (ls * 2.1).max(0.16) * (0.8 + r.f() * 0.4);
            leaves.push(Leaf::Pt { p: v3(q.x + nx * d * side + q.tx * along, y0 + v * hh, q.z + nz * d * side + q.tz * along), s });
            if v > 0.92 && r.f() < 0.5 {
                let a = (r.f() - 0.5) * hw * 2.0;
                let y = y0 + hh * (0.97 + r.f() * 0.04);
                let b = (r.f() - 0.5) * hw * 2.0;
                let s = ls * 2.1 * (0.8 + r.f() * 0.4);
                leaves.push(Leaf::Pt { p: v3(q.x + nx * a, y, q.z + nz * b), s });
            }
            if t.fl { r.f(); }
            if t.fr { r.f(); }
        }
    }
    inst_mesh(&leaves, seed)
}

// ---------- Output (Z up) ----------
fn zup(p: V) -> [f32; 3] { [p[0] as f32, -p[2] as f32, p[1] as f32] }
fn empty() -> Mesh { Mesh { pos: vec![], nrm: vec![], uv: vec![], sway: vec![], idx: vec![], col: vec![], inst: vec![] } }

/// Leaf quads of instances: corners of the curled reference card, UV quadrant from the instance hash.
/// `keep`/`sz` thin and grow cards by the per-instance hash; `cc` = crown centre (normals point away from it).
/// The greens of species or hedge `id` as the leaf shader reads them (hex values, taken as linear).
pub fn greens(id: &str) -> (V, V) {
    let hx = |h: &str| { let n = u32::from_str_radix(&h[1..], 16).unwrap_or(0x56703a); v3(((n >> 16) & 255) as f64 / 255.0, ((n >> 8) & 255) as f64 / 255.0, (n & 255) as f64 / 255.0) };
    GREENS.iter().find(|g| g.0 == id).map_or((hx("#56653a"), hx("#6b7546")), |g| (hx(g.1), hx(g.2)))
}

/// LEAF_BEGIN's colour of the card at `ip` (`ipb`: its origin in the plant, ipB) for the seasonal look
/// (crown centre `cc`, plant height `h`).
fn leaf_colour(ip: V, ipb: V, lk: &Look, cc: V, h: f64) -> [f32; 3] {
    let hh = h21(ip[0] * 13.1 + ip[1] * 3.7, ip[2] * 13.1 + ip[1] * 3.7);
    let h2 = h21(ip[0] * 5.3 + ip[1], ip[2] * 5.3 + ip[1]);
    let g = add(lk.g1, mul(sub(lk.g2, lk.g1), h2));
    let ha = h21(ip[0] * 2.7 + ip[1] * 0.9, ip[2] * 2.7 + ip[1] * 0.9);
    let a = mul(lk.a[if ha < 0.25 { 0 } else if ha < 0.5 { 1 } else if ha < 0.75 { 2 } else { 3 }], 0.9 + 0.2 * hh);
    let t = sstep(hh * 0.75 - 0.05, hh * 0.75 + 0.3, lk.aut);
    let mut c = add(g, mul(sub(a, g), t));
    c = add(c, mul(sub([c[0] * 1.15, c[1] * 1.2, c[2] * 0.85], c), lk.young));
    let k = (ipb[1] / h).clamp(0.0, 1.0);
    let d = sub(ipb, cc);
    let inner = (dot(d, d).sqrt() / (h * 0.35).max(0.3)).clamp(0.0, 1.0);
    c = mul(c, (0.55 + 0.45 * inner) * (0.8 + 0.3 * k) * (0.85 + 0.3 * h2));
    let old = (1.0 - inner) * if h21(ip[2] * 7.7, ip[1] * 7.7) >= 0.7 { 1.0 } else { 0.0 };
    c = add(c, mul(sub([c[0] * 1.25, c[1] * 1.12, c[2] * 0.6], c), old * 0.45));
    let lum = (c[0] + c[1] + c[2]) * 0.33;
    let sat = (1.12 + 0.08 * hh) + (0.95 - (1.12 + 0.08 * hh)) * t;
    let c = [0, 1, 2].map(|i| (lum + (c[i] - lum) * sat).max(0.0));
    let mut c = c.map(|v| (v.powf(1.3) * 1.5).min(0.7));
    c[2] += (c[2].min(c[1] * 0.85) - c[2]) * t;
    c.map(|v| v as f32)
}

/// A leaf card template (`dir`: rooted at its bottom edge), curled (cardC/cardB);
/// image coordinates of a quadrant image (v up).
fn card_template(dir: bool) -> Mesh {
    let mut m = empty();
    let n = 4usize;
    for j in 0..=n {
        for i in 0..=n {
            let (cx, cy) = (i as f64 / n as f64 - 0.5, j as f64 / n as f64 - 0.5);
            let (x, y) = if dir { (cx, cy + 0.5) } else { (cx, cy) };
            let z = if dir { 0.12 * x * x + 0.25 * y * y } else { 0.35 * x * x + 0.18 * y * y };
            m.pos.extend([x as f32, y as f32, z as f32]);
            m.nrm.extend([0.0, 0.0, 1.0]);
            m.uv.extend([(cx + 0.5) as f32, (cy + 0.5) as f32]);
            m.sway.push(1.0);
        }
    }
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let a = j * (n as u32 + 1) + i;
            let b = a + n as u32 + 1;
            m.idx.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
    }
    m
}

/// The leaf cards of `list` as instances of the card templates: `out[kind * 4 + quadrant]`
/// (kind 1: rooted cards), each instance its map (rows, z up) and colour, as LEAF_BEGIN keeps,
/// sizes and colours them.
pub fn leaf_instances(out: &mut [Mesh; 8], list: &[Inst], (keep, sz): (f64, f64), cc: V, y_off: f64, lk: &Look, h: f64) {
    for l in list {
        let ip = v3(l.o[0], l.o[1] + y_off, l.o[2]);
        if h21(ip[0] * 13.1 + ip[1] * 3.7, ip[2] * 13.1 + ip[1] * 3.7) > lk.leaf || h21(ip[0] * 7.9 + ip[1] * 1.3, ip[2] * 7.9 + ip[1] * 1.3) > keep { continue; }
        let k = (0.5 + 0.5 * (1.0 - lk.young * 0.7)) * (0.87 + 0.26 * h21(ip[0] * 3.3 + ip[1] * 9.1, ip[2] * 3.3 + ip[1] * 9.1)) * sz;
        let hq = fract((dot(l.o, v3(12.9898, 78.233, 37.719))).sin() * 43758.5453);
        let q = usize::from(hq >= 0.5) + 2 * usize::from(fract(hq * 7.31) >= 0.5);
        let m = &mut out[usize::from(l.dir) * 4 + q];
        if m.idx.is_empty() {
            let t = card_template(l.dir);
            (m.pos, m.nrm, m.uv, m.sway, m.idx) = (t.pos, t.nrm, t.uv, t.sway, t.idx);
        }
        // (The origin's height lowered from the card's single-precision height, as the reference
        // places its cards: the renderer ranks the cards by it.)
        let o = zup(v3(l.o[0], l.o[1] as f32 as f64 + y_off, l.o[2]));
        let (c0, c1, c2) = (zup(mul(l.c[0], k)), zup(mul(l.c[1], k)), zup(mul(l.c[2], k)));
        for r in 0..3 { m.inst.extend([c0[r], c1[r], c2[r], o[r]]); }
        m.inst.extend(leaf_colour(ip, l.o, lk, cc, h));
    }
}

/// The card instances baked into one plain mesh (tests, measures).
pub fn baked(ls: &[Mesh; 8]) -> Mesh {
    let mut out = empty();
    for m in ls {
        for r in m.inst.as_chunks::<15>().0 {
            let base = out.sway.len() as u32;
            for v in m.pos.as_chunks::<3>().0 {
                out.pos.extend((0..3).map(|k| r[k * 4] * v[0] + r[k * 4 + 1] * v[1] + r[k * 4 + 2] * v[2] + r[k * 4 + 3]));
            }
            for n in m.nrm.as_chunks::<3>().0 {
                out.nrm.extend((0..3).map(|k| r[k * 4] * n[0] + r[k * 4 + 1] * n[1] + r[k * 4 + 2] * n[2]));
            }
            out.uv.extend(&m.uv);
            out.sway.extend(&m.sway);
            out.idx.extend(m.idx.iter().map(|i| base + i));
        }
    }
    out
}

/// Bark mesh with area-weighted vertex normals; sway from ring radius.
fn bark_mesh(b: &Built, idx: &[u32], y_off: f64) -> Mesh {
    let n = b.bark_rad.len();
    let mut nr = vec![[0.0f64; 3]; n];
    let at = |i: usize| [b.bark_pos[i * 3], b.bark_pos[i * 3 + 1], b.bark_pos[i * 3 + 2]];
    for t in idx.chunks(3) {
        let (a, bb, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let f = cross(sub(at(c), at(bb)), sub(at(a), at(bb)));
        for i in [a, bb, c] { nr[i] = add(nr[i], f); }
    }
    let rt = b.bark_rad.iter().cloned().fold(f64::MAX, f64::min).max(1e-4);
    let rr = b.bark_rad.iter().cloned().fold(0.0, f64::max).max(rt * 1.01);
    let mut m = empty();
    for (i, &ni) in nr.iter().enumerate() {
        let p = at(i);
        m.pos.extend(zup([p[0], p[1] + y_off, p[2]]));
        m.nrm.extend(zup(norm(ni)));
        // (The bark's relief repeats 2 × 3 times a unit.)
        m.uv.extend([b.bark_uv[i * 2] as f32 * 2.0, b.bark_uv[i * 2 + 1] as f32 * 3.0]);
        m.sway.push((1.0 - ((b.bark_rad[i].max(rt) / rt).ln() / (rr / rt).ln())).clamp(0.0, 1.0) as f32);
    }
    m.idx = idx.to_vec();
    m
}

/// The leaf-texture shape for a species leaf description.
pub fn js_shape(leaf: &str) -> &'static str {
    match leaf.split(' ').next().unwrap_or("") {
        "lobed" => "lobed", "cordate" => "heart", "palmate" => "palmate", "lanceolate" => "narrow", "fan" => "fan",
        "orbicular" => "round", "compound" => "compound", "needle" => "needle", "scale" => "scale", "linear" => "blade",
        "pinnate" => "frond", "broad" => "broad", "succulent" => "thick", _ => "oval",
    }
}

/// Representative camera distance of each LOD level.
/// (The 3D views size and thin the cards by their own distance from the eye.)
pub const LOD_DIST: [f64; 3] = [0.0, 10.0, FAR_D];
/// The distance the host's far stand-in shows a plant from (lodPlant's 35–70 m band).
pub const FAR_D: f64 = 50.0;
/// The nearest the host shows the far stand-in (its 40 m border less a tenth).
const FAR_SHOWN: f64 = 36.0;

/// Bark and leaf meshes of a species (metres, Z up, origin at the plant's ground point). LOD 0 finest .. 2 coarse.
pub fn tree_meshes(s: &Species, lod: u8, seed: u32) -> (Mesh, [Mesh; 8]) {
    let p = plant_parts(s, lod, seed, &crate::season::season_state(45.0, 200.0));
    (p.bark, p.leaves)
}

/// The meshes of a plant on a date: bark, leaf cards, flower cards (instances of the card
/// templates, [kind * 4 + quadrant]), flower cups and fruits (instances, rows z up + rgb).
pub struct Parts { pub bark: Mesh, pub leaves: [Mesh; 8], pub flowers: [Mesh; 8], pub cups: Mesh, pub fruits: Mesh }

/// The bark kind of a species.
pub fn bark_kind(s: &Species) -> &'static str {
    preset(s).bark
}

fn preset(s: &Species) -> Sp {
    let base = sp_by_name(s.base.as_deref().unwrap_or(&s.name)).map(|mut sp| {
        if s.base.is_some() { (sp.h, sp.r) = (s.height.unwrap_or(sp.h), s.crown.map_or(sp.r, |c| c / 2.0)); }
        sp
    });
    base.unwrap_or_else(|| Sp { id: "", cat: "shrub", habit: "dome", h: s.height.unwrap_or(2.0), r: s.crown.unwrap_or(1.2) / 2.0, leaf: "oval", ls: 0.08, ls_def: 0.08, ls0: 0.2, fl: false, bark: "brown", fshape: "", fsize: 0.0 })
}

/// build_plant once per preset and seed.
fn built(sp: &Sp, seed: u32) -> std::rc::Rc<Built> {
    type Cache = std::collections::HashMap<(String, u64, u64, u32), std::rc::Rc<Built>>;
    thread_local! { static CACHE: std::cell::RefCell<Cache> = Default::default(); }
    let key = (sp.id.to_string(), sp.h.to_bits(), sp.r.to_bits(), seed);
    if let Some(b) = CACHE.with(|c| c.borrow().get(&key).cloned()) { return b; }
    let b = std::rc::Rc::new(build_plant(sp, &Plant { height: sp.h, radius: sp.r, variation: 0.25, seed }));
    CACHE.with(|c| c.borrow_mut().insert(key, b.clone()));
    b
}

pub fn plant_parts(s: &Species, lod: u8, seed: u32, ss: &crate::season::SeasonState) -> Parts {
    plant_parts_at(s, LOD_DIST[lod.min(2) as usize], seed, ss)
}

/// The plant as lodPlant shows it from `d` metres.
pub fn plant_parts_at(s: &Species, d: f64, seed: u32, ss: &crate::season::SeasonState) -> Parts {
    plant_parts_with(s, d, seed, ss, false)
}

/// The host's far stand-in: lodPlant's far bark, with every card the 3D view may keep from
/// 36 m (where it shows), unsized (the view sizes cards by their distance: never twice).
pub fn plant_parts_far(s: &Species, seed: u32, ss: &crate::season::SeasonState) -> Parts {
    plant_parts_with(s, FAR_D, seed, ss, true)
}

fn plant_parts_with(s: &Species, d: f64, seed: u32, ss: &crate::season::SeasonState, far: bool) -> Parts {
    let sp = preset(s);
    let o = built(&sp, seed);
    let mut st = lod_plant(o.n, o.tall, d);
    if far {
        let near = lod_plant(o.n, o.tall, FAR_SHOWN);
        (st.keep, st.sz, st.im) = (near.keep, 1.0, near.im);
    }
    let y_off = -0.15;
    let (lk, fk, bloom) = apply_season_g(sp.id, &sp, ss, s.leaf_colour.as_deref().zip(s.leaf_colour_2.as_deref()));
    // Twigs only at the finest level; the main branches otherwise (far bark).
    let bark = bark_mesh(&o, if st.bark_full || o.idx_m.is_empty() { &o.idx } else { &o.idx_m }, y_off);
    let mut leaves: [Mesh; 8] = std::array::from_fn(|_| empty());
    if st.im { leaf_instances(&mut leaves, &o.im, (st.keep, st.sz), o.cc, y_off, &lk, o.h); }
    if st.clump { leaf_instances(&mut leaves, &o.clump, (st.clump_keep, 1.0), o.cc, y_off, &lk, o.h); }
    leaf_instances(&mut leaves, &o.dry, (1.0, 1.0), o.cc, y_off, &dry_look(), o.h);
    let mut flowers: [Mesh; 8] = std::array::from_fn(|_| empty());
    // flowers follow the leaves' keep, and vanish with the clumps
    let fkeep = if st.im { st.keep * (1.0 - sstep(35.0 - 2.5, 35.0 + 2.5, d)) } else { 0.0 };
    if bloom { leaf_instances(&mut flowers, &o.fl, (fkeep, st.sz), o.cc, y_off, &fk, o.h); }
    let mut cups = empty();
    if bloom && !o.cups.is_empty() {
        let t = cup_geo();
        (cups.pos, cups.nrm, cups.uv, cups.sway, cups.idx) = (t.pos, t.nrm, t.uv, t.sway, t.idx);
        let fc = hexv(SEASON_ROWS.iter().find(|r| r.0 == sp.id).map_or("#ffffff", |r| if r.6.is_empty() { "#ffffff" } else { r.6 }));
        let mut r2 = Rng::new(seed.wrapping_add(5));
        let shown = ((o.cups.len() as f64 * 0.5).round() as usize).min(o.cups.len());
        for (i, c) in o.cups.iter().enumerate() {
            let col = offset_hsl(fc, (r2.f() - 0.5) * 0.03, 0.0, (r2.f() - 0.5) * 0.12);
            if i >= shown { continue; }
            let cols = from_y(c.1).map(|v| mul(v, c.2));
            push_inst(&mut cups, cols, v3(c.0[0], c.0[1] + y_off, c.0[2]), col);
        }
    }
    let mut fruits = empty();
    if let Some(fr) = fruit_of(sp.id)
        && let Some(stg) = fruit_stage(fr, (ss.d - 1.0) / 30.42 + 1.0) {
            let t = fruit_geo(sp.id, fruit_shape(sp.id));
            (fruits.pos, fruits.nrm, fruits.uv, fruits.sway, fruits.idx, fruits.col) = (t.pos, t.nrm, t.uv, t.sway, t.idx, t.col);
            let (green, ripe) = (hexv(if fr.9.is_empty() { "#5f7a2e" } else { fr.9 }), hexv(fr.1));
            for f in o.fruits.iter() {
                // (the golden-ratio thinning is overridden for every fruit, as in the reference)
                let vis = if f.ground { stg.ripe && f.v < 0.3 + 0.7 * stg.fall } else { !(stg.ripe && f.v < stg.fall * 0.6) };
                if !vis { continue; }
                let sz = f.s * (0.35 + 0.65 * (stg.t * 1.15).min(1.0));
                let ang = (f.v - 0.5) * 0.6;
                let cols = [v3(ang.cos() * sz, ang.sin() * sz, 0.0), v3(-ang.sin() * sz * fr.7, ang.cos() * sz * fr.7, 0.0), v3(0.0, 0.0, sz)];
                let rc = if sp.id == "plum" && f.v > 0.86 { hexv("#d4b43a") } else if sp.id == "plum" && f.v > 0.6 { hexv("#6a2440") } else { ripe };
                let k = (((stg.t - 0.55) / 0.45).clamp(0.0, 1.0) + (f.v - 0.5) * 0.25).max(0.0);
                let mut col = add(green, mul(sub(rc, green), k));
                if f.ground { col = mul(col, 0.75); }
                let col = offset_hsl(col, (f.v - 0.5) * 0.035, (f.v - 0.5) * 0.1, (f.v - 0.5) * 0.08);
                push_inst(&mut fruits, cols, v3(f.p[0], f.p[1] + y_off, f.p[2]), col);
            }
        }
    Parts { bark, leaves, flowers, cups, fruits }
}

/// One instance: Y-up basis columns and origin, written as z-up map rows + rgb.
fn push_inst(m: &mut Mesh, c: [V; 3], o: V, col: V) {
    let (c0, c1, c2, o) = (zup(c[0]), zup(c[1]), zup(c[2]), zup(o));
    for r in 0..3 { m.inst.extend([c0[r], c1[r], c2[r], o[r]]); }
    m.inst.extend(col.map(|v| v as f32));
}

/// Basis rotating +Y onto unit d (setFromUnitVectors).
fn from_y(d: V) -> [V; 3] {
    let y = v3(0.0, 1.0, 0.0);
    let ax = cross(y, d);
    let l = len(ax);
    if l < 1e-9 { return if d[1] > 0.0 { [v3(1.0, 0.0, 0.0), y, v3(0.0, 0.0, 1.0)] } else { [v3(-1.0, 0.0, 0.0), v3(0.0, -1.0, 0.0), v3(0.0, 0.0, 1.0)] }; }
    let ax = mul(ax, 1.0 / l);
    let ang = dot(y, d).clamp(-1.0, 1.0).acos();
    [axis_angle(v3(1.0, 0.0, 0.0), ax, ang), axis_angle(y, ax, ang), axis_angle(v3(0.0, 0.0, 1.0), ax, ang)]
}

/// Smooth vertex normals of an indexed mesh (local space, as computeVertexNormals).
fn smooth_normals(m: &mut Mesh) {
    let n = m.pos.len() / 3;
    let mut nr = vec![[0.0f64; 3]; n];
    let at = |i: usize| v3(m.pos[i * 3] as f64, m.pos[i * 3 + 1] as f64, m.pos[i * 3 + 2] as f64);
    for t in m.idx.chunks(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let f = cross(sub(at(c), at(b)), sub(at(a), at(b)));
        for i in [a, b, c] { nr[i] = add(nr[i], f); }
    }
    m.nrm = nr.iter().flat_map(|v| norm(*v).map(|x| x as f32)).collect();
}

/// Lathe around Y of profile pts (x = radius, y = height), seg sides (LatheGeometry).
fn lathe_y(pts: &[(f64, f64)], seg: usize, rot: f64, m: &mut Mesh) {
    let base = (m.pos.len() / 3) as u32;
    for i in 0..=seg {
        let phi = i as f64 / seg as f64 * PI * 2.0;
        let (sn, cs) = (phi.sin(), phi.cos());
        for (j, p) in pts.iter().enumerate() {
            let (x, z) = (p.0 * sn, p.0 * cs);
            // rotateY(rot)
            let (xr, zr) = (x * rot.cos() + z * rot.sin(), -x * rot.sin() + z * rot.cos());
            m.pos.extend([xr as f32, p.1 as f32, zr as f32]);
            m.uv.extend([i as f32 / seg as f32, j as f32 / (pts.len() - 1) as f32]);
            m.sway.push(1.0);
        }
    }
    let np = pts.len() as u32;
    for i in 0..seg as u32 {
        for j in 0..np - 1 {
            let a = base + i * np + j;
            let b = a + np;
            m.idx.extend([a, b, a + 1, b, b + 1, a + 1]);
        }
    }
}

/// A cup flower: four nested lathe shells.
fn cup_geo() -> Mesh {
    let mut m = empty();
    for r in 0..4 {
        let rf = r as f64;
        let pts: Vec<(f64, f64)> = (0..=6).map(|i| { let t = i as f64 / 6.0; ((0.15 + 0.35 * (t * 1.4).sin()) * (1.0 - rf * 0.18), t * 0.5 * (1.0 - rf * 0.1)) }).collect();
        lathe_y(&pts, 10, rf * 0.5, &mut m);
    }
    smooth_normals(&mut m);
    m
}

/// A fruit: unit-diameter sphere shaped per species, blush as vertex colours.
fn fruit_geo(id: &str, shape: &str) -> Mesh {
    let blush: Option<V> = match id { "peach" => Some(v3(0.95, 0.32, 0.22)), "apricot" => Some(v3(1.0, 0.5, 0.3)), "apple" => Some(v3(0.75, 0.25, 0.2)), "pear" => Some(v3(1.0, 0.75, 0.5)), "plum" | "cherry" => Some(v3(1.0, 1.0, 1.0)), _ => None };
    let mut m = empty();
    let (ws, hs) = (20usize, 14usize);
    for iy in 0..=hs {
        let v = iy as f64 / hs as f64;
        for ix in 0..=ws {
            let u = ix as f64 / ws as f64;
            let (x, y, z) = (-0.5 * (u * PI * 2.0).cos() * (v * PI).sin(), 0.5 * (v * PI).cos(), 0.5 * (u * PI * 2.0).sin() * (v * PI).sin());
            let mut k = 1.0;
            if id == "peach" || id == "apricot" { let ang = z.atan2(x); k = 1.0 - 0.07 * (-ang * ang * 30.0).exp(); }
            if if !shape.is_empty() { shape == "pear" } else { id == "fig" || id == "pear" } { k *= 1.0 - 0.55 * (y + 0.1).max(0.0) / 0.6; }
            if shape == "nut" { k *= 1.0 + 0.12 * (z.atan2(x) * 9.0).sin() * ((y * 2.0).clamp(-1.0, 1.0).acos() * 7.0).sin(); }
            m.pos.extend([(x * k) as f32, y as f32, (z * k) as f32]);
            m.uv.extend([u as f32, 1.0 - v as f32]);
            m.sway.push(0.6);
            let t = blush.map_or(0.0, |_| ((x + 0.35 * y + 0.2) * 1.6).clamp(0.0, 1.0));
            let b = blush.unwrap_or(v3(1.0, 1.0, 1.0));
            m.col.extend([(1.0 + (b[0] - 1.0) * t) as f32, (1.0 + (b[1] - 1.0) * t) as f32, (1.0 + (b[2] - 1.0) * t) as f32]);
        }
    }
    for iy in 0..hs as u32 {
        for ix in 0..ws as u32 {
            let w = ws as u32 + 1;
            let (a, b, c, d) = (iy * w + ix + 1, iy * w + ix, (iy + 1) * w + ix, (iy + 1) * w + ix + 1);
            if iy != 0 { m.idx.extend([a, b, d]); }
            if iy != hs as u32 - 1 { m.idx.extend([b, c, d]); }
        }
    }
    smooth_normals(&mut m);
    m
}

fn fruit_shape(id: &str) -> &'static str {
    match id { "oak" | "beech" | "plane" | "chestnut" => "nut", "holmoak" | "corkoak" | "spruce" | "stonepine" | "olive" => "ovoid", "walnut" => "drupe", "myrtle" => "sphere", "fig" | "pear" => "pear", "peach" | "apricot" => "oblate", _ => "" }
}

type FruitRow = (&'static str, &'static str, f64, f64, f64, f64, f64, f64, bool, &'static str);
pub fn fruit_of(id: &str) -> Option<&'static FruitRow> { FRUIT_ROWS.iter().find(|r| r.0 == id) }

pub struct Stage { pub t: f64, pub ripe: bool, pub fall: f64 }
/// Growth stage of a fruit at fractional month mf.
pub fn fruit_stage(f: &FruitRow, mf: f64) -> Option<Stage> {
    let span = |a: f64, b: f64| ((b - a) % 12.0 + 12.0) % 12.0;
    let k = span(f.3, mf);
    let grow = { let g = span(f.3, f.4); if g == 0.0 { 12.0 } else { g } };
    let hold = span(f.4, f.5);
    if k <= grow { return Some(Stage { t: k / grow, ripe: false, fall: 0.0 }); }
    if k <= grow + hold { return Some(Stage { t: 1.0, ripe: true, fall: (k - grow) / hold.max(0.5) }); }
    if f.8 && k <= grow + hold + 1.0 { return Some(Stage { t: 1.0, ripe: true, fall: 1.0 }); }
    None
}

/// The leaf shader's seasonal uniforms.
#[derive(Clone)]
pub struct Look { pub leaf: f64, pub aut: f64, pub young: f64, pub g1: V, pub g2: V, pub a: [V; 4] }

fn hexv(h: &str) -> V {
    let n = u32::from_str_radix(h.trim_start_matches('#'), 16).unwrap_or(0x56703a);
    // Linear colours (sRGB hex converted to linear).
    let lin = |b: u32| { let c = b as f64 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } };
    v3(lin((n >> 16) & 255), lin((n >> 8) & 255), lin(n & 255))
}
fn to_hsl(c: V) -> V {
    let (mx, mn) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let l = (mn + mx) / 2.0;
    if mn == mx { return v3(0.0, 0.0, l); }
    let d = mx - mn;
    let s = if l <= 0.5 { d / (mx + mn) } else { d / (2.0 - mx - mn) };
    let h = if mx == c[0] { (c[1] - c[2]) / d + if c[1] < c[2] { 6.0 } else { 0.0 } } else if mx == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    v3(h / 6.0, s, l)
}
fn from_hsl(h: f64, s: f64, l: f64) -> V {
    let h = ((h % 1.0) + 1.0) % 1.0;
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    if s == 0.0 { return v3(l, l, l); }
    let p = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let q = 2.0 * l - p;
    let hue = |t: f64| { let t = if t < 0.0 { t + 1.0 } else if t > 1.0 { t - 1.0 } else { t };
        if t < 1.0 / 6.0 { q + (p - q) * 6.0 * t } else if t < 0.5 { p } else if t < 2.0 / 3.0 { q + (p - q) * 6.0 * (2.0 / 3.0 - t) } else { q } };
    v3(hue(h + 1.0 / 3.0), hue(h), hue(h - 1.0 / 3.0))
}
fn offset_hsl(c: V, dh: f64, ds: f64, dl: f64) -> V { let h = to_hsl(c); from_hsl(h[0] + dh, h[1] + ds, h[2] + dl) }
fn warm_clamp(c: V) -> V { let h = to_hsl(c); if h[0] > 0.17 && h[0] < 0.97 { from_hsl(if h[0] < 0.6 { 0.15 } else { 0.0 }, h[1], h[2]) } else { c } }

fn dry_look() -> Look { let (a, b) = (hexv("#6e5a38"), hexv("#8a7448")); Look { leaf: 1.0, aut: 0.0, young: 0.0, g1: a, g2: b, a: [a, b, [0.0; 3], [0.0; 3]] } }

/// applySeason: leaf and flower looks of species (or hedge type) `id` on the season state, and bloom.
pub fn apply_season(id: &str, sp: &Sp, ss: &crate::season::SeasonState) -> (Look, Look, bool) { apply_season_g(id, sp, ss, None) }

/// applySeason with a type's own greens `g` (addType's g1, g2 over its species').
pub fn apply_season_g(id: &str, sp: &Sp, ss: &crate::season::SeasonState, g: Option<(&str, &str)>) -> (Look, Look, bool) {
    let row = SEASON_ROWS.iter().find(|r| r.0 == id);
    let (g1, g2) = match g { Some((a, b)) => (hexv(a), hexv(b)), None => row.map_or(greens(id), |r| (hexv(r.1), hexv(r.2))) };
    let (a1, a2) = row.map_or((g1, g2), |r| (hexv(r.3), hexv(r.4)));
    let ever = row.is_some_and(|r| r.5);
    let lk = if ever {
        let dk = if ss.name == "winter" { 0.82 } else { 1.0 };
        Look { leaf: 1.0, aut: 0.0, young: 0.0, g1: mul(g1, dk), g2: mul(g2, dk), a: [g1, g2, g1, g2] }
    } else {
        let grass = sp.cat == "grass";
        let a = match AUTUMN_ROWS.iter().find(|r| r.0 == id) {
            Some(p) => p.1.map(hexv),
            None => [a1, a2, add(a1, mul(sub(hexv("#c8a040"), a1), 0.35)), a2],
        };
        Look { leaf: if grass { 1.0 } else { ss.leaf }, aut: if grass && ss.name == "winter" { 1.0 } else { ss.autumn }, young: if grass { 0.0 } else { ss.young }, g1, g2, a: a.map(warm_clamp) }
    };
    let (fl, m1, m2) = row.map_or(("", 0, 0), |r| (r.6, r.7, r.8));
    let bloom = !fl.is_empty() && m1 != 0 && if m1 <= m2 { ss.month >= m1 && ss.month <= m2 } else { ss.month >= m1 || ss.month <= m2 };
    let fc = if fl.is_empty() { v3(1.0, 1.0, 1.0) } else { hexv(fl) };
    let fk = Look { leaf: if bloom { 0.5 } else { 0.0 }, aut: 0.0, young: 0.0, g1: fc, g2: mul(fc, 0.85), a: [fc, fc, [0.0; 3], [0.0; 3]] };
    (lk, fk, bloom)
}

/// applyHedgeSeason: the hedge type's look (clipped beech and hornbeam keep brown leaves in winter).
pub fn hedge_look(id: &str, t: &HedgeType, ss: &crate::season::SeasonState) -> Look {
    let sp = Sp { id: "", cat: "hedge", habit: "hedge", h: t.h, r: t.w / 2.0, leaf: t.leaf, ls: 0.06, ls_def: 0.06, ls0: 0.3, fl: false, bark: "brown", fshape: "", fsize: 0.0 };
    let mut lk = apply_season(id, &sp, ss).0;
    let ever = SEASON_ROWS.iter().find(|r| r.0 == id).is_some_and(|r| r.5);
    if !ever && t.clipped && (t.look == "beech" || t.look == "hornbeam") { lk.leaf = lk.leaf.max(0.85); }
    lk
}

/// Season data: id, g1, g2, a1, a2, evergreen, flower colour ("" none), bloom m1, m2.
/// A species' seasonal row.
pub type SeasonRow = (&'static str, &'static str, &'static str, &'static str, &'static str, bool, &'static str, u8, u8);
pub const SEASON_ROWS: &[SeasonRow] = &[
    ("oak", "#56653a", "#6b7546", "#8f7a3e", "#6e5530", false, "", 0, 0),
    ("beech", "#56693a", "#6f7d44", "#9a6e36", "#7a5230", false, "", 0, 0),
    ("birch", "#64773e", "#7b8a4a", "#b39a48", "#9a8040", false, "", 0, 0),
    ("lime", "#5c6c3a", "#727f46", "#ad9a4a", "#93803e", false, "#ddd6a8", 6, 6),
    ("plane", "#5b6b3a", "#717d45", "#9c8446", "#7c6638", false, "", 0, 0),
    ("maple", "#576a38", "#6e7e44", "#b08a3e", "#93583a", false, "", 0, 0),
    ("redmaple", "#566838", "#6a7a42", "#a4553a", "#7e3e30", false, "", 0, 0),
    ("chestnut", "#516434", "#66763f", "#9a7a3e", "#765632", false, "#ece6da", 4, 5),
    ("ash", "#5c6e3c", "#738246", "#a59a50", "#8c8044", false, "", 0, 0),
    ("poplar", "#5b6e3b", "#728346", "#b3a048", "#998a3e", false, "", 0, 0),
    ("willow", "#6c7d44", "#839250", "#a89c4e", "#908444", false, "", 0, 0),
    ("cherry", "#566a3a", "#6a7c44", "#a2603c", "#80463a", false, "#ecc8d2", 3, 4),
    ("ginkgo", "#647a40", "#7a8c4a", "#c4a648", "#b09440", false, "", 0, 0),
    ("walnut", "#56683a", "#6c7c44", "#9c8e48", "#82743e", false, "", 0, 0),
    ("fig", "#566c38", "#6c8244", "#9c9048", "#82783e", false, "", 0, 0),
    ("hornbeam", "#56693a", "#6c7e44", "#a88c44", "#8c6c38", false, "", 0, 0),
    ("jacaranda", "#5f7440", "#74864a", "#5f7440", "#74864a", true, "#8c7cc8", 5, 6),
    ("orange", "#3c5530", "#4f6a38", "#3c5530", "#4f6a38", true, "#f4f0e0", 3, 4),
    ("mandarin", "#3c5530", "#4f6a38", "#3c5530", "#4f6a38", true, "#f4f0e0", 3, 4),
    ("apple", "#566c38", "#6a7e42", "#a8903e", "#8a6a34", false, "#f0d4dc", 4, 4),
    ("pear", "#4f6a36", "#64803e", "#b05a3a", "#8a4030", false, "#f2eee4", 3, 4),
    ("plum", "#4f6634", "#647a3e", "#a8603a", "#804a30", false, "#f4f0e8", 3, 4),
    ("apricot", "#566c38", "#6a7e42", "#c08a3a", "#a0602e", false, "#f2d8dc", 3, 3),
    ("peach", "#566c38", "#6a7e42", "#b89a40", "#9a7a36", false, "#e89ab4", 3, 4),
    ("persimmon", "#4f6834", "#647c3e", "#c0602a", "#a0402a", false, "#f0ecd0", 5, 5),
    ("pomegranate", "#4f6a34", "#62803e", "#c4a03e", "#a8862e", false, "#d8402e", 5, 6),
    ("olive", "#6c7360", "#8a8f7c", "#6c7360", "#8a8f7c", true, "#ece8cc", 5, 5),
    ("holmoak", "#3c4a30", "#4e5c3a", "#3c4a30", "#4e5c3a", true, "", 0, 0),
    ("corkoak", "#435232", "#56643c", "#435232", "#56643c", true, "", 0, 0),
    ("carob", "#3e4c30", "#505e3a", "#3e4c30", "#505e3a", true, "", 0, 0),
    ("lemon", "#465c32", "#5a703c", "#465c32", "#5a703c", true, "#f0ecdc", 3, 5),
    ("magnolia", "#38482e", "#4c5a38", "#38482e", "#4c5a38", true, "#eeeadc", 5, 7),
    ("arbutus", "#40522f", "#536438", "#40522f", "#536438", true, "#ece4d4", 10, 11),
    ("larch", "#6c8044", "#80904e", "#b8963e", "#a07e36", false, "", 0, 0),
    ("cypress", "#34422c", "#435136", "#34422c", "#435136", true, "", 0, 0),
    ("stonepine", "#40512f", "#526238", "#40512f", "#526238", true, "", 0, 0),
    ("cedar", "#56645a", "#687668", "#56645a", "#687668", true, "", 0, 0),
    ("spruce", "#30402c", "#3c4e34", "#30402c", "#3c4e34", true, "", 0, 0),
    ("fir", "#32442e", "#405436", "#32442e", "#405436", true, "", 0, 0),
    ("scotspine", "#465a36", "#566a3e", "#465a36", "#566a3e", true, "", 0, 0),
    ("yew", "#2e3c28", "#3a4a30", "#2e3c28", "#3a4a30", true, "", 0, 0),
    ("datepalm", "#66705a", "#7a8264", "#66705a", "#7a8264", true, "", 0, 0),
    ("canarypalm", "#556a3a", "#687c44", "#556a3a", "#687c44", true, "", 0, 0),
    ("washingtonia", "#5f6e40", "#72804a", "#5f6e40", "#72804a", true, "", 0, 0),
    ("chamaerops", "#56683e", "#687a4a", "#56683e", "#687a4a", true, "", 0, 0),
    ("coconut", "#62763e", "#768a48", "#62763e", "#768a48", true, "", 0, 0),
    ("banana", "#62803e", "#76944a", "#62803e", "#76944a", true, "", 0, 0),
    ("laurel", "#3c4c30", "#4e5e3a", "#3c4c30", "#4e5e3a", true, "", 0, 0),
    ("boxwood", "#38492c", "#485a34", "#38492c", "#485a34", true, "", 0, 0),
    ("oleander", "#435634", "#566a3e", "#435634", "#566a3e", true, "#d88ca4", 6, 9),
    ("photinia", "#40522f", "#8a4a38", "#40522f", "#8a4a38", true, "", 0, 0),
    ("pittosporum", "#465c32", "#58703c", "#465c32", "#58703c", true, "#ece6d0", 4, 5),
    ("hydrangea", "#566e3a", "#687f44", "#8c8c48", "#76703e", false, "#8ea0d0", 6, 8),
    ("rose", "#2f4428", "#3d5432", "#8c7a3e", "#70603a", false, "#b8404a", 5, 9),
    ("viburnum", "#43562f", "#566a3a", "#43562f", "#566a3a", true, "#ece8dc", 3, 4),
    ("myrtle", "#3a4b2e", "#4a5c36", "#3a4b2e", "#4a5c36", true, "#f2efe6", 6, 7),
    ("rosemary", "#525e4c", "#646e5c", "#525e4c", "#646e5c", true, "#8c9cd0", 3, 4),
    ("laurelhedge", "#34452c", "#445634", "#34452c", "#445634", true, "", 0, 0),
    ("privet", "#3e5030", "#4e6038", "#3e5030", "#4e6038", true, "#ece8dc", 6, 6),
    ("boxhedge", "#38492c", "#485a34", "#38492c", "#485a34", true, "", 0, 0),
    ("ivy", "#33422a", "#425232", "#33422a", "#425232", true, "", 0, 0),
    ("wisteria", "#5e7440", "#72864a", "#a0944a", "#88803e", false, "#b0a0d8", 4, 5),
    ("bougainvillea", "#465c32", "#58703c", "#465c32", "#58703c", true, "#b8407e", 5, 10),
    ("jasmine", "#34452c", "#445634", "#34452c", "#445634", true, "#f2eee4", 5, 6),
    ("vcreeper", "#566c38", "#6a7e42", "#9e4a36", "#7c3a30", false, "", 0, 0),
    ("miscanthus", "#6a7a46", "#7e8a52", "#ab9a70", "#94845e", false, "#dcd0b4", 8, 11),
    ("pennisetum", "#64763e", "#788848", "#ab9a70", "#94845e", false, "#d4c6b2", 7, 10),
    ("stipa", "#929a72", "#aaac88", "#929a72", "#aaac88", true, "#e4dcc0", 5, 7),
    ("festuca", "#7a8e94", "#90a2a6", "#7a8e94", "#90a2a6", true, "#c4bca0", 6, 7),
    ("pampas", "#64743e", "#768448", "#64743e", "#768448", true, "#ece4d2", 8, 11),
    ("agave", "#71878a", "#869a9a", "#71878a", "#869a9a", true, "", 0, 0),
    ("aloe", "#62774e", "#748a5c", "#62774e", "#748a5c", true, "#d4743e", 1, 3),
    ("yucca", "#54684a", "#667c56", "#54684a", "#667c56", true, "#eeeadc", 7, 8),
    ("echeveria", "#8aa49c", "#9eb4ac", "#8aa49c", "#9eb4ac", true, "", 0, 0),
    ("cordyline", "#4f6440", "#62764c", "#4f6440", "#62764c", true, "", 0, 0),
    ("lavender", "#7c8872", "#929c88", "#7c8872", "#929c88", true, "#8474b8", 6, 8),
    ("salvia", "#526a3e", "#647c4a", "#7a7444", "#686038", false, "#5c48a0", 5, 9),
    ("agapanthus", "#536c38", "#668044", "#536c38", "#668044", true, "#5c78c8", 6, 8),
    ("iris", "#62774e", "#748a5c", "#8a8458", "#76704c", false, "#6656a8", 4, 5),
    ("daylily", "#5c7438", "#708844", "#8e8450", "#7a7044", false, "#d48a3a", 6, 8),
    ("h_laurel", "#34452c", "#445634", "#34452c", "#445634", true, "#efeadc", 4, 5),
    ("h_privet", "#3e5030", "#4e6038", "#3e5030", "#4e6038", true, "#ece8dc", 6, 7),
    ("h_box", "#38492c", "#485a34", "#38492c", "#485a34", true, "", 0, 0),
    ("h_yew", "#2e3c28", "#3a4a30", "#2e3c28", "#3a4a30", true, "", 0, 0),
    ("h_beech", "#56683a", "#6a7c44", "#a0602e", "#8a5a2a", false, "", 0, 0),
    ("h_hornbeam", "#56693a", "#6a7d44", "#c8a040", "#b08a3a", false, "", 0, 0),
    ("h_photinia", "#3e5232", "#a8382c", "#3e5232", "#a8382c", true, "#eeeadc", 4, 5),
    ("h_pittosporum", "#4a6638", "#5c7a44", "#4a6638", "#5c7a44", true, "#f0ecd8", 4, 5),
    ("h_holly", "#2c3e28", "#3a5032", "#2c3e28", "#3a5032", true, "", 0, 0),
    ("h_leylandii", "#3a4e30", "#4a5e38", "#3a4e30", "#4a5e38", true, "", 0, 0),
    ("h_thuja", "#45603a", "#557044", "#45603a", "#557044", true, "", 0, 0),
    ("h_lavender", "#7c8c74", "#8c9c84", "#7c8c74", "#8c9c84", true, "#8a72c8", 6, 7),
    ("h_rosemary", "#4c5e48", "#5c6e58", "#4c5e48", "#5c6e58", true, "#a8b8e8", 3, 5),
    ("h_myrtle", "#3a4e2e", "#4a5e38", "#3a4e2e", "#4a5e38", true, "#f4f0e4", 6, 7),
    ("h_oleander", "#4a5e3c", "#5a6e48", "#4a5e3c", "#5a6e48", true, "#e88aa8", 6, 9),
    ("h_pyracantha", "#3a4e2c", "#4a5e36", "#3a4e2c", "#4a5e36", true, "#f0ecdc", 5, 5),
    ("h_hawthorn", "#56683a", "#667a44", "#b8742e", "#8a4a2a", false, "#f2eee4", 5, 5),
    ("h_bamboo", "#5c7a3a", "#6e8c46", "#5c7a3a", "#6e8c46", true, "", 0, 0),
    ("h_escallonia", "#3a5230", "#4a6238", "#3a5230", "#4a6238", true, "#d86a8a", 6, 8),
    ("h_wild", "#56683a", "#6a7a42", "#b8742e", "#9a5a2a", false, "#f0ecdc", 4, 5),
];
/// Fruit: id, ripe colour, diameter m, set, ripe, drop month, count, elongation, kept in winter, unripe colour ("" default).
pub const FRUIT_ROWS: &[FruitRow] = &[
    ("oak", "#7a6a3a", 0.025, 5.0, 9.0, 10.0, 200.0, 1.4, false, ""),
    ("beech", "#7a5a3a", 0.015, 5.0, 9.0, 10.0, 150.0, 1.0, false, ""),
    ("plane", "#6a5a3a", 0.03, 5.0, 10.0, 3.0, 80.0, 1.0, false, ""),
    ("holmoak", "#5a4a2a", 0.02, 5.0, 10.0, 11.0, 150.0, 1.4, false, ""),
    ("corkoak", "#5a4a2a", 0.025, 5.0, 10.0, 11.0, 120.0, 1.4, false, ""),
    ("stonepine", "#7a5a32", 0.1, 4.0, 10.0, 1.0, 30.0, 1.2, true, ""),
    ("spruce", "#6a4a2a", 0.04, 5.0, 9.0, 12.0, 60.0, 3.0, true, ""),
    ("cypress", "#6a6a50", 0.03, 4.0, 9.0, 12.0, 80.0, 1.0, true, ""),
    ("yew", "#c03028", 0.01, 8.0, 9.0, 10.0, 150.0, 1.0, false, ""),
    ("coconut", "#6a5a2a", 0.25, 1.0, 12.0, 12.0, 12.0, 1.1, true, ""),
    ("vcreeper", "#202040", 0.008, 8.0, 10.0, 11.0, 100.0, 1.0, false, ""),
    ("myrtle", "#23233a", 0.01, 7.0, 10.0, 1.0, 260.0, 1.15, false, ""),
    ("arbutus", "#c8321e", 0.02, 9.0, 11.0, 12.0, 200.0, 1.0, false, ""),
    ("laurel", "#1e1e24", 0.012, 5.0, 10.0, 11.0, 160.0, 1.2, false, ""),
    ("datepalm", "#c8782a", 0.03, 4.0, 9.0, 11.0, 400.0, 1.6, false, ""),
    ("canarypalm", "#d8902a", 0.02, 5.0, 10.0, 12.0, 400.0, 1.3, false, ""),
    ("viburnum", "#34345e", 0.008, 5.0, 9.0, 11.0, 220.0, 1.0, false, ""),
    ("photinia", "#a8282a", 0.008, 6.0, 10.0, 12.0, 220.0, 1.0, false, ""),
    ("carob", "#4a2e1e", 0.025, 5.0, 9.0, 10.0, 90.0, 6.0, false, ""),
    ("ivy", "#1e1e28", 0.008, 10.0, 2.0, 4.0, 160.0, 1.0, false, ""),
    ("rose", "#b8321e", 0.018, 7.0, 9.0, 12.0, 70.0, 1.35, false, ""),
    ("orange", "#e8822a", 0.08, 6.0, 12.0, 4.0, 140.0, 1.0, true, ""),
    ("mandarin", "#ec8a26", 0.06, 6.0, 11.0, 2.0, 160.0, 0.85, true, ""),
    ("lemon", "#e8d23a", 0.08, 5.0, 11.0, 4.0, 110.0, 1.3, true, ""),
    ("apple", "#b8382e", 0.075, 5.0, 9.0, 10.0, 120.0, 0.95, false, ""),
    ("pear", "#c8b24a", 0.07, 5.0, 9.0, 10.0, 90.0, 1.4, false, ""),
    ("plum", "#46285e", 0.042, 4.0, 7.0, 8.0, 200.0, 1.18, false, ""),
    ("apricot", "#eea23a", 0.045, 4.0, 6.0, 7.0, 180.0, 0.95, false, ""),
    ("peach", "#e8a440", 0.07, 4.0, 7.0, 8.0, 110.0, 0.93, false, ""),
    ("persimmon", "#e8701e", 0.07, 6.0, 10.0, 12.0, 80.0, 0.85, false, ""),
    ("pomegranate", "#a8282a", 0.09, 6.0, 9.0, 11.0, 40.0, 1.0, false, ""),
    ("cherry", "#8a1a20", 0.02, 4.0, 6.0, 6.0, 300.0, 1.0, false, ""),
    ("chestnut", "#7a6a2a", 0.06, 5.0, 9.0, 10.0, 60.0, 1.0, false, ""),
    ("fig", "#5e3a48", 0.06, 5.0, 8.0, 9.0, 70.0, 1.2, false, ""),
    ("olive", "#2e2a2a", 0.018, 6.0, 11.0, 12.0, 500.0, 1.35, true, ""),
    ("walnut", "#6a7a3a", 0.045, 5.0, 9.0, 10.0, 80.0, 1.0, false, ""),
];
/// Autumn palettes.
pub const AUTUMN_ROWS: &[(&str, [&str; 4])] = &[
    ("cherry", ["#d0702a", "#b0362a", "#8a5a2e", "#d8b040"]),
    ("redmaple", ["#c0302a", "#d85a26", "#e08a2a", "#9a2a22"]),
    ("maple", ["#d8b040", "#c89a30", "#b07a2a", "#e0c050"]),
    ("oak", ["#8a6a30", "#7a5428", "#a07a38", "#6e5a2c"]),
    ("beech", ["#b8743a", "#a0602e", "#c88a40", "#8a5a2a"]),
    ("birch", ["#d8c040", "#c8b030", "#e0d050", "#b8a03a"]),
    ("ginkgo", ["#e8c838", "#d8b830", "#f0d848", "#c8a82c"]),
    ("lime", ["#c8a840", "#b89838", "#d8b848", "#a8883a"]),
    ("plane", ["#a08040", "#8a6a34", "#b8904a", "#7a5a2e"]),
];

/// Per-species metrics in reference coordinates (Y up), for the comparison log.
pub fn metrics(name: &str, seed: u32) -> String {
    let sp = crate::season::species().into_iter().find(|s| s.name == name).map(|s| preset(&s)).filter(|s| !s.id.is_empty()).expect(name);
    let g = generate_plant(&sp, &Plant { height: sp.h, radius: sp.r, variation: 0.25, seed });
    let segs = g.idx.len() / 6;
    let mut blen = 0.0;
    let sizes: Vec<f64> = g.leaves.iter().map(|l| match *l { Leaf::Pt { s, .. } => s, Leaf::Card { len, .. } => len }).collect();
    let (mn, mx) = sizes.iter().fold((f64::MAX, 0f64), |a, &v| (a.0.min(v), a.1.max(v)));
    let mean = sizes.iter().sum::<f64>() / sizes.len().max(1) as f64;
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for l in &g.leaves { let p = l.p(); for k in 0..3 { lo[k] = lo[k].min(p[k]); hi[k] = hi[k].max(p[k]); } }
    let vol = (hi[0] - lo[0]) * (hi[1] - lo[1]) * (hi[2] - lo[2]);
    for t in g.idx.chunks(6) { let (a, b) = (t[0] as usize, t[1] as usize); blen += d2([g.pos[a * 3], g.pos[a * 3 + 1], g.pos[a * 3 + 2]], [g.pos[b * 3], g.pos[b * 3 + 1], g.pos[b * 3 + 2]]).sqrt(); }
    format!("{name}|{segs}|{blen:.2}|{}|{mean:.4}|{mn:.4}|{mx:.4}|{:.2}x{:.2}x{:.2}|{:.2}|{:.4}", g.leaves.len(), hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2], g.leaves.len() as f64 / vol.max(1e-6), g.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::season::species;

    fn sp(name: &str) -> Species { species().into_iter().find(|s| s.name == name).expect(name) }
    fn ok(m: &Mesh) {
        let n = m.sway.len();
        assert_eq!(m.pos.len(), 3 * n); assert_eq!(m.nrm.len(), 3 * n); assert_eq!(m.uv.len(), 2 * n);
        assert_eq!(m.idx.len() % 3, 0);
        assert!(m.idx.iter().all(|&i| (i as usize) < n));
        assert!(m.pos.iter().all(|x| x.is_finite()) && m.sway.iter().all(|w| (0.0..=1.0).contains(w)));
    }

    #[test]
    fn buffers_extents() {
        for name in ["English oak", "European beech", "Lombardy poplar", "Norway spruce", "Weeping willow", "Stone pine", "Date palm", "Italian cypress"] {
            let s = sp(name);
            for lod in 0..3u8 {
                let (b, l) = tree_meshes(&s, lod, 7);
                let l = baked(&l);
                ok(&b); ok(&l);
                assert!(!l.idx.is_empty(), "{name} leaves lod {lod}");
                let mz = b.pos.chunks(3).chain(l.pos.chunks(3)).fold(0f64, |a, v| a.max(v[2] as f64));
                let h = s.height.unwrap();
                assert!((mz / h - 1.0).abs() < 0.3, "{name} lod {lod} height {mz} vs {h}");
                assert!(b.sway.iter().cloned().fold(1.0f32, f32::min) < 0.2, "{name} base sway");
            }
        }
    }

    #[test]
    fn deterministic() {
        let s = sp("English oak");
        assert_eq!(tree_meshes(&s, 1, 3).0.pos, tree_meshes(&s, 1, 3).0.pos);
    }

    #[test]
    fn hedge_leaves() {
        let t = hedge_type("h_privet").unwrap();
        assert!(build_hedge(&[([0.0, 0.0], [6.0, 0.0])], &t, 11, 0, 0.0, 0.0).len() > 1000);
    }

    #[test]
    fn a_raised_hedge_keeps_its_height() {
        let t = hedge_type("h_privet").unwrap();
        let top = |base: f64| build_hedge(&[([0.0, 0.0], [6.0, 0.0])], &t, 11, 0, base, 0.0).iter().map(|i| i.o[1]).fold(f64::MIN, f64::max);
        assert!((top(1.2) - top(0.0) - 1.2).abs() < 0.05, "{} {}", top(1.2), top(0.0));
    }

    #[test]
    fn seasons() {
        use crate::season::{day_of_year, season_state};
        let at = |name: &str, m: u8| { let s = sp(name); plant_parts(&s, 0, 1, &season_state(45.0, day_of_year(2026, m, 15))) };
        let cards = |p: &Parts| p.leaves.iter().map(|m| m.inst.len() / 15).sum::<usize>();
        let flw = |p: &Parts| p.flowers.iter().map(|m| m.inst.len() / 15).sum::<usize>();
        let (apr, jul, oct, jan) = (at("English oak", 4), at("English oak", 7), at("English oak", 10), at("English oak", 1));
        println!("oak cards apr {} jul {} oct {} jan {}", cards(&apr), cards(&jul), cards(&oct), cards(&jan));
        assert_eq!(cards(&jan), 0);
        assert!(cards(&jul) > cards(&apr) && cards(&oct) > 0 && cards(&at("English oak", 11)) < cards(&oct));
        // autumn cards are warmer (more red than green relative to July)
        let red = |p: &Parts| { let v: Vec<f32> = p.leaves.iter().flat_map(|m| m.inst.chunks(15).map(|r| r[12] / (r[13] + 1e-4))).collect(); v.iter().sum::<f32>() / v.len().max(1) as f32 };
        assert!(red(&oct) > red(&jul) * 1.1, "oct {} jul {}", red(&oct), red(&jul));
        // evergreen keeps its cards in winter
        assert!(cards(&at("Olive", 1)) > 0);
        // blossom and fruit
        let ch = |m| at("Ornamental cherry", m);
        println!("cherry flowers apr {} jul {}", flw(&ch(4)), flw(&ch(7)));
        let ap = |m| at("Apple tree", m).fruits.inst.len() / 15;
        println!("apple fruits apr {} jul {} oct {} jan {}", ap(4), ap(7), ap(10), ap(1));
        assert!(ap(7) > 0 && ap(1) == 0);
    }

    /// Every species, seeds 1 and 2: branch segments, branch length, cards, card sizes,
    /// crown extents and height equal the JavaScript generator's own values (species_metrics.txt).
    #[test]
    fn species_metrics() {
        let mut n = 0;
        for l in include_str!("species_metrics.txt").lines() {
            let f: Vec<&str> = l.split('|').collect();
            let m: Vec<String> = metrics(f[2], f[1].parse().unwrap()).split('|').map(String::from).collect();
            let ours: Vec<&str> = m.iter().map(|s| s.as_str()).collect();
            let ours = [&ours[..8], &ours[9..]].concat();
            assert_eq!(&f[2..], &ours[..], "seed {}", f[1]);
            n += 1;
        }
        assert_eq!(n, 166);
    }

    #[test]
    fn print_metrics() {
        for r in SP_ROWS { for seed in [1, 2] { println!("M|{seed}|{}", metrics(r.1, seed)); } }
        for r in SP_ROWS {
            let Some(s) = species().into_iter().find(|s| s.name == r.1) else { continue };
            let c: Vec<String> = (0..3).map(|l| { let (b, f) = tree_meshes(&s, l, 1); let f = baked(&f); format!("{}/{}", b.idx.len() / 3, f.idx.len() / 6) }).collect();
            println!("L|{}|{}", r.1, c.join("|"));
        }
    }
}
/// Leaf greens g1, g2 (the species and hedge rows).
pub const GREENS: &[(&str, &str, &str)] = &[
    ("oak", "#56653a", "#6b7546"),
    ("beech", "#56693a", "#6f7d44"),
    ("birch", "#64773e", "#7b8a4a"),
    ("lime", "#5c6c3a", "#727f46"),
    ("plane", "#5b6b3a", "#717d45"),
    ("maple", "#576a38", "#6e7e44"),
    ("redmaple", "#566838", "#6a7a42"),
    ("chestnut", "#516434", "#66763f"),
    ("ash", "#5c6e3c", "#738246"),
    ("poplar", "#5b6e3b", "#728346"),
    ("willow", "#6c7d44", "#839250"),
    ("cherry", "#566a3a", "#6a7c44"),
    ("ginkgo", "#647a40", "#7a8c4a"),
    ("walnut", "#56683a", "#6c7c44"),
    ("fig", "#566c38", "#6c8244"),
    ("hornbeam", "#56693a", "#6c7e44"),
    ("jacaranda", "#5f7440", "#74864a"),
    ("orange", "#3c5530", "#4f6a38"),
    ("mandarin", "#3c5530", "#4f6a38"),
    ("apple", "#566c38", "#6a7e42"),
    ("pear", "#4f6a36", "#64803e"),
    ("plum", "#4f6634", "#647a3e"),
    ("apricot", "#566c38", "#6a7e42"),
    ("peach", "#566c38", "#6a7e42"),
    ("persimmon", "#4f6834", "#647c3e"),
    ("pomegranate", "#4f6a34", "#62803e"),
    ("olive", "#6c7360", "#8a8f7c"),
    ("holmoak", "#3c4a30", "#4e5c3a"),
    ("corkoak", "#435232", "#56643c"),
    ("carob", "#3e4c30", "#505e3a"),
    ("lemon", "#465c32", "#5a703c"),
    ("magnolia", "#38482e", "#4c5a38"),
    ("arbutus", "#40522f", "#536438"),
    ("larch", "#6c8044", "#80904e"),
    ("cypress", "#34422c", "#435136"),
    ("stonepine", "#40512f", "#526238"),
    ("cedar", "#56645a", "#687668"),
    ("spruce", "#30402c", "#3c4e34"),
    ("fir", "#32442e", "#405436"),
    ("scotspine", "#465a36", "#566a3e"),
    ("yew", "#2e3c28", "#3a4a30"),
    ("datepalm", "#66705a", "#7a8264"),
    ("canarypalm", "#556a3a", "#687c44"),
    ("washingtonia", "#5f6e40", "#72804a"),
    ("chamaerops", "#56683e", "#687a4a"),
    ("coconut", "#62763e", "#768a48"),
    ("banana", "#62803e", "#76944a"),
    ("laurel", "#3c4c30", "#4e5e3a"),
    ("boxwood", "#38492c", "#485a34"),
    ("oleander", "#435634", "#566a3e"),
    ("photinia", "#40522f", "#8a4a38"),
    ("pittosporum", "#465c32", "#58703c"),
    ("hydrangea", "#566e3a", "#687f44"),
    ("rose", "#2f4428", "#3d5432"),
    ("viburnum", "#43562f", "#566a3a"),
    ("myrtle", "#3a4b2e", "#4a5c36"),
    ("rosemary", "#525e4c", "#646e5c"),
    ("laurelhedge", "#34452c", "#445634"),
    ("privet", "#3e5030", "#4e6038"),
    ("boxhedge", "#38492c", "#485a34"),
    ("ivy", "#33422a", "#425232"),
    ("wisteria", "#5e7440", "#72864a"),
    ("bougainvillea", "#465c32", "#58703c"),
    ("jasmine", "#34452c", "#445634"),
    ("vcreeper", "#566c38", "#6a7e42"),
    ("miscanthus", "#6a7a46", "#7e8a52"),
    ("pennisetum", "#64763e", "#788848"),
    ("stipa", "#929a72", "#aaac88"),
    ("festuca", "#7a8e94", "#90a2a6"),
    ("pampas", "#64743e", "#768448"),
    ("agave", "#71878a", "#869a9a"),
    ("aloe", "#62774e", "#748a5c"),
    ("yucca", "#54684a", "#667c56"),
    ("echeveria", "#8aa49c", "#9eb4ac"),
    ("cordyline", "#4f6440", "#62764c"),
    ("lavender", "#7c8872", "#929c88"),
    ("salvia", "#526a3e", "#647c4a"),
    ("agapanthus", "#536c38", "#668044"),
    ("iris", "#62774e", "#748a5c"),
    ("daylily", "#5c7438", "#708844"),
    ("h_laurel", "#34452c", "#445634"),
    ("h_privet", "#3e5030", "#4e6038"),
    ("h_box", "#38492c", "#485a34"),
    ("h_yew", "#2e3c28", "#3a4a30"),
    ("h_beech", "#56683a", "#6a7c44"),
    ("h_hornbeam", "#56693a", "#6a7d44"),
    ("h_photinia", "#3e5232", "#a8382c"),
    ("h_pittosporum", "#4a6638", "#5c7a44"),
    ("h_holly", "#2c3e28", "#3a5032"),
    ("h_leylandii", "#3a4e30", "#4a5e38"),
    ("h_thuja", "#45603a", "#557044"),
    ("h_lavender", "#7c8c74", "#8c9c84"),
    ("h_rosemary", "#4c5e48", "#5c6e58"),
    ("h_myrtle", "#3a4e2e", "#4a5e38"),
    ("h_oleander", "#4a5e3c", "#5a6e48"),
    ("h_pyracantha", "#3a4e2c", "#4a5e36"),
    ("h_hawthorn", "#56683a", "#667a44"),
    ("h_bamboo", "#5c7a3a", "#6e8c46"),
    ("h_escallonia", "#3a5230", "#4a6238"),
    ("h_wild", "#56683a", "#6a7a42"),
];
#[cfg(test)]
mod probe {
    #[test]
    fn leaves_every_lod() {
        let ss = crate::season::season_state(45.0, 196.0);
        for s in crate::season::species() {
            for lod in 0..3u8 {
                let p = super::plant_parts(&s, lod, 7, &ss);
                let n: usize = p.leaves.iter().map(|m| m.inst.len() / 15).sum();
                if n == 0 { println!("ZERO {} lod {lod}", s.name); }
            }
        }
    }
}

#[cfg(test)]
mod port_metrics {
    use super::*;
    /// (leaf-on cards, cards drawn at the reference shot's eye, trunk base radius) of a species
    /// standing at the origin: the plugin's cards, then the realistic view's thinning by distance
    /// (its card rank and bands, realistic/mod.rs and realistic.wgsl).
    fn shot_metrics(name: &str, h: f64, crown: f64) -> (usize, usize, f64) {
        let s = crate::season::species().into_iter().find(|s| s.name == name).unwrap();
        // 25 October, latitude 41.9 (the reference shots)
        let p = plant_parts(&s, 0, 1, &crate::season::season_state(41.9, 298.0));
        let d = (1.6 * h).max(1.4 * crown / 2.0) + 2.0;
        let eye = [0.0, -d, h * 0.5];
        let (mut on, mut drawn) = (0, 0);
        for m in &p.leaves {
            for r in m.inst.as_chunks::<15>().0 {
                on += 1;
                let (x, y, z) = (r[3] as f64, r[11] as f64, -(r[7] as f64));
                let dd = ((x - eye[0]).powi(2) + (r[7] as f64 - eye[1]).powi(2) + (y - eye[2]).powi(2)).sqrt();
                let (k1, k2, k3) = (sstep(12.5, 17.5, dd), sstep(32.5, 37.5, dd), sstep(65.0, 75.0, dd));
                let keep = (1.0 - 0.55 * k1 - 0.25 * k2) * (1.0 - k3) + 0.25 * k3;
                let rank = ((h21(x * 7.9 + y * 1.3, z * 7.9 + y * 1.3) * 1024.0) as u32).min(1023);
                if (rank as f64 + 0.5) / 1024.0 <= keep { drawn += 1; }
            }
        }
        let z0 = p.bark.pos.as_chunks::<3>().0.iter().map(|v| v[2]).fold(f32::MAX, f32::min);
        let ring: Vec<&[f32; 3]> = p.bark.pos.as_chunks::<3>().0.iter().filter(|v| v[2] < z0 + 0.02).collect();
        let n = ring.len() as f64;
        let (cx, cy) = (ring.iter().map(|v| v[0] as f64).sum::<f64>() / n, ring.iter().map(|v| v[1] as f64).sum::<f64>() / n);
        (on, drawn, ring.iter().map(|v| (v[0] as f64 - cx).hypot(v[1] as f64 - cy)).sum::<f64>() / n)
    }
    /// Every type's numbers at the reference shot (`cargo test dump_every_type -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn dump_every_type() {
        for s in crate::season::species() {
            let (h, c) = (s.height.unwrap_or(1.0), s.crown.unwrap_or(1.0));
            let (o, d, r) = shot_metrics(&s.name, h, c);
            println!("METRIC\t{}\t{o}\t{d}\t{r:.5}", s.name);
        }
    }
    /// Every type's mean leaf colour (LEAF_BEGIN's vLC) at the reference date (`cargo test dump_leaf_colours -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn dump_leaf_colours() {
        for s in crate::season::species() {
            let doy = std::env::var("DOY").ok().and_then(|d| d.parse().ok()).unwrap_or(298.0);
            let p = plant_parts(&s, 0, 1, &crate::season::season_state(41.9, doy));
            let (mut c, mut n) = ([0.0f64; 3], 0usize);
            for m in &p.leaves { for r in m.inst.as_chunks::<15>().0 { for k in 0..3 { c[k] += r[12 + k] as f64; } n += 1; } }
            let n1 = n.max(1) as f64;
            println!("C|{}|{n}|{:.5}|{:.5}|{:.5}", s.name, c[0] / n1, c[1] / n1, c[2] / n1);
        }
    }
    /// Every type's mean leaf colour (vLC) on 25 October at latitude 41.9 equals the JavaScript
    /// generator's (species_colours.txt: id|name|cards|r|g|b).
    #[test]
    fn species_colours() {
        let all = crate::season::species();
        let mut n = 0;
        for l in include_str!("species_colours.txt").lines() {
            let f: Vec<&str> = l.split('|').collect();
            let s = all.iter().find(|s| s.name == f[2]).expect(f[2]);
            let p = plant_parts(s, 0, 1, &crate::season::season_state(41.9, 298.0));
            let (mut c, mut k) = ([0.0f64; 3], 0usize);
            for m in &p.leaves { for r in m.inst.as_chunks::<15>().0 { for j in 0..3 { c[j] += r[12 + j] as f64; } k += 1; } }
            assert_eq!(k.to_string(), f[3], "{} cards", f[2]);
            for j in 0..3 { assert!((c[j] / k.max(1) as f64 - f[4 + j].parse::<f64>().unwrap()).abs() < 2e-4, "{} channel {j}", f[2]); }
            n += 1;
        }
        assert_eq!(n, 83);
    }
    /// The reference's numbers for the same shot (plant at the origin, its cards ranked alike).
    #[test]
    fn cards_and_trunk_as_the_reference() {
        for (n, h, c, on, drawn, r) in [("Italian cypress", 18.0, 2.6, 900, 393, 0.6245161274520797), ("Red maple", 14.0, 10.0, 6421, 2879, 0.20093585632585473)] {
            let (o, d, rr) = shot_metrics(n, h, c);
            assert!((o as f64 / on as f64 - 1.0).abs() < 0.01, "{n} leaf-on cards {o} vs {on}");
            assert!((d as f64 / drawn as f64 - 1.0).abs() < 0.01, "{n} drawn cards {d} vs {drawn}");
            assert!((rr / r - 1.0).abs() < 0.01, "{n} trunk base radius {rr} vs {r}");
        }
    }
}
