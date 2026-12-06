// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Import maps: CAD colour number to line weight (pen), and SHX font to TrueType; text files of `key value` lines.

use std::collections::BTreeMap;

/// The maps an import applies.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportMaps {
    /// Colour number (1–255) to pen (1–16).
    pub weights: BTreeMap<u16, u8>,
    /// SHX font file (lower case, no extension) to TrueType font file.
    pub fonts: BTreeMap<String, String>,
}

impl Default for ImportMaps {
    fn default() -> Self {
        let weights = (1..=255u16).map(|c| (c, if c <= 7 { c as u8 } else { 1 + (c % 16) as u8 })).collect();
        let fonts = [
            ("txt", "arial.ttf"),
            ("simplex", "arial.ttf"),
            ("romans", "arial.ttf"),
            ("romand", "arial.ttf"),
            ("monotxt", "cour.ttf"),
            ("isocp", "isocpeur.ttf"),
            ("complex", "times.ttf"),
            ("italic", "ariali.ttf"),
        ]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
        ImportMaps { weights, fonts }
    }
}

fn key(font: &str) -> String {
    let f = font.rsplit(['/', '\\']).next().unwrap_or(font).to_lowercase();
    f.strip_suffix(".shx").unwrap_or(&f).to_string()
}

impl ImportMaps {
    /// The pen of a colour number.
    pub fn pen(&self, color: u16) -> Option<u8> {
        self.weights.get(&color).copied()
    }

    /// The TrueType font of an SHX font (a TrueType font maps to itself).
    pub fn font(&self, font: &str) -> Option<String> {
        if font.is_empty() {
            return None;
        }
        if !font.to_lowercase().ends_with(".shx") && font.contains('.') {
            return Some(font.to_string());
        }
        self.fonts.get(&key(font)).cloned()
    }

    /// The line-weight map as text (`colour pen` per line).
    pub fn weights_text(&self) -> String {
        self.weights.iter().map(|(c, p)| format!("{c} {p}\n")).collect()
    }

    /// The line-weight map read from text; bad lines are errors.
    pub fn set_weights_text(&mut self, t: &str) -> Result<(), String> {
        let mut m = BTreeMap::new();
        for (i, l) in t.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with(';')) {
            let w: Vec<&str> = l.split_whitespace().collect();
            let ok = (w.len() == 2)
                .then(|| Some((w[0].parse::<u16>().ok().filter(|c| (1..=255).contains(c))?, w[1].parse::<u8>().ok().filter(|p| (1..=16).contains(p))?)))
                .flatten();
            let (c, p) = ok.ok_or_else(|| format!("line {}: {l}", i + 1))?;
            m.insert(c, p);
        }
        self.weights = m;
        Ok(())
    }

    /// The font map as text (`shx ttf` per line).
    pub fn fonts_text(&self) -> String {
        self.fonts.iter().map(|(a, b)| format!("{a}.shx {b}\n")).collect()
    }

    /// The font map read from text.
    pub fn set_fonts_text(&mut self, t: &str) -> Result<(), String> {
        let mut m = BTreeMap::new();
        for (i, l) in t.lines().enumerate().filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with(';')) {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() != 2 {
                return Err(format!("line {}: {l}", i + 1));
            }
            m.insert(key(w[0]), w[1].to_string());
        }
        self.fonts = m;
        Ok(())
    }
}

static CURRENT: std::sync::RwLock<Option<ImportMaps>> = std::sync::RwLock::new(None);

/// The maps imports use now.
pub fn current() -> ImportMaps {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Sets the maps imports use.
pub fn set_current(m: ImportMaps) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(m);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_round_trip_and_resolve() {
        let mut m = ImportMaps::default();
        assert_eq!(m.pen(3), Some(3));
        assert_eq!(m.font("C:\\fonts\\ROMANS.SHX").as_deref(), Some("arial.ttf"));
        assert_eq!(m.font("verdana.ttf").as_deref(), Some("verdana.ttf"));
        m.set_weights_text("; c p\n1 5\n2 9\n").unwrap();
        assert_eq!((m.pen(1), m.pen(3)), (Some(5), None));
        assert!(m.set_weights_text("1 40").is_err());
        let t = m.fonts_text();
        m.set_fonts_text(&t).unwrap();
        assert_eq!(m.font("simplex").as_deref(), Some("arial.ttf"));
    }
}
