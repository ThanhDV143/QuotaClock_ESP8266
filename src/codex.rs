use std::fmt;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

use crate::usage::{UsageSnapshot, from_codex};

const MAX_FRAME_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    Spawn,
    Io,
    Timeout,
    Closed,
    FrameTooLarge,
    InvalidMessage,
    UnexpectedRequest,
    AccountChanged,
    Rejected,
    AuthenticationRequired,
    UnsupportedAccount,
    UnsupportedLimits,
    Clock,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Codex quota read failed: {self:?}")
    }
}

impl std::error::Error for ReadError {}

/// Owns one child for a single, read-only App Server exchange.
/// The spike supplies a fake executable in its integration test.
pub async fn read_usage(
    mut command: Command,
    deadline: Duration,
) -> Result<UsageSnapshot, ReadError> {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| ReadError::Spawn)?;

    let input = child.stdin.take().ok_or(ReadError::Io)?;
    let output = child.stdout.take().ok_or(ReadError::Io)?;
    let result = timeout(deadline, exchange(input, output))
        .await
        .unwrap_or(Err(ReadError::Timeout));
    let _ = timeout(Duration::from_secs(1), child.kill()).await;
    result
}

async fn exchange(mut input: ChildStdin, output: ChildStdout) -> Result<UsageSnapshot, ReadError> {
    let mut output = BufReader::new(output);
    send(
        &mut input,
        json!({"id": 1, "method": "initialize", "params": {
            "clientInfo": {"name": "quotaclock", "version": env!("CARGO_PKG_VERSION")}
        }}),
    )
    .await?;
    read_response(&mut output, 1).await?;
    send(&mut input, json!({"method": "initialized"})).await?;
    send(
        &mut input,
        json!({"id": 2, "method": "account/read", "params": {
            "refreshToken": false
        }}),
    )
    .await?;
    let account = read_response(&mut output, 2).await?;
    match account.get("account") {
        Some(Value::Null) => return Err(ReadError::AuthenticationRequired),
        Some(account) if account["type"].as_str() == Some("chatgpt") => {}
        Some(account) if account["type"].is_string() => return Err(ReadError::UnsupportedAccount),
        _ => return Err(ReadError::InvalidMessage),
    }

    send(
        &mut input,
        json!({"id": 3, "method": "account/rateLimits/read"}),
    )
    .await?;
    let limits = read_response(&mut output, 3).await?;
    let received_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ReadError::Clock)?
        .as_secs();
    from_codex(
        &limits,
        i64::try_from(received_at).map_err(|_| ReadError::Clock)?,
    )
}

async fn send(input: &mut ChildStdin, message: Value) -> Result<(), ReadError> {
    let mut bytes = serde_json::to_vec(&message).map_err(|_| ReadError::InvalidMessage)?;
    bytes.push(b'\n');
    input.write_all(&bytes).await.map_err(|_| ReadError::Io)
}

async fn read_response(output: &mut BufReader<ChildStdout>, id: u64) -> Result<Value, ReadError> {
    let mut line = Vec::new();
    loop {
        line.clear();
        let count = (&mut *output)
            .take((MAX_FRAME_BYTES + 1) as u64)
            .read_until(b'\n', &mut line)
            .await
            .map_err(|_| ReadError::Io)?;
        if count > MAX_FRAME_BYTES {
            return Err(ReadError::FrameTooLarge);
        }
        if line.last() != Some(&b'\n') {
            return Err(ReadError::Closed);
        }

        let mut message: Value =
            serde_json::from_slice(&line).map_err(|_| ReadError::InvalidMessage)?;
        let message = message.as_object_mut().ok_or(ReadError::InvalidMessage)?;
        if let Some(method) = message.get("method") {
            if message.contains_key("id") {
                return Err(ReadError::UnexpectedRequest);
            }
            let method = method.as_str().ok_or(ReadError::InvalidMessage)?;
            if id == 3 && method == "account/updated" {
                return Err(ReadError::AccountChanged);
            }
            continue;
        }
        if message.get("id").and_then(Value::as_u64) != Some(id) {
            return Err(ReadError::InvalidMessage);
        }
        if message.contains_key("error") {
            return Err(ReadError::Rejected);
        }
        return message.remove("result").ok_or(ReadError::InvalidMessage);
    }
}
