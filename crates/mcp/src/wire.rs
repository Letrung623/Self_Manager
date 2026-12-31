use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

/// Bumped when the bridge and the app can no longer talk to each other.
pub const WIRE_VERSION: u32 = 1;

/// MCP protocol versions the app speaks, newest first.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Longest line either side accepts, newline excluded.
pub const MAX_LINE: usize = 1024 * 1024;

pub const MAX_HELLO: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub hello: u32,
    pub token: String,
    pub bridge_version: String,
}

/// The app's answer to a hello with the right token. A wrong token gets no answer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloReply {
    pub ok: bool,
    pub app_version: String,
    /// `"version"` when the bridge speaks another [`WIRE_VERSION`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 32 random bytes from the operating system, as 64 hex digits.
pub fn new_token() -> std::io::Result<String> {
    random_hex(32)
}

pub fn random_hex(bytes: usize) -> std::io::Result<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// Compares in time that depends only on the lengths, not on where the strings differ.
pub fn same_token(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn reply(id: Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

pub fn error(id: Value, code: i64, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

/// The answer to `initialize`, in the protocol version the AI app asked for when we speak it.
pub fn initialized(id: Value, params: &Value, app_version: &str, instructions: &str) -> String {
    let asked = params.get("protocolVersion").and_then(Value::as_str);
    let version = asked.filter(|v| PROTOCOL_VERSIONS.contains(v)).unwrap_or(PROTOCOL_VERSIONS[0]);
    reply(
        id,
        json!({
            "protocolVersion": version,
            "capabilities": { "tools": { "listChanged": true } },
            "serverInfo": { "name": "self-manager", "title": "Self Manager", "version": app_version },
            "instructions": instructions,
        }),
    )
}

#[derive(Debug, PartialEq, Eq)]
pub enum LineError {
    TooLong,
    NotUtf8,
}

/// Reads one line without its line ending. `Ok(None)` at the end of the stream; a line longer
/// than `max` is an error and the rest of the stream should be dropped.
pub async fn read_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    max: usize,
) -> std::io::Result<Result<Option<String>, LineError>> {
    let mut buf = Vec::new();
    let n = reader.take(max as u64 + 2).read_until(b'\n', &mut buf).await?;
    if n == 0 {
        return Ok(Ok(None));
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
    } else if n as u64 > max as u64 {
        return Ok(Err(LineError::TooLong));
    }
    if buf.len() > max {
        return Ok(Err(LineError::TooLong));
    }
    Ok(String::from_utf8(buf).map(Some).map_err(|_| LineError::NotUtf8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_random_and_compared_whole() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_eq!(a.len(), 64);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert!(same_token(&a, &a.clone()));
        assert!(!same_token(&a, &b));
        assert!(!same_token(&a, &a[..63]));
        assert!(!same_token("", &a));
    }

    #[tokio::test]
    async fn lines_are_split_and_capped() {
        let data = b"one\r\ntwo\nthree".to_vec();
        let mut r = tokio::io::BufReader::new(&data[..]);
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Ok(Some("one".into())));
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Ok(Some("two".into())));
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Ok(Some("three".into())));
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Ok(None));

        let long = b"0123456789ABC\nok\n".to_vec();
        let mut r = tokio::io::BufReader::new(&long[..]);
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Err(LineError::TooLong));

        let exact = b"0123456789\n".to_vec();
        let mut r = tokio::io::BufReader::new(&exact[..]);
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Ok(Some("0123456789".into())));

        let bad = b"\xff\xfe\n".to_vec();
        let mut r = tokio::io::BufReader::new(&bad[..]);
        assert_eq!(read_line(&mut r, 10).await.unwrap(), Err(LineError::NotUtf8));
    }
}
