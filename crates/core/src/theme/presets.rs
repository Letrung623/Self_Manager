//! Ready-made themes: a start for people without an AI, and the example in the prompt.

use serde_json::{json, Value};

pub fn all() -> Vec<Value> {
    vec![
        json!({
            "meta": { "name": "Mộng mơ" },
            "colors": {
                "background": "#FFF1F7", "surface": "#FFFFFF", "primary": "#C2377D", "accent": "#FFD1E8",
                "text": "#4A2140", "text_muted": "#855273", "danger": "#C62F4B", "success": "#3E9E72"
            },
            "background": { "kind": "gradient", "gradient_to": "#EEE6FF", "pattern": "hearts" },
            "typography": { "font": "baloo-2", "base_size": 15, "heading_weight": 700 },
            "shape": { "radius": 22, "border_width": 1.5, "border_style": "solid", "shadow": "glow" },
            "icons": { "set": "lucide", "areas": {
                "actually-output": "heart", "pomodoro": "alarm-clock", "timetable": "calendar-days", "roadmap": "sparkles",
                "goals": "crown", "diary": "book-heart", "settings": "flower"
            } },
            "decorations": [
                { "slot": "header", "sticker": "ribbon", "size": 30, "opacity": 1 },
                { "slot": "top_right", "sticker": "unicorn", "size": 72, "opacity": 0.85 },
                { "slot": "bottom_right", "sticker": "blossom", "size": 64, "opacity": 0.9 },
                { "slot": "empty_state", "sticker": "bunny", "size": 56, "opacity": 1 }
            ],
            "effects": { "sparkle": true, "cursor_blink": false, "level": "subtle" }
        }),
        json!({
            "meta": { "name": "Hacker" },
            "colors": {
                "background": "#050A07", "surface": "#0C1510", "primary": "#22E06B", "accent": "#1B5E38",
                "text": "#C9F7D8", "text_muted": "#7FB893", "danger": "#FF6B6B", "success": "#22E06B"
            },
            "background": { "kind": "color", "pattern": "scanlines" },
            "typography": { "font": "jetbrains-mono", "base_size": 14, "heading_weight": 700 },
            "shape": { "radius": 2, "border_width": 1, "border_style": "solid", "shadow": "glow" },
            "icons": { "set": "lucide", "areas": {
                "actually-output": "terminal", "pomodoro": "timer", "timetable": "table", "roadmap": "route",
                "goals": "target", "diary": "lock", "settings": "cpu"
            } },
            "decorations": [{ "slot": "empty_state", "sticker": "alien", "size": 56, "opacity": 0.9 }],
            "effects": { "sparkle": false, "cursor_blink": true, "level": "subtle" }
        }),
        json!({
            "meta": { "name": "Tối giản" },
            "colors": {
                "background": "#F7F7F5", "surface": "#FFFFFF", "primary": "#2F3437", "accent": "#E8E6E1",
                "text": "#202325", "text_muted": "#62676B", "danger": "#B83A32", "success": "#3B7F5C"
            },
            "background": { "kind": "color", "pattern": "none" },
            "typography": { "font": "be-vietnam-pro", "base_size": 15, "heading_weight": 600 },
            "shape": { "radius": 8, "border_width": 1, "border_style": "solid", "shadow": "none" },
            "icons": { "set": "lucide", "areas": {} },
            "decorations": [],
            "effects": { "sparkle": false, "cursor_blink": false, "level": "none" }
        }),
        json!({
            "meta": { "name": "Đêm yên" },
            "colors": {
                "background": "#12162B", "surface": "#1B2140", "primary": "#8EA2FF", "accent": "#F2C66D",
                "text": "#E9ECFA", "text_muted": "#A5ADD0", "danger": "#FF8A80", "success": "#6FD3A3"
            },
            "background": { "kind": "gradient", "gradient_to": "#2A1E45", "pattern": "stars" },
            "typography": { "font": "nunito", "base_size": 15, "heading_weight": 800 },
            "shape": { "radius": 16, "border_width": 1, "border_style": "solid", "shadow": "soft" },
            "icons": { "set": "lucide", "areas": { "roadmap": "compass", "goals": "star", "diary": "moon" } },
            "decorations": [
                { "slot": "top_right", "sticker": "moon", "size": 64, "opacity": 0.8 },
                { "slot": "empty_state", "sticker": "planet", "size": 56, "opacity": 0.9 }
            ],
            "effects": { "sparkle": true, "cursor_blink": false, "level": "subtle" }
        }),
    ]
}
