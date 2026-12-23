<!-- SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev> -->
<!-- SPDX-License-Identifier: MIT -->

# Command sample

The smallest command plugin for BIMopen, to copy when you write your own. It counts the elements of
the project, saves the number to a file, and opens a small mode of its own in the ribbon.

## What it does

| Command | Where | What it shows |
|---|---|---|
| **Count** | **File**, **Export** | a dialog, a preview line, a query, a file to save |
| **Sample mode** | **Massing & site** tab, **Sample** panel | a command that opens a mode |
| **End sample** | the mode's panel | a command that closes it |

## Use it

1. Click **File**, then **Export**, then **Count**.
2. The dialog shows a **Name**, an **All** box, and a line such as "120 elements".
3. Press **Count** and choose where to save `count.txt`. The selection is cleared too.
4. In the **Massing & site** tab click **Sample mode**. Its panel has **Count** and **End sample**.

**Name** and **All** are there to show two kinds of field: the command does not read them.

## A plugin is a folder

```text
command-sample/
  plugin.json            who it is
  command-sample.wasm    what it does
  lang/en.ftl            its texts, one file per language
```

Icons and other assets, if any, go in the same folder. The `.wasm` file is named after the `id`.

### `plugin.json`

Six short fields and a description; see [the file](plugin.json).

| Field | Meaning |
|---|---|
| `id` | letters, digits, `-` and `_` |
| `api` | the version of the plugin interface it is built for; it must be the program's, now 0.4 |
| `world` | `command` for commands; left out, the plugin adds elements; `both` for one that does both |
| `name`, `description` | shown in the **Add-In Manager**, translated by the files in `lang/` |
| `version`, `license` | the plugin's own version and licence |

## The exports

A command plugin exports two functions that do the work, `run` and `preview`, and a `manifest` that
lists its commands. The interface is a WIT file, `plugin.wit`, and `wit-bindgen` turns it into a Rust
trait:

```rust
wit_bindgen::generate!({ path: "../../crates/plugin/api/wit", world: "command-plugin" });

impl Guest for Sample {
    fn manifest() -> String { /* the commands, as JSON */ }
    fn run(id: String, args: String) -> Result<String, String> { /* do it */ }
    fn preview(id: String, args: String) -> String { /* say what it would do */ }
}

export!(Sample);
```

**`run`** does the work. It receives the command's `id` and the dialog's values as JSON, and returns
a message for the status line, or an error.

**`preview`** returns the line the dialog shows before the command runs. It should only read.

**`manifest`** gives, for each command, an `id`, a `label`, a `tip`, a `place`, and a `dialog` if it
has one, with `ok` as the label of its button.

| `place` | The button is |
|---|---|
| `export` | in **File**, **Export** |
| `ribbon:<tab>` | in a panel of that tab, named by the manifest's `panel` |
| `item-after:<command>` | next to one of the program's commands |
| `selection` | in the contextual tab, for what is selected |
| `context:<category>` | in the contextual tab, while an element of that category is selected |

A tab is named by its key in the program, which is Italian: `ribbon:Masse e sito` is **Massing &
site**. A dialog field has a `key`, a `label`, a `kind` (`text`, `bool`, `number`, `choice` and
others) and a `default`. A command's `mode` opens one of the manifest's `modes`; `ends_mode` closes
it.

## What it can ask

The `document` interface is the plugin's way to the open project. The sample uses three functions:

| Function | What it does |
|---|---|
| `query(what, args)` | reads the project, as JSON: `elements`, `levels`, `selection`, `params`, `views` and more |
| `run(command, args)` | runs one of the program's commands |
| `save_file(name, bytes)` | offers a file to the user |

There are also `read_file` and `write_file` for the files the project uses, `fetch` for a web address
or a local file, and `keep_file` and `kept_files` for downloads. What `run`, `save_file` and
`write_file` ask is carried out after the command returns, in order, as one step of undo.

## Build it

You need Rust with the WebAssembly target:

```sh
rustup target add wasm32-wasip2
cargo build --release --target wasm32-wasip2
```

`Cargo.toml` asks for a `cdylib` and depends only on `wit-bindgen`. The path to the interface points
into BIMopen's source tree, so the sample builds from there. Then make the plugin's folder. Rust
writes the file with an underscore, so rename it:

```sh
mkdir -p out/command-sample
cp plugin.json out/command-sample/
cp -r lang out/command-sample/
cp target/wasm32-wasip2/release/command_sample.wasm out/command-sample/command-sample.wasm
```

## Install it

Zip the `command-sample` folder. In the **Add-Ins** tab open the **Add-In Manager** and choose
**Install from file…**. The commands work at once.

Or copy the folder into one of the plugin folders and press **Reload** in the **Add-In Manager**:

- `~/.local/share/bimopen/plugins`, or `%APPDATA%\BIMopen\plugins` on Windows;
- `plugins` beside the program;
- a folder named in the environment variable `BIMOPEN_PLUGINS`, handy while you develop.

The **Add-In Manager** says whether the plugin is loaded, and can disable or remove it.

## Limits

- The count is a text search for `"id"` in the answer: enough for an example, not a way to read JSON.
- The labels of the commands are in English only; `lang/` holds the plugin's name and description.

## In the code

| File | Content |
|---|---|
| `plugin.json`, `Cargo.toml` | the plugin's identity and its build |
| `src/lib.rs` | the whole plugin, in some 40 lines |
| `lang/` | its name and description in 15 languages |

## Licence

MIT, unlike the other plugins of BIMopen: copy it, change it and give your plugin the licence you
want, closed source included. Keep the notice in [LICENSE](LICENSE) with what you copy.
