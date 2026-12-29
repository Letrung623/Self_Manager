use self_manager_core::notes::looks::{self, Look};
use self_manager_core::notes::{lines_and_code, without_images, Note, NoteItem};
use serde::Serialize;

const LISTED: usize = 50;
const LINES_SHOWN: usize = 100;
const LINE_CHARS: usize = 300;
const NOTE_CHARS: usize = 8000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListRow {
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub look: Option<&'static Look>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Heading,
    Done,
    Text,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub kind: LineKind,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoteWidget {
    pub id: String,
    pub title: String,
    pub lines: Vec<Line>,
    pub look: Option<&'static Look>,
}

fn known(color: Option<String>) -> Option<&'static Look> {
    color.and_then(|id| looks::find(&id))
}

pub fn list_rows(notes: Vec<NoteItem>) -> Vec<ListRow> {
    notes
        .into_iter()
        .take(LISTED)
        .map(|n| ListRow { id: n.id, title: n.title, snippet: n.snippet, look: known(n.color) })
        .collect()
}

fn line(raw: &str) -> Line {
    let words = raw.trim_start();
    let indent = &raw[..raw.len() - words.len()];
    let heading = words.trim_start_matches('#');
    let level = words.len() - heading.len();
    let (kind, mark, rest) = if (1..=6).contains(&level) && heading.starts_with(' ') {
        (LineKind::Heading, "", heading.trim_start())
    } else if let Some(item) = ["- ", "* ", "+ "].iter().find_map(|m| words.strip_prefix(m)) {
        if let Some(todo) = item.strip_prefix("[ ] ") {
            (LineKind::Text, "☐ ", todo)
        } else if let Some(done) = item.strip_prefix("[x] ").or_else(|| item.strip_prefix("[X] ")) {
            (LineKind::Done, "☑ ", done)
        } else {
            (LineKind::Text, "• ", item)
        }
    } else {
        (LineKind::Text, "", words)
    };
    let text = format!("{indent}{mark}{}", without_images(&rest.replace("**", "").replace("~~", "")));
    Line { kind, text: cut(&text) }
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_CHARS).collect()
}

pub fn note_widget(note: Note) -> NoteWidget {
    let mut left = NOTE_CHARS;
    let lines = lines_and_code(note.body.trim())
        .take(LINES_SHOWN)
        .map(|(raw, code)| if code { Line { kind: LineKind::Text, text: cut(raw) } } else { line(raw) })
        .take_while(|l| {
            let fits = left > 0;
            left = left.saturating_sub(l.text.chars().count());
            fits
        })
        .collect();
    NoteWidget { id: note.id, title: note.title, lines, look: known(note.color) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widget(body: &str) -> Vec<(LineKind, String)> {
        let note = Note { id: "n".into(), title: "T".into(), body: body.into(), version: "v".into(), updated_at: 0, color: None };
        note_widget(note).lines.into_iter().map(|l| (l.kind, l.text)).collect()
    }

    #[test]
    fn a_note_is_shown_without_its_markdown() {
        let shown = widget("# Đi **chợ**\n\n- [ ] sữa\n  - [x] trứng\n- rau\n#thẻ\n![](images/ab.png)\n");
        let line = |kind, text: &str| (kind, text.to_string());
        assert_eq!(
            shown,
            [
                line(LineKind::Heading, "Đi chợ"),
                line(LineKind::Text, ""),
                line(LineKind::Text, "☐ sữa"),
                line(LineKind::Done, "  ☑ trứng"),
                line(LineKind::Text, "• rau"),
                line(LineKind::Text, "#thẻ"),
                line(LineKind::Text, "[ảnh]"),
            ]
        );
    }

    #[test]
    fn code_is_shown_as_it_was_written() {
        let text = |t: &str| (LineKind::Text, t.to_string());
        let heading = (LineKind::Heading, "Sau".to_string());
        assert_eq!(
            widget("```python\n# in ra\n    print(2**3)\n- [ ] x\n```\n# Sau"),
            [text("# in ra"), text("    print(2**3)"), text("- [ ] x"), heading]
        );
        assert_eq!(widget("a\n```\n# b\n- c"), [text("a"), text("# b"), text("- c")]);
    }

    #[test]
    fn a_note_brings_its_colour_and_an_unknown_one_shows_as_none() {
        let sent = |color: &str| {
            let note = Note { id: "n".into(), title: "T".into(), body: String::new(), version: "v".into(), updated_at: 0, color: Some(color.into()) };
            let item = NoteItem { id: "n".into(), title: "T".into(), snippet: String::new(), updated_at: 0, color: note.color.clone() };
            (note_widget(note).look, list_rows(vec![item])[0].look)
        };
        let night = looks::find("night");
        assert!(night.is_some());
        assert_eq!(sent("night"), (night, night));
        assert_eq!(sent("aurora"), (None, None));
    }

    #[test]
    fn a_long_note_is_cut_to_what_a_widget_can_carry() {
        assert_eq!(widget(&"a\n".repeat(500)).len(), LINES_SHOWN);
        let long = widget(&format!("{}\n", "b".repeat(1000)).repeat(80));
        assert!(long.iter().all(|(_, t)| t.chars().count() <= LINE_CHARS));
        assert!(long.iter().map(|(_, t)| t.chars().count()).sum::<usize>() <= NOTE_CHARS + LINE_CHARS);
    }
}
