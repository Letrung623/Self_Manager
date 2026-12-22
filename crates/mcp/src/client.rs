//! The bridge's side of the pipe.

use std::path::Path;
use std::time::Duration;

use tokio::io::{AsyncWriteExt, BufReader, ReadHalf, WriteHalf};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY};
use windows_sys::Win32::Storage::FileSystem::SECURITY_IDENTIFICATION;

use crate::endpoint;
use crate::wire::{self, Hello, HelloReply, WIRE_VERSION};

#[derive(Debug)]
pub enum ConnectError {
    /// No endpoint file or no pipe: the app is closed or the switch is off.
    NotRunning,
    /// Every connection slot is taken.
    Busy,
    /// The app closed the pipe without answering: the token is out of date.
    Refused,
    /// The app speaks another wire version.
    Version { app_version: String },
    Io(std::io::Error),
}

impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning => write!(f, "Self Manager chưa mở, hoặc chưa bật \"Cho app AI dùng Self Manager\" trong Cài đặt."),
            Self::Busy => write!(f, "Self Manager đang có quá nhiều ứng dụng AI kết nối. Hãy đóng bớt rồi thử lại."),
            Self::Refused => write!(f, "Self Manager từ chối kết nối (khóa đã đổi). Hãy thử lại."),
            Self::Version { app_version } => write!(
                f,
                "Bản Self Manager đang mở ({app_version}) không khớp với chương trình kết nối này. Hãy cài lại Self Manager bản mới nhất."
            ),
            Self::Io(e) => write!(f, "Không kết nối được tới Self Manager: {e}"),
        }
    }
}

pub struct Connection {
    pub reader: BufReader<ReadHalf<NamedPipeClient>>,
    pub writer: WriteHalf<NamedPipeClient>,
    pub app_version: String,
}

const WAIT: Duration = Duration::from_secs(2);

async fn open(pipe: &str) -> Result<NamedPipeClient, ConnectError> {
    let deadline = tokio::time::Instant::now() + WAIT;
    loop {
        // Identification level: the app may learn who connected but cannot act as this user.
        let opened = ClientOptions::new().security_qos_flags(SECURITY_IDENTIFICATION).open(pipe);
        match opened {
            Ok(client) => return Ok(client),
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => return Err(ConnectError::NotRunning),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                if tokio::time::Instant::now() >= deadline {
                    return Err(ConnectError::Busy);
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(ConnectError::Io(e)),
        }
    }
}

/// Reads the endpoint file in `data_dir`, connects and says hello.
pub async fn connect(data_dir: &Path, bridge_version: &str) -> Result<Connection, ConnectError> {
    let ep = match endpoint::read(data_dir) {
        Ok(ep) => ep,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ConnectError::NotRunning),
        Err(e) => return Err(ConnectError::Io(e)),
    };
    let client = open(&ep.pipe).await?;
    let (read, mut writer) = tokio::io::split(client);
    let mut reader = BufReader::new(read);
    let hello = Hello { hello: WIRE_VERSION, token: ep.token, bridge_version: bridge_version.to_string() };
    let mut line = serde_json::to_string(&hello).map_err(|e| ConnectError::Io(e.into()))?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await.map_err(ConnectError::Io)?;
    let answer = tokio::time::timeout(Duration::from_secs(5), wire::read_line(&mut reader, wire::MAX_HELLO))
        .await
        .map_err(|_| ConnectError::Refused)?;
    let Ok(Ok(Some(answer))) = answer else {
        return Err(ConnectError::Refused);
    };
    let reply: HelloReply = serde_json::from_str(&answer).map_err(|_| ConnectError::Refused)?;
    if !reply.ok {
        return Err(ConnectError::Version { app_version: reply.app_version });
    }
    Ok(Connection { reader, writer, app_version: reply.app_version })
}
