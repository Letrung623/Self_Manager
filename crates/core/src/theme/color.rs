//! Colours, and the WCAG contrast rules that keep every theme readable.

/// WCAG AA for normal text.
pub const AA: f64 = 4.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color(pub [f64; 3]);

pub const BLACK: Color = Color([0.0; 3]);
pub const WHITE: Color = Color([255.0; 3]);

impl Color {
    /// `#rgb` or `#rrggbb`, nothing else: no names, functions or alpha.
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.trim().strip_prefix('#')?;
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let full: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 => hex.to_string(),
            _ => return None,
        };
        let part = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).ok().map(f64::from);
        Some(Self([part(0)?, part(2)?, part(4)?]))
    }

    pub fn hex(self) -> String {
        let [r, g, b] = self.0.map(|c| c.round().clamp(0.0, 255.0) as u8);
        format!("#{r:02X}{g:02X}{b:02X}")
    }

    pub fn rgba(self, alpha: f64) -> String {
        let [r, g, b] = self.0.map(|c| c.round().clamp(0.0, 255.0) as u8);
        format!("rgba({r}, {g}, {b}, {alpha:.2})")
    }

    /// `amount` of `other` in this colour, rounded as it will be written.
    pub fn mix(self, other: Self, amount: f64) -> Self {
        let mut out = [0.0; 3];
        for (i, o) in out.iter_mut().enumerate() {
            *o = (self.0[i] * (1.0 - amount) + other.0[i] * amount).round();
        }
        Self(out)
    }

    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.0.map(|c| {
            let c = c / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn is_dark(self) -> bool {
        self.contrast(WHITE) > self.contrast(BLACK)
    }

    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn reads_on(self, backs: &[Self], min: f64) -> bool {
        backs.iter().all(|b| self.contrast(*b) >= min)
    }

    /// The nearest shade of this colour that reads on every one of `backs`; none if black and
    /// white both fail, which needs one light and one dark background.
    pub fn readable(self, backs: &[Self], min: f64) -> Option<Self> {
        (0..=20).map(|i| f64::from(i) / 20.0).find_map(|t| {
            [BLACK, WHITE].into_iter().map(|pole| self.mix(pole, t)).find(|c| c.reads_on(backs, min))
        })
    }

    /// Black or white, whichever reads better on this colour. One of them always reaches AA.
    pub fn ink(self) -> Self {
        if self.contrast(WHITE) >= AA { WHITE } else { BLACK }
    }

    /// This colour with a touch of `hue`, as strong as `amount` but never so strong that one of
    /// `inks` stops reading on it.
    pub fn tint(self, hue: Self, amount: f64, inks: &[Self]) -> Self {
        (0..=10)
            .map(|i| self.mix(hue, amount * (1.0 - f64::from(i) / 10.0)))
            .find(|c| inks.iter().all(|ink| ink.contrast(*c) >= AA))
            .unwrap_or(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_hex_is_a_colour() {
        assert_eq!(Color::parse("#abc").unwrap().hex(), "#AABBCC");
        assert_eq!(Color::parse(" #0ea593 ").unwrap().hex(), "#0EA593");
        for bad in ["red", "#12", "#12345", "#12345678", "url(x)", "#ggg", "#é1", "rgb(1,2,3)", ""] {
            assert!(Color::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn ink_always_reaches_aa() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let c = Color([f64::from(r), f64::from(g), f64::from(b)]);
                    assert!(c.contrast(c.ink()) >= AA, "{}", c.hex());
                }
            }
        }
    }
}
