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
        r#"{"commands":[{"id":"count","label":"Count","tip":"Counts the elements","place":"export","dialog":[{"key":"name","label":"Name","kind":"text","default":"count.txt"}]}]}"#.into()
    }
    fn run(id: String, args: String) -> Result<String, String> {
        if id != "count" {
            return Err(format!("unknown command {id}"));
        }
        let n = count();
        document::save_file("count.txt", format!("{n}\n").as_bytes());
        document::run("select", &args);
        Ok(format!("{n} elements"))
    }
    fn preview(_id: String, _args: String) -> String {
        format!("{} elements", count())
    }
}

export!(Sample);
