// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The point clouds the plugin imports (LAS, LAZ).

/// At most this many points of a cloud are shown.
pub const CLOUD_POINTS: usize = 50_000;

/// A cloud's points (as the file gives them) with their colours as 0xRRGGBB (-1: none), thinned to
/// [`CLOUD_POINTS`].
pub fn read_las(b: &[u8]) -> Result<Vec<[f64; 4]>, String> {
    let mut r = las::Reader::new(std::io::Cursor::new(b.to_vec())).map_err(|e| e.to_string())?;
    let n = r.header().number_of_points() as usize;
    let step = n.div_ceil(CLOUD_POINTS).max(1);
    let pd = r.read_points(n as u64).map_err(|e| e.to_string())?;
    pd.points()
        .step_by(step)
        .map(|p| p.map_err(|e| e.to_string()))
        .map(|p| {
            p.map(|p| [p.x, p.y, p.z, p.color.map_or(-1.0, |c| f64::from(u32::from(c.red >> 8) << 16 | u32::from(c.green >> 8) << 8 | u32::from(c.blue >> 8)))])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_las_cloud_is_read_with_its_colours() {
        let mut b = las::Builder::from((1, 2));
        b.point_format = las::point::Format::new(2).unwrap();
        let mut w = las::Writer::new(std::io::Cursor::new(Vec::new()), b.into_header().unwrap()).unwrap();
        for i in 0..10 {
            w.write_point(las::Point { x: i as f64, y: 0.0, z: 1.0, color: Some(las::Color::new(65535, 0, 0)), ..Default::default() }).unwrap();
        }
        let bytes = w.into_inner().unwrap().into_inner();
        let p = super::read_las(&bytes).unwrap();
        assert_eq!((p.len(), p[3]), (10, [3.0, 0.0, 1.0, f64::from(0xFF0000u32)]));
    }
}
