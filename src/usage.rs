use serde::Serialize;
use serde_json::Value;

use crate::codex::ReadError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsageSnapshot {
    pub schema_version: u8,
    pub profile_id: &'static str,
    pub provider: &'static str,
    pub label: &'static str,
    pub status: &'static str,
    pub source_observed_at: i64,
    pub received_at: i64,
    pub freshness_basis: &'static str,
    pub windows: Vec<UsageWindow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UsageWindow {
    pub key: &'static str,
    pub duration_seconds: Option<i64>,
    pub used_percent: Option<u8>,
    pub reset_at: Option<i64>,
}

pub(crate) fn from_codex(result: &Value, observed_at: i64) -> Result<UsageSnapshot, ReadError> {
    let bucket = match result.get("rateLimitsByLimitId") {
        Some(Value::Object(buckets)) if !buckets.is_empty() => buckets.get("codex"),
        Some(Value::Object(_)) | Some(Value::Null) | None => result
            .get("rateLimits")
            .filter(|bucket| bucket["limitId"].as_str() == Some("codex")),
        _ => return Err(ReadError::InvalidMessage),
    }
    .ok_or(ReadError::UnsupportedLimits)?;

    let windows: Vec<_> = ["primary", "secondary"]
        .into_iter()
        .filter_map(|key| {
            let window = bucket.get(key)?.as_object()?;
            Some(UsageWindow {
                key,
                duration_seconds: window
                    .get("windowDurationMins")
                    .and_then(Value::as_i64)
                    .filter(|minutes| *minutes > 0)
                    .and_then(|minutes| minutes.checked_mul(60)),
                used_percent: window
                    .get("usedPercent")
                    .and_then(Value::as_i64)
                    .filter(|percent| (0..=100).contains(percent))
                    .map(|percent| percent as u8),
                reset_at: window
                    .get("resetsAt")
                    .and_then(Value::as_i64)
                    .filter(|epoch| *epoch > 0),
            })
        })
        .collect();

    if windows.iter().all(|window| window.used_percent.is_none()) {
        return Err(ReadError::UnsupportedLimits);
    }

    Ok(UsageSnapshot {
        schema_version: 1,
        profile_id: "codex-default",
        provider: "codex",
        label: "Codex",
        status: "ok",
        source_observed_at: observed_at,
        received_at: observed_at,
        freshness_basis: "provider_read",
        windows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalizes_to_the_display_contract() {
        let provider = serde_json::from_str(include_str!("../tests/fixtures/codex_limits.json"))
            .expect("valid provider fixture");
        let expected: Value = serde_json::from_str(include_str!("../tests/fixtures/snapshot.json"))
            .expect("valid display fixture");
        let snapshot = from_codex(&provider, 1796905740).unwrap();
        assert_eq!(serde_json::to_value(snapshot).unwrap(), expected);
    }

    #[test]
    fn preserves_independent_windows_and_missing_values() {
        let response = json!({"rateLimits": {
            "limitId": "codex",
            "primary": {"usedPercent": 120, "windowDurationMins": i64::MAX, "resetsAt": -1},
            "secondary": {"usedPercent": 0, "windowDurationMins": 60}
        }});
        let snapshot = from_codex(&response, 1796905740).unwrap();
        assert_eq!(snapshot.windows[0].used_percent, None);
        assert_eq!(snapshot.windows[0].duration_seconds, None);
        assert_eq!(snapshot.windows[0].reset_at, None);
        assert_eq!(snapshot.windows[1].used_percent, Some(0));
        assert_eq!(snapshot.windows[1].duration_seconds, Some(3600));
        assert_eq!(snapshot.windows[1].reset_at, None);
    }

    #[test]
    fn rejects_an_unidentified_or_unusable_bucket() {
        let responses = [
            json!({"rateLimits": {"primary": {"usedPercent": 0}}}),
            json!({
                "rateLimits": {"limitId": "codex", "primary": {"usedPercent": 0}},
                "rateLimitsByLimitId": {"codex_other": {}}
            }),
            json!({"rateLimits": {"limitId": "codex", "primary": null}}),
        ];
        for response in responses {
            assert_eq!(
                from_codex(&response, 1796905740),
                Err(ReadError::UnsupportedLimits)
            );
        }
    }
}
