// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! STEP physical files (ISO 10303-21), as IFC uses them: an index of the DATA section built in
//! one pass over the bytes, and each entity's arguments read when asked for. The file's bytes
//! are the only copy of its data, so a large file costs its size plus a few bytes per entity.

use std::collections::HashMap;

/// A catalogue key (the reader's errors), marked for the translation scan; the caller translates.
const fn k(key: &'static str) -> &'static str {
    key
}

/// A value of a STEP entity's argument list.
#[derive(Clone, Debug, PartialEq)]
/// A reference to an entity (`#12`).
pub enum Arg {
    /// A reference to an entity (`#12`).
    Ref(u64),
    /// A string.
    Str(String),
    /// A number.
    Num(f64),
    /// An enumeration value (`.T.`).
    Enum(String),
    /// A list.
    List(Vec<Arg>),
    /// A typed value, as `IFCLENGTHMEASURE(2.5)`.
    Typed(String, Box<Arg>),
    /// No value (`$` or `*`).
    Null,
}

impl Arg {
    /// The entity referred to.
    pub fn as_ref(&self) -> Option<u64> {
        match self {
            Arg::Ref(r) => Some(*r),
            _ => None,
        }
    }
    /// The number.
    pub fn num(&self) -> Option<f64> {
        match self {
            Arg::Num(n) => Some(*n),
            Arg::Typed(_, a) => a.num(),
            _ => None,
        }
    }
    /// The string (decoded).
    pub fn text(&self) -> Option<String> {
        match self {
            Arg::Str(s) => Some(s.clone()),
            Arg::Typed(_, a) => a.text(),
            _ => None,
        }
    }
    /// The list (empty for anything else).
    pub fn list(&self) -> &[Arg] {
        match self {
            Arg::List(l) => l,
            _ => &[],
        }
    }
    /// An enumeration's value (`.T.` is `T`), or a boolean.
    pub fn enum_is(&self, v: &str) -> bool {
        matches!(self, Arg::Enum(e) if e.eq_ignore_ascii_case(v))
    }
    /// The numbers of a list.
    pub fn nums(&self) -> Vec<f64> {
        self.list().iter().filter_map(Arg::num).collect()
    }
    /// The references of a list.
    pub fn refs(&self) -> Vec<u64> {
        self.list().iter().filter_map(Arg::as_ref).collect()
    }
}

/// Decodes a STEP string: doubled quotes, and the escapes for UTF-16 and Latin-1 characters.
fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('\\') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        if let Some(t) = tail.strip_prefix("\\X2\\") {
            let end = t.find("\\X0\\").unwrap_or(t.len());
            let units: Vec<u16> = t.as_bytes()[..end].chunks(4).filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
            out.push_str(&String::from_utf16_lossy(&units));
            rest = t.get(end + 4..).unwrap_or("");
        } else if let Some(t) = tail.strip_prefix("\\X\\") {
            if let Some(c) = t.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(c as char);
            }
            rest = t.get(2..).unwrap_or("");
        } else if let Some(t) = tail.strip_prefix("\\S\\") {
            if let Some(c) = t.chars().next() {
                out.push(char::from_u32(c as u32 + 128).unwrap_or(c));
                rest = &t[c.len_utf8()..];
            } else {
                rest = "";
            }
        } else {
            out.push('\\');
            rest = &tail[1..];
        }
    }
    out.push_str(rest);
    out
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    /// How many lists deep the parser is.
    depth: u32,
}

/// Lists nested deeper than this are not IFC: the entity is not read.
const MAX_DEPTH: u32 = 64;

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() {
            if self.b[self.i].is_ascii_whitespace() {
                self.i += 1;
            } else if self.b[self.i..].starts_with(b"/*") {
                self.i = self.b[self.i..].windows(2).position(|w| w == b"*/").map(|p| self.i + p + 2).unwrap_or(self.b.len());
            } else {
                break;
            }
        }
    }
    fn arg(&mut self) -> Option<Arg> {
        self.ws();
        let c = *self.b.get(self.i)?;
        match c {
            b'$' | b'*' => {
                self.i += 1;
                Some(Arg::Null)
            }
            b'#' => {
                self.i += 1;
                let s = self.i;
                while self.i < self.b.len() && self.b[self.i].is_ascii_digit() {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok().map(Arg::Ref)
            }
            b'\'' => {
                self.i += 1;
                let mut bytes = Vec::new();
                while self.i < self.b.len() {
                    if self.b[self.i] == b'\'' {
                        if self.b.get(self.i + 1) == Some(&b'\'') {
                            bytes.push(b'\'');
                            self.i += 2;
                            continue;
                        }
                        self.i += 1;
                        break;
                    }
                    bytes.push(self.b[self.i]);
                    self.i += 1;
                }
                Some(Arg::Str(decode(&String::from_utf8_lossy(&bytes))))
            }
            b'.' => {
                self.i += 1;
                let s = self.i;
                while self.i < self.b.len() && self.b[self.i] != b'.' {
                    self.i += 1;
                }
                let e = String::from_utf8_lossy(&self.b[s..self.i]).to_string();
                self.i += 1;
                Some(Arg::Enum(e))
            }
            b'(' => {
                self.i += 1;
                Some(Arg::List(self.args()?))
            }
            c if c.is_ascii_digit() || c == b'-' || c == b'+' => {
                let s = self.i;
                self.i += 1;
                while self.i < self.b.len() && (self.b[self.i].is_ascii_digit() || matches!(self.b[self.i], b'.' | b'E' | b'e' | b'-' | b'+')) {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok().map(Arg::Num)
            }
            c if c.is_ascii_alphabetic() => {
                let s = self.i;
                while self.i < self.b.len() && (self.b[self.i].is_ascii_alphanumeric() || self.b[self.i] == b'_') {
                    self.i += 1;
                }
                let name = String::from_utf8_lossy(&self.b[s..self.i]).to_uppercase();
                self.ws();
                if self.b.get(self.i) == Some(&b'(') {
                    self.i += 1;
                    let inner = self.args()?;
                    Some(Arg::Typed(name, Box::new(inner.into_iter().next().unwrap_or(Arg::Null))))
                } else {
                    Some(Arg::Enum(name))
                }
            }
            _ => None,
        }
    }
    /// The arguments up to the closing parenthesis (which is consumed).
    fn args(&mut self) -> Option<Vec<Arg>> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let mut out = Vec::new();
        loop {
            self.ws();
            match self.b.get(self.i)? {
                b')' => {
                    self.i += 1;
                    self.depth -= 1;
                    return Some(out);
                }
                b',' => self.i += 1,
                _ => out.push(self.arg()?),
            }
        }
    }
}

/// The DATA section of a STEP file: each entity's class and where its arguments start.
pub struct Step<'a> {
    b: &'a [u8],
    classes: Vec<String>,
    /// (id, offset just after the opening parenthesis, class), by id.
    ents: Vec<(u64, u32, u16)>,
    /// When the ids are dense: the position in `ents` of each id, plus one (0: none).
    dense: Vec<u32>,
}

impl<'a> Step<'a> {
    /// Indexes a file. Fails when it has no DATA section, or is too large to index (4 GB).
    pub fn index(b: &'a [u8]) -> Result<Step<'a>, String> {
        let start = b.windows(5).position(|w| w == b"DATA;").ok_or_else(|| k("file IFC non valido: manca la sezione DATA").to_string())?;
        if b.len() > u32::MAX as usize {
            return Err(k("file IFC troppo grande").to_string());
        }
        let mut classes: Vec<String> = Vec::new();
        let mut class_of: HashMap<&[u8], u16> = HashMap::new();
        let mut ents = Vec::new();
        let mut p = Parser { b, i: start + 5, depth: 0 };
        let skip_statement = |i: usize| -> usize {
            let mut quoted = false;
            let mut j = i;
            while j < b.len() {
                match b[j] {
                    b'\'' => quoted = !quoted,
                    b';' if !quoted => return j + 1,
                    _ => {}
                }
                j += 1;
            }
            b.len()
        };
        loop {
            p.ws();
            if p.i >= b.len() || b[p.i..].starts_with(b"ENDSEC") {
                break;
            }
            if b[p.i] != b'#' {
                p.i = skip_statement(p.i);
                continue;
            }
            p.i += 1;
            let s = p.i;
            while p.i < b.len() && b[p.i].is_ascii_digit() {
                p.i += 1;
            }
            let id: Option<u64> = std::str::from_utf8(&b[s..p.i]).ok().and_then(|t| t.parse().ok());
            p.ws();
            if b.get(p.i) != Some(&b'=') {
                p.i = skip_statement(p.i);
                continue;
            }
            p.i += 1;
            p.ws();
            let s = p.i;
            while p.i < b.len() && (b[p.i].is_ascii_alphanumeric() || b[p.i] == b'_') {
                p.i += 1;
            }
            let name = &b[s..p.i];
            p.ws();
            // A complex instance, `(IFCA() IFCB())`, has no class name: left out.
            if let (Some(id), false, Some(b'(')) = (id, name.is_empty(), b.get(p.i)) {
                let class = match class_of.get(name) {
                    Some(c) => *c,
                    None => {
                        // IFC has about a thousand classes; more names than an index holds is
                        // not an IFC file.
                        if classes.len() >= u16::MAX as usize {
                            return Err(k("file IFC non valido: troppe classi").to_string());
                        }
                        let c = classes.len() as u16;
                        classes.push(String::from_utf8_lossy(name).to_uppercase());
                        class_of.insert(name, c);
                        c
                    }
                };
                ents.push((id, (p.i + 1) as u32, class));
            }
            p.i = skip_statement(p.i);
        }
        ents.sort_unstable_by_key(|e| e.0);
        ents.dedup_by_key(|e| e.0);
        let max = ents.last().map(|e| e.0).unwrap_or(0);
        let dense = if max < 4 * ents.len() as u64 + 1024 {
            let mut d = vec![0u32; max as usize + 1];
            for (k, e) in ents.iter().enumerate() {
                d[e.0 as usize] = k as u32 + 1;
            }
            d
        } else {
            Vec::new()
        };
        Ok(Step { b, classes, ents, dense })
    }

    fn slot(&self, id: u64) -> Option<usize> {
        if !self.dense.is_empty() {
            return self.dense.get(id as usize).filter(|k| **k > 0).map(|k| *k as usize - 1);
        }
        self.ents.binary_search_by_key(&id, |e| e.0).ok()
    }

    /// How many entities the file has.
    pub fn len(&self) -> usize {
        self.ents.len()
    }

    /// Whether it has no entities.
    pub fn is_empty(&self) -> bool {
        self.ents.is_empty()
    }

    /// An entity's class (upper case, as `IFCWALL`).
    pub fn class(&self, id: u64) -> Option<&str> {
        self.slot(id).map(|k| self.classes[self.ents[k].2 as usize].as_str())
    }

    /// An entity's class and arguments.
    pub fn get(&self, id: u64) -> Option<(&str, Vec<Arg>)> {
        let k = self.slot(id)?;
        let (_, at, class) = self.ents[k];
        let args = Parser { b: self.b, i: at as usize, depth: 0 }.args()?;
        Some((self.classes[class as usize].as_str(), args))
    }

    /// Every entity, by id, with its class.
    pub fn ids(&self) -> impl Iterator<Item = (u64, &str)> + '_ {
        self.ents.iter().map(|(id, _, c)| (*id, self.classes[*c as usize].as_str()))
    }

    /// The entities of a class, by id.
    pub fn of_class<'s>(&'s self, class: &str) -> impl Iterator<Item = u64> + 's {
        let c = self.classes.iter().position(|x| x == class);
        self.ents.iter().filter(move |e| Some(e.2 as usize) == c).map(|e| e.0)
    }

    /// The `n`-th argument of an entity when it is a reference, read without parsing the others.
    pub fn ref_arg(&self, id: u64, n: usize) -> Option<u64> {
        let k = self.slot(id)?;
        let b = self.b;
        let mut i = self.ents[k].1 as usize;
        let (mut depth, mut arg, mut quoted) = (0usize, 0usize, false);
        while i < b.len() {
            let c = b[i];
            if quoted {
                quoted = c != b'\'';
            } else {
                match c {
                    b'\'' => quoted = true,
                    b'(' => depth += 1,
                    b')' if depth == 0 => return None,
                    b')' => depth -= 1,
                    b',' if depth == 0 => {
                        arg += 1;
                        if arg > n {
                            return None;
                        }
                    }
                    b'#' if depth == 0 && arg == n => {
                        let s = i + 1;
                        let mut e = s;
                        while e < b.len() && b[e].is_ascii_digit() {
                            e += 1;
                        }
                        return std::str::from_utf8(&b[s..e]).ok()?.parse().ok();
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        None
    }
}

/// A STEP string literal (the inverse of the reader's decoding).
pub fn encode(s: &str) -> String {
    use std::fmt::Write;
    let mut o = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => o.push_str("''"),
            '\\' => o.push_str("\\\\"),
            c if c.is_ascii() && !c.is_ascii_control() => o.push(c),
            c => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    let _ = write!(o, "\\X2\\{u:04X}\\X0\\");
                }
            }
        }
    }
    o.push('\'');
    o
}

/// A 128-bit id as an IFC GlobalId: 22 characters of IFC's base-64.
pub fn guid(v: u128) -> String {
    const CHARS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
    let mut out = String::with_capacity(22);
    out.push(CHARS[(v >> 126) as usize & 0x3] as char);
    for i in (0..21).rev() {
        out.push(CHARS[(v >> (i * 6)) as usize & 0x3f] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_values() {
        let text = b"ISO-10303-21;\nDATA;\n#1=IFCX('a''b;',$,.T.,(1.,-2.5E1),#7,IFCLENGTHMEASURE(3.),'\\X2\\00E8\\X0\\');\n#7= IFCY ( #1 , ( #2 ) , #3 );\n#8=(IFCA() IFCB());\nENDSEC;";
        let s = Step::index(text).unwrap();
        let (c, a) = s.get(1).unwrap();
        assert_eq!(c, "IFCX");
        assert_eq!(a[0], Arg::Str("a'b;".into()));
        assert_eq!(a[1], Arg::Null);
        assert_eq!(a[2], Arg::Enum("T".into()));
        assert_eq!(a[3], Arg::List(vec![Arg::Num(1.0), Arg::Num(-25.0)]));
        assert_eq!(a[4], Arg::Ref(7));
        assert_eq!(a[5].num(), Some(3.0));
        assert_eq!(a[6], Arg::Str("è".into()));
        assert_eq!(s.class(7), Some("IFCY"));
        assert_eq!((s.ref_arg(7, 0), s.ref_arg(7, 1), s.ref_arg(7, 2), s.ref_arg(1, 4)), (Some(1), None, Some(3), Some(7)));
        assert_eq!(s.len(), 2);
        assert_eq!(s.of_class("IFCY").collect::<Vec<_>>(), vec![7]);
    }

    #[test]
    fn lists_nested_without_end_are_refused() {
        let text = format!("DATA;\n#1=IFCX({});\n#2=IFCY((((1.))));\nENDSEC;", "(".repeat(1_000_000));
        let s = Step::index(text.as_bytes()).unwrap();
        assert!(s.get(1).is_none());
        assert!(s.get(2).is_some());
    }
}
