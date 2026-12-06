// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! IFC geometry as triangle meshes: the representation items an IFC body is made of, in metres,
//! in the coordinates of the object they belong to.
//!
//! Read exactly: extruded and revolved area solids (every common profile), faceted breps and
//! surface models, polygonal and triangulated face sets, mapped items (type geometry placed by
//! a transformation), CSG primitives and swept disks. Approximated, and counted: boolean
//! differences by a half space clip the first operand (the cut is left open), differences by a
//! solid keep the first operand whole; the B-spline faces of an advanced brep are tessellated
//! over their whole parameter range (trimming ignored), its other curved faces are triangulated
//! from their boundary.

use crate::ifc_step::{Arg, Step};
use bimopen_geom::{Mesh, V2, V3, bridge_holes, point_in_polygon, polygon_area, triangulate};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// Segments of a full circle.
const CIRCLE: usize = 24;

/// An affine map: the images of the three axes and of the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M4 {
    /// The image of the x axis.
    pub x: V3,
    /// The image of the y axis.
    pub y: V3,
    /// The image of the z axis.
    pub z: V3,
    /// The image of the origin.
    pub t: V3,
}

impl M4 {
    /// The identity.
    pub const ID: M4 = M4 { x: V3::new(1.0, 0.0, 0.0), y: V3::new(0.0, 1.0, 0.0), z: V3::new(0.0, 0.0, 1.0), t: V3::ZERO };
    /// A point mapped.
    pub fn apply(&self, p: V3) -> V3 {
        self.t + self.x * p.x + self.y * p.y + self.z * p.z
    }
    /// A direction mapped (without the translation).
    pub fn dir(&self, v: V3) -> V3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
    /// `self` after `local`: a point of `local`'s frame into `self`'s parent.
    pub fn then(&self, local: &M4) -> M4 {
        M4 { x: self.dir(local.x), y: self.dir(local.y), z: self.dir(local.z), t: self.apply(local.t) }
    }
    fn det(&self) -> f64 {
        self.x.dot(self.y.cross(self.z))
    }
    /// A point in this frame's coordinates (for frames with square axes).
    fn local(&self, p: V3) -> V3 {
        let v = p - self.t;
        let c = |a: V3| if a.dot(a) > 1e-18 { v.dot(a) / a.dot(a) } else { 0.0 };
        V3::new(c(self.x), c(self.y), c(self.z))
    }
}

/// Maps a mesh, keeping its faces outward when the map mirrors.
pub fn transform(m: &mut Mesh, t: &M4) {
    let flip = t.det() < 0.0;
    for tri in &mut m.tris {
        for p in &mut tri.p {
            *p = t.apply(*p);
        }
        if flip {
            tri.p.swap(1, 2);
        }
    }
}

/// A part of a body with the colour its style gives (sRGB, alpha).
#[derive(Clone, Debug, Default)]
pub struct Part {
    /// Its colour, if its style gives one.
    pub color: Option<[u8; 4]>,
    /// Its triangles.
    pub mesh: Mesh,
}

/// What was approximated or could not be read, by kind.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// What was approximated, by kind.
    pub approximated: BTreeMap<String, usize>,
    /// What could not be read, by kind.
    pub unsupported: BTreeMap<String, usize>,
}

fn rodrigues(v: V3, axis: V3, a: f64) -> V3 {
    let (s, c) = a.sin_cos();
    v * c + axis.cross(v) * s + axis * (axis.dot(v) * (1.0 - c))
}

/// Builds meshes from the representation items of a file.
pub struct Geo<'s, 'a> {
    /// The file.
    pub s: &'s Step<'a>,
    /// Metres per length unit of the file.
    pub unit: f64,
    /// Radians per plane angle unit of the file.
    pub angle: f64,
    styles: HashMap<u64, [u8; 4]>,
    maps: RefCell<HashMap<u64, Rc<Vec<Part>>>>,
    /// What was approximated or not read.
    pub stats: RefCell<Stats>,
}

impl<'s, 'a> Geo<'s, 'a> {
    /// A reader of `s`, with its length and angle units.
    pub fn new(s: &'s Step<'a>, unit: f64, angle: f64) -> Self {
        let mut g = Geo { s, unit, angle, styles: HashMap::new(), maps: RefCell::default(), stats: RefCell::default() };
        g.styles = g.read_styles();
        g
    }

    fn approx(&self, what: &str) {
        *self.stats.borrow_mut().approximated.entry(what.to_string()).or_default() += 1;
    }
    fn unsupported(&self, class: &str) {
        *self.stats.borrow_mut().unsupported.entry(class.to_string()).or_default() += 1;
    }

    // ---- styles -----------------------------------------------------------------------------

    /// The colour of each styled item: its surface style's colour and transparency.
    fn read_styles(&self) -> HashMap<u64, [u8; 4]> {
        let mut out = HashMap::new();
        let mut cache: HashMap<u64, Option<[u8; 4]>> = HashMap::new();
        for id in self.s.of_class("IFCSTYLEDITEM").collect::<Vec<_>>() {
            let Some((_, a)) = self.s.get(id) else { continue };
            let Some(item) = a.first().and_then(Arg::as_ref) else { continue };
            let styles = a.get(1).map(Arg::refs).unwrap_or_default();
            if let Some(c) = styles.into_iter().find_map(|st| *cache.entry(st).or_insert_with(|| self.style_color(st, 0))) {
                out.insert(item, c);
            }
        }
        out
    }

    /// The colour of a presentation style (or of what it holds).
    pub fn style_color(&self, id: u64, depth: usize) -> Option<[u8; 4]> {
        if depth > 4 {
            return None;
        }
        let (c, a) = self.s.get(id)?;
        match c {
            "IFCPRESENTATIONSTYLEASSIGNMENT" => a.first()?.refs().into_iter().find_map(|s| self.style_color(s, depth + 1)),
            "IFCSURFACESTYLE" => a.get(2)?.refs().into_iter().find_map(|s| self.style_color(s, depth + 1)),
            "IFCSURFACESTYLERENDERING" | "IFCSURFACESTYLESHADING" => {
                let (_, rgb) = self.s.get(a.first()?.as_ref()?)?;
                let ch = |i: usize| (rgb.get(i).and_then(Arg::num).unwrap_or(0.7).clamp(0.0, 1.0) * 255.0).round() as u8;
                let transparency = a.get(1).and_then(Arg::num).unwrap_or(0.0).clamp(0.0, 1.0);
                Some([ch(1), ch(2), ch(3), ((1.0 - transparency) * 255.0).round() as u8])
            }
            _ => None,
        }
    }

    // ---- points, directions, placements ------------------------------------------------------

    fn coords(&self, a: &Arg, scale: f64) -> Option<V3> {
        let v = a.nums();
        Some(V3::new(*v.first()? * scale, v.get(1).copied().unwrap_or(0.0) * scale, v.get(2).copied().unwrap_or(0.0) * scale))
    }
    /// A cartesian point.
    pub fn point(&self, id: u64) -> Option<V3> {
        match self.s.get(id)? {
            ("IFCCARTESIANPOINT", a) => self.coords(a.first()?, self.unit),
            ("IFCVERTEXPOINT", a) => self.point(a.first()?.as_ref()?),
            _ => None,
        }
    }
    fn dir(&self, id: Option<u64>) -> Option<V3> {
        match self.s.get(id?)? {
            ("IFCDIRECTION", a) => Some(self.coords(a.first()?, 1.0)?.normalized()).filter(|d| d.len() > 0.5),
            _ => None,
        }
    }
    /// An IfcAxis2Placement2D/3D (or 1D: a point and its z axis).
    pub fn axis(&self, id: Option<u64>) -> M4 {
        let Some((c, a)) = id.and_then(|i| self.s.get(i)) else { return M4::ID };
        let t = a.first().and_then(Arg::as_ref).and_then(|p| self.point(p)).unwrap_or(V3::ZERO);
        let (z, x) = match c {
            "IFCAXIS2PLACEMENT3D" => (self.dir(a.get(1).and_then(Arg::as_ref)), self.dir(a.get(2).and_then(Arg::as_ref))),
            "IFCAXIS2PLACEMENT2D" => (None, self.dir(a.get(1).and_then(Arg::as_ref))),
            "IFCAXIS1PLACEMENT" => (self.dir(a.get(1).and_then(Arg::as_ref)), None),
            _ => (None, None),
        };
        let z = z.unwrap_or(V3::new(0.0, 0.0, 1.0));
        let mut x = x.unwrap_or(V3::new(1.0, 0.0, 0.0));
        x = (x - z * x.dot(z)).normalized();
        if x.len() < 0.5 {
            x = (V3::new(0.0, 0.0, 1.0).cross(z)).normalized();
            if x.len() < 0.5 {
                x = V3::new(1.0, 0.0, 0.0);
            }
        }
        M4 { x, y: z.cross(x), z, t }
    }
    /// An object's placement in the world: IfcLocalPlacement chains.
    pub fn placement(&self, id: Option<u64>, depth: usize) -> M4 {
        let Some(("IFCLOCALPLACEMENT", a)) = id.and_then(|i| self.s.get(i)) else { return M4::ID };
        let local = self.axis(a.get(1).and_then(Arg::as_ref));
        if depth > 64 {
            return local;
        }
        self.placement(a.first().and_then(Arg::as_ref), depth + 1).then(&local)
    }
    /// An IfcCartesianTransformationOperator (2D or 3D, uniform or not).
    fn operator(&self, id: Option<u64>) -> M4 {
        let Some((c, a)) = id.and_then(|i| self.s.get(i)) else { return M4::ID };
        let three = c.contains("3D");
        let ax = |i: usize| self.dir(a.get(i).and_then(Arg::as_ref));
        let t = a.get(2).and_then(Arg::as_ref).and_then(|p| self.point(p)).unwrap_or(V3::ZERO);
        let s = a.get(3).and_then(Arg::num).unwrap_or(1.0);
        let z = if three { ax(4).unwrap_or(V3::new(0.0, 0.0, 1.0)) } else { V3::new(0.0, 0.0, 1.0) };
        let mut x = ax(0).unwrap_or(V3::new(1.0, 0.0, 0.0));
        x = (x - z * x.dot(z)).normalized();
        if x.len() < 0.5 {
            x = V3::new(1.0, 0.0, 0.0);
        }
        let y = match ax(1) {
            Some(y) if y.dot(z.cross(x)) < 0.0 => z.cross(x) * -1.0,
            _ => z.cross(x),
        };
        let (s2, s3) = if c.contains("NONUNIFORM") {
            let i = if three { 5 } else { 4 };
            (a.get(i).and_then(Arg::num).unwrap_or(s), a.get(i + 1).and_then(Arg::num).unwrap_or(s))
        } else {
            (s, s)
        };
        M4 { x: x * s, y: y * s2, z: z * s3, t }
    }

    // ---- curves --------------------------------------------------------------------------------

    fn arc_points(c: V3, x: V3, y: V3, rx: f64, ry: f64, a0: f64, a1: f64) -> Vec<V3> {
        if !(a0.is_finite() && a1.is_finite()) {
            return Vec::new();
        }
        // At most a few turns' worth of segments, whatever the angles.
        let n = (((a1 - a0).abs() / (std::f64::consts::TAU / CIRCLE as f64)).ceil() as usize).clamp(2, 4 * CIRCLE);
        (0..=n)
            .map(|i| {
                let a = a0 + (a1 - a0) * i as f64 / n as f64;
                c + x * (rx * a.cos()) + y * (ry * a.sin())
            })
            .collect()
    }

    /// A conic's frame and radii: IfcCircle, IfcEllipse.
    fn conic(&self, id: u64) -> Option<(M4, f64, f64)> {
        match self.s.get(id)? {
            ("IFCCIRCLE", a) => {
                let r = a.get(1)?.num()? * self.unit;
                Some((self.axis(a.first().and_then(Arg::as_ref)), r, r))
            }
            ("IFCELLIPSE", a) => Some((self.axis(a.first().and_then(Arg::as_ref)), a.get(1)?.num()? * self.unit, a.get(2)?.num()? * self.unit)),
            _ => None,
        }
    }

    /// A curve as points (closed curves without repeating the first point).
    pub fn curve(&self, id: u64, depth: usize) -> Vec<V3> {
        if depth > 16 {
            return Vec::new();
        }
        let Some((c, a)) = self.s.get(id) else { return Vec::new() };
        match c {
            "IFCPOLYLINE" => a.first().map(|l| l.refs().into_iter().filter_map(|p| self.point(p)).collect()).unwrap_or_default(),
            "IFCINDEXEDPOLYCURVE" => {
                let pts = a.first().and_then(Arg::as_ref).map(|l| self.point_list(l)).unwrap_or_default();
                let at = |i: f64| pts.get((i as usize).wrapping_sub(1)).copied();
                match a.get(1) {
                    Some(Arg::List(segs)) => {
                        let mut out: Vec<V3> = Vec::new();
                        for s in segs {
                            let (name, idx) = match s {
                                Arg::Typed(n, inner) => (n.as_str(), inner.nums()),
                                _ => continue,
                            };
                            let seg: Vec<V3> = if name == "IFCARCINDEX" && idx.len() == 3 {
                                match (at(idx[0]), at(idx[1]), at(idx[2])) {
                                    (Some(p), Some(q), Some(r)) => Self::arc3(p, q, r),
                                    _ => Vec::new(),
                                }
                            } else {
                                idx.iter().filter_map(|i| at(*i)).collect()
                            };
                            push_run(&mut out, seg);
                        }
                        out
                    }
                    _ => pts,
                }
            }
            "IFCCOMPOSITECURVE" | "IFCCOMPOSITECURVEONSURFACE" => {
                let mut out = Vec::new();
                for s in a.first().map(Arg::refs).unwrap_or_default() {
                    let Some((_, sa)) = self.s.get(s) else { continue };
                    let Some(parent) = sa.get(2).and_then(Arg::as_ref) else { continue };
                    let mut pts = self.curve(parent, depth + 1);
                    if sa.get(1).is_some_and(|x| x.enum_is("F")) {
                        pts.reverse();
                    }
                    push_run(&mut out, pts);
                }
                out
            }
            "IFCTRIMMEDCURVE" => self.trimmed(&a, depth),
            "IFCCIRCLE" | "IFCELLIPSE" => {
                let Some((f, rx, ry)) = self.conic(id) else { return Vec::new() };
                let mut p = Self::arc_points(f.t, f.x, f.y, rx, ry, 0.0, std::f64::consts::TAU);
                p.pop();
                p
            }
            "IFCBSPLINECURVEWITHKNOTS" | "IFCRATIONALBSPLINECURVEWITHKNOTS" => self.bspline_curve(&a),
            "IFCLINE" => Vec::new(),
            _ => {
                self.unsupported(c);
                Vec::new()
            }
        }
    }

    fn point_list(&self, id: u64) -> Vec<V3> {
        match self.s.get(id) {
            Some(("IFCCARTESIANPOINTLIST2D" | "IFCCARTESIANPOINTLIST3D", a)) => {
                a.first().map(|l| l.list().iter().filter_map(|p| self.coords(p, self.unit)).collect()).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The arc through three points.
    fn arc3(p: V3, q: V3, r: V3) -> Vec<V3> {
        let (u, v) = (q - p, r - p);
        let n = u.cross(v);
        if n.len() < 1e-12 {
            return vec![p, q, r];
        }
        // The circumcentre.
        let c = p + (n.cross(u) * v.dot(v) + v.cross(n) * u.dot(u)) * (1.0 / (2.0 * n.dot(n)));
        let x = (p - c).normalized();
        let y = n.normalized().cross(x);
        let rad = (p - c).len();
        let ang = |w: V3| {
            let a = (w - c).dot(y).atan2((w - c).dot(x));
            if a < 0.0 { a + std::f64::consts::TAU } else { a }
        };
        let (aq, ar) = (ang(q), ang(r));
        let end = if aq <= ar { ar } else { ar + std::f64::consts::TAU };
        Self::arc_points(c, x, y, rad, rad, 0.0, end)
    }

    fn trimmed(&self, a: &[Arg], depth: usize) -> Vec<V3> {
        let Some(basis) = a.first().and_then(Arg::as_ref) else { return Vec::new() };
        let sense = !a.get(3).is_some_and(|x| x.enum_is("F"));
        // A trim: a point, or a parameter.
        let trim = |i: usize| -> (Option<V3>, Option<f64>) {
            let l = a.get(i).map(Arg::list).unwrap_or(&[]);
            let p = l.iter().filter_map(Arg::as_ref).find_map(|r| self.point(r));
            let t = l.iter().find_map(|x| match x {
                Arg::Typed(n, v) if n == "IFCPARAMETERVALUE" => v.num(),
                _ => None,
            });
            (p, t)
        };
        let (t1, t2) = (trim(1), trim(2));
        match self.s.get(basis) {
            Some(("IFCLINE", la)) => {
                let o = la.first().and_then(Arg::as_ref).and_then(|p| self.point(p)).unwrap_or(V3::ZERO);
                let (d, mag) = match la.get(1).and_then(Arg::as_ref).and_then(|v| self.s.get(v)) {
                    Some(("IFCVECTOR", va)) => {
                        (self.dir(va.first().and_then(Arg::as_ref)).unwrap_or(V3::new(1.0, 0.0, 0.0)), va.get(1).and_then(Arg::num).unwrap_or(1.0))
                    }
                    _ => (V3::new(1.0, 0.0, 0.0), 1.0),
                };
                let at = |t: (Option<V3>, Option<f64>)| t.0.or_else(|| t.1.map(|u| o + d * (u * mag * self.unit)));
                match (at(t1), at(t2)) {
                    (Some(p), Some(q)) => {
                        if sense {
                            vec![p, q]
                        } else {
                            vec![q, p]
                        }
                    }
                    _ => Vec::new(),
                }
            }
            Some(("IFCCIRCLE" | "IFCELLIPSE", _)) => {
                let Some((f, rx, ry)) = self.conic(basis) else { return Vec::new() };
                let ang = |t: (Option<V3>, Option<f64>)| -> Option<f64> {
                    match t {
                        (_, Some(u)) => Some(u * self.angle),
                        (Some(p), None) => {
                            let l = f.local(p);
                            Some((l.y / ry.max(1e-12)).atan2(l.x / rx.max(1e-12)))
                        }
                        _ => None,
                    }
                };
                let (Some(mut a0), Some(mut a1)) = (ang(t1), ang(t2)) else { return Vec::new() };
                if !sense {
                    std::mem::swap(&mut a0, &mut a1);
                }
                a1 = ccw_end(a0, a1);
                let mut pts = Self::arc_points(f.t, f.x, f.y, rx, ry, a0, a1);
                if !sense {
                    pts.reverse();
                }
                pts
            }
            _ => self.curve(basis, depth + 1),
        }
    }

    fn bspline_curve(&self, a: &[Arg]) -> Vec<V3> {
        let ctrl: Vec<V3> = a.get(1).map(|l| l.refs().into_iter().filter_map(|p| self.point(p)).collect()).unwrap_or_default();
        let Some(deg) = degree(a.first(), ctrl.len()) else { return ctrl };
        let knots = expand_knots(a.get(5), a.get(6));
        let weights = a.get(8).map(Arg::nums).filter(|w| w.len() == ctrl.len());
        if ctrl.len() < 2 || Some(knots.len()) != ctrl.len().checked_add(deg + 1) {
            return ctrl;
        }
        let (u0, u1) = (knots[deg], knots[ctrl.len()]);
        let n = (ctrl.len() * 4).clamp(8, 64);
        (0..=n).map(|i| de_boor(deg, &knots, &ctrl, weights.as_deref(), u0 + (u1 - u0) * i as f64 / n as f64)).collect()
    }

    // ---- profiles -----------------------------------------------------------------------------

    fn ring(&self, curve: u64) -> Vec<V2> {
        let mut pts: Vec<V2> = self.curve(curve, 0).into_iter().map(V3::xy).collect();
        pts.dedup_by(|a, b| a.dist(*b) < 1e-9);
        if pts.len() > 1 && pts[0].dist(pts[pts.len() - 1]) < 1e-9 {
            pts.pop();
        }
        pts
    }

    /// A profile: its areas, each an outline with its holes, in the profile's plane.
    pub fn profile(&self, id: u64, depth: usize) -> Vec<(Vec<V2>, Vec<Vec<V2>>)> {
        let Some((c, a)) = self.s.get(id) else { return Vec::new() };
        if depth > 8 {
            return Vec::new();
        }
        let u = self.unit;
        let n = |i: usize| a.get(i).and_then(Arg::num).map(|v| v * u);
        let pos = self.axis(a.get(2).and_then(Arg::as_ref));
        let place = |pts: Vec<V2>| -> Vec<V2> { pts.into_iter().map(|p| pos.apply(p.with_z(0.0)).xy()).collect() };
        let rect = |w: f64, h: f64| vec![V2::new(-w / 2.0, -h / 2.0), V2::new(w / 2.0, -h / 2.0), V2::new(w / 2.0, h / 2.0), V2::new(-w / 2.0, h / 2.0)];
        let circle = |r: f64| (0..CIRCLE).map(|i| V2::from_angle(i as f64 / CIRCLE as f64 * std::f64::consts::TAU) * r).collect::<Vec<_>>();
        let one = |outer: Vec<V2>, holes: Vec<Vec<V2>>| if outer.len() >= 3 { vec![(outer, holes)] } else { Vec::new() };
        match c {
            "IFCARBITRARYCLOSEDPROFILEDEF" => one(a.get(2).and_then(Arg::as_ref).map(|c| self.ring(c)).unwrap_or_default(), Vec::new()),
            "IFCARBITRARYPROFILEDEFWITHVOIDS" => one(
                a.get(2).and_then(Arg::as_ref).map(|c| self.ring(c)).unwrap_or_default(),
                a.get(3).map(Arg::refs).unwrap_or_default().into_iter().map(|c| self.ring(c)).filter(|h| h.len() >= 3).collect(),
            ),
            "IFCRECTANGLEPROFILEDEF" => one(place(rect(n(3).unwrap_or(0.0), n(4).unwrap_or(0.0))), Vec::new()),
            "IFCROUNDEDRECTANGLEPROFILEDEF" => {
                let (w, h, r) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0));
                let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
                let mut pts = Vec::new();
                for (k, (cx, cy)) in
                    [(w / 2.0 - r, h / 2.0 - r), (-w / 2.0 + r, h / 2.0 - r), (-w / 2.0 + r, -h / 2.0 + r), (w / 2.0 - r, -h / 2.0 + r)].into_iter().enumerate()
                {
                    for i in 0..=CIRCLE / 4 {
                        let ang = (k as f64 + i as f64 / (CIRCLE / 4) as f64) * std::f64::consts::FRAC_PI_2;
                        pts.push(V2::new(cx, cy) + V2::from_angle(ang) * r);
                    }
                }
                pts.dedup_by(|a, b| a.dist(*b) < 1e-9);
                one(place(pts), Vec::new())
            }
            "IFCRECTANGLEHOLLOWPROFILEDEF" => {
                let (w, h, t) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0));
                one(place(rect(w, h)), vec![place(rect(w - 2.0 * t, h - 2.0 * t))].into_iter().filter(|_| t > 0.0 && w > 2.0 * t && h > 2.0 * t).collect())
            }
            "IFCCIRCLEPROFILEDEF" => one(place(circle(n(3).unwrap_or(0.0))), Vec::new()),
            "IFCCIRCLEHOLLOWPROFILEDEF" => {
                let (r, t) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0));
                one(place(circle(r)), if t > 0.0 && t < r { vec![place(circle(r - t))] } else { Vec::new() })
            }
            "IFCELLIPSEPROFILEDEF" => {
                let (rx, ry) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0));
                one(place(circle(1.0).into_iter().map(|p| V2::new(p.x * rx, p.y * ry)).collect()), Vec::new())
            }
            "IFCISHAPEPROFILEDEF" | "IFCASYMMETRICISHAPEPROFILEDEF" => {
                if c == "IFCASYMMETRICISHAPEPROFILEDEF" {
                    self.approx("asymmetric I profile: symmetric");
                }
                let (w, d, tw, tf) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0), n(6).unwrap_or(0.0));
                let (hw, hd, ht) = (w / 2.0, d / 2.0, tw / 2.0);
                let pts = [
                    (-hw, -hd),
                    (hw, -hd),
                    (hw, -hd + tf),
                    (ht, -hd + tf),
                    (ht, hd - tf),
                    (hw, hd - tf),
                    (hw, hd),
                    (-hw, hd),
                    (-hw, hd - tf),
                    (-ht, hd - tf),
                    (-ht, -hd + tf),
                    (-hw, -hd + tf),
                ];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCLSHAPEPROFILEDEF" => {
                let (d, w, t) = (n(3).unwrap_or(0.0), n(4).or(n(3)).unwrap_or(0.0), n(5).unwrap_or(0.0));
                let (hw, hd) = (w / 2.0, d / 2.0);
                let pts = [(-hw, -hd), (hw, -hd), (hw, -hd + t), (-hw + t, -hd + t), (-hw + t, hd), (-hw, hd)];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCTSHAPEPROFILEDEF" => {
                let (d, w, tw, tf) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0), n(6).unwrap_or(0.0));
                let (hw, hd, ht) = (w / 2.0, d / 2.0, tw / 2.0);
                let pts = [(-ht, -hd), (ht, -hd), (ht, hd - tf), (hw, hd - tf), (hw, hd), (-hw, hd), (-hw, hd - tf), (-ht, hd - tf)];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCUSHAPEPROFILEDEF" => {
                let (d, w, tw, tf) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0), n(6).unwrap_or(0.0));
                let (hw, hd) = (w / 2.0, d / 2.0);
                let pts = [(-hw, -hd), (hw, -hd), (hw, -hd + tf), (-hw + tw, -hd + tf), (-hw + tw, hd - tf), (hw, hd - tf), (hw, hd), (-hw, hd)];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCCSHAPEPROFILEDEF" => {
                let (d, w, t, g) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0), n(6).unwrap_or(0.0));
                let (hw, hd) = (w / 2.0, d / 2.0);
                let pts = [
                    (hw, -hd + g),
                    (hw, -hd),
                    (-hw, -hd),
                    (-hw, hd),
                    (hw, hd),
                    (hw, hd - g),
                    (hw - t, hd - g),
                    (hw - t, hd - t),
                    (-hw + t, hd - t),
                    (-hw + t, -hd + t),
                    (hw - t, -hd + t),
                    (hw - t, -hd + g),
                ];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCZSHAPEPROFILEDEF" => {
                let (d, w, tw, tf) = (n(3).unwrap_or(0.0), n(4).unwrap_or(0.0), n(5).unwrap_or(0.0), n(6).unwrap_or(0.0));
                let (hd, ht) = (d / 2.0, tw / 2.0);
                let pts = [
                    (-ht - w + tw, -hd),
                    (ht, -hd),
                    (ht, hd - tf),
                    (ht + w - tw, hd - tf),
                    (ht + w - tw, hd),
                    (-ht, hd),
                    (-ht, -hd + tf),
                    (-ht - w + tw, -hd + tf),
                ];
                one(place(pts.iter().map(|(x, y)| V2::new(*x, *y)).collect()), Vec::new())
            }
            "IFCDERIVEDPROFILEDEF" => {
                let op = self.operator(a.get(3).and_then(Arg::as_ref));
                let map = |pts: Vec<V2>| pts.into_iter().map(|p| op.apply(p.with_z(0.0)).xy()).collect::<Vec<_>>();
                a.get(2)
                    .and_then(Arg::as_ref)
                    .map(|p| self.profile(p, depth + 1))
                    .unwrap_or_default()
                    .into_iter()
                    .map(|(o, h)| (map(o), h.into_iter().map(map).collect()))
                    .collect()
            }
            "IFCCOMPOSITEPROFILEDEF" => a.get(2).map(Arg::refs).unwrap_or_default().into_iter().flat_map(|p| self.profile(p, depth + 1)).collect(),
            _ => {
                self.unsupported(c);
                Vec::new()
            }
        }
    }

    // ---- solids and surfaces ------------------------------------------------------------------

    /// The parts an item draws, in its own coordinates; `inherited` is the colour of the item
    /// that holds it.
    pub fn item(&self, id: u64, inherited: Option<[u8; 4]>, depth: usize) -> Vec<Part> {
        let color = self.styles.get(&id).copied().or(inherited);
        if depth > 16 {
            return Vec::new();
        }
        let Some(class) = self.s.class(id) else { return Vec::new() };
        if class == "IFCMAPPEDITEM" {
            return self.mapped(id, color, depth);
        }
        let mesh = self.solid(id, depth);
        if mesh.tris.is_empty() { Vec::new() } else { vec![Part { color, mesh }] }
    }

    fn mapped(&self, id: u64, color: Option<[u8; 4]>, depth: usize) -> Vec<Part> {
        let Some((_, a)) = self.s.get(id) else { return Vec::new() };
        let Some(source) = a.first().and_then(Arg::as_ref) else { return Vec::new() };
        let target = self.operator(a.get(1).and_then(Arg::as_ref));
        let cached = self.maps.borrow().get(&source).cloned();
        let parts = match cached {
            Some(p) => p,
            None => {
                // The map's items, in the map's origin frame.
                let mut parts = Vec::new();
                if let Some((_, m)) = self.s.get(source) {
                    let origin = self.axis(m.first().and_then(Arg::as_ref));
                    if let Some((_, rep)) = m.get(1).and_then(Arg::as_ref).and_then(|r| self.s.get(r)) {
                        for item in rep.get(3).map(Arg::refs).unwrap_or_default() {
                            for mut p in self.item(item, None, depth + 1) {
                                transform(&mut p.mesh, &origin);
                                parts.push(p);
                            }
                        }
                    }
                }
                let parts = Rc::new(parts);
                self.maps.borrow_mut().insert(source, parts.clone());
                parts
            }
        };
        parts
            .iter()
            .map(|p| {
                let mut mesh = p.mesh.clone();
                transform(&mut mesh, &target);
                Part { color: p.color.or(color), mesh }
            })
            .collect()
    }

    /// The mesh of a solid or surface item (one colour).
    pub fn solid(&self, id: u64, depth: usize) -> Mesh {
        let mut m = Mesh::default();
        if depth > 16 {
            return m;
        }
        let Some((c, a)) = self.s.get(id) else { return m };
        let u = self.unit;
        match c {
            "IFCEXTRUDEDAREASOLID" | "IFCEXTRUDEDAREASOLIDTAPERED" => {
                let pos = self.axis(a.get(1).and_then(Arg::as_ref));
                let d = self.dir(a.get(2).and_then(Arg::as_ref)).unwrap_or(V3::new(0.0, 0.0, 1.0));
                let depth_len = a.get(3).and_then(Arg::num).unwrap_or(0.0) * u;
                if d.z.abs() < 1e-9 || !(depth_len > 0.0 && depth_len.is_finite()) {
                    return m;
                }
                if c == "IFCEXTRUDEDAREASOLIDTAPERED" {
                    self.approx("tapered extrusion: start profile");
                }
                for (outer, holes) in a.first().and_then(Arg::as_ref).map(|p| self.profile(p, 0)).unwrap_or_default() {
                    m.push_slab(&outer, &holes, &|_| 0.0, &|_| depth_len);
                }
                // Along the direction: (x, y, z) → (x, y, 0) + d z.
                transform(&mut m, &M4 { x: V3::new(1.0, 0.0, 0.0), y: V3::new(0.0, 1.0, 0.0), z: d, t: V3::ZERO });
                transform(&mut m, &pos);
            }
            "IFCREVOLVEDAREASOLID" => {
                let pos = self.axis(a.get(1).and_then(Arg::as_ref));
                let ax = self.axis(a.get(2).and_then(Arg::as_ref));
                // At most a full turn either way.
                let total = (a.get(3).and_then(Arg::num).unwrap_or(0.0) * self.angle).clamp(-std::f64::consts::TAU, std::f64::consts::TAU);
                if !total.is_finite() {
                    return m;
                }
                let (o, k) = (ax.t, ax.z);
                let n = ((total.abs() / std::f64::consts::TAU * CIRCLE as f64).ceil() as usize).max(2);
                for (outer, holes) in a.first().and_then(Arg::as_ref).map(|p| self.profile(p, 0)).unwrap_or_default() {
                    let rot = |p: V2, t: f64| o + rodrigues(p.with_z(0.0) - o, k, t);
                    // The outline counter-clockwise, the holes the other way: their faces then
                    // all face out of the solid.
                    let turn = |r: &[V2], ccw: bool| if (polygon_area(r) >= 0.0) == ccw { r.to_vec() } else { r.iter().rev().copied().collect() };
                    let mut rings = vec![turn(&outer, true)];
                    rings.extend(holes.iter().map(|h| turn(h, false)));
                    for ring in &rings {
                        let l = ring.len();
                        for s in 0..n {
                            let (t0, t1) = (total * s as f64 / n as f64, total * (s + 1) as f64 / n as f64);
                            for i in 0..l {
                                let (p, q) = (ring[i], ring[(i + 1) % l]);
                                m.push_quad(rot(p, t0), rot(q, t0), rot(q, t1), rot(p, t1));
                            }
                        }
                    }
                    if total.abs() < std::f64::consts::TAU - 1e-6 {
                        let mut cap = Mesh::default();
                        cap.push_slab(&outer, &holes, &|_| 0.0, &|_| 0.0);
                        for t in cap.tris.iter().filter(|t| t.normal().z > 0.0) {
                            let [p, q, r] = t.p.map(|v| v.xy());
                            m.push_tri(rot(p, 0.0), rot(r, 0.0), rot(q, 0.0));
                            m.push_tri(rot(p, total), rot(q, total), rot(r, total));
                        }
                    }
                }
                m.orient();
                transform(&mut m, &pos);
            }
            "IFCSWEPTDISKSOLID" | "IFCSWEPTDISKSOLIDPOLYGONAL" => {
                let path = a.first().and_then(Arg::as_ref).map(|c| self.curve(c, 0)).unwrap_or_default();
                let r = a.get(1).and_then(Arg::num).unwrap_or(0.0) * u;
                // A hollow tube, or one along a part of its directrix: drawn solid and whole.
                if a.get(2).and_then(Arg::num).is_some_and(|x| x > 0.0) || a.get(3).and_then(Arg::num).is_some() || a.get(4).and_then(Arg::num).is_some() {
                    self.approx("swept disk: solid, along its whole directrix");
                }
                sweep_disk(&mut m, &path, r);
            }
            "IFCFACETEDBREP" | "IFCFACETEDBREPWITHVOIDS" | "IFCADVANCEDBREP" | "IFCADVANCEDBREPWITHVOIDS" => {
                if let Some(shell) = a.first().and_then(Arg::as_ref) {
                    self.shell(&mut m, shell);
                }
            }
            "IFCCLOSEDSHELL" | "IFCOPENSHELL" | "IFCCONNECTEDFACESET" => self.shell(&mut m, id),
            "IFCSHELLBASEDSURFACEMODEL" | "IFCFACEBASEDSURFACEMODEL" => {
                for s in a.first().map(Arg::refs).unwrap_or_default() {
                    self.shell(&mut m, s);
                }
            }
            "IFCPOLYGONALFACESET" => {
                let pts = self.face_set_points(a.first(), a.get(3));
                for f in a.get(2).map(Arg::refs).unwrap_or_default() {
                    let Some((fc, fa)) = self.s.get(f) else { continue };
                    let ring = |l: &Arg| l.nums().into_iter().filter_map(|i| pts.get((i as usize).wrapping_sub(1)).copied()).collect::<Vec<_>>();
                    let mut loops = vec![fa.first().map(ring).unwrap_or_default()];
                    if fc == "IFCINDEXEDPOLYGONALFACEWITHVOIDS" {
                        loops.extend(fa.get(1).map(|l| l.list().iter().map(ring).collect::<Vec<_>>()).unwrap_or_default());
                    }
                    push_face(&mut m, &loops);
                }
            }
            "IFCTRIANGULATEDFACESET" | "IFCTRIANGULATEDIRREGULARNETWORK" => {
                let pts = self.face_set_points(a.first(), a.get(4));
                for t in a.get(3).map(Arg::list).unwrap_or(&[]) {
                    let i = t.nums();
                    let p = |k: usize| i.get(k).and_then(|x| pts.get((*x as usize).wrapping_sub(1))).copied();
                    if let (Some(p0), Some(p1), Some(p2)) = (p(0), p(1), p(2)) {
                        m.push_tri(p0, p1, p2);
                    }
                }
            }
            "IFCBOOLEANRESULT" | "IFCBOOLEANCLIPPINGRESULT" => {
                let op = a.first().map(|o| match o {
                    Arg::Enum(e) => e.to_uppercase(),
                    _ => String::new(),
                });
                let first = a.get(1).and_then(Arg::as_ref).map(|f| self.operand(f, depth)).unwrap_or_default();
                let second = a.get(2).and_then(Arg::as_ref);
                m = first;
                match (op.as_deref(), second) {
                    (Some("UNION"), Some(s)) => m.extend(&self.operand(s, depth)),
                    (Some("DIFFERENCE"), Some(s)) => {
                        if !self.clip(&mut m, s) {
                            self.approx("difference by a solid: kept whole");
                        }
                    }
                    (Some("INTERSECTION"), _) => self.approx("intersection: first operand kept"),
                    _ => {}
                }
            }
            "IFCCSGSOLID" => {
                if let Some(r) = a.first().and_then(Arg::as_ref) {
                    m = self.operand(r, depth);
                }
            }
            "IFCBLOCK" => {
                let pos = self.axis(a.first().and_then(Arg::as_ref));
                let (x, y, z) = (
                    a.get(1).and_then(Arg::num).unwrap_or(0.0) * u,
                    a.get(2).and_then(Arg::num).unwrap_or(0.0) * u,
                    a.get(3).and_then(Arg::num).unwrap_or(0.0) * u,
                );
                m.push_prism(&[V2::new(0.0, 0.0), V2::new(x, 0.0), V2::new(x, y), V2::new(0.0, y)], 0.0, z);
                transform(&mut m, &pos);
            }
            "IFCBOUNDINGBOX" => {
                let c = a.first().and_then(Arg::as_ref).and_then(|p| self.point(p)).unwrap_or(V3::ZERO);
                let (x, y, z) = (
                    a.get(1).and_then(Arg::num).unwrap_or(0.0) * u,
                    a.get(2).and_then(Arg::num).unwrap_or(0.0) * u,
                    a.get(3).and_then(Arg::num).unwrap_or(0.0) * u,
                );
                m.push_prism(&[V2::new(c.x, c.y), V2::new(c.x + x, c.y), V2::new(c.x + x, c.y + y), V2::new(c.x, c.y + y)], c.z, c.z + z);
            }
            "IFCRIGHTCIRCULARCYLINDER" | "IFCRIGHTCIRCULARCONE" => {
                let pos = self.axis(a.first().and_then(Arg::as_ref));
                let h = a.get(1).and_then(Arg::num).unwrap_or(0.0) * u;
                let r = a.get(2).and_then(Arg::num).unwrap_or(0.0) * u;
                let circle: Vec<V2> = (0..CIRCLE).map(|i| V2::from_angle(i as f64 / CIRCLE as f64 * std::f64::consts::TAU) * r).collect();
                if c == "IFCRIGHTCIRCULARCYLINDER" {
                    m.push_prism(&circle, 0.0, h);
                } else {
                    for i in 0..CIRCLE {
                        let (p, q) = (circle[i], circle[(i + 1) % CIRCLE]);
                        m.push_tri(p.with_z(0.0), q.with_z(0.0), V3::new(0.0, 0.0, h));
                        m.push_tri(q.with_z(0.0), p.with_z(0.0), V3::ZERO);
                    }
                }
                transform(&mut m, &pos);
            }
            "IFCSPHERE" => {
                let pos = self.axis(a.first().and_then(Arg::as_ref));
                let r = a.get(1).and_then(Arg::num).unwrap_or(0.0) * u;
                let (nu, nv) = (CIRCLE, CIRCLE / 2);
                let at = |i: usize, j: usize| {
                    let (th, ph) = (i as f64 / nu as f64 * std::f64::consts::TAU, j as f64 / nv as f64 * std::f64::consts::PI - std::f64::consts::FRAC_PI_2);
                    V3::new(r * ph.cos() * th.cos(), r * ph.cos() * th.sin(), r * ph.sin())
                };
                for i in 0..nu {
                    for j in 0..nv {
                        m.push_quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    }
                }
                m.tris.retain(|t| t.normal().len() > 0.5);
                transform(&mut m, &pos);
            }
            _ => self.unsupported(c),
        }
        m
    }

    /// A boolean operand: a solid, or a mapped or other item drawn as one mesh.
    fn operand(&self, id: u64, depth: usize) -> Mesh {
        let mut m = Mesh::default();
        for p in self.item(id, None, depth + 1) {
            m.extend(&p.mesh);
        }
        m
    }

    fn face_set_points(&self, coords: Option<&Arg>, pn: Option<&Arg>) -> Vec<V3> {
        let pts = coords.and_then(Arg::as_ref).map(|c| self.point_list(c)).unwrap_or_default();
        match pn.map(Arg::nums) {
            Some(idx) if !idx.is_empty() => idx.into_iter().filter_map(|i| pts.get((i as usize).wrapping_sub(1)).copied()).collect(),
            _ => pts,
        }
    }

    /// Removes the half space of a difference; false when the operand is not a half space.
    fn clip(&self, m: &mut Mesh, id: u64) -> bool {
        let Some((c, a)) = self.s.get(id) else { return false };
        if !matches!(c, "IFCHALFSPACESOLID" | "IFCPOLYGONALBOUNDEDHALFSPACE" | "IFCBOXEDHALFSPACE") {
            return false;
        }
        let Some(("IFCPLANE", pa)) = a.first().and_then(Arg::as_ref).and_then(|p| self.s.get(p)) else { return false };
        let plane = self.axis(pa.first().and_then(Arg::as_ref));
        // The material is on the side the normal points away from when the flag is true.
        let keep = if a.get(1).is_some_and(|f| f.enum_is("F")) { plane.z * -1.0 } else { plane.z };
        let bound = (c == "IFCPOLYGONALBOUNDEDHALFSPACE").then(|| {
            let pos = self.axis(a.get(2).and_then(Arg::as_ref));
            let ring = a.get(3).and_then(Arg::as_ref).map(|r| self.ring(r)).unwrap_or_default();
            (pos, ring)
        });
        if c == "IFCBOXEDHALFSPACE" {
            self.approx("boxed half space: unbounded");
        }
        let side = |p: V3| (p - plane.t).dot(keep);
        let mut out = Mesh::default();
        for t in &m.tris {
            let d = t.p.map(side);
            if d.iter().all(|x| *x >= -1e-9) {
                out.tris.push(*t);
                continue;
            }
            let (kept, cut) = (clip_polygon(&t.p, &d, true), clip_polygon(&t.p, &d, false));
            fan(&mut out, &kept);
            // A bounded half space removes only what lies within its boundary.
            if let Some((pos, ring)) = &bound
                && ring.len() >= 3
                && cut.len() >= 3
            {
                let c = cut.iter().fold(V3::ZERO, |s, p| s + *p) * (1.0 / cut.len() as f64);
                if !point_in_polygon(pos.local(c).xy(), ring) {
                    fan(&mut out, &cut);
                }
            }
        }
        *m = out;
        true
    }

    // ---- boundary representations ---------------------------------------------------------

    fn shell(&self, m: &mut Mesh, shell: u64) {
        let Some((_, a)) = self.s.get(shell) else { return };
        for f in a.first().map(Arg::refs).unwrap_or_default() {
            self.face(m, f);
        }
    }

    fn face(&self, m: &mut Mesh, f: u64) {
        let Some((c, a)) = self.s.get(f) else { return };
        let same_sense = !a.get(2).is_some_and(|x| x.enum_is("F"));
        if c == "IFCADVANCEDFACE" || c == "IFCFACESURFACE" {
            let surface = a.get(1).and_then(Arg::as_ref);
            match surface.and_then(|s| self.s.get(s)) {
                Some(("IFCBSPLINESURFACEWITHKNOTS" | "IFCRATIONALBSPLINESURFACEWITHKNOTS", sa)) => {
                    let before = m.tris.len();
                    self.bspline_surface(m, &sa);
                    if !same_sense {
                        m.tris[before..].iter_mut().for_each(|t| t.p.swap(1, 2));
                    }
                    self.approx("B-spline face: untrimmed tessellation");
                    return;
                }
                Some(("IFCPLANE", _)) | None => {}
                Some((other, _)) => self.approx(&format!("{} face: from its boundary", other.trim_start_matches("IFC").to_lowercase())),
            }
        }
        let mut loops: Vec<Vec<V3>> = Vec::new();
        let mut outer_first = None;
        for b in a.first().map(Arg::refs).unwrap_or_default() {
            let Some((bc, ba)) = self.s.get(b) else { continue };
            let Some(l) = ba.first().and_then(Arg::as_ref) else { continue };
            let mut pts = self.face_loop(l);
            if ba.get(1).is_some_and(|x| x.enum_is("F")) {
                pts.reverse();
            }
            if pts.len() < 3 {
                continue;
            }
            if bc == "IFCFACEOUTERBOUND" && outer_first.is_none() {
                outer_first = Some(loops.len());
            }
            loops.push(pts);
        }
        if let Some(k) = outer_first {
            loops.swap(0, k);
        }
        push_face(m, &loops);
    }

    fn face_loop(&self, l: u64) -> Vec<V3> {
        let Some((c, a)) = self.s.get(l) else { return Vec::new() };
        match c {
            "IFCPOLYLOOP" => a.first().map(|p| p.refs().into_iter().filter_map(|q| self.point(q)).collect()).unwrap_or_default(),
            "IFCEDGELOOP" => {
                let mut out: Vec<V3> = Vec::new();
                for oe in a.first().map(Arg::refs).unwrap_or_default() {
                    let Some((_, oa)) = self.s.get(oe) else { continue };
                    let Some(edge) = oa.get(2).and_then(Arg::as_ref) else { continue };
                    let mut pts = self.edge(edge);
                    if oa.get(3).is_some_and(|x| x.enum_is("F")) {
                        pts.reverse();
                    }
                    push_run(&mut out, pts);
                }
                if out.len() > 1 && (out[0] - out[out.len() - 1]).len() < 1e-9 {
                    out.pop();
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// An edge from its start to its end vertex, along its curve.
    fn edge(&self, e: u64) -> Vec<V3> {
        let Some((c, a)) = self.s.get(e) else { return Vec::new() };
        let p0 = a.first().and_then(Arg::as_ref).and_then(|v| self.point(v));
        let p1 = a.get(1).and_then(Arg::as_ref).and_then(|v| self.point(v));
        let (Some(p0), Some(p1)) = (p0, p1) else { return Vec::new() };
        if c != "IFCEDGECURVE" {
            return vec![p0, p1];
        }
        let same = !a.get(3).is_some_and(|x| x.enum_is("F"));
        let Some(geom) = a.get(2).and_then(Arg::as_ref) else { return vec![p0, p1] };
        let mut pts = match self.s.class(geom) {
            Some("IFCLINE") => return vec![p0, p1],
            Some("IFCCIRCLE" | "IFCELLIPSE") => {
                let Some((f, rx, ry)) = self.conic(geom) else { return vec![p0, p1] };
                let ang = |p: V3| {
                    let l = f.local(p);
                    (l.y / ry.max(1e-12)).atan2(l.x / rx.max(1e-12))
                };
                let (mut a0, mut a1) = (ang(p0), ang(p1));
                if !same {
                    std::mem::swap(&mut a0, &mut a1);
                }
                a1 = ccw_end(a0, a1);
                let mut pts = Self::arc_points(f.t, f.x, f.y, rx, ry, a0, a1);
                if !same {
                    pts.reverse();
                }
                return pts;
            }
            _ => self.curve(geom, 0),
        };
        if !same {
            pts.reverse();
        }
        if pts.len() < 2 {
            return vec![p0, p1];
        }
        // The curve may run the other way, or beyond the vertices: its ends are the vertices.
        if (pts[0] - p1).len() + (pts[pts.len() - 1] - p0).len() < (pts[0] - p0).len() + (pts[pts.len() - 1] - p1).len() {
            pts.reverse();
        }
        let n = pts.len();
        pts[0] = p0;
        pts[n - 1] = p1;
        pts
    }

    fn bspline_surface(&self, m: &mut Mesh, a: &[Arg]) {
        let rows: Vec<Vec<V3>> =
            a.get(2).map(|l| l.list().iter().map(|r| r.refs().into_iter().filter_map(|p| self.point(p)).collect()).collect()).unwrap_or_default();
        let (nu, nv) = (rows.len(), rows.first().map(Vec::len).unwrap_or(0));
        let (Some(du), Some(dv)) = (degree(a.first(), nu), degree(a.get(1), nv)) else { return };
        let ku = expand_knots(a.get(7), a.get(9));
        let kv = expand_knots(a.get(8), a.get(10));
        // The weights: one per control point, or none.
        let weights: Option<Vec<Vec<f64>>> =
            a.get(12).map(|l| l.list().iter().map(Arg::nums).collect::<Vec<_>>()).filter(|w| w.len() == nu && w.iter().all(|r| r.len() == nv));
        if nu < 2 || nv < 2 || Some(ku.len()) != nu.checked_add(du + 1) || Some(kv.len()) != nv.checked_add(dv + 1) || rows.iter().any(|r| r.len() != nv) {
            return;
        }
        let (su, sv) = ((nu * 3).clamp(4, 24), (nv * 3).clamp(4, 24));
        let (u0, u1, v0, v1) = (ku[du], ku[nu], kv[dv], kv[nv]);
        let mut grid = vec![vec![V3::ZERO; sv + 1]; su + 1];
        for (i, row) in grid.iter_mut().enumerate() {
            let u = u0 + (u1 - u0) * i as f64 / su as f64;
            // Each row of control points along v, evaluated at u, then along v.
            let col: Vec<(V3, f64)> = (0..nv)
                .map(|j| {
                    let ctrl: Vec<V3> = rows.iter().map(|r| r[j]).collect();
                    let w: Option<Vec<f64>> = weights.as_ref().map(|w| w.iter().map(|r| r.get(j).copied().unwrap_or(1.0)).collect());
                    let wsum = w.as_ref().map(|w| de_boor_scalar(du, &ku, w, u)).unwrap_or(1.0);
                    (de_boor(du, &ku, &ctrl, w.as_deref(), u), wsum)
                })
                .collect();
            let ctrl: Vec<V3> = col.iter().map(|c| c.0).collect();
            let w: Vec<f64> = col.iter().map(|c| c.1).collect();
            for (k, p) in row.iter_mut().enumerate() {
                let v = v0 + (v1 - v0) * k as f64 / sv as f64;
                *p = de_boor(dv, &kv, &ctrl, weights.as_ref().map(|_| w.as_slice()), v);
            }
        }
        for i in 0..su {
            for k in 0..sv {
                let (p, q, r, s) = (grid[i][k], grid[i + 1][k], grid[i + 1][k + 1], grid[i][k + 1]);
                for t in [[p, q, r], [p, r, s]] {
                    if (t[1] - t[0]).cross(t[2] - t[0]).len() > 1e-14 {
                        m.push_tri(t[0], t[1], t[2]);
                    }
                }
            }
        }
    }
}

/// The end of a counter-clockwise arc from `a0` towards `a1`: `a1` brought within one turn
/// above `a0` (a whole turn when they meet). Not a number when either is not.
fn ccw_end(a0: f64, a1: f64) -> f64 {
    let span = (a1 - a0).rem_euclid(std::f64::consts::TAU);
    a0 + if span < 1e-9 { std::f64::consts::TAU } else { span }
}

/// Appends a run of points, without repeating the joint.
fn push_run(out: &mut Vec<V3>, pts: Vec<V3>) {
    for p in pts {
        if out.last().is_none_or(|q| (*q - p).len() > 1e-9) {
            out.push(p);
        }
    }
}

/// A B-spline's degree: a whole number from 1 to 25, below its number of control points.
fn degree(a: Option<&Arg>, ctrl: usize) -> Option<usize> {
    let d = a.and_then(Arg::num).unwrap_or(1.0);
    (d.is_finite() && (1.0..=25.0).contains(&d) && (d as usize) < ctrl).then_some(d as usize)
}

/// Knots repeated by their multiplicities.
fn expand_knots(mult: Option<&Arg>, knots: Option<&Arg>) -> Vec<f64> {
    let (m, k) = (mult.map(Arg::nums).unwrap_or_default(), knots.map(Arg::nums).unwrap_or_default());
    // A knot repeats at most its curve's degree plus one: a larger count is not a curve.
    m.iter().zip(&k).flat_map(|(n, v)| std::iter::repeat_n(*v, if n.is_finite() { n.clamp(0.0, 32.0) as usize } else { 0 })).collect()
}

/// The knot span of `u`.
fn span(deg: usize, knots: &[f64], n: usize, u: f64) -> usize {
    if u >= knots[n] {
        return n - 1;
    }
    let mut k = deg;
    while k + 1 < n && knots[k + 1] <= u {
        k += 1;
    }
    k
}

/// A point of a (rational) B-spline curve.
fn de_boor(deg: usize, knots: &[f64], ctrl: &[V3], w: Option<&[f64]>, u: f64) -> V3 {
    let n = ctrl.len();
    let k = span(deg, knots, n, u);
    let mut d: Vec<(V3, f64)> = (0..=deg)
        .map(|j| {
            let i = (j + k).saturating_sub(deg).min(n - 1);
            let wi = w.map(|w| w[i]).unwrap_or(1.0);
            (ctrl[i] * wi, wi)
        })
        .collect();
    for r in 1..=deg {
        for j in (r..=deg).rev() {
            let i = j + k - deg;
            let den = knots.get(i + deg + 1 - r).copied().unwrap_or(0.0) - knots.get(i).copied().unwrap_or(0.0);
            let a = if den.abs() < 1e-15 { 0.0 } else { (u - knots[i]) / den };
            d[j] = (d[j - 1].0 * (1.0 - a) + d[j].0 * a, d[j - 1].1 * (1.0 - a) + d[j].1 * a);
        }
    }
    let (p, wsum) = d[deg];
    if wsum.abs() > 1e-15 { p * (1.0 / wsum) } else { p }
}

/// The weight function of a rational B-spline at `u`.
fn de_boor_scalar(deg: usize, knots: &[f64], w: &[f64], u: f64) -> f64 {
    let ctrl: Vec<V3> = w.iter().map(|x| V3::new(*x, 0.0, 0.0)).collect();
    de_boor(deg, knots, &ctrl, None, u).x
}

/// The part of a triangle on the kept side (`d >= 0`) or the other.
fn clip_polygon(p: &[V3; 3], d: &[f64; 3], kept: bool) -> Vec<V3> {
    let s = |x: f64| if kept { x } else { -x };
    let mut out = Vec::new();
    for i in 0..3 {
        let j = (i + 1) % 3;
        let (a, b) = (s(d[i]), s(d[j]));
        if a >= 0.0 {
            out.push(p[i]);
        }
        if (a >= 0.0) != (b >= 0.0) {
            let t = a / (a - b);
            out.push(p[i] + (p[j] - p[i]) * t);
        }
    }
    out
}

fn fan(m: &mut Mesh, poly: &[V3]) {
    for i in 1..poly.len().saturating_sub(1) {
        if (poly[i] - poly[0]).cross(poly[i + 1] - poly[0]).len() > 1e-14 {
            m.push_tri(poly[0], poly[i], poly[i + 1]);
        }
    }
}

/// A planar face from its loops (the outer first), triangulated in its plane; its front is
/// where the outer loop runs counter-clockwise.
pub fn push_face(m: &mut Mesh, loops: &[Vec<V3>]) {
    let Some(outer) = loops.first().filter(|l| l.len() >= 3) else { return };
    if loops.len() == 1 && outer.len() == 3 {
        m.push_tri(outer[0], outer[1], outer[2]);
        return;
    }
    // Newell's normal.
    let mut n = V3::ZERO;
    for i in 0..outer.len() {
        let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
        n = n + V3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    let n = n.normalized();
    if n.len() < 0.5 {
        return;
    }
    let x = if n.z.abs() < 0.9 { V3::new(0.0, 0.0, 1.0).cross(n) } else { V3::new(1.0, 0.0, 0.0).cross(n) }.normalized();
    let y = n.cross(x);
    let o = outer[0];
    let mut back: HashMap<(u64, u64), V3> = HashMap::new();
    let mut flat = |l: &Vec<V3>| -> Vec<V2> {
        l.iter()
            .map(|p| {
                let q = V2::new((*p - o).dot(x), (*p - o).dot(y));
                back.insert((q.x.to_bits(), q.y.to_bits()), *p);
                q
            })
            .collect()
    };
    let outer2 = flat(outer);
    let holes: Vec<Vec<V2>> = loops[1..].iter().filter(|l| l.len() >= 3).map(&mut flat).collect();
    if polygon_area(&outer2).abs() < 1e-14 {
        return;
    }
    let pts = if holes.is_empty() { outer2 } else { bridge_holes(&outer2, &holes) };
    let at = |q: V2| back.get(&(q.x.to_bits(), q.y.to_bits())).copied().unwrap_or(o + x * q.x + y * q.y);
    // `triangulate` answers counter-clockwise in (x, y): the side `n` faces.
    for t in triangulate(&pts) {
        m.push_tri(at(pts[t[0]]), at(pts[t[1]]), at(pts[t[2]]));
    }
}

/// A tube of radius `r` along a path.
fn sweep_disk(m: &mut Mesh, path: &[V3], r: f64) {
    if path.len() < 2 || r <= 0.0 {
        return;
    }
    let k = 12;
    let mut rings: Vec<Vec<V3>> = Vec::new();
    let mut prev_x: Option<V3> = None;
    for i in 0..path.len() {
        let t = if i == 0 {
            path[1] - path[0]
        } else if i + 1 == path.len() {
            path[i] - path[i - 1]
        } else {
            (path[i] - path[i - 1]).normalized() + (path[i + 1] - path[i]).normalized()
        }
        .normalized();
        if t.len() < 0.5 {
            continue;
        }
        let x = match prev_x {
            Some(px) if (px - t * px.dot(t)).len() > 1e-6 => (px - t * px.dot(t)).normalized(),
            _ => {
                let a = if t.z.abs() < 0.9 { V3::new(0.0, 0.0, 1.0) } else { V3::new(1.0, 0.0, 0.0) };
                a.cross(t).normalized()
            }
        };
        prev_x = Some(x);
        let y = t.cross(x);
        rings.push(
            (0..k)
                .map(|j| path[i] + (x * (j as f64 / k as f64 * std::f64::consts::TAU).cos() + y * (j as f64 / k as f64 * std::f64::consts::TAU).sin()) * r)
                .collect(),
        );
    }
    for w in rings.windows(2) {
        for j in 0..k {
            let jn = (j + 1) % k;
            m.push_quad(w[0][j], w[0][jn], w[1][jn], w[1][j]);
        }
    }
    if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
        for j in 1..k - 1 {
            m.push_tri(first[0], first[j + 1], first[j]);
            m.push_tri(last[0], last[j], last[j + 1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo_of(text: &str, f: impl FnOnce(&Geo)) {
        let s = Step::index(text.as_bytes()).unwrap();
        let g = Geo::new(&s, 1.0, 1.0);
        f(&g);
    }

    fn volume(m: &Mesh) -> f64 {
        m.tris.iter().map(|t| t.p[0].dot(t.p[1].cross(t.p[2]))).sum::<f64>() / 6.0
    }

    #[test]
    fn an_extrusion_along_a_slanted_direction_keeps_its_volume() {
        geo_of(
            "DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCAXIS2PLACEMENT2D(#1,$);
#3=IFCRECTANGLEPROFILEDEF(.AREA.,$,#2,2.,1.);
#4=IFCDIRECTION((0.,0.6,0.8));
#5=IFCAXIS2PLACEMENT3D(#1,$,$);
#6=IFCEXTRUDEDAREASOLID(#3,#5,#4,5.);
ENDSEC;",
            |g| {
                let m = g.solid(6, 0);
                assert_eq!(m.tris.len(), 12);
                // Base 2 × 1, height 5 × 0.8.
                assert!((volume(&m) - 8.0).abs() < 1e-9, "{}", volume(&m));
            },
        );
    }

    #[test]
    fn a_half_space_clips_and_a_polyloop_brep_is_closed() {
        geo_of(
            "DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCCARTESIANPOINT((1.,0.,0.));
#3=IFCCARTESIANPOINT((1.,1.,0.));
#4=IFCCARTESIANPOINT((0.,1.,0.));
#5=IFCCARTESIANPOINT((0.,0.,1.));
#6=IFCCARTESIANPOINT((1.,0.,1.));
#7=IFCCARTESIANPOINT((1.,1.,1.));
#8=IFCCARTESIANPOINT((0.,1.,1.));
#10=IFCFACE((IFCFACEOUTERBOUND(#20,.T.)));
#20=IFCPOLYLOOP((#1,#4,#3,#2));
#11=IFCFACE((#31));
#31=IFCFACEOUTERBOUND(#21,.T.);
#21=IFCPOLYLOOP((#5,#6,#7,#8));
#12=IFCFACE((#32));
#32=IFCFACEOUTERBOUND(#22,.T.);
#22=IFCPOLYLOOP((#1,#2,#6,#5));
#13=IFCFACE((#33));
#33=IFCFACEOUTERBOUND(#23,.T.);
#23=IFCPOLYLOOP((#2,#3,#7,#6));
#14=IFCFACE((#34));
#34=IFCFACEOUTERBOUND(#24,.T.);
#24=IFCPOLYLOOP((#3,#4,#8,#7));
#15=IFCFACE((#35));
#35=IFCFACEOUTERBOUND(#25,.T.);
#25=IFCPOLYLOOP((#4,#1,#5,#8));
#40=IFCCLOSEDSHELL((#11,#12,#13,#14,#15,#16));
#16=IFCFACE((#36));
#36=IFCFACEOUTERBOUND(#26,.T.);
#26=IFCPOLYLOOP((#1,#4,#3,#2));
#41=IFCFACETEDBREP(#40);
#50=IFCCARTESIANPOINT((0.,0.,0.5));
#51=IFCAXIS2PLACEMENT3D(#50,$,$);
#52=IFCPLANE(#51);
#53=IFCHALFSPACESOLID(#52,.F.);
#54=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#41,#53);
ENDSEC;",
            |g| {
                let m = g.solid(41, 0);
                assert_eq!(m.tris.len(), 12);
                assert!((volume(&m) - 1.0).abs() < 1e-9, "{}", volume(&m));
                // The flag false: the material is above the plane; what is left is below it.
                let c = g.solid(54, 0);
                let (lo, hi) = c.bounds().unwrap();
                assert!(lo.z.abs() < 1e-9 && (hi.z - 0.5).abs() < 1e-9, "{lo:?} {hi:?}");
            },
        );
    }

    /// A hollow square turned a full circle: a ring whose hole faces inward, so its volume is
    /// the area times the path of the centroid (Pappus), not the outline's plus the hole's.
    #[test]
    fn a_revolved_hollow_profile_has_the_volume_of_its_area() {
        geo_of(
            "DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCCARTESIANPOINT((3.,0.));
#3=IFCAXIS2PLACEMENT2D(#2,$);
#4=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,#3,2.,2.,0.5,$,$);
#5=IFCAXIS2PLACEMENT3D(#1,$,$);
#6=IFCDIRECTION((0.,1.,0.));
#7=IFCAXIS1PLACEMENT(#1,#6);
#8=IFCREVOLVEDAREASOLID(#4,#5,#7,1E300);
ENDSEC;",
            |g| {
                let m = g.solid(8, 0);
                // Area 4 − 1 = 3, centroid 3 from the axis; 24 segments shrink it by sin(x)/x.
                let x = std::f64::consts::PI / CIRCLE as f64;
                let expected = 3.0 * std::f64::consts::TAU * 3.0 * (x.sin() / x) * x.cos();
                assert!((volume(&m) - expected).abs() / expected < 0.02, "{} {expected}", volume(&m));
            },
        );
    }

    /// A profile touching its axis turned a full circle (a cylinder, as domes and cones are
    /// made): the quads along the axis collapse, and the solid is still closed and outward.
    #[test]
    fn a_revolution_touching_its_axis_is_closed() {
        geo_of(
            "DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCCARTESIANPOINT((0.5,0.));
#3=IFCAXIS2PLACEMENT2D(#2,$);
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,#3,1.,2.);
#5=IFCAXIS2PLACEMENT3D(#1,$,$);
#6=IFCDIRECTION((0.,1.,0.));
#7=IFCAXIS1PLACEMENT(#1,#6);
#8=IFCREVOLVEDAREASOLID(#4,#5,#7,6.283185307179586);
ENDSEC;",
            |g| {
                let mut m = g.solid(8, 0);
                assert!(m.orient(), "closed");
                assert!(volume(&m) > 0.0, "{}", volume(&m));
            },
        );
    }

    #[test]
    fn a_mapped_item_is_placed_and_scaled() {
        geo_of(
            "DATA;
#1=IFCCARTESIANPOINT((0.,0.,0.));
#2=IFCAXIS2PLACEMENT3D(#1,$,$);
#3=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1.,0.,0.),(0.,1.,0.)));
#4=IFCTRIANGULATEDFACESET(#3,$,.F.,((1,2,3)),$);
#5=IFCSHAPEREPRESENTATION($,'Body','Tessellation',(#4));
#6=IFCREPRESENTATIONMAP(#2,#5);
#7=IFCCARTESIANPOINT((10.,0.,0.));
#8=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#7,2.,$);
#9=IFCMAPPEDITEM(#6,#8);
#10=IFCCOLOURRGB($,1.,0.,0.);
#11=IFCSURFACESTYLERENDERING(#10,0.5,$,$,$,$,$,$,.FLAT.);
#12=IFCSURFACESTYLE($,.BOTH.,(#11));
#13=IFCSTYLEDITEM(#4,(#12),$);
ENDSEC;",
            |g| {
                let parts = g.item(9, None, 0);
                assert_eq!(parts.len(), 1);
                let (lo, hi) = parts[0].mesh.bounds().unwrap();
                assert!((lo.x - 10.0).abs() < 1e-9 && (hi.x - 12.0).abs() < 1e-9 && (hi.y - 2.0).abs() < 1e-9, "{lo:?} {hi:?}");
                assert_eq!(parts[0].color, Some([255, 0, 0, 128]));
            },
        );
    }
}
