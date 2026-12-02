use std::path::PathBuf;

use eframe::egui;
use journall::entry_editor::EntryEditor;
use journall::entry_list::EntryList;
use journall::journal::Journal;

pub struct JournallApp {
    editor: EntryEditor,
    journal: Option<Journal>,
    entry_list: EntryList,
    project_path: Option<PathBuf>,
    open_error: Option<String>,
    save_error: Option<String>,
}

impl JournallApp {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            editor: EntryEditor::default(),
            entry_list: EntryList::default(),
            journal: None,
            project_path: None,
            open_error: None,
            save_error: None,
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
                if self.journal.is_none() {
                    ui.heading("Open a journal to get started");
                    if ui.button("Open journal…").clicked() {
                        self.open_error = None;
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Markdown", &["md", "markdown"])
                            .pick_file()
                        {
                            match Journal::parse_file(&path) {
                                Ok(journal) => {
                                    self.entry_list.set_entries(&journal.entries);
                                    self.journal = Some(journal);
                                    self.project_path = Some(path);
                                    self.open_error = None;
                                }
                                Err(error) => {
                                    self.open_error =
                                        Some(format!("Failed to open {}: {error}", path.display()));
                                }
                            }
                        }
                    }
                    if let Some(error) = &self.open_error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                    return;
                }

                let journal = self.journal.as_mut().expect("checked above");
                ui.label(&journal.title);
                if let Some(path) = &self.project_path {
                    ui.label(path.display().to_string());
                    if ui.button("Save").clicked() {
                        self.save_error =
                            journal.save_file(path).err().map(|error| error.to_string());
                    }
                }
                if let Some(error) = &self.save_error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
                ui.separator();
                if let Some(entry) = self.editor.show(ui) {
                    self.entry_list.push_entry(&entry);
                    journal.add_entry(entry);
                }
                ui.separator();
                self.entry_list.show(ui, &journal.entries);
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
