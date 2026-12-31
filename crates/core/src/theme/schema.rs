use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::color::{Color, AA, BLACK, WHITE};

pub const SCHEMA: i64 = 1;

#[derive(Deserialize)]
pub struct Choices {
    pub fonts: BTreeMap<String, String>,
    pub patterns: Vec<String>,
    pub icon_sets: Vec<String>,
    pub areas: Vec<String>,
    pub icons: Vec<String>,
    pub stickers: BTreeMap<String, String>,
    pub slots: Vec<String>,
}

pub fn choices() -> &'static Choices {
    static CHOICES: OnceLock<Choices> = OnceLock::new();
    CHOICES.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../ui/src/lib/themeChoices.json"))
            .expect("themeChoices.json is checked by a test")
    })
}

pub const BACKGROUND_KINDS: [&str; 3] = ["color", "gradient", "image"];
pub const BORDER_STYLES: [&str; 3] = ["solid", "dashed", "dotted"];
pub const SHADOWS: [&str; 3] = ["none", "soft", "glow"];
pub const LEVELS: [&str; 3] = ["none", "subtle", "lively"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Device {
    Laptop,
    Phone,
}

impl Device {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Laptop => "laptop",
            Self::Phone => "phone",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Meta {
    pub name: String,
    pub device: Device,
    pub schema: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Colors {
    pub background: String,
    pub surface: String,
    pub primary: String,
    pub accent: String,
    pub text: String,
    pub text_muted: String,
    pub danger: String,
    pub success: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Background {
    pub kind: String,
    pub gradient_to: String,
    pub image: Option<String>,
    pub overlay: f64,
    pub pattern: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Typography {
    pub font: String,
    pub base_size: f64,
    pub heading_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shape {
    pub radius: f64,
    pub border_width: f64,
    pub border_style: String,
    pub shadow: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Icons {
    pub set: String,
    pub areas: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Decoration {
    pub slot: String,
    pub image: Option<String>,
    pub sticker: Option<String>,
    pub size: f64,
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effects {
    pub sparkle: bool,
    pub cursor_blink: bool,
    pub level: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Theme {
    pub meta: Meta,
    pub colors: Colors,
    pub background: Background,
    pub typography: Typography,
    pub shape: Shape,
    pub icons: Icons,
    pub decorations: Vec<Decoration>,
    pub effects: Effects,
}

struct Reader<'v> {
    root: &'v Map<String, Value>,
    problems: Vec<String>,
}

#[derive(Clone, Copy)]
struct Section<'v> {
    at: &'static str,
    value: &'v Value,
}

impl<'v> Section<'v> {
    fn field(self, key: &str) -> Option<&'v Value> {
        self.value.get(key).filter(|v| !v.is_null())
    }
}

impl<'v> Reader<'v> {
    fn section(&mut self, at: &'static str) -> Section<'v> {
        let value = self.root.get(at).unwrap_or(&Value::Null);
        if !value.is_object() && !value.is_null() {
            self.problems.push(format!("{at} must be an object"));
        }
        Section { at, value }
    }

    fn color(&mut self, from: Section, key: &str) -> Color {
        match from.field(key).and_then(Value::as_str).and_then(Color::parse) {
            Some(c) => c,
            None => {
                self.problems.push(format!("{}.{key} must be a hex colour like #1A2B3C", from.at));
                BLACK
            }
        }
    }

    fn number(&mut self, from: Section, key: &str, range: (f64, f64), default: f64) -> f64 {
        match from.field(key) {
            None => default,
            Some(v) => match v.as_f64() {
                Some(n) => (n.clamp(range.0, range.1) * 100.0).round() / 100.0,
                None => {
                    self.problems.push(format!("{}.{key} must be a number from {} to {}", from.at, range.0, range.1));
                    default
                }
            },
        }
    }

    fn choice<S: AsRef<str>>(&mut self, from: Section, key: &str, allowed: &[S], default: &str) -> String {
        match from.field(key) {
            None => default.to_string(),
            Some(v) => match v.as_str().filter(|s| allowed.iter().any(|a| a.as_ref() == *s)) {
                Some(s) => s.to_string(),
                None => {
                    let names: Vec<&str> = allowed.iter().map(AsRef::as_ref).collect();
                    self.problems.push(format!("{}.{key} must be one of: {}", from.at, names.join(", ")));
                    default.to_string()
                }
            },
        }
    }

    fn flag(&mut self, from: Section, key: &str) -> bool {
        match from.field(key) {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                self.problems.push(format!("{}.{key} must be true or false", from.at));
                false
            }
        }
    }
}

impl Theme {
    pub fn read(v: &Value, device: Device, images: &[String]) -> Result<Self, Vec<String>> {
        let Some(root) = v.as_object() else {
            return Err(vec!["The theme must be one JSON object".into()]);
        };
        let ch = choices();
        let mut r = Reader { root, problems: Vec::new() };
        let known_image = |v: Option<&Value>| {
            v.and_then(Value::as_str).filter(|id| images.iter().any(|i| i == id)).map(String::from)
        };

        let meta = r.section("meta");
        let name: String = meta
            .field("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect();
        let name = name.trim().to_string();

        let c = r.section("colors");
        let mut palette = Palette {
            background: r.color(c, "background"),
            surface: r.color(c, "surface"),
            primary: r.color(c, "primary"),
            accent: r.color(c, "accent"),
            text: r.color(c, "text"),
            text_muted: r.color(c, "text_muted"),
            danger: r.color(c, "danger"),
            success: r.color(c, "success"),
            gradient_to: BLACK,
        };

        let b = r.section("background");
        let mut kind = r.choice(b, "kind", &BACKGROUND_KINDS, "color");
        let image = known_image(b.field("image"));
        if kind == "image" && image.is_none() {
            kind = "color".into();
        }
        palette.gradient_to =
            if kind == "gradient" { r.color(b, "gradient_to") } else { palette.background };
        let overlay = r.number(b, "overlay", (0.0, 1.0), 0.6);
        let pattern = r.choice(b, "pattern", &ch.patterns, "none");

        let t = r.section("typography");
        let fonts: Vec<&String> = ch.fonts.keys().collect();
        let typography = Typography {
            font: r.choice(t, "font", &fonts, "be-vietnam-pro"),
            base_size: r.number(t, "base_size", (13.0, 17.0), 15.0),
            heading_weight: (r.number(t, "heading_weight", (500.0, 800.0), 800.0) / 100.0).round() * 100.0,
        };

        let s = r.section("shape");
        let shape = Shape {
            radius: r.number(s, "radius", (0.0, 24.0), 14.0),
            border_width: r.number(s, "border_width", (0.0, 3.0), 1.5),
            border_style: r.choice(s, "border_style", &BORDER_STYLES, "solid"),
            shadow: r.choice(s, "shadow", &SHADOWS, "soft"),
        };

        let i = r.section("icons");
        let icons = Icons {
            set: r.choice(i, "set", &ch.icon_sets, "classic"),
            areas: i
                .field("areas")
                .and_then(Value::as_object)
                .map(|m| {
                    m.iter()
                        .filter_map(|(area, icon)| Some((area.clone(), icon.as_str()?.to_string())))
                        .filter(|(area, icon)| ch.areas.contains(area) && ch.icons.contains(icon))
                        .collect()
                })
                .unwrap_or_default(),
        };

        let mut decorations: Vec<Decoration> = Vec::new();
        if let Some(list) = root.get("decorations").filter(|v| !v.is_null()) {
            let Some(list) = list.as_array() else {
                r.problems.push("decorations must be a list".into());
                return Err(r.problems);
            };
            for d in list.iter().take(20).map(|value| Section { at: "decorations[]", value }) {
                let slot = r.choice(d, "slot", &ch.slots, "");
                let image = known_image(d.field("image"));
                let sticker = d
                    .field("sticker")
                    .and_then(Value::as_str)
                    .filter(|s| image.is_none() && ch.stickers.contains_key(*s))
                    .map(String::from);
                let size = r.number(d, "size", (24.0, 160.0), 64.0);
                let opacity = r.number(d, "opacity", (0.1, 1.0), 0.9);
                let taken = decorations.iter().any(|x| x.slot == slot);
                if !slot.is_empty() && !taken && (image.is_some() || sticker.is_some()) {
                    decorations.push(Decoration { slot, image, sticker, size, opacity });
                }
            }
        }

        let e = r.section("effects");
        let effects = Effects {
            sparkle: r.flag(e, "sparkle"),
            cursor_blink: r.flag(e, "cursor_blink"),
            level: r.choice(e, "level", &LEVELS, "subtle"),
        };

        if !r.problems.is_empty() {
            return Err(r.problems);
        }
        palette.make_readable();
        let overlay = if kind == "image" { palette.safe_overlay(overlay) } else { overlay };
        Ok(Self {
            meta: Meta {
                name: if name.is_empty() { "Giao diện của tôi".into() } else { name },
                device,
                schema: SCHEMA,
            },
            colors: Colors {
                background: palette.background.hex(),
                surface: palette.surface.hex(),
                primary: palette.primary.hex(),
                accent: palette.accent.hex(),
                text: palette.text.hex(),
                text_muted: palette.text_muted.hex(),
                danger: palette.danger.hex(),
                success: palette.success.hex(),
            },
            background: Background { kind, gradient_to: palette.gradient_to.hex(), image, overlay, pattern },
            typography,
            shape,
            icons,
            decorations,
            effects,
        })
    }

    pub fn images(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self
            .background
            .image
            .iter()
            .chain(self.decorations.iter().filter_map(|d| d.image.as_ref()))
            .map(String::as_str)
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn tokens(&self) -> BTreeMap<&'static str, String> {
        let of = |s: &str| Color::parse(s).unwrap_or(BLACK);
        let c = &self.colors;
        let (nen, mat, chinh, nhan) = (of(&c.background), of(&c.surface), of(&c.primary), of(&c.accent));
        let (chu, phu) = (of(&c.text), of(&c.text_muted));
        let danger = of(&c.danger);
        let inks = [chu, phu];
        let hue = |hex: &str, amount: f64| mat.tint(of(hex), amount, &inks).hex();
        let chinh_nhat = mat.tint(chinh, 0.18, &inks);
        let faint = phu.mix(mat, 0.3);

        let (small, large) = match self.shape.shadow.as_str() {
            "none" => ("none".to_string(), "none".to_string()),
            "glow" => (format!("0 0 16px -3px {}", chinh.rgba(0.55)), format!("0 0 48px -8px {}", chinh.rgba(0.6))),
            _ => (
                format!("0 6px 18px -8px {}", BLACK.rgba(0.3)),
                format!("0 24px 60px -20px {}", BLACK.rgba(0.5)),
            ),
        };
        BTreeMap::from([
            ("--nen", nen.hex()),
            ("--be-mat", mat.hex()),
            ("--be-mat-2", mat.tint(chu, 0.06, &inks).hex()),
            ("--chu", chu.hex()),
            ("--chu-phu", phu.hex()),
            ("--chu-nhat", faint.readable(&[mat], 3.0).unwrap_or(phu).hex()),
            ("--vien", mat.mix(chu, 0.14).hex()),
            ("--vien-dam", mat.mix(chu, 0.3).hex()),
            ("--chinh", chinh.hex()),
            ("--chinh-dam", chinh.mix(BLACK, 0.2).readable(&[mat, chinh_nhat], AA).unwrap_or(chu).hex()),
            ("--chinh-nhat", chinh_nhat.hex()),
            ("--nhan", nhan.hex()),
            ("--nhan-nhat", mat.tint(nhan, 0.25, &inks).hex()),
            ("--vang-nhat", hue("#FFC93C", 0.25)),
            ("--thanh-cong", c.success.clone()),
            ("--nguy-hiem", danger.hex()),
            ("--tren-chinh", chinh.ink().hex()),
            ("--tren-nhan", nhan.ink().hex()),
            ("--tren-chu", chu.ink().hex()),
            ("--tren-nguy", danger.ink().hex()),
            ("--nhan-tren-chu", nhan.readable(&[chu], AA).unwrap_or(chu.ink()).hex()),
            ("--mo-nen", BLACK.rgba(0.5)),
            ("--o-deadline-nhat", hue("#EF4638", 0.16)),
            ("--o-quan-trong-nhat", hue("#F59A0B", 0.18)),
            ("--o-khong-qt-nhat", hue("#3D7FF2", 0.16)),
            ("--o-nho-nhat", hue("#8C949B", 0.16)),
            ("--buoi-sang", hue("#FFC93C", 0.2)),
            ("--buoi-chieu", hue("#0EA593", 0.16)),
            ("--buoi-toi", hue("#8B5CF6", 0.16)),
            ("--buoi-khuya", hue("#4F5BD5", 0.2)),
            ("--bong", small),
            ("--bong-lon", large),
            ("--ti-bo", format!("{:.4}", self.shape.radius / 14.0)),
            ("--day-vien", format!("{}px", self.shape.border_width)),
            ("--kieu-vien", self.shape.border_style.clone()),
            ("--ti-chu", format!("{:.4}", self.typography.base_size / 15.0)),
            ("--dam-1", self.typography.heading_weight.to_string()),
            ("--dam-2", (self.typography.heading_weight - 100.0).to_string()),
            ("--lop-phu", nen.rgba(self.background.overlay)),
            ("--hoa-tiet", nhan.mix(chinh, 0.5).hex()),
            ("color-scheme", if mat.is_dark() { "dark" } else { "light" }.into()),
        ])
    }
}

struct Palette {
    background: Color,
    surface: Color,
    primary: Color,
    accent: Color,
    text: Color,
    text_muted: Color,
    danger: Color,
    success: Color,
    gradient_to: Color,
}

impl Palette {
    fn make_readable(&mut self) {
        let text = loop {
            let backs = [self.background, self.surface, self.gradient_to];
            if let Some(text) = self.text.readable(&backs, AA) {
                break text;
            }
            let near = |c: Color| {
                let next = c.mix(self.background, 0.15);
                if next == c { self.background } else { next }
            };
            (self.surface, self.gradient_to) = (near(self.surface), near(self.gradient_to));
        };
        let backs = [self.background, self.surface, self.gradient_to];
        self.text = text;
        self.text_muted = self.text_muted.readable(&backs, AA).unwrap_or(text);
        self.danger = self.danger.readable(&backs, AA).unwrap_or(text);
    }

    fn safe_overlay(&self, wanted: f64) -> f64 {
        let mut overlay = wanted;
        while overlay < 1.0 {
            let over = |pixel: Color| pixel.mix(self.background, overlay);
            if [BLACK, WHITE].into_iter().all(|p| self.text.contrast(over(p)) >= AA) {
                return overlay;
            }
            overlay = ((overlay + 0.02) * 100.0).round() / 100.0;
        }
        1.0
    }
}
