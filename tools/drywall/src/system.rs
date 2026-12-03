// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The system of a drywall wall type: frames, insulation and board layers per side, and the
//! generic catalogue of systems (indicative values, "not tested").


use serde::{Deserialize, Serialize};

/// How the frames stand across the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrameKind {
    /// One frame.
    #[default]
    Single,
    /// Two frames on one track, the second shifted half a spacing.
    Staggered,
    /// Two frames side by side.
    Double,
    /// Three frames, a board in the middle.
    Triple,
}

impl FrameKind {
    /// The number of frames.
    pub fn count(self) -> usize {
        match self {
            FrameKind::Single => 1,
            FrameKind::Triple => 3,
            _ => 2,
        }
    }
}

/// Where the stud pattern starts along the wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Justify {
    /// From the start.
    #[default]
    Start,
    /// Centred.
    Centre,
    /// From the end.
    End,
}

/// The side of the wall a board layer is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    /// Side A (the exterior side of the wall line).
    A,
    /// Side B.
    B,
}

/// A board layer of one side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardLayer {
    /// Its side.
    pub side: Side,
    /// Board type (GKB, GKI, GKF, GKFI, …).
    pub board: String,
    /// Thickness (mm).
    pub t: f64,
    /// Width (mm).
    pub w: f64,
    /// Length (mm).
    pub len: f64,
}

/// The system of a drywall wall type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrywallSpec {
    /// Catalogue category key (Partition, Counter-wall, Lining, Shaft).
    pub category: String,
    /// System code ("T2 · single 2+2").
    pub code: String,
    /// Frames.
    pub frame: FrameKind,
    /// Stud profile width (mm: 50, 75, 100).
    pub prof: f64,
    /// Stud spacing (mm: 600, 400, 300).
    pub spacing: f64,
    /// Pattern justification.
    pub just: Justify,
    /// Gap between frames (mm).
    pub gap: f64,
    /// UA profiles at the door jambs (else doubled C).
    pub jamb_ua: bool,
    /// Wool thickness (mm; 0: air).
    pub wool: f64,
    /// Wool density (kg/m³).
    pub density: f64,
    /// Board layers, side A first, each side from the frame outwards.
    pub layers: Vec<BoardLayer>,
    /// The board layer the elevation shows at fine detail (JS `S.show`: "A1".."B2"; empty: outermost of A).
    #[serde(default)]
    pub show: String,
}

/// Board weights (kg/m² at 12.5 mm).
pub fn board_kg(board: &str) -> f64 {
    match board {
        "GKB" => 8.5,
        "GKI" => 9.0,
        "GKF" => 10.0,
        "GKFI" => 10.5,
        "Acoustic" => 12.0,
        "High hardness" => 12.5,
        _ => 9.0,
    }
}

fn mk(category: &str, code: &str, frame: FrameKind, prof: f64, a: usize, b: usize, board: &str) -> DrywallSpec {
    let l = |side| BoardLayer { side, board: board.to_string(), t: 12.5, w: 1200.0, len: 2700.0 };
    let layers = std::iter::repeat_n(l(Side::A), a).chain(std::iter::repeat_n(l(Side::B), b)).collect();
    DrywallSpec {
        category: category.into(),
        code: code.into(),
        frame,
        prof,
        spacing: 600.0,
        just: Justify::Start,
        gap: 10.0,
        jamb_ua: true,
        wool: 60.0,
        density: 40.0,
        layers,
        show: String::new(),
    }
}

/// The generic catalogue (indicative, "not tested").
pub fn systems() -> Vec<DrywallSpec> {
    use FrameKind::*;
    vec![
        mk("Partition", "T1 · single 1+1", Single, 75.0, 1, 1, "GKB"),
        mk("Partition", "T2 · single 2+2", Single, 75.0, 2, 2, "GKB"),
        mk("Partition", "T2F · single 2+2 fire", Single, 75.0, 2, 2, "GKF"),
        mk("Partition", "T3 · single 3+3", Single, 100.0, 3, 3, "GKF"),
        mk("Partition", "TS · staggered 2+2", Staggered, 50.0, 2, 2, "Acoustic"),
        mk("Partition", "TD · double 2+2", Double, 50.0, 2, 2, "GKB"),
        mk("Partition", "TT · triple (middle board)", Triple, 50.0, 2, 2, "GKB"),
        mk("Counter-wall", "C1 · free-standing 2 layers", Single, 50.0, 2, 0, "GKB"),
        mk("Counter-wall", "C2 · bracketed 1 layer", Single, 50.0, 1, 0, "GKI"),
        mk("Lining", "P1 · lining on profiles 1 layer", Single, 50.0, 1, 0, "GKB"),
        mk("Shaft", "S1 · shaft 2 layers one side", Single, 75.0, 2, 0, "GKF"),
    ]
}
