//! Finds the cells of a ruled table in a page image and collects the text of each.

use crate::error::AppResult;
use crate::platform::{GrayImage, Ocr, PdfPage};

/// A table cell. Coordinates are pixels for pages and column/row indexes for spreadsheets.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub text: String,
}

impl Cell {
    pub fn cx(&self) -> f32 {
        (self.x0 + self.x1) / 2.0
    }

    pub fn cy(&self) -> f32 {
        (self.y0 + self.y1) / 2.0
    }
}

type Rect = (usize, usize, usize, usize);

/// How much darker than its surroundings a ruling must be.
const LINE_CONTRAST: i16 = 18;

/// Shortest ruling that can be told from a stroke of a letter.
const MIN_HORIZONTAL: usize = 30;
const MIN_VERTICAL: usize = 7;

/// Marks pixels that belong to straight rulings.
fn find_walls(img: &GrayImage) -> Vec<bool> {
    let (w, h) = (img.width, img.height);
    let at = |x: usize, y: usize| i16::from(img.pixels[y * w + x]);
    let mut walls = vec![false; w * h];

    let mut paint_runs = |len: usize,
                          lanes: usize,
                          min: usize,
                          index: &dyn Fn(usize, usize) -> usize,
                          dark: &dyn Fn(usize, usize) -> bool,
                          accept: &dyn Fn(&[bool], usize, usize, usize) -> bool| {
        let mut found = Vec::new();
        for lane in 0..lanes {
            let (mut start, mut last) = (None::<usize>, 0);
            for i in 0..=len {
                let on = i < len && dark(lane, i);
                if on {
                    start.get_or_insert(i);
                    last = i;
                } else if let Some(s) = start {
                    // Bridge breaks of up to two pixels.
                    if i >= len || i - last > 2 {
                        if last + 1 - s >= min && accept(&walls, lane, s, last) {
                            found.push((lane, s, last));
                        }
                        start = None;
                    }
                }
            }
        }
        for (lane, s, e) in found {
            for i in s.saturating_sub(2)..=(e + 2).min(len - 1) {
                walls[index(lane, i)] = true;
            }
        }
    };

    let darker = |p: i16, a: i16, b: i16| a.min(b) - p > LINE_CONTRAST;
    let is_h = |y: usize, x: usize| {
        [2usize, 4].iter().any(|&k| y >= k && y + k < h && darker(at(x, y), at(x, y - k), at(x, y + k)))
    };
    let is_v = |x: usize, y: usize| {
        [2usize, 4].iter().any(|&k| x >= k && x + k < w && darker(at(x, y), at(x - k, y), at(x + k, y)))
    };

    paint_runs(w, h, MIN_HORIZONTAL, &|y, x| y * w + x, &is_h, &|_, _, _, _| true);
    // A vertical ruling ends on horizontal ones; a letter stroke does not.
    let touches = |walls: &[bool], x: usize, y: usize| {
        (y.saturating_sub(4)..=(y + 4).min(h - 1)).any(|yy| walls[yy * w + x])
    };
    paint_runs(h, w, MIN_VERTICAL, &|x, y| y * w + x, &is_v, &|walls, x, s, e| {
        touches(walls, x, s) && touches(walls, x, e)
    });
    walls
}

/// Closed rectangles of a ruled table, in reading order.
pub fn find_cells(img: &GrayImage) -> Vec<Rect> {
    let (w, h) = (img.width, img.height);
    if w < 50 || h < 50 || img.pixels.len() != w * h {
        return Vec::new();
    }
    let walls = find_walls(img);
    let mut seen = walls;
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut y0, mut x1, mut y1, mut area) = (w, h, 0, 0, 0usize);
        while let Some(p) = stack.pop() {
            let (x, y) = (p % w, p / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            area += 1;
            let mut visit = |q: usize| {
                if !seen[q] {
                    seen[q] = true;
                    stack.push(q);
                }
            };
            if x > 0 {
                visit(p - 1);
            }
            if x + 1 < w {
                visit(p + 1);
            }
            if y > 0 {
                visit(p - w);
            }
            if y + 1 < h {
                visit(p + w);
            }
        }
        let (cw, ch) = (x1 + 1 - x0, y1 + 1 - y0);
        let touches_edge = x0 == 0 || y0 == 0 || x1 + 1 == w || y1 + 1 == h;
        if !touches_edge && cw >= 12 && ch >= 12 && area * 10 >= cw * ch * 8 {
            out.push((x0, y0, x1 + 1, y1 + 1));
        }
    }
    out.sort_by_key(|r| (r.1, r.0));
    out
}

/// Cuts a cell out, or `None` if nothing is written in it.
fn crop(img: &GrayImage, r: Rect) -> Option<GrayImage> {
    let (x0, y0, x1, y1) = (r.0 + 1, r.1 + 1, r.2 - 1, r.3 - 1);
    let (w, h) = (x1 - x0, y1 - y0);
    let mut pixels = Vec::with_capacity(w * h);
    for y in y0..y1 {
        pixels.extend_from_slice(&img.pixels[y * img.width + x0..y * img.width + x1]);
    }
    let mut sorted = pixels.clone();
    let (_, background, _) = sorted.select_nth_unstable(w * h / 2);
    let background = i16::from(*background);
    let ink = pixels.iter().filter(|p| (background - i16::from(**p)).abs() > 60).count();
    (ink >= 6).then_some(GrayImage { width: w, height: h, pixels })
}

pub fn read_image(img: &GrayImage, ocr: &dyn Ocr) -> AppResult<Vec<Cell>> {
    let mut out = Vec::new();
    for r in find_cells(img) {
        let text = match crop(img, r) {
            Some(part) => super::glossary::restore_accents(&ocr.read_text(&part)?),
            None => String::new(),
        };
        out.push(to_cell(r, text, 0.0));
    }
    Ok(out)
}

fn to_cell(r: Rect, text: String, dy: f32) -> Cell {
    Cell {
        x0: r.0 as f32,
        y0: r.1 as f32 + dy,
        x1: r.2 as f32,
        y1: r.3 as f32 + dy,
        text: text.trim().to_string(),
    }
}

/// Pages are stacked below each other, so a table may continue on the next page.
pub fn read_pdf(pages: &[PdfPage], ocr: &dyn Ocr) -> AppResult<Vec<Cell>> {
    let mut out = Vec::new();
    let mut dy = 0.0;
    for page in pages {
        if page.chars.is_empty() {
            for mut c in read_image(&page.image, ocr)? {
                c.y0 += dy;
                c.y1 += dy;
                out.push(c);
            }
        } else {
            for r in find_cells(&page.image) {
                out.push(to_cell(r, text_inside(page, r), dy));
            }
        }
        dy += page.image.height as f32;
    }
    Ok(out)
}

fn text_inside(page: &PdfPage, r: Rect) -> String {
    let mut text = String::new();
    let mut last_bottom: Option<f32> = None;
    let mut space = false;
    for c in &page.chars {
        if c.ch.is_whitespace() || c.ch.is_control() {
            space = true;
            continue;
        }
        let (x, y) = ((c.x0 + c.x1) / 2.0, (c.y0 + c.y1) / 2.0);
        let inside = x >= r.0 as f32 && x <= r.2 as f32 && y >= r.1 as f32 && y <= r.3 as f32;
        if inside {
            if last_bottom.is_some_and(|b| c.y0 >= b - 1.0) {
                text.push('\n');
            } else if space && !text.is_empty() {
                text.push(' ');
            }
            text.push(c.ch);
            // Accents above a letter must not look like a new line, hence the maximum.
            last_bottom = Some(match last_bottom {
                Some(b) if c.y0 < b - 1.0 => b.max(c.y1),
                _ => c.y1,
            });
        }
        space = false;
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(light: u8) -> GrayImage {
        // 3 columns by 2 rows; the last column is one merged cell.
        let (w, h) = (200usize, 120usize);
        let mut pixels = vec![255u8; w * h];
        for x in 10..=190 {
            for y in [10, 110] {
                pixels[y * w + x] = light;
            }
            if x <= 130 {
                pixels[60 * w + x] = light;
            }
        }
        for y in 10..=110 {
            for x in [10, 70, 130, 190] {
                pixels[y * w + x] = light;
            }
        }
        GrayImage { width: w, height: h, pixels }
    }

    #[test]
    fn finds_merged_cells_with_dark_and_light_rulings() {
        for light in [0, 200] {
            let cells = find_cells(&sheet(light));
            assert_eq!(cells.len(), 5, "{cells:?}");
            assert_eq!(cells[2], (131, 11, 190, 110));
        }
    }

    #[test]
    fn blank_image_has_no_cells() {
        let img = GrayImage { width: 300, height: 300, pixels: vec![255; 90_000] };
        assert!(find_cells(&img).is_empty());
    }
}
