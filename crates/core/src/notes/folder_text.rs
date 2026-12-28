use super::{TITLE_MAX, UNTITLED_FILE};

const STEM_MAX: usize = 120;
const RESERVED: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1",
    "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

pub fn file_stem(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '-' } else { c })
        .take(STEM_MAX)
        .collect();
    let clean = clean.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']);
    if clean.is_empty() {
        return UNTITLED_FILE.to_string();
    }
    let device = clean.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    if RESERVED.contains(&device.as_str()) {
        return format!("_{clean}");
    }
    clean.to_string()
}

pub fn stem_of(file_name: &str) -> &str {
    file_name.rsplit_once('.').map_or(file_name, |(stem, _)| stem)
}

pub fn title_of(file_name: &str) -> String {
    stem_of(file_name).trim().chars().take(TITLE_MAX).collect()
}

pub fn named_after(file_name: &str, title: &str) -> bool {
    if title_of(file_name) == title {
        return true;
    }
    let (stem, wanted) = (stem_of(file_name), file_stem(title));
    let Some(rest) = stem.strip_prefix(wanted.as_str()) else { return false };
    let number = rest.strip_prefix(" (").and_then(|r| r.strip_suffix(')'));
    rest.is_empty() || number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub from: usize,
    pub to: usize,
    pub target: String,
}

pub fn pictures(body: &str) -> Vec<Picture> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(start) = body[at..].find("![").map(|i| at + i) {
        at = start + 2;
        let line = body[start..].split('\n').next().unwrap_or_default();
        let link = if let Some(inside) = line.strip_prefix("![[") {
            inside.find("]]").map(|end| {
                let target = inside[..end].split(['|', '#']).next().unwrap_or_default();
                (target.trim().to_string(), 3 + end + 2)
            })
        } else {
            line.find("](").and_then(|open| {
                let inside = &line[open + 2..];
                let (target, end) = match inside.strip_prefix('<') {
                    Some(wrapped) => {
                        let close = wrapped.find('>')?;
                        (&wrapped[..close], close + 2 + wrapped[close + 1..].find(')')?)
                    }
                    None => {
                        let end = closing_bracket(inside)?;
                        (inside[..end].split(" \"").next().unwrap_or_default(), end)
                    }
                };
                Some((decoded(target.trim()), open + 2 + end + 1))
            })
        };
        if let Some((target, len)) = link {
            if !target.is_empty() && !target.contains("://") && !target.starts_with("data:") {
                found.push(Picture { from: start, to: start + len, target });
            }
            at = start + len;
        }
    }
    found
}

fn closing_bracket(inside: &str) -> Option<usize> {
    let mut open = 0;
    for (i, c) in inside.char_indices() {
        match c {
            '(' => open += 1,
            ')' if open == 0 => return Some(i),
            ')' => open -= 1,
            _ => {}
        }
    }
    None
}

fn decoded(target: &str) -> String {
    let bytes = target.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| target.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| target.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_becomes_a_name_windows_accepts() {
        assert_eq!(file_stem("Đi chợ: sữa/trứng?"), "Đi chợ- sữa-trứng-");
        assert_eq!(file_stem("..ẩn. "), "ẩn");
        assert_eq!(file_stem("  "), UNTITLED_FILE);
        assert_eq!(file_stem("con"), "_con");
        assert_eq!(file_stem("Nul.txt"), "_Nul.txt");
        assert_eq!(file_stem(&"a".repeat(300)).len(), STEM_MAX);
    }

    #[test]
    fn a_numbered_file_still_belongs_to_its_title() {
        assert!(named_after("Mua.md", "Mua"));
        assert!(named_after("Mua (2).md", "Mua"));
        assert!(!named_after("Mua (cũ).md", "Mua"));
        assert!(!named_after("Mua sắm.md", "Mua"));
        assert!(named_after("a-b.md", "a:b"));
    }

    #[test]
    fn a_picture_name_may_hold_brackets() {
        let body = "![](anh%20(1).png) (xem ![a](b.png)) ![](c(1)(2).png \"tên\")";
        let found: Vec<(String, &str)> = pictures(body).into_iter().map(|p| (p.target, &body[p.from..p.to])).collect();
        assert_eq!(
            found,
            [
                ("anh (1).png".to_string(), "![](anh%20(1).png)"),
                ("b.png".to_string(), "![a](b.png)"),
                ("c(1)(2).png".to_string(), "![](c(1)(2).png \"tên\")"),
            ]
        );
    }

    #[test]
    fn finds_the_ways_obsidian_and_markdown_place_a_picture() {
        let body = "x ![[Pasted image 1.png|300]] y\n![a](b%20c.png) ![](<d e.jpg>) ![t](f.gif \"g\")\n![w](https://a.vn/x.png) ![";
        let found = pictures(body);
        let targets: Vec<&str> = found.iter().map(|p| p.target.as_str()).collect();
        assert_eq!(targets, ["Pasted image 1.png", "b c.png", "d e.jpg", "f.gif"]);
        assert_eq!(&body[found[0].from..found[0].to], "![[Pasted image 1.png|300]]");
        assert_eq!(&body[found[1].from..found[1].to], "![a](b%20c.png)");
        assert_eq!(&body[found[2].from..found[2].to], "![](<d e.jpg>)");
        assert_eq!(&body[found[3].from..found[3].to], "![t](f.gif \"g\")");
    }
}
