//! Restores accents that OCR loses in small print, for words common in subject names.

use super::layout::plain;

/// Each phrase, stripped of accents, means only itself in a subject name.
const PHRASES: &[&str] = &[
    "hệ thống thông tin",
    "công nghệ thông tin",
    "cơ sở dữ liệu",
    "cấu trúc dữ liệu",
    "phân tích",
    "thiết kế",
    "phát triển",
    "ứng dụng",
    "hệ thống",
    "lập trình",
    "máy tính",
    "an ninh mạng",
    "trí tuệ nhân tạo",
    "học máy",
    "kỹ thuật",
    "giải thuật",
    "hệ điều hành",
    "kiến trúc",
    "đồ án",
    "thực hành",
    "thí nghiệm",
    "tiếng anh",
    "giáo dục thể chất",
    "giáo dục quốc phòng",
    "triết học",
    "kinh tế",
    "chính trị",
    "chủ nghĩa xã hội",
    "tư tưởng hồ chí minh",
    "pháp luật đại cương",
    "toán cao cấp",
    "đại số tuyến tính",
    "giải tích",
    "xác suất thống kê",
    "quản trị",
    "quản lý",
    "kế toán",
    "tài chính",
    "thủy sản",
];

fn same_case(from: &str, word: &str) -> String {
    if from.chars().next().is_some_and(char::is_uppercase) {
        let mut chars = word.chars();
        return chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
    }
    word.to_string()
}

/// Keeps line breaks and everything that is not part of a known phrase.
pub fn restore_accents(text: &str) -> String {
    let mut words: Vec<String> = text.split_inclusive(char::is_whitespace).map(str::to_string).collect();
    let keys: Vec<String> = words.iter().map(|w| plain(w)).collect();
    let mut done = vec![false; words.len()];
    for phrase in PHRASES {
        let parts: Vec<&str> = phrase.split(' ').collect();
        let wanted: Vec<String> = parts.iter().map(|p| plain(p)).collect();
        for at in 0..(keys.len() + 1).saturating_sub(parts.len()) {
            let range = at..at + parts.len();
            if keys[range.clone()] != wanted[..] || done[range.clone()].iter().any(|d| *d) {
                continue;
            }
            for (i, part) in range.zip(&parts) {
                let bare = words[i].trim_end().to_string();
                // A word with punctuation attached is left alone.
                if bare.chars().all(char::is_alphabetic) {
                    let space = words[i][bare.len()..].to_string();
                    words[i] = same_case(&bare, part) + &space;
                }
                done[i] = true;
            }
        }
    }
    words.concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repairs_known_phrases_only() {
        assert_eq!(
            restore_accents("Phân tích thiết kê hệ\nthông thông tin"),
            "Phân tích thiết kế hệ\nthống thông tin"
        );
        assert_eq!(restore_accents("Phát triên ứng đụng Web"), "Phát triển ứng dụng Web");
        assert_eq!(restore_accents("Kỹ năng thông tin"), "Kỹ năng thông tin");
    }
}
