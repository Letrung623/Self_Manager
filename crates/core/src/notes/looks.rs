use serde::Serialize;

/// A colour or theme a note can have, with what the phone's widget needs to draw it.
/// The app's own screens take theirs from `ui/src/lib/noteLooks.ts`, whose test compares the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Look {
    pub id: &'static str,
    pub paper: &'static str,
    pub ink: &'static str,
    pub muted: &'static str,
    pub line: &'static str,
}

const fn look(
    id: &'static str,
    paper: &'static str,
    ink: &'static str,
    muted: &'static str,
    line: &'static str,
) -> Look {
    Look { id, paper, ink, muted, line }
}

pub const LOOKS: &[Look] = &[
    look("yellow", "#FFF7D1", "#1C2B2D", "#5F5836", "#A88000"),
    look("orange", "#FFEFDF", "#1C2B2D", "#66533F", "#C76A12"),
    look("pink", "#FFECF3", "#1C2B2D", "#674D58", "#D0487F"),
    look("purple", "#F4EEFF", "#1C2B2D", "#584F6C", "#8A5FD6"),
    look("blue", "#E9F3FF", "#1C2B2D", "#485769", "#3D7FD6"),
    look("teal", "#E2F8F4", "#1C2B2D", "#435B58", "#0B8C7E"),
    look("green", "#EBF8E4", "#1C2B2D", "#4B5A43", "#4A9130"),
    look("sticky", "#FFEE9E", "#1C2B2D", "#5A5023", "#876300"),
    look("grid", "#FDFDFB", "#1C2B2D", "#51606B", "#6487A0"),
    look("night", "#1B2140", "#F1F2FC", "#BFC5E6", "#9FABE4"),
    look("blossom", "#FFF3F6", "#1C2B2D", "#674D57", "#B03A63"),
    look("sea", "#EAF8FD", "#1C2B2D", "#44586A", "#2C84A6"),
];

pub fn find(id: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.id == id)
}
