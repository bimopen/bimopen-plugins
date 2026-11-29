// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Manifest JSON: kinds, commands and the species presets.

pub fn manifest() -> String {
    let mut m: serde_json::Value = serde_json::from_str(include_str!("manifest.json")).expect("manifest.json");
    m["presets"]["plant"] = serde_json::from_str(include_str!("species.json")).expect("species.json");
    m.to_string()
}
