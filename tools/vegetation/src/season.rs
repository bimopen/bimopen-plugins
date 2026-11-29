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

#[cfg(test)]
mod tests {
    use super::*;
    fn get(n: &str) -> Species { species().into_iter().find(|s| s.name == n).unwrap() }
    #[test]
    fn eighty_presets() { assert_eq!(species().len(), 80); }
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
