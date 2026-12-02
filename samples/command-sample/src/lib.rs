// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! The smallest command plugin: `count` reads the project's elements, offers a text file with
//! their number and queues an engine command; the host test runs it.

wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

use bimopen::plugin::document;
use exports::bimopen::plugin::command::Guest;

struct Sample;

fn count() -> usize {
    document::query("elements", "{}").map(|s| s.matches("\"id\"").count()).unwrap_or(0)
}

impl Guest for Sample {
    fn manifest() -> String {
        r#"{"panel":{"label":"Sample"},"commands":[
            {"id":"count","label":"Count","tip":"Counts the elements","place":"export","ok":"Count","dialog":[{"key":"name","label":"Name","kind":"text","default":"count.txt"},{"key":"all","label":"All","kind":"bool","default":true}]},
            {"id":"sample-mode","label":"Sample mode","tip":"Opens the sample mode","place":"ribbon:Masse e sito","mode":"sample"},
            {"id":"sample-end","label":"End sample","tip":"Ends the sample mode","ends_mode":true}],
          "modes":[{"id":"sample","label":"Sample mode","panels":[{"label":"Sample","commands":["count","sample-end"]}]}]}"#
            .into()
    }
    fn run(id: String, args: String) -> Result<String, String> {
        match id.as_str() {
            "count" => {
                let n = count();
                document::save_file("count.txt", format!("{n}\n").as_bytes());
                document::run("deselect", &args);
                Ok(format!("{n} elements"))
            }
            "sample-mode" | "sample-end" => Ok(id),
            _ => Err(format!("unknown command {id}")),
        }
    }
    fn preview(_id: String, _args: String) -> String {
        format!("{} elements", count())
    }
}

export!(Sample);
