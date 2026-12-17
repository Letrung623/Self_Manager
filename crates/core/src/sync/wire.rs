//! Messages between two devices and their framing: 4-byte length, then UTF-8 JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use super::merge::TableRow;

pub const SYNC_VERSION: i64 = 1;
pub const MAX_FRAME: usize = 4 * 1024 * 1024;

/// Diary key id → base64 of its device secret. Travels only inside TLS between paired devices.
pub type SecretMap = BTreeMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiaryOffer {
    pub key: TableRow,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Who {
    pub sync_version: i64,
    pub device_id: String,
    pub name: String,
    #[serde(rename = "device_type")]
    pub kind: String,
    /// Where this device listens.
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    Hello {
        who: Who,
        clock: i64,
        /// Newest change of the receiver that the sender has already merged.
        received_seq: i64,
    },
    Secrets { secrets: SecretMap },
    Batch { rows: Vec<TableRow>, up_to_seq: i64, last: bool },
    Ack { seq: i64 },
    Ping,
    Error { code: String },
    PairRequest { who: Who, token: String },
    PairOffer { who: Who, diary: Option<Box<DiaryOffer>> },
    PairCommit,
    PairDone,
}

#[derive(Debug)]
pub struct Closed;

pub async fn send<W: AsyncWrite + Unpin>(w: &mut W, m: &Message) -> Result<(), Closed> {
    let body = serde_json::to_vec(m).map_err(|_| Closed)?;
    if body.len() > MAX_FRAME {
        return Err(Closed);
    }
    let length = u32::try_from(body.len()).map_err(|_| Closed)?;
    w.write_all(&length.to_be_bytes()).await.map_err(|_| Closed)?;
    w.write_all(&body).await.map_err(|_| Closed)?;
    w.flush().await.map_err(|_| Closed)
}

pub async fn receive<R: AsyncRead + Unpin>(r: &mut R) -> Result<Message, Closed> {
    let mut length = [0u8; 4];
    r.read_exact(&mut length).await.map_err(|_| Closed)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_FRAME {
        return Err(Closed);
    }
    let mut body = vec![0u8; length];
    r.read_exact(&mut body).await.map_err(|_| Closed)?;
    serde_json::from_slice(&body).map_err(|_| Closed)
}

/// Splits rows so that no frame comes near the limit.
pub fn batches(rows: Vec<TableRow>, up_to_seq: i64) -> Vec<Message> {
    const TARGET: usize = 1024 * 1024;
    let mut groups: Vec<Vec<TableRow>> = vec![Vec::new()];
    let mut size = 0;
    for row in rows {
        let n = serde_json::to_string(&row).map_or(0, |s| s.len());
        if size + n > TARGET && size > 0 {
            groups.push(Vec::new());
            size = 0;
        }
        size += n;
        if let Some(g) = groups.last_mut() {
            g.push(row);
        }
    }
    let count = groups.len();
    groups
        .into_iter()
        .enumerate()
        .map(|(i, rows)| Message::Batch { rows, up_to_seq, last: i + 1 == count })
        .collect()
}
