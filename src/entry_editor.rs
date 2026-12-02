use eframe::egui;
use egui_extras::DatePickerButton;
use jiff::{Zoned, civil::Date};

use crate::journal::Entry;

/// Persistent form state for composing a journal entry.
pub struct EntryEditor {
    date: Date,
    title: String,
    body: String,
    time_spent: String,
    error: Option<String>,
}

impl Default for EntryEditor {
    fn default() -> Self {
        Self {
            date: Zoned::now().date(),
            title: String::new(),
            body: String::new(),
            time_spent: String::new(),
            error: None,
        }
    }
}

impl EntryEditor {
    /// Renders the form and returns a new entry when the user clicks Add entry.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Entry> {
        ui.heading("Write an entry");
        ui.label("Date (YYYY-MM-DD)");
        ui.add(DatePickerButton::new(&mut self.date));
        ui.label("Title");
        ui.add(egui::TextEdit::singleline(&mut self.title).desired_width(f32::INFINITY));
        ui.label("Entry (Markdown)");
        ui.add(
            egui::TextEdit::multiline(&mut self.body)
                .desired_rows(12)
                .desired_width(f32::INFINITY),
        );
        ui.label("Time spent (e.g. 2h 30m)");
        ui.text_edit_singleline(&mut self.time_spent);

        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }

        if ui.button("Add entry").clicked() {
            match Entry::from_markdown(
                &self.date.to_string(),
                self.title.trim(),
                &self.body,
                self.time_spent.trim(),
            ) {
                Ok(entry) => {
                    self.title.clear();
                    self.body.clear();
                    self.time_spent.clear();
                    self.error = None;
                    return Some(entry);
                }
                Err(error) => self.error = Some(error),
            }
        }
        None
    }
}
