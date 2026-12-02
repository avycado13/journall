use std::path::PathBuf;

use eframe::egui;
use journall::entry_editor::EntryEditor;
use journall::entry_list::EntryList;
use journall::journal::Entry;

pub struct JournallApp {
    editor: EntryEditor,
    entries: Vec<Entry>,
    entry_list: EntryList,
    initialized: bool,
    project_path: PathBuf,
}

impl JournallApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            editor: EntryEditor::default(),
            entry_list: EntryList::default(),
            entries: Vec::new(),
            project_path: PathBuf::new(),
            initialized: false,
        }
    }
}

impl eframe::App for JournallApp {
    // fn new(cc: &eframe::CreationContext<'_>) -> Self {}
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Journall");
                ui.separator();
                if let Some(entry) = self.editor.show(ui) {
                    self.entries.push(entry);
                }
                ui.separator();
                self.entry_list.show(ui, &self.entries);
            });
        });
    }
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.initialized {
            self.initialized = true;
        }
    }
}

fn main() -> eframe::Result {
    let native_options = eframe::NativeOptions::default();
    eframe::run_native(
        "Journall",
        native_options,
        Box::new(|cc| Ok(Box::new(JournallApp::new(cc)))),
    )
}
