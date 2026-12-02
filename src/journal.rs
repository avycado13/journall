use gray_matter::Matter;
use gray_matter::engine::YAML;
use jiff::{Span, civil::Date};
use markdown::mdast::{Node, Root};
use markdown::{Constructs, ParseOptions};
use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Debug, serde::Serialize)]
pub struct Journal {
    pub title: String,
    pub github_repo: String,
    pub description: String,
    pub created_at: Date,

    #[serde(skip_serializing)]
    pub entries: Vec<Entry>,
}

#[derive(Debug)]
pub struct Entry {
    pub date: Date,
    pub title: String,
    pub content: Vec<Node>,
    pub images: Vec<Image>,
    pub time_spent: Span,
}

#[derive(Debug)]
pub struct Image {
    pub url: String,
    pub alt_text: String,
}

#[derive(Deserialize)]
struct FrontMatter {
    title: String,
    github_repo: String,
    description: String,
    created_at: Date,
}

impl Journal {
    pub fn parse_file<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let file_content = fs::read_to_string(path)?;
        Self::parse(&file_content)
    }

    pub fn save_file<P: AsRef<Path>>(&self, path: P) -> Result<(), Box<dyn std::error::Error>> {
        let markdown = self.journal_to_markdown()?;
        fs::write(path, markdown)?;
        Ok(())
    }

    pub fn parse(file_content: &str) -> Result<Self, Box<dyn std::error::Error>> {
        // Frontmatter parsing
        let matter = Matter::<YAML>::new();
        let result = matter.parse(file_content)?;
        let frontmatter: FrontMatter = result.data.ok_or("Missing front matter")?;

        let mut journal = Journal {
            title: frontmatter.title,
            github_repo: frontmatter.github_repo,
            description: frontmatter.description,
            created_at: frontmatter.created_at,
            entries: Vec::new(),
        };

        let options = &ParseOptions {
            constructs: Constructs {
                frontmatter: true,
                ..Constructs::default()
            },
            ..ParseOptions::default()
        };
        let tree = markdown::to_mdast(file_content, options).map_err(|err| err.to_string())?;

        let mut header = None;
        let mut previous_date = journal.created_at;
        let mut body = Vec::new();
        if let Some(children) = tree.children() {
            for node in children {
                if matches!(node, Node::Heading(heading) if heading.depth == 1) {
                    if let Some((date, title)) = header.take() {
                        let time_spent = extract_time_spent(&body)?;
                        let images = extract_images(&body)?;
                        journal.entries.push(Entry {
                            date,
                            title,
                            content: std::mem::take(&mut body),
                            images,
                            time_spent,
                        });
                    }
                    let parsed = parse_entry_header(&extract_text(node), previous_date)?;
                    previous_date = parsed.0;
                    header = Some(parsed);
                } else if header.is_some() {
                    body.push(node.clone());
                }
            }
        }
        if let Some((date, title)) = header {
            let time_spent = extract_time_spent(&body)?;
            let images = extract_images(&body)?;
            journal.entries.push(Entry {
                date,
                title,
                content: body,
                images,
                time_spent,
            });
        }
        Ok(journal)
    }

    pub fn journal_to_markdown(&self) -> Result<String, Box<dyn std::error::Error>> {
        let nodes = self.journal_to_nodes()?;
        let Node::Yaml(frontmatter) = &nodes[0] else {
            unreachable!("journal_to_nodes always starts with frontmatter")
        };
        let body = nodes_to_markdown(&nodes[1..])?;
        Ok(format!("---\n{}---\n\n{body}", frontmatter.value))
    }

    pub fn journal_to_nodes(&self) -> Result<Vec<Node>, Box<dyn std::error::Error>> {
        let mut ast: Vec<Node> = Vec::new();
        ast.push(Node::Yaml(markdown::mdast::Yaml {
            value: yaml_serde::to_string(self)?,
            position: None,
        }));
        for entry in self.entries.iter() {
            ast.extend(entry.entry_to_nodes()?);
        }
        Ok(ast)
    }

    pub fn add_entry(&mut self, entry: Entry) {
        self.entries.push(entry);
    }
}

impl Entry {
    /// Build an entry from the editor's Markdown body and validate its fields.
    pub fn from_markdown(
        date: &str,
        title: &str,
        body: &str,
        time_spent: &str,
    ) -> Result<Self, String> {
        let date = date
            .parse::<Date>()
            .map_err(|_| "Enter a valid date (YYYY-MM-DD)".to_string())?;
        if title.is_empty() || title.contains(['\n', '\r']) {
            return Err("Enter a single-line title".to_string());
        }
        let time_spent = if time_spent.is_empty() {
            Span::new()
        } else {
            parse_time_spent(time_spent)
                .map_err(|_| "Enter a valid duration (e.g. 2h 30m or 1.5 hours)".to_string())?
        };
        let tree = markdown::to_mdast(body, &ParseOptions::default())
            .map_err(|error| error.to_string())?;
        let content = tree.children().map_or(&[][..], Vec::as_slice).to_vec();
        if content
            .iter()
            .any(|node| matches!(node, Node::Heading(heading) if heading.depth == 1))
        {
            return Err(
                "Use ## or lower headings inside an entry; # starts a new entry".to_string(),
            );
        }
        // A time-spent label in the body would override the separate field on reload.
        if extract_time_spent(&content)
            .map_err(|error| error.to_string())?
            .fieldwise()
            != Span::new().fieldwise()
        {
            return Err(
                "Put time spent in the Time spent field, not in the entry body".to_string(),
            );
        }
        let images = extract_images(&content).map_err(|error| error.to_string())?;
        Ok(Self {
            date,
            title: title.to_string(),
            content,
            images,
            time_spent,
        })
    }

    pub fn add_image(&mut self, image: Image) {
        self.images.push(image);
    }
    pub fn entry_to_nodes(&self) -> Result<Vec<Node>, Box<dyn std::error::Error>> {
        let mut ast: Vec<Node> = Vec::new();
        ast.push(Node::Heading(markdown::mdast::Heading {
            children: vec![Node::Text(markdown::mdast::Text {
                value: format_entry_header(&self.date, &self.title),
                position: None,
            })],
            position: None,
            depth: 1,
        }));
        ast.extend(self.content.iter().cloned());
        // Parsed entries already contain their time-spent paragraph.
        let has_time_spent = self.content.iter().any(|node| {
            matches!(node, Node::Paragraph(paragraph) if paragraph.children.iter().any(|child| {
                matches!(child, Node::Strong(_))
                    && extract_text(child)
                        .trim()
                        .to_ascii_lowercase()
                        .starts_with("total time spent")
            }))
        });
        if !has_time_spent && self.time_spent.fieldwise() != Span::new().fieldwise() {
            ast.push(Node::Paragraph(markdown::mdast::Paragraph {
                children: vec![Node::Strong(markdown::mdast::Strong {
                    children: vec![Node::Text(markdown::mdast::Text {
                        value: format!("Total time spent: {:#}", self.time_spent),
                        position: None,
                    })],
                    position: None,
                })],
                position: None,
            }));
        }
        let existing_images = extract_images(&self.content)?;
        for image in &self.images {
            if existing_images
                .iter()
                .any(|existing| existing.url == image.url && existing.alt_text == image.alt_text)
            {
                continue;
            }
            ast.push(Node::Paragraph(markdown::mdast::Paragraph {
                children: vec![Node::Image(markdown::mdast::Image {
                    url: image.url.clone(),
                    alt: image.alt_text.clone(),
                    title: None,
                    position: None,
                })],
                position: None,
            }));
        }
        Ok(ast)
    }
}

pub fn nodes_to_markdown(nodes: &[Node]) -> Result<String, Box<dyn std::error::Error>> {
    let root = Node::Root(Root {
        children: nodes.to_vec(),
        position: None,
    });

    let md = mdast_util_to_markdown::to_markdown(&root).map_err(|e| e.to_string())?;

    Ok(md)
}
fn parse_entry_header(
    header: &str,
    previous_date: Date,
) -> Result<(Date, String), Box<dyn std::error::Error>> {
    if let Some((date_part, title_part)) = header.split_once(" - ") {
        let date = date_part.trim().parse::<Date>()?;
        return Ok((date, title_part.trim().to_string()));
    }

    if let Some((month_day, title)) = header.split_once(':') {
        let mut parts = month_day.split_whitespace();
        if let (Some(month), Some(day), None) = (parts.next(), parts.next(), parts.next()) {
            let month = match month.to_ascii_lowercase().as_str() {
                "jan" => 1,
                "feb" => 2,
                "mar" => 3,
                "apr" => 4,
                "may" => 5,
                "jun" => 6,
                "jul" => 7,
                "aug" => 8,
                "sep" => 9,
                "oct" => 10,
                "nov" => 11,
                "dec" => 12,
                _ => return Err(format!("Unknown month in entry heading: {header}").into()),
            };
            let day = day.parse::<i8>()?;
            let year = if previous_date.month() == 12 && month == 1 {
                previous_date
                    .year()
                    .checked_add(1)
                    .ok_or("Year out of range")?
            } else {
                previous_date.year()
            };
            let date = Date::new(year, month, day)?;
            return Ok((date, title.trim().to_string()));
        }
    }

    Err(format!("Unrecognized entry heading: {header}").into())
}

fn format_entry_header(date: &Date, title: &str) -> String {
    format!("{date} - {title}")
}
fn extract_text(node: &Node) -> String {
    let mut text = String::new();
    match node {
        Node::Text(t) => text.push_str(&t.value),
        Node::InlineCode(c) => text.push_str(&c.value),
        _ => {
            if let Some(children) = node.children() {
                for child in children {
                    text.push_str(&extract_text(child));
                }
            }
        }
    }
    text
}

fn extract_images(nodes: &[Node]) -> Result<Vec<Image>, Box<dyn std::error::Error>> {
    let mut images = Vec::new();
    for node in nodes {
        if let Node::Image(image) = node {
            images.push(Image {
                url: image.url.clone(),
                alt_text: image.alt.clone(),
            });
        }
        if let Some(children) = node.children() {
            images.extend(extract_images(children)?);
        }
    }
    Ok(images)
}

fn parse_time_spent(value: &str) -> Result<Span, String> {
    value
        .to_ascii_lowercase()
        .parse::<Span>()
        .map_err(|error| error.to_string())
}

fn extract_time_spent(nodes: &[Node]) -> Result<Span, Box<dyn std::error::Error>> {
    for node in nodes {
        let Node::Paragraph(paragraph) = node else {
            continue;
        };
        for (index, child) in paragraph.children.iter().enumerate() {
            let Node::Strong(_) = child else {
                continue;
            };
            let bold_text = extract_text(child);
            let bold_text = bold_text.trim();
            let label = "total time spent";
            let Some(prefix) = bold_text.get(..label.len()) else {
                continue;
            };
            if !prefix.eq_ignore_ascii_case(label) {
                continue;
            }
            let suffix = bold_text[label.len()..].trim();
            if !suffix.is_empty() && !suffix.starts_with(':') {
                continue;
            }
            let after_bold = paragraph.children[index + 1..]
                .iter()
                .map(extract_text)
                .collect::<String>();
            let value = format!("{}{}", suffix.trim_start_matches(':'), after_bold);
            let value = value.trim().trim_start_matches(':').trim();
            return Ok(parse_time_spent(&value)?);
        }
    }
    Ok(Span::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn parses_decimal_hours_in_journal_and_editor() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# Oct 5: Work\n\n**Total Time Spent: 1.5 Hour**\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(
            journal.entries[0].time_spent.fieldwise(),
            "1h 30m".parse::<Span>().unwrap().fieldwise()
        );
        assert_eq!(
            parse_time_spent("3 Hours").unwrap().fieldwise(),
            "3h".parse::<Span>().unwrap().fieldwise()
        );
        let entry = Entry::from_markdown("2026-06-01", "Work", "Notes", "0.5 hours").unwrap();
        assert_eq!(
            entry.time_spent.fieldwise(),
            "30m".parse::<Span>().unwrap().fieldwise()
        );
        assert_eq!(
            parse_time_spent("2h 30m").unwrap().fieldwise(),
            "2h 30m".parse::<Span>().unwrap().fieldwise()
        );
    }

    #[test]
    fn parses_quoted_frontmatter() {
        let input = "---\ntitle: \"avyduino\"\ngithub_repo: \"avycado13/avyduino\"\ndescription: \"an arduino but my way\"\ncreated_at: \"2026-10-04\"\n---\n\n# Oct 5: Started Project and Made Schematic\n";
        assert!(Journal::parse(input).is_ok());
    }

    #[test]
    fn creates_entry_from_editor_fields() {
        let entry = Entry::from_markdown(
            "2026-06-08",
            "A day",
            "Some **notes**.\n\n![photo](./photo.png)",
            "2h 30m",
        )
        .unwrap();
        assert_eq!(entry.date, date(2026, 6, 8));
        assert_eq!(entry.title, "A day");
        assert_eq!(entry.images[0].url, "./photo.png");
        assert_eq!(
            entry.time_spent.fieldwise(),
            "2h 30m".parse::<Span>().unwrap().fieldwise()
        );
        assert!(
            nodes_to_markdown(&entry.entry_to_nodes().unwrap())
                .unwrap()
                .contains("**notes**")
        );
    }

    #[test]
    fn editor_rejects_invalid_fields_and_entry_headings() {
        assert!(Entry::from_markdown("bad", "Title", "Body", "").is_err());
        assert!(Entry::from_markdown("2026-06-08", "", "Body", "").is_err());
        assert!(Entry::from_markdown("2026-06-08", "Title", "Body", "bad").is_err());
        assert!(Entry::from_markdown("2026-06-08", "Title", "# Another entry", "").is_err());
    }

    #[test]
    fn parses_time_spent_from_each_entry_body() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\n**Total time spent:** 2h 30m\n\nOther **bold** text.\n\n# 2026-06-09 - Second\n\n**Total time spent**: 45m\n\n# 2026-06-10 - Third\n\nNo time recorded.\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(
            journal.entries[0].time_spent.fieldwise(),
            "2h 30m".parse::<Span>().unwrap().fieldwise()
        );
        assert_eq!(
            journal.entries[1].time_spent.fieldwise(),
            "45m".parse::<Span>().unwrap().fieldwise()
        );
        assert_eq!(
            journal.entries[2].time_spent.fieldwise(),
            Span::new().fieldwise()
        );
        assert!(
            nodes_to_markdown(&journal.entries[0].content)
                .unwrap()
                .contains("**Total time spent:** 2h 30m")
        );
    }

    #[test]
    fn parses_time_spent_inside_bold_text() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\n**Total time spent: 2h**\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(
            journal.entries[0].time_spent.fieldwise(),
            "2h".parse::<Span>().unwrap().fieldwise()
        );
    }

    #[test]
    fn serializes_time_spent_without_duplicating_existing_content() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\nNote.\n";
        let mut journal = Journal::parse(input).unwrap();
        journal.entries[0].time_spent = "2h 30m".parse().unwrap();
        let markdown = journal.journal_to_markdown().unwrap();
        assert!(markdown.contains("**Total time spent: 2h 30m**"));
        let reparsed = Journal::parse(&markdown).unwrap();
        assert_eq!(
            reparsed.entries[0].time_spent.fieldwise(),
            journal.entries[0].time_spent.fieldwise()
        );
        assert_eq!(
            reparsed
                .journal_to_markdown()
                .unwrap()
                .matches("Total time spent")
                .count(),
            1
        );
    }

    #[test]
    fn invalid_time_spent_fails_to_parse() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\n**Total time spent:** not a duration\n";
        assert!(Journal::parse(input).is_err());
    }

    #[test]
    fn parses_images_in_each_entry_body() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\n![diagram](https://example.com/diagram.png)\n\n- ![nested](https://example.com/nested.jpg)\n\n# 2026-06-09 - Second\n\n![screenshot](https://example.com/screenshot.png)\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.entries[0].images.len(), 2);
        assert_eq!(journal.entries[0].images[0].alt_text, "diagram");
        assert_eq!(
            journal.entries[0].images[0].url.as_str(),
            "https://example.com/diagram.png"
        );
        assert_eq!(journal.entries[0].images[1].alt_text, "nested");
        assert_eq!(journal.entries[1].images.len(), 1);
        assert_eq!(journal.entries[1].images[0].alt_text, "screenshot");
    }

    #[test]
    fn relative_image_url_is_preserved() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\n![local](./image.png)\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.entries[0].images[0].url, "./image.png");
        assert_eq!(
            journal
                .journal_to_markdown()
                .unwrap()
                .matches("![local]")
                .count(),
            1
        );
    }

    #[test]
    fn parse_entries_preserves_mixed_markdown_bodies() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\nA **bold** paragraph.\n\n- a list\n- another item\n\n```rust\nlet x = 1;\n```\n\n# 2026-06-09 - Second\n\n![diagram](https://example.com/diagram.png)\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.entries.len(), 2);
        assert_eq!(journal.entries[0].title, "First");
        let first = nodes_to_markdown(&journal.entries[0].content).unwrap();
        let second = nodes_to_markdown(&journal.entries[1].content).unwrap();
        assert!(first.contains("**bold**"));
        assert!(first.contains("a list"));
        assert!(first.contains("let x = 1;"));
        assert!(!first.contains("diagram"));
        assert!(second.contains("![diagram](https://example.com/diagram.png)"));
    }

    #[test]
    fn journal_to_nodes_includes_entry_body() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First\n\nA **bold** paragraph.\n\n- a list\n";
        let journal = Journal::parse(input).unwrap();
        let nodes = journal.journal_to_nodes().unwrap();
        assert!(matches!(nodes[0], Node::Yaml(_)));
        assert!(matches!(nodes[1], Node::Heading(_)));
        assert!(nodes.iter().any(|node| matches!(node, Node::Paragraph(_))));
        assert!(nodes.iter().any(|node| matches!(node, Node::List(_))));
    }

    #[test]
    fn parse_requires_valid_frontmatter() {
        for input in [
            "# 2026-06-08 - Entry\n",
            "---\ntitle: Journal\n---\n\n# 2026-06-08 - Entry\n",
            "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: invalid\n---\n",
        ] {
            assert!(
                Journal::parse(input).is_err(),
                "accepted invalid input: {input}"
            );
        }
    }

    #[test]
    fn parse_ignores_content_before_first_entry_and_keeps_empty_entries() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\nIntro paragraph.\n\n# 2026-06-08 - First\n# 2026-06-09 - Second\n\nBody text.\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.created_at, date(2026, 6, 1));
        assert_eq!(journal.entries.len(), 2);
        assert!(journal.entries[0].content.is_empty());
        let body = nodes_to_markdown(&journal.entries[1].content).unwrap();
        assert!(body.contains("Body text."));
        assert!(!body.contains("Intro paragraph."));
    }

    #[test]
    fn markdown_round_trip_preserves_metadata_entries_and_body() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# 2026-06-08 - First - milestone\n\nA **bold** paragraph.\n\n## Details\n\n- one\n- two\n\n# 2026-06-09 - Second\n\nFinal note.\n";
        let journal = Journal::parse(input).unwrap();
        let markdown = journal.journal_to_markdown().unwrap();
        let reparsed = Journal::parse(&markdown).unwrap();
        assert_eq!(reparsed.title, journal.title);
        assert_eq!(reparsed.github_repo, journal.github_repo);
        assert_eq!(reparsed.description, journal.description);
        assert_eq!(reparsed.created_at, journal.created_at);
        assert_eq!(reparsed.entries.len(), 2);
        for (before, after) in journal.entries.iter().zip(&reparsed.entries) {
            assert_eq!(after.date, before.date);
            assert_eq!(after.title, before.title);
            assert_eq!(
                nodes_to_markdown(&after.content).unwrap(),
                nodes_to_markdown(&before.content).unwrap()
            );
        }
    }

    #[test]
    fn invalid_entry_date_fails_to_parse_journal() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-06-01\n---\n\n# not-a-date - Entry\n";
        assert!(Journal::parse(input).is_err());
    }

    #[test]
    fn test_parse_entry_header_with_date() {
        let fallback = date(2026, 6, 1);
        let result = parse_entry_header("2026-06-08 - worked on project", fallback).unwrap();

        assert_eq!(result, (date(2026, 6, 8), "worked on project".to_string()));
    }

    #[test]
    fn test_parse_entry_header_legacy_date() {
        let previous = date(2026, 10, 4);
        let result = parse_entry_header("Oct 5: worked on project", previous).unwrap();
        assert_eq!(result, (date(2026, 10, 5), "worked on project".to_string()));
    }

    #[test]
    fn legacy_headings_round_trip_with_correct_dates() {
        let input = "---\ntitle: avyduino\ngithub_repo: avycado13/avyduino\ndescription: Notes\ncreated_at: 2026-10-04\n---\n\n# Oct 5: Started Project\n\n**Total Time Spent: 3 Hours**\n\n# Oct 13: Redid Layout\n\n**Total Time Spent: 1.5 Hour**\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.entries[0].date, date(2026, 10, 5));
        assert_eq!(journal.entries[1].date, date(2026, 10, 13));
        let reparsed = Journal::parse(&journal.journal_to_markdown().unwrap()).unwrap();
        assert_eq!(reparsed.entries[0].date, journal.entries[0].date);
        assert_eq!(reparsed.entries[1].date, journal.entries[1].date);
    }

    #[test]
    fn legacy_dates_roll_over_at_new_year() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-12-30\n---\n\n# Dec 31: Last day\n\n# Jan 1: New year\n";
        let journal = Journal::parse(input).unwrap();
        assert_eq!(journal.entries[0].date, date(2026, 12, 31));
        assert_eq!(journal.entries[1].date, date(2027, 1, 1));
    }

    #[test]
    fn unknown_entry_heading_fails_instead_of_using_today() {
        let input = "---\ntitle: Journal\ngithub_repo: example/repo\ndescription: Notes\ncreated_at: 2026-10-04\n---\n\n# worked on project\n";
        assert!(Journal::parse(input).is_err());
    }

    #[test]
    fn test_parse_entry_header_invalid_date() {
        let fallback = date(2026, 6, 1);
        let result = parse_entry_header("not-a-date - worked on project", fallback);

        assert!(result.is_err());
    }
}
