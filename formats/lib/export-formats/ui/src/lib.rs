// SPDX-FileCopyrightText: 2026 Antonio Sanna <atsanna@antoniosanna.dev>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! "Print ➤ Batch Print…": a job of projects in order, the view/sheet set to print of each,
//! the order, and the log of the last run.

use bimopen_i18n::k;
use bimopen_ui_egui::dialog_look::Button;
use bimopen_ui_egui::element_tool::ElementTool;
use bimopen_ui_egui::files::FileKind;
use bimopen_ui_egui::{BimApp, Tool, column_layout, field, row, t};
use egui::RichText;
use std::any::Any;

/// The window's state: open, the job and the last log.
#[derive(Default)]
pub struct BatchUi {
    /// The window is open.
    pub open: bool,
    /// The projects of the job, in order: name and bytes.
    pub job: Vec<(String, Vec<u8>)>,
    /// The row selected.
    pub selected: Option<usize>,
    /// "View/sheet set" of each project (empty: its sheets).
    pub set: String,
    /// "Reverse print order".
    pub reverse: bool,
    /// The log of the last run.
    pub log: String,
}

fn state(app: &mut BimApp) -> &mut BatchUi {
    app.tool_state_mut()
}

/// Opens "Batch Print".
pub fn open_batch(app: &mut BimApp) {
    state(app).open = true;
}

fn add(app: &mut BimApp) {
    // The web hands the bytes; the desktop a path, once its dialog answers.
    let got = if let Some(pick) = &app.services.pick_open {
        pick(FileKind::ProjectData)
    } else if let Some(pick) = &app.services.pick_open_path {
        pick(FileKind::ProjectData).and_then(|p| std::fs::read(&p).ok().map(|b| (p, b)))
    } else {
        return;
    };
    match got {
        Some((name, bytes)) => {
            let name = std::path::Path::new(&name).file_name().and_then(|n| n.to_str()).unwrap_or(&name).to_string();
            state(app).job.push((name, bytes));
        }
        None => app.when_answered(add),
    }
}

/// Prints the job, delivers each PDF and the log.
fn run(app: &mut BimApp) {
    let (job, set, reverse) = {
        let s = state(app);
        (s.job.clone(), s.set.clone(), s.reverse)
    };
    let folder = match &app.services.pick_folder {
        Some(pick) => match pick() {
            Some(f) => Some(f),
            // The desktop's dialog answers later.
            None => return app.when_answered(run),
        },
        None => None,
    };
    let at = |name: &str| match &folder {
        Some(f) => std::path::Path::new(f).join(name).to_string_lossy().into_owned(),
        None => name.to_string(),
    };
    let mut log = String::new();
    for p in bimopen_export_formats_logic::batch::print(&job, &set, reverse) {
        if let (Ok((name, bytes)), Some(d)) = (p.pdf, &app.services.deliver)
            && let Err(e) = d(&at(&name), bytes)
        {
            log.push_str(&format!("{name}: {e}\n"));
        }
        log.push_str(&p.log);
        log.push('\n');
    }
    if let Some(d) = &app.services.deliver {
        let _ = d(&at("batchprint.log"), log.clone().into_bytes());
    }
    app.session.log.push(t("Stampa in serie terminata"));
    state(app).log = log;
}

fn window(app: &mut BimApp, ctx: &egui::Context) {
    if !state(app).open {
        return;
    }
    let mut open = true;
    let mut act = None;
    let buttons = [Button::primary(t("Stampa")).enabled(!state(app).job.is_empty()), Button::cancel(t("Chiudi"))];
    let (_, answer) = bimopen_ui_egui::dialog_place::dialog(t("Stampa in serie"), egui::Id::new("batch-print"))
        .min_size(egui::vec2(480.0, 0.0))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show_with(ctx, &buttons, |ui| {
            let s = state(app);
            ui.with_layout(column_layout(), |ui| {
                ui.label(RichText::new(t("Progetti del lavoro")).strong());
                // A list of fixed height: the window keeps its size as projects come and go.
                egui::ScrollArea::vertical().min_scrolled_height(120.0).max_height(120.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (i, (name, _)) in s.job.iter().enumerate() {
                        if ui.selectable_label(s.selected == Some(i), format!("{}. {name}", i + 1)).clicked() {
                            s.selected = Some(i);
                        }
                    }
                    if s.job.is_empty() {
                        ui.label(RichText::new(t("Nessun progetto: aggiungine uno")).weak());
                    }
                });
                row(ui, |ui| {
                    if ui.button(t("Aggiungi…")).clicked() {
                        act = Some(0);
                    }
                    let sel = s.selected.filter(|i| *i < s.job.len());
                    if ui.add_enabled(sel.is_some(), egui::Button::new(t("Rimuovi"))).clicked() {
                        act = Some(1);
                    }
                    if ui.add_enabled(sel.is_some_and(|i| i > 0), egui::Button::new(t("Su"))).clicked() {
                        act = Some(2);
                    }
                    if ui.add_enabled(sel.is_some_and(|i| i + 1 < s.job.len()), egui::Button::new(t("Giù"))).clicked() {
                        act = Some(3);
                    }
                });
                field(ui, t("Insieme di viste/tavole:"), |ui| ui.add(egui::TextEdit::singleline(&mut s.set).hint_text(t("Tutte le tavole"))));
                ui.checkbox(&mut s.reverse, t("Inverti ordine di stampa"));
                ui.label(RichText::new(t("Ogni progetto con le sue impostazioni di stampa, in un PDF")).weak());
                if !s.log.is_empty() {
                    ui.label(RichText::new(t("Registro")).strong());
                    ui.label(RichText::new(s.log.as_str()).monospace());
                }
            });
        });
    let s = state(app);
    let sel = s.selected.filter(|i| *i < s.job.len());
    match (act, sel) {
        (Some(0), _) => add(app),
        (Some(1), Some(i)) => {
            s.job.remove(i);
            s.selected = None;
        }
        (Some(2), Some(i)) if i > 0 => {
            s.job.swap(i, i - 1);
            s.selected = Some(i - 1);
        }
        (Some(3), Some(i)) if i + 1 < s.job.len() => {
            s.job.swap(i, i + 1);
            s.selected = Some(i + 1);
        }
        _ => {}
    }
    match answer.button {
        Some(0) => run(app),
        Some(_) => state(app).open = false,
        None => {}
    }
    if !open {
        state(app).open = false;
    }
}

/// The plugin's interface: only its window.
pub struct BatchTool;

impl ElementTool for BatchTool {
    fn tools(&self) -> &'static [Tool] {
        &[]
    }
    fn new_state(&self) -> Box<dyn Any + Send> {
        Box::new(BatchUi::default())
    }
    fn start_command(&self, app: &mut BimApp, id: &str) -> bool {
        (id == "batchprintui").then(|| open_batch(app)).is_some()
    }
    fn windows(&self, app: &mut BimApp, ctx: &egui::Context) {
        window(app, ctx);
    }
}

/// Puts "Batch Print…" on the Print page.
pub fn register_globals() {
    bimopen_ui_egui::file_panel::register_print_entry(bimopen_ui_egui::file_panel::ExportEntry {
        label: k("Stampa in serie…"),
        tip: k("Stampa in PDF più progetti in fila, ognuno con le sue impostazioni di stampa, con un registro"),
        disabled_tip: k("Stampa in PDF più progetti in fila, ognuno con le sue impostazioni di stampa, con un registro"),
        enabled: |_| true,
        run: open_batch,
    });
}

/// The plugin's tool (its window).
pub fn tools() -> &'static [&'static dyn ElementTool] {
    &[&BatchTool]
}

/// Registers the plugin on the application.
pub fn register(app: &mut BimApp) {
    register_globals();
    app.register_tool(&BatchTool);
}
