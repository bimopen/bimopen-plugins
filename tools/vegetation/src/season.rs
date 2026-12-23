// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Seasonal state of a species from the project date and hemisphere.

use serde::Deserialize;

#[derive(Deserialize, Clone, Debug)]
pub struct Flower { pub form: String, pub color: String, pub from: u8, pub to: u8 }
#[derive(Deserialize, Clone, Debug)]
pub struct Fruit { pub form: String, pub color: String, pub size_cm: f64, pub set: u8, pub ripe: u8, pub drop: u8 }
#[derive(Deserialize, Clone, Debug)]
pub struct Species {
    pub name: String, pub category: String, pub habit: String,
    pub height: Option<f64>, pub crown: Option<f64>,
    pub leaf: String, pub leaf_habit: String, pub bark: String,
    pub flower: Option<Flower>, pub fruit: Option<Fruit>,
    /// A type of another species (an old olive, a clipped cypress): its form, at its own size.
    #[serde(default)] pub base: Option<String>,
    /// Such a type's own leaf greens (the old olive's).
    #[serde(default)] pub leaf_colour: Option<String>,
    #[serde(default)] pub leaf_colour_2: Option<String>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Foliage { Bare, Budding, Full, Autumn }
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum FruitState { None, Unripe, Ripe }

pub fn species() -> Vec<Species> {
    serde_json::from_str(include_str!("species.json")).expect("species.json")
}

/// Month as seen by the northern-hemisphere tables (south shifted by six months).
pub fn month_north(month: u8, latitude: f64) -> u8 {
    if latitude < 0.0 { (month + 5) % 12 + 1 } else { month }
}

/// True when `m` lies in the cyclic range `a..=b`.
fn within(m: u8, a: u8, b: u8) -> bool { if a <= b { (a..=b).contains(&m) } else { m >= a || m <= b } }

pub fn foliage(s: &Species, m: u8) -> Foliage {
    if s.leaf_habit != "deciduous" { return Foliage::Full; }
    match m { 12 | 1 | 2 => Foliage::Bare, 3 | 4 => Foliage::Budding, 10 | 11 => Foliage::Autumn, _ => Foliage::Full }
}

pub fn flowering(s: &Species, m: u8) -> bool { s.flower.as_ref().is_some_and(|f| within(m, f.from, f.to)) }

pub fn fruit(s: &Species, m: u8) -> FruitState {
    let Some(f) = &s.fruit else { return FruitState::None };
    if within(m, f.ripe, f.drop) { FruitState::Ripe }
    else if within(m, f.set, f.ripe) { FruitState::Unripe }
    else { FruitState::None }
}

/// Seasonal state of the vegetation on a day of year at a latitude (seasonState).
#[derive(Debug, Clone)]
pub struct SeasonState { pub leaf: f64, pub autumn: f64, pub young: f64, pub name: &'static str, pub d: f64, pub amp: f64, pub month: u8 }

pub fn season_state(lat: f64, doy: f64) -> SeasonState {
    let d = if lat < 0.0 { (doy + 182.0) % 365.0 } else { doy };
    let amp = ((lat.abs() - 12.0) / 22.0).clamp(0.0, 1.0);
    let (mut leaf, mut autumn, mut young) =
        if d < 75.0 || d > 335.0 { (0.0, 1.0, 0.0) }
        else if d < 135.0 { ((d - 75.0) / 60.0, 0.0, 1.0 - (d - 75.0) / 60.0) }
        else if d < 255.0 { (1.0, 0.0, 0.0) }
        else { (1.0 - ((d - 292.0) / 43.0).max(0.0), ((d - 255.0) / 60.0).min(1.0), 0.0) };
    leaf = 1.0 - (1.0 - leaf) * amp;
    autumn *= amp;
    young *= amp;
    let name = if d < 75.0 || d > 335.0 { "winter" } else if d < 160.0 { "spring" } else if d < 255.0 { "summer" } else { "autumn" };
    let month = (((d - 1.0) / 30.42).floor() as i64 + 1).min(12) as u8;
    SeasonState { leaf, autumn, young, name: if amp < 0.2 { "tropical" } else { name }, d, amp, month }
}

/// Day of the year, 1 = 1 January.
pub fn day_of_year(y: i32, m: u8, d: u8) -> f64 {
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let cum = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    (cum[(m.clamp(1, 12) - 1) as usize] + d as i32 + if leap && m > 2 { 1 } else { 0 }) as f64
}

/// The bounce (uBounce) of a species: 1 for narrow crowns and columnar conifers, else 0.
pub fn bounce_of(sp: &Species) -> f32 {
    if sp.habit == "narrow" || (sp.habit == "columnar" && sp.category == "conifer") { 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn get(n: &str) -> Species { species().into_iter().find(|s| s.name == n).unwrap() }
    #[test]
    fn eighty_presets() {
        // 80 species and 3 types of them (old and young olive, clipped cypress).
        assert_eq!(species().iter().filter(|s| s.base.is_none()).count(), 80);
        assert_eq!(species().iter().filter(|s| s.base.is_some()).count(), 3);
    }
    #[test]
    fn manifest_offers_every_variety() {
        let m: serde_json::Value = serde_json::from_str(&crate::manifest::manifest()).unwrap();
        let n = |k: &str| m["presets"][k].as_array().map_or(0, |l| l.len());
        assert_eq!((n("lawn"), n("road"), n("path"), n("parking"), n("parking-area")), (8, 4, 5, 5, 2));
        assert_eq!(m["defaults"]["lawn"]["density"], 140.0);
        assert_eq!(m["defaults"]["lawn"]["blade_height"], 0.16);
        assert!(m["instance"]["lawn"]["season"].is_object() && m["instance"]["hedge"]["season_mode"].is_object());
    }
    #[test]
    fn oak_cycle_and_south() {
        let oak = get("English oak");
        assert_eq!(foliage(&oak, 1), Foliage::Bare);
        assert_eq!(foliage(&oak, month_north(7, -34.0)), Foliage::Bare);
        assert_eq!(fruit(&oak, 9), FruitState::Ripe);
        assert_eq!(fruit(&oak, 7), FruitState::Unripe);
    }
    #[test]
    fn orange_wraps_year() {
        let o = get("Orange tree");
        assert_eq!(fruit(&o, 2), FruitState::Ripe);
        assert!(flowering(&o, 3) && !flowering(&o, 8));
        assert_eq!(foliage(&o, 1), Foliage::Full);
    }
}
