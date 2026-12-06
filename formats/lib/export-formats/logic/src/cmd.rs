// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! `batchprint {"files":[…],"set":…,"out":…,"reverse":…}`: "Batch Print" from disk.

use bimopen_engine::Session;
use bimopen_engine::cmd::{CommandInfo, CommandSet, Outcome, arg_str};
use bimopen_engine::{EngineError, Result};
use serde_json::Value;

bimopen_engine::cmds! {
    /// The export formats' commands.
    pub const COMMANDS;

    "batchprint" ["stampainserie"] "batchprint {\"files\":[…],\"out\":…}" "Stampa in PDF i progetti di un lavoro, ognuno con le sue impostazioni di stampa, e ne scrive il registro";
}

/// The export formats' command set.
pub struct Commands;

impl CommandSet for Commands {
    fn commands(&self) -> &'static [CommandInfo] {
        COMMANDS
    }
    fn positional(&self, _cmd: &str, _t: &[String]) -> Option<Result<Value>> {
        None
    }
    fn execute(&self, _s: &mut Session, command: &str, _name: &str, a: &Value) -> Option<Result<Outcome>> {
        (command == "batchprint").then(|| {
            let files: Vec<String> =
                a.get("files").and_then(Value::as_array).map(|v| v.iter().filter_map(|f| f.as_str().map(String::from)).collect()).unwrap_or_default();
            if files.is_empty() {
                return Err(EngineError::Args(bimopen_i18n::tr("nessun progetto nel lavoro").into()));
            }
            let out = std::path::PathBuf::from(arg_str(a, "out").unwrap_or("."));
            let job: Vec<(String, Vec<u8>)> = files.iter().map(|f| (f.clone(), std::fs::read(f).unwrap_or_default())).collect();
            let done = crate::batch::print(&job, arg_str(a, "set").unwrap_or(""), a.get("reverse").and_then(Value::as_bool).unwrap_or(false));
            let mut log = String::new();
            for p in &done {
                if let Ok((name, bytes)) = &p.pdf {
                    std::fs::write(out.join(name), bytes).map_err(|e| EngineError::Args(e.to_string()))?;
                }
                log.push_str(&p.log);
                log.push('\n');
            }
            std::fs::write(out.join("batchprint.log"), &log).map_err(|e| EngineError::Args(e.to_string()))?;
            let ok = done.iter().filter(|p| p.pdf.is_ok()).count();
            Ok(Outcome::msg(bimopen_i18n::trf("Stampa in serie: {ok} di {n} progetti stampati", &[("ok", &ok), ("n", &done.len())])))
        })
    }
    fn schema(&self, command: &str) -> Option<(&'static str, &'static str)> {
        (command == "batchprint").then_some((
            "Batch Print: print each project file to a PDF with its own print settings, in order, and write batchprint.log",
            r#"{"type":"object","properties":{"files":{"type":"array","items":{"type":"string"}},"set":{"type":"string","description":"A view/sheet set of each project, else its sheets"},"out":{"type":"string","description":"Folder of the PDFs and the log"},"reverse":{"type":"boolean"}},"required":["files"]}"#,
        ))
    }
    fn outside_undo(&self, _s: &Session, command: &str, _a: &Value) -> bool {
        command == "batchprint"
    }
}
