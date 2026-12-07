// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Delimited text («Export Schedule»): fields, delimiters and text qualifiers.

/// How text around a field is quoted in an exported schedule (“Text qualifier”).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Qualifier {
    /// Double quotation marks only where the text needs them (a delimiter, a quotation mark, a
    /// line break).
    #[default]
    WhenNeeded,
    /// Double quotation marks around every text.
    Double,
    /// Single quotation marks around every text.
    Single,
    /// No quotation marks.
    None,
}

/// «Export Schedule»: how a schedule becomes delimited text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextExport {
    /// “Field delimiter”: tab, space, comma or semicolon.
    pub delimiter: char,
    /// How texts are quoted.
    pub qualifier: Qualifier,
    /// “Export column headers”: as formatted (the title and every heading row) or
    /// only the column headings.
    pub all_headings: bool,
    /// «Export group headers, footers and blank lines».
    pub group_rows: bool,
}

impl Default for TextExport {
    /// Semicolons, what Italian spreadsheets expect, with everything the schedule shows.
    fn default() -> Self {
        Self { delimiter: ';', qualifier: Qualifier::WhenNeeded, all_headings: true, group_rows: true }
    }
}

impl TextExport {
    /// A field quoted as the qualifier says.
    pub fn field(&self, s: &str) -> String {
        let quote = |q: char| format!("{q}{}{q}", s.replace(q, &format!("{q}{q}")));
        match self.qualifier {
            Qualifier::WhenNeeded if s.contains([self.delimiter, '"', '\n']) => quote('"'),
            Qualifier::WhenNeeded | Qualifier::None => s.to_string(),
            Qualifier::Double => quote('"'),
            Qualifier::Single => quote('\''),
        }
    }
    /// A line of fields.
    pub fn line<'a>(&self, cells: impl Iterator<Item = &'a String>) -> String {
        cells.map(|c| self.field(c)).collect::<Vec<_>>().join(&self.delimiter.to_string()) + "\n"
    }
}

impl TextExport {
    /// Rows of fields as delimited text.
    pub fn text(&self, rows: &[Vec<String>]) -> String {
        rows.iter().map(|r| self.line(r.iter())).collect()
    }
}
