// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! OBJ, STL, STEP and FBX as an external command plugin: the 3D view's parts, read through the
//! host's `parts` query, written by writers of its own.

/// A named object read from a file and its triangles.
pub type Object3 = (String, Vec<[bimopen_geom::V3; 3]>);

#[cfg(target_arch = "wasm32")]
mod plugin {
    wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });
    use bimopen::plugin::document;
    use exports::bimopen::plugin::command::Guest;

    struct MeshExport;

    impl Guest for MeshExport {
        fn manifest() -> String {
            crate::manifest()
        }
        fn run(id: String, args: String) -> Result<String, String> {
            if id == "mesh-import" {
                let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
                let path = a["path"].as_str().ok_or("no file")?;
                let (command, cmd, msg) = crate::import_args(path, &document::read_file(path)?, &a)?;
                document::run(command, &cmd.to_string());
                return Ok(msg);
            }
            // The 3D view the export names (`view3d_view` of the command `export`), else {3D}.
            let a: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
            let parts = crate::parse(&document::query("parts", &serde_json::json!({ "view": a["view3d_view"] }).to_string())?);
            let (name, bytes) = match id.as_str() {
                "mesh-obj" => ("model.obj", crate::obj(&parts)),
                "mesh-stl" => ("model.stl", crate::stl(&parts)),
                "mesh-step" => {
                    let info: serde_json::Value = serde_json::from_str(&document::query("info", "{}")?).unwrap_or_default();
                    ("model.stp", crate::step::export(&parts, info["name"].as_str().unwrap_or(""), "model.stp"))
                }
                "mesh-fbx" => ("model.fbx", crate::fbx::export(&parts)),
                "mesh-sat" => ("model.sat", crate::sat(&parts)),
                _ => return Err(format!("unknown command {id}")),
            };
            document::save_file(name, &bytes);
            Ok(format!("{} parts", parts.len()))
        }
        fn preview(_id: String, _args: String) -> String {
            String::new()
        }
    }
    export!(MeshExport);
}

pub mod cloud;
pub mod fbx;
pub mod read;
pub mod scene;
pub mod step;
pub mod step_read;

use serde_json::{Value, json};
use std::fmt::Write as _;

/// One element's part, as the host's `parts` query gives it.
pub struct Part {
    /// The element's number.
    pub id: u64,
    /// Its category's name.
    pub category: String,
    /// Its material's name.
    pub material: String,
    /// Its colour (linear rgba).
    pub color: [f32; 4],
    /// Its triangles (metres).
    pub tris: Vec<[[f64; 3]; 3]>,
}

/// The parts of a `parts` answer.
pub fn parse(json: &str) -> Vec<Part> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    v.as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let n: Vec<f64> = p["tris"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            Part {
                id: p["id"].as_u64().unwrap_or(0),
                category: p["category"].as_str().unwrap_or("").into(),
                material: p["material"].as_str().unwrap_or("").into(),
                color: std::array::from_fn(|i| p["color"][i].as_f64().unwrap_or(1.0) as f32),
                tris: n.as_chunks::<9>().0.iter().map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]]).collect(),
            }
        })
        .collect()
}

/// The plugin's commands, on File ▸ Export.
pub fn manifest() -> String {
    json!({
        "panel": { "label": "Mesh export" },
        "formats": [
            { "name": "STL", "extensions": ["stl"], "import": "mesh-import" },
            { "name": "OBJ", "extensions": ["obj"], "import": "mesh-import" },
            { "name": "glTF", "extensions": ["glb"], "import": "mesh-import" },
            { "name": "USD", "extensions": ["usdz", "usda"], "import": "mesh-import" },
            { "name": "FBX", "extensions": ["fbx"], "import": "mesh-import" },
            { "name": "STEP", "extensions": ["stp", "step"], "import": "mesh-import" },
            { "name": "ACIS (SAT)", "extensions": ["sat"], "import": "mesh-import" },
            { "name": "LAS / LAZ", "extensions": ["las", "laz"], "import": "mesh-import" },
            { "name": "OBJ", "extensions": ["obj"], "export": "mesh-obj" },
            { "name": "STL", "extensions": ["stl"], "export": "mesh-stl" },
            { "name": "STEP", "extensions": ["stp", "step"], "export": "mesh-step" },
            { "name": "FBX", "extensions": ["fbx"], "export": "mesh-fbx" },
            { "name": "ACIS (SAT)", "extensions": ["sat"], "export": "mesh-sat" }
        ],
        "commands": [
            { "id": "mesh-import", "label": "Mesh import", "place": "none", "tip": "" },
            { "id": "mesh-obj", "label": "OBJ…", "place": "export", "tip": "The 3D view as a Wavefront OBJ mesh, one group per element" },
            { "id": "mesh-stl", "label": "STL…", "place": "export", "tip": "The 3D view's triangles as a binary STL, in millimetres" },
            { "id": "mesh-step", "label": "STEP…", "place": "export", "tip": "The 3D view as a STEP file of faceted solids, one per element" },
            { "id": "mesh-sat", "label": "ACIS (SAT)…", "place": "export", "tip": "The 3D view as one ACIS body, a lump per element, in millimetres" },
            { "id": "mesh-fbx", "label": "FBX…", "place": "export", "tip": "The 3D view as a binary FBX, one mesh per element with its material" }
        ]
    })
    .to_string()
}

fn ident(s: &str) -> String {
    let o: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if o.is_empty() { "_".into() } else { o }
}

pub(crate) fn indexed(tris: &[[[f64; 3]; 3]]) -> (Vec<[f64; 3]>, Vec<[usize; 3]>) {
    let mut seen = std::collections::HashMap::new();
    let mut pts = Vec::new();
    let idx = tris
        .iter()
        .map(|t| {
            t.map(|p| {
                *seen.entry(p.map(f64::to_bits)).or_insert_with(|| {
                    pts.push(p);
                    pts.len() - 1
                })
            })
        })
        .collect();
    (pts, idx)
}

/// Wavefront OBJ: a group per element part, named after its category and number, with its material.
pub fn obj(parts: &[Part]) -> Vec<u8> {
    let mut s = String::from("# BIMopen\n");
    let mut base = 1usize;
    for p in parts {
        let (pts, idx) = indexed(&p.tris);
        let _ = writeln!(s, "g {}_{}\nusemtl {}", ident(&p.category), p.id, ident(&p.material));
        for v in &pts {
            let _ = writeln!(s, "v {} {} {}", v[0], v[1], v[2]);
        }
        for t in idx {
            let _ = writeln!(s, "f {} {} {}", t[0] + base, t[1] + base, t[2] + base);
        }
        base += pts.len();
    }
    s.into_bytes()
}

pub(crate) fn normal(t: &[[f64; 3]; 3]) -> [f64; 3] {
    let (a, b) = ([t[1][0] - t[0][0], t[1][1] - t[0][1], t[1][2] - t[0][2]], [t[2][0] - t[0][0], t[2][1] - t[0][1], t[2][2] - t[0][2]]);
    let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if l > 1e-15 { [n[0] / l, n[1] / l, n[2] / l] } else { [0.0; 3] }
}

/// Binary STL in millimetres.
pub fn stl(parts: &[Part]) -> Vec<u8> {
    let tris: Vec<_> = parts.iter().flat_map(|p| p.tris.iter()).collect();
    let mut o = Vec::with_capacity(84 + tris.len() * 50);
    let mut head = *b"BIMopen STL, millimetres                                                        ";
    head[79] = b' ';
    o.extend_from_slice(&head);
    o.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        for v in normal(t) {
            o.extend_from_slice(&(v as f32).to_le_bytes());
        }
        for p in t {
            for v in p {
                o.extend_from_slice(&((v * 1000.0) as f32).to_le_bytes());
            }
        }
        o.extend_from_slice(&[0, 0]);
    }
    o
}

/// The host command that imports the file at `path` (`importmesh`, or `importcloud` for a point
/// cloud), its arguments with the import's options (level, offset, unit or factor, link), and
/// what to say.
pub fn import_args(path: &str, bytes: &[u8], a: &Value) -> Result<(&'static str, Value, String), String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let name = a["name"].as_str().unwrap_or(path);
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    if ext == "las" || ext == "laz" {
        let points = cloud::read_las(bytes)?;
        let msg = format!("{file}: {} points", points.len());
        let mut cmd = json!({ "name": name, "points": points });
        for k in ["level", "factor", "link"] {
            if !a[k].is_null() {
                cmd[k] = a[k].clone();
            }
        }
        return Ok(("importcloud", cmd, msg));
    }
    let (format, objs) = match ext.as_str() {
        "stl" => ("STL", read::read_stl(bytes)?),
        "obj" => ("OBJ", read::read_obj(bytes)?),
        "glb" => ("glTF", metres(scene::read_glb_objects(bytes)?)),
        "usdz" | "usda" => ("USD", metres(scene::read_usd_objects(bytes, path)?)),
        "fbx" => ("FBX", metres(scene::read_fbx_objects(bytes)?)),
        "stp" | "step" => ("STEP", metres(step_read::read_step(bytes)?)),
        "sat" => (
            "SAT",
            metres(bimopen_acis::read_sat(&String::from_utf8_lossy(bytes))?.into_iter().enumerate().map(|(i, t)| (format!("Lump {}", i + 1), t)).collect()),
        ),
        _ => return Err(format!("not a mesh file: {path}")),
    };
    let scene = matches!(ext.as_str(), "glb" | "usdz" | "usda" | "fbx");
    let tris: usize = objs.iter().map(|o| o.1.len()).sum();
    let mut cmd = json!({ "name": name, "format": format, "parts": objs });
    for k in ["level", "offset", "unit", "factor", "link"] {
        if !a[k].is_null() {
            cmd[k] = a[k].clone();
        }
    }
    // The unit the format gives when the import names none: metres for scenes, else millimetres.
    if a["unit"].is_null() && a["factor"].is_null() {
        cmd["unit"] = json!(if scene { "m" } else { "mm" });
    }
    Ok(("importmesh", cmd, format!("{file}: {} objects, {tris} triangles", objs.len())))
}

type Objects = Vec<(String, Vec<[[f64; 3]; 3]>)>;

fn metres(o: Vec<(String, Vec<[bimopen_geom::V3; 3]>)>) -> Objects {
    o.into_iter().map(|(n, t)| (n, t.into_iter().map(|t| t.map(|p| [p.x, p.y, p.z])).collect())).collect()
}

/// ACIS SAT: the parts as one body, a lump per part, in millimetres.
pub fn sat(parts: &[Part]) -> Vec<u8> {
    use bimopen_geom::V3;
    let lumps: Vec<Vec<[V3; 3]>> =
        parts.iter().map(|p| p.tris.iter().map(|t| t.map(|v| V3::new(v[0] * 1000.0, v[1] * 1000.0, v[2] * 1000.0))).collect()).collect();
    bimopen_acis::body(&lumps).to_sat_string().into_bytes()
}
