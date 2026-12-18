//! The AI providers the owner can pick. Every address is fixed here: nothing typed by the owner
//! or read from a peer ever becomes part of a URL.

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AiProvider {
    Claude,
    Openai,
    Gemini,
    Deepseek,
    Glm,
    Qwen,
    Groq,
}

impl AiProvider {
    pub const ALL: [AiProvider; 7] = [
        Self::Claude,
        Self::Openai,
        Self::Gemini,
        Self::Deepseek,
        Self::Glm,
        Self::Qwen,
        Self::Groq,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Openai => "openai",
            Self::Gemini => "gemini",
            Self::Deepseek => "deepseek",
            Self::Glm => "glm",
            Self::Qwen => "qwen",
            Self::Groq => "groq",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Claude => "Claude (Anthropic)",
            Self::Openai => "OpenAI",
            Self::Gemini => "Gemini (Google)",
            Self::Deepseek => "DeepSeek",
            Self::Glm => "GLM (Zhipu)",
            Self::Qwen => "Qwen (Alibaba)",
            Self::Groq => "Groq",
        }
    }

    /// A starting point only: the owner can type any model name of the provider.
    pub fn default_model(self) -> &'static str {
        match self {
            Self::Claude => "claude-opus-5-5",
            Self::Openai => "gpt-5.4-mini",
            Self::Gemini => "gemini-3-flash-preview",
            Self::Deepseek => "deepseek-flash",
            Self::Glm => "glm-4.6v",
            Self::Qwen => "qwen3-vl-plus",
            Self::Groq => "qwen/qwen3.6-27b",
        }
    }

    /// `(id, label, base URL)`; the first one is the default.
    fn regions(self) -> &'static [(&'static str, &'static str, &'static str)] {
        match self {
            Self::Claude => &[("", "", "https://api.anthropic.com/v1/messages")],
            Self::Openai => &[("", "", "https://api.openai.com/v1/chat/completions")],
            Self::Gemini => &[(
                "",
                "",
                "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
            )],
            Self::Deepseek => &[("", "", "https://api.deepseek.com/chat/completions")],
            Self::Groq => &[("", "", "https://api.groq.com/openai/v1/chat/completions")],
            Self::Glm => &[
                ("intl", "Quốc tế (api.z.ai)", "https://api.z.ai/api/paas/v4/chat/completions"),
                ("cn", "Trung Quốc (open.bigmodel.cn)", "https://open.bigmodel.cn/api/paas/v4/chat/completions"),
            ],
            Self::Qwen => &[
                (
                    "intl",
                    "Quốc tế (Singapore)",
                    "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions",
                ),
                (
                    "us",
                    "Mỹ (Virginia)",
                    "https://dashscope-us.aliyuncs.com/compatible-mode/v1/chat/completions",
                ),
                (
                    "cn",
                    "Trung Quốc (Bắc Kinh)",
                    "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
                ),
            ],
        }
    }

    /// The region to store: `None` for providers with one address.
    pub fn check_region(self, region: Option<&str>) -> AppResult<Option<String>> {
        let regions = self.regions();
        if regions.len() == 1 {
            return Ok(None);
        }
        let id = region.filter(|r| !r.is_empty()).unwrap_or(regions[0].0);
        regions
            .iter()
            .find(|r| r.0 == id)
            .map(|r| Some(r.0.to_string()))
            .ok_or_else(|| AppError::validation("Khu vực không hợp lệ", "invalid_ai_region").with_field("region"))
    }

    pub fn url(self, region: Option<&str>) -> &'static str {
        let regions = self.regions();
        let id = region.unwrap_or("");
        regions.iter().find(|r| r.0 == id).unwrap_or(&regions[0]).2
    }
}

/// Hosts a request may go to. The app's HTTPS client checks this again before connecting.
pub fn is_allowed_url(url: &str) -> bool {
    AiProvider::ALL.iter().any(|p| p.regions().iter().any(|r| r.2 == url))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AiRegion {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AiProviderInfo {
    pub id: AiProvider,
    pub label: String,
    pub default_model: String,
    pub regions: Vec<AiRegion>,
}

pub fn catalogue() -> Vec<AiProviderInfo> {
    AiProvider::ALL
        .into_iter()
        .map(|p| AiProviderInfo {
            id: p,
            label: p.label().into(),
            default_model: p.default_model().into(),
            regions: p
                .regions()
                .iter()
                .filter(|r| !r.0.is_empty())
                .map(|r| AiRegion { id: r.0.into(), label: r.1.into() })
                .collect(),
        })
        .collect()
}

/// Claude models that take `effort` and the server-side refusal fallback.
const CLAUDE_CURRENT: &[&str] =
    &["claude-opus-5-5", "claude-opus-5", "claude-fable-5-2", "claude-fable-5-1", "claude-sonnet-5-5"];

pub struct Request {
    pub url: &'static str,
    pub headers: Vec<(&'static str, Zeroizing<String>)>,
    pub body: Vec<u8>,
}

/// A request with an instruction and, optionally, one JPEG picture.
pub fn build(
    provider: AiProvider,
    region: Option<&str>,
    model: &str,
    api_key: &str,
    system: &str,
    text: &str,
    jpeg: Option<&[u8]>,
) -> Request {
    let url = provider.url(region);
    let plain = |s: &str| Zeroizing::new(s.to_string());
    let picture = jpeg.map(|b| BASE64_STANDARD.encode(b));
    let (headers, body) = if provider == AiProvider::Claude {
        let mut content = Vec::new();
        if let Some(data) = &picture {
            content.push(json!({
                "type": "image",
                "source": { "type": "base64", "media_type": "image/jpeg", "data": data }
            }));
        }
        content.push(json!({ "type": "text", "text": text }));
        let mut body = json!({
            "model": model,
            "max_tokens": 16000,
            "system": system,
            "messages": [{ "role": "user", "content": content }],
        });
        let mut headers = vec![
            ("x-api-key", plain(api_key)),
            ("anthropic-version", plain("2026-10-21")),
        ];
        if CLAUDE_CURRENT.contains(&model) {
            body["output_config"] = json!({ "effort": "low" });
            body["fallbacks"] = json!("default");
            headers.push(("anthropic-beta", plain("server-side-fallback-2026-07-01")));
        }
        (headers, body)
    } else {
        let mut content = vec![json!({ "type": "text", "text": text })];
        if let Some(data) = &picture {
            content.push(json!({
                "type": "image_url",
                "image_url": { "url": format!("data:image/jpeg;base64,{data}") }
            }));
        }
        let body = json!({
            "model": model,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": content },
            ],
        });
        (vec![("authorization", Zeroizing::new(format!("Bearer {api_key}")))], body)
    };
    let mut headers = headers;
    headers.push(("content-type", plain("application/json")));
    Request { url, headers, body: serde_json::to_vec(&body).unwrap_or_default() }
}

fn provider_said(body: &[u8], api_key: &str) -> String {
    let v: Value = serde_json::from_slice(body).unwrap_or(Value::Null);
    let msg = v["error"]["message"]
        .as_str()
        .or_else(|| v["error"].as_str())
        .or_else(|| v["message"].as_str())
        .unwrap_or("");
    // A provider may quote the key back; it must never reach the screen or a log.
    let msg = if api_key.len() >= 4 { msg.replace(api_key, "••••") } else { msg.to_string() };
    msg.chars().filter(|c| !c.is_control()).take(160).collect()
}

/// The text of a successful answer, or an error that never contains the key.
pub fn read_answer(provider: AiProvider, status: u16, body: &[u8], api_key: &str) -> AppResult<String> {
    if !(200..300).contains(&status) {
        let said = provider_said(body, api_key);
        let with = |m: &str| if said.is_empty() { m.to_string() } else { format!("{m} ({said})") };
        return Err(match status {
            401 | 403 => AppError::network(with("Nhà cung cấp AI từ chối khóa API"), "ai_key_rejected"),
            429 => AppError::network(with("Khóa API đã hết lượt hoặc gọi quá nhanh, thử lại sau"), "ai_quota"),
            400 | 404 | 422 => AppError::network(with("Nhà cung cấp AI không nhận yêu cầu, kiểm tra tên model"), "ai_bad_request"),
            _ => AppError::network(with("Máy chủ AI đang lỗi, thử lại sau"), "ai_server_error"),
        });
    }
    let v: Value = serde_json::from_slice(body)
        .map_err(|_| AppError::network("Câu trả lời của AI không đọc được", "ai_bad_answer"))?;
    let text = if provider == AiProvider::Claude {
        if v["stop_reason"] == "refusal" {
            return Err(AppError::network("AI từ chối đọc ảnh này", "ai_refused"));
        }
        v["content"]
            .as_array()
            .map(|blocks| {
                blocks
                    .iter()
                    .filter(|b| b["type"] == "text")
                    .filter_map(|b| b["text"].as_str())
                    .collect::<String>()
            })
            .unwrap_or_default()
    } else {
        let content = &v["choices"][0]["message"]["content"];
        match content {
            Value::String(s) => s.clone(),
            Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
            _ => String::new(),
        }
    };
    if text.trim().is_empty() {
        return Err(AppError::network("AI không trả lời gì", "ai_empty_answer"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_come_only_from_the_table() {
        assert_eq!(AiProvider::Groq.url(None), "https://api.groq.com/openai/v1/chat/completions");
        assert_eq!(AiProvider::Glm.url(Some("cn")), "https://open.bigmodel.cn/api/paas/v4/chat/completions");
        assert_eq!(AiProvider::Qwen.url(Some("evil.example")), AiProvider::Qwen.url(None));
        assert!(AiProvider::Qwen.check_region(Some("evil.example")).is_err());
        assert!(is_allowed_url(AiProvider::Deepseek.url(None)));
        assert!(!is_allowed_url("https://api.groq.com.evil.example/openai/v1/chat/completions"));
    }

    #[test]
    fn errors_never_repeat_the_key() {
        let body = br#"{"error":{"message":"Incorrect API key provided: sk-secret-123456"}}"#;
        let e = read_answer(AiProvider::Openai, 401, body, "sk-secret-123456").unwrap_err();
        assert!(!e.message.contains("sk-secret-123456"));
        assert_eq!(e.details.reason, "ai_key_rejected");
    }

    #[test]
    fn reads_both_answer_shapes() {
        let claude = br#"{"stop_reason":"end_turn","content":[{"type":"thinking","thinking":""},{"type":"text","text":"{\"rows\":[]}"}]}"#;
        assert_eq!(read_answer(AiProvider::Claude, 200, claude, "k").unwrap(), r#"{"rows":[]}"#);
        let openai = br#"{"choices":[{"message":{"content":"ok"}}]}"#;
        assert_eq!(read_answer(AiProvider::Groq, 200, openai, "k").unwrap(), "ok");
    }
}
