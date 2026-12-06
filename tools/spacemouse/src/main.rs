// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The 3D mouse companion: reads a six-axis HID device and sends each motion to the window's
//! MCP server (`BIMOPEN_MCP`, default 127.0.0.1:7968) as `navinput`.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

/// Vendors of six-axis devices.
const VENDORS: [u16; 2] = [0x256f, 0x046d];
/// A full deflection, in device counts.
const FULL: f64 = 350.0;

/// The motion of a report: translation and rotation, each axis between -1 and 1. Report 1
/// carries the translation (or all six axes), report 2 the rotation.
pub fn decode(report: &[u8], last: &mut [f64; 6]) -> bool {
    let axis = |i: usize| -> f64 { (i16::from_le_bytes([report[1 + 2 * i], report[2 + 2 * i]]) as f64 / FULL).clamp(-1.0, 1.0) };
    match (report.first(), report.len()) {
        (Some(1), n) if n >= 13 => (0..6).for_each(|i| last[i] = axis(i)),
        (Some(1), n) if n >= 7 => (0..3).for_each(|i| last[i] = axis(i)),
        (Some(2), n) if n >= 7 => (0..3).for_each(|i| last[3 + i] = axis(i)),
        _ => return false,
    }
    true
}

/// The `navinput` request of a motion: the device's y goes into the screen, z down.
pub fn request(id: u64, m: &[f64; 6]) -> String {
    let args = serde_json::json!({ "t": [m[0], -m[2], -m[1]], "r": [m[3], m[5], m[4]] });
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "run", "arguments": { "command": "navinput", "args": args } } })
        .to_string()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let addr = std::env::var("BIMOPEN_MCP").unwrap_or_else(|_| "127.0.0.1:7968".into());
    let api = hidapi::HidApi::new()?;
    let info = api.device_list().find(|d| VENDORS.contains(&d.vendor_id())).ok_or("no six-axis device found")?;
    let dev = info.open_device(&api)?;
    let stream = TcpStream::connect(&addr)?;
    let mut out = stream.try_clone()?;
    let mut back = BufReader::new(stream);
    let (mut buf, mut m, mut id) = ([0u8; 64], [0.0; 6], 0u64);
    loop {
        let n = dev.read_timeout(&mut buf, 50)?;
        if n > 0 && decode(&buf[..n], &mut m) && m.iter().any(|v| v.abs() > 0.02) {
            id += 1;
            writeln!(out, "{}", request(id, &m))?;
            let mut line = String::new();
            back.read_line(&mut line)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_decode_and_become_navinput_requests() {
        let mut m = [0.0; 6];
        // Report 1: x = 350 (full right), y = 0, z = -175.
        assert!(decode(&[1, 0x5e, 0x01, 0, 0, 0x51, 0xff], &mut m));
        assert_eq!((m[0], m[2]), (1.0, -0.5));
        // Report 2: rotation about z = 175.
        assert!(decode(&[2, 0, 0, 0, 0, 0xaf, 0x00], &mut m));
        assert_eq!(m[5], 0.5);
        let r: serde_json::Value = serde_json::from_str(&request(7, &m)).unwrap();
        assert_eq!(r["params"]["arguments"]["command"], "navinput");
        assert_eq!(r["params"]["arguments"]["args"]["r"][1], 0.5);
    }
}
