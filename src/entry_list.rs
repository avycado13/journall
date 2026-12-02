use eframe::egui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::journal::{Entry, nodes_to_markdown};

/// Displays journal entries with their Markdown bodies and recorded time.
#[derive(Default)]
pub struct EntryList {
    markdown_cache: CommonMarkCache,
}

impl EntryList {
    pub fn show(&mut self, ui: &mut egui::Ui, entries: &[Entry]) {
        ui.heading("Entries");
        if entries.is_empty() {
            ui.label("No entries yet. Write your first entry above.");
            return;
        }

        for (index, entry) in entries.iter().enumerate() {
            ui.push_id(index, |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading(&entry.title);
                    ui.label(entry.date.to_string());
                    match entry_body_markdown(entry) {
                        Ok(body) if !body.trim().is_empty() => {
                            CommonMarkViewer::new().show(ui, &mut self.markdown_cache, &body);
                        }
                        Ok(_) => {}
                        Err(error) => {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                format!("Could not display entry: {error}"),
                            );
                        }
                    }
                });
            });
            ui.add_space(8.0);
        }
    }
}

// Use the same serialization as saving a journal, so time spent and any
// separately added images appear without duplicating those already in the body.
fn entry_body_markdown(entry: &Entry) -> Result<String, Box<dyn std::error::Error>> {
    let nodes = entry.entry_to_nodes()?;
    nodes_to_markdown(&nodes[1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_body_and_time_spent_without_repeating_title() {
        let entry = Entry::from_markdown("2026-06-08", "A day", "Some **notes**.", "2h").unwrap();
        let body = entry_body_markdown(&entry).unwrap();
        assert!(body.contains("Some **notes**."));
        assert!(body.contains("Total time spent: 2h"));
        assert!(!body.contains("A day"));
    }

    #[test]
    fn empty_entry_has_empty_body() {
        let entry = Entry::from_markdown("2026-06-08", "A day", "", "").unwrap();
        assert!(entry_body_markdown(&entry).unwrap().trim().is_empty());
    }
}
