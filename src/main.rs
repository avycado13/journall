use eframe::egui;
use journall::entry_editor::EntryEditor;
use journall::journal::Entry;

pub struct JournallApp {
    editor: EntryEditor,
    entries: Vec<Entry>,
}

impl JournallApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            editor: EntryEditor::default(),
            entries: Vec::new(),
        }
    }
}

impl eframe::App for JournallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Journall");
                ui.separator();
                if let Some(entry) = self.editor.show(ui) {
                    self.entries.push(entry);
                }
                if !self.entries.is_empty() {
                    ui.separator();
                    ui.heading("Entries");
                    for entry in &self.entries {
                        ui.label(format!("{} — {}", entry.date, entry.title));
                    }
                }
            });
        });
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
