use crate::usage::{UsageSnapshot, UsageWindow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    env,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    time::timeout,
};

pub const INPUT_LIMIT: u64 = 128 * 1024;
const CACHE_LIMIT: u64 = 4096;

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Window {
    used: u8,
    reset: Option<i64>,
}

#[derive(Deserialize, Serialize)]
struct Cache {
    observed_at: i64,
    five_hour: Option<Window>,
    seven_day: Option<Window>,
}

pub fn cache_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
    }?;
    Some(base.join("dev.quotaclock.desktop").join("claude.json"))
}

fn window(data: &Value) -> Option<Window> {
    let used = data.get("used_percentage")?.as_f64()?;
    if !(0.0..=100.0).contains(&used) {
        return None;
    }
    Some(Window {
        used: used.round() as u8,
        reset: data
            .get("resets_at")
            .and_then(Value::as_i64)
            .filter(|v| *v > 0),
    })
}

fn read(path: &Path) -> Option<Cache> {
    let mut data = Vec::new();
    File::open(path)
        .ok()?
        .take(CACHE_LIMIT + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() as u64 > CACHE_LIMIT {
        return None;
    }
    serde_json::from_slice(&data).ok()
}

fn write_cache(
    path: &Path,
    now: i64,
    five_hour: Option<Window>,
    seven_day: Option<Window>,
) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing cache directory"))?;
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(
        &mut temp,
        &Cache {
            observed_at: now,
            five_hour,
            seven_day,
        },
    )?;
    temp.flush()?;
    temp.persist(path).map_err(|failure| failure.error)?;
    Ok(())
}

pub fn capture(input: &[u8], now: i64, path: &Path) -> io::Result<bool> {
    if input.len() as u64 > INPUT_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "statusline input exceeded its size limit",
        ));
    }
    let root: Value = serde_json::from_slice(input)?;
    let rates = &root["rate_limits"];
    let five_hour = window(&rates["five_hour"]);
    let seven_day = window(&rates["seven_day"]);
    if five_hour.is_none() && seven_day.is_none() {
        // A missing documented field cannot extend the previous observation.
        return Ok(false);
    }
    if read(path)
        .is_some_and(|previous| previous.five_hour == five_hour && previous.seven_day == seven_day)
    {
        return Ok(true);
    }
    write_cache(path, now, five_hour, seven_day)?;
    Ok(true)
}

fn unified_window(data: &Value) -> Option<Window> {
    let utilization = data.get("utilization")?.as_f64()?;
    if !(0.0..=1.0).contains(&utilization) {
        return None;
    }
    Some(Window {
        used: (utilization * 100.0).round() as u8,
        reset: data
            .get("resetsAt")
            .and_then(Value::as_i64)
            .filter(|v| *v > 0),
    })
}

fn parse_rate_limit_event(line: &str) -> Option<(Option<Window>, Option<Window>)> {
    let root: Value = serde_json::from_str(line).ok()?;
    if root.get("type").and_then(Value::as_str) != Some("rate_limit_event") {
        return None;
    }
    let unified = root.get("rate_limit_info")?.get("unifiedWindows")?;
    let five_hour = unified_window(&unified["five_hour"]);
    let seven_day = unified_window(&unified["seven_day"]);
    if five_hour.is_none() && seven_day.is_none() {
        return None;
    }
    Some((five_hour, seven_day))
}

pub async fn probe_usage(
    mut command: Command,
    deadline: Duration,
    now: i64,
    path: &Path,
) -> Option<UsageSnapshot> {
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let found = timeout(deadline, async {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(windows) = parse_rate_limit_event(&line) {
                return Some(windows);
            }
        }
        None
    })
    .await
    .ok()
    .flatten();
    let _ = timeout(Duration::from_secs(1), child.kill()).await;
    let (five_hour, seven_day) = found?;
    write_cache(path, now, five_hour, seven_day).ok()?;
    snapshot(path, now)
}

pub fn snapshot(path: &Path, now: i64) -> Option<UsageSnapshot> {
    let cache = read(path)?;
    if !(0..1800).contains(&now.checked_sub(cache.observed_at)?) {
        return None;
    }
    let windows: Vec<_> = [
        ("primary", 18_000, cache.five_hour),
        ("secondary", 604_800, cache.seven_day),
    ]
    .into_iter()
    .filter_map(|(key, duration, window)| {
        window
            .filter(|window| window.used <= 100)
            .map(|window| UsageWindow {
                key,
                duration_seconds: Some(duration),
                used_percent: Some(window.used),
                reset_at: window.reset,
            })
    })
    .collect();
    if windows.is_empty() {
        return None;
    }
    Some(UsageSnapshot {
        schema_version: 1,
        profile_id: "claude-default",
        provider: "claude",
        label: "Claude",
        status: "ok",
        source_observed_at: cache.observed_at,
        received_at: cache.observed_at,
        freshness_basis: "passive_event",
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_only_quota_and_does_not_extend_identical_events() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("claude.json");
        let input = br#"{"session_id":"private-identity","rate_limits":{"five_hour":{"used_percentage":56.8,"resets_at":1796910000}}}"#;
        assert!(capture(input, 100, &path).unwrap());
        assert!(capture(input, 200, &path).unwrap());
        let snapshot = snapshot(&path, 250).unwrap();
        assert_eq!(snapshot.source_observed_at, 100);
        assert_eq!(snapshot.windows[0].used_percent, Some(57));
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("private-identity")
        );
        assert!(super::snapshot(&path, 1900).is_none());
    }

    #[test]
    fn parses_stream_json_rate_limit_event() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"unifiedWindows":{"five_hour":{"utilization":0.03,"resetsAt":1796941200},"seven_day":{"utilization":0.91,"resetsAt":1797026400}}}}"#;
        let (five, seven) = parse_rate_limit_event(line).unwrap();
        assert_eq!(five.as_ref().unwrap().used, 3);
        assert_eq!(five.unwrap().reset, Some(1796941200));
        assert_eq!(seven.as_ref().unwrap().used, 91);
        assert_eq!(seven.unwrap().reset, Some(1797026400));
    }
}
