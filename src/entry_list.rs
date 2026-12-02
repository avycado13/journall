use eframe::egui;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

use crate::journal::{Entry, nodes_to_markdown};

/// Displays journal entries with their Markdown bodies and recorded time.
#[derive(Default)]
pub struct EntryList {
    markdown_cache: CommonMarkCache,
    bodies: Vec<Result<String, String>>,
}

impl EntryList {
    pub fn set_entries(&mut self, entries: &[Entry]) {
        self.bodies = entries.iter().map(cached_body).collect();
    }

    pub fn push_entry(&mut self, entry: &Entry) {
        self.bodies.push(cached_body(entry));
    }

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
                    match self.bodies.get(index) {
                        Some(Ok(body)) if !body.trim().is_empty() => {
                            CommonMarkViewer::new().show(ui, &mut self.markdown_cache, body);
                        }
                        Some(Ok(_)) => {}
                        Some(Err(error)) => {
                            ui.colored_label(
                                ui.visuals().error_fg_color,
                                format!("Could not display entry: {error}"),
                            );
                        }
                        None => {
                            ui.colored_label(ui.visuals().error_fg_color, "Entry cache missing");
                        }
                    }
                });
            });
            ui.add_space(8.0);
        }
    }
}

fn cached_body(entry: &Entry) -> Result<String, String> {
    entry_body_markdown(entry).map_err(|error| error.to_string())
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
    fn cache_is_rebuilt_on_load_and_extended_on_add() {
        let first = Entry::from_markdown("2026-06-08", "First", "First body", "1h").unwrap();
        let second = Entry::from_markdown("2026-06-09", "Second", "Second body", "").unwrap();
        let mut list = EntryList::default();
        list.set_entries(&[first]);
        assert!(list.bodies[0].as_ref().unwrap().contains("First body"));
        list.push_entry(&second);
        assert_eq!(list.bodies.len(), 2);
        assert!(list.bodies[1].as_ref().unwrap().contains("Second body"));
        list.set_entries(&[second]);
        assert_eq!(list.bodies.len(), 1);
        assert!(list.bodies[0].as_ref().unwrap().contains("Second body"));
    }

    #[test]
    fn empty_entry_has_empty_body() {
        let entry = Entry::from_markdown("2026-06-08", "A day", "", "").unwrap();
        assert!(entry_body_markdown(&entry).unwrap().trim().is_empty());
    }
}
