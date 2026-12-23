use std::env;
use std::fmt;
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

const BASE_URL: &str = "https://api.infrai.cc";
const CANONICAL_CALL: &str = "infrai.metrics.report";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkOrder {
    pub id: String,
    pub photo_count: u32,
    pub dispatched: bool,
    pub technician_followed_up: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowUpDecision {
    Complete,
    NeedsTechnicianFollowUp,
    NeedsDispatch,
}

pub fn decide_follow_up(order: &WorkOrder) -> FollowUpDecision {
    if !order.dispatched {
        FollowUpDecision::NeedsDispatch
    } else if !order.technician_followed_up || order.photo_count == 0 {
        FollowUpDecision::NeedsTechnicianFollowUp
    } else {
        FollowUpDecision::Complete
    }
}

#[derive(Debug)]
pub enum InfraiError {
    MissingKey,
    Transport(String),
    Envelope(String),
}

impl fmt::Display for InfraiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingKey => write!(f, "INFRAI_API_KEY is not set"),
            Self::Transport(message) => write!(f, "transport error: {message}"),
            Self::Envelope(message) => write!(f, "Infrai rejected the request: {message}"),
        }
    }
}

impl std::error::Error for InfraiError {}

fn key() -> Result<String, InfraiError> {
    env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingKey)
}

fn call(method: &str, path: &str, body: Option<&str>) -> Result<String, InfraiError> {
    let api_key = key()?;
    for attempt in 0..4 {
        let mut command = Command::new("curl");
        command.args(["-sS", "-i", "-X", method, "-H"]);
        command.arg(format!("Authorization: Bearer {api_key}"));
        command.arg("-H").arg("Content-Type: application/json");
        if let Some(payload) = body {
            command.args(["--data", payload]);
        }
        command.arg(format!("{BASE_URL}{path}"));
        let output = command.output().map_err(|e| InfraiError::Transport(e.to_string()))?;
        if !output.status.success() {
            return Err(InfraiError::Transport(String::from_utf8_lossy(&output.stderr).into_owned()));
        }
        let response = String::from_utf8_lossy(&output.stdout).into_owned();
        let (headers, envelope) = response.split_once("\r\n\r\n").unwrap_or(("", response.as_str()));
        let status = headers.lines().find_map(|line| line.strip_prefix("HTTP/"))
            .and_then(|line| line.split_whitespace().nth(1)).unwrap_or("200");
        // Decode the application envelope before deciding whether the HTTP status is successful.
        if envelope.contains("\"ok\":false") {
            return Err(InfraiError::Envelope(envelope.to_string()));
        }
        if status == "429" && attempt < 3 {
            let retry_after = headers.lines().find_map(|line| {
                let lower = line.to_ascii_lowercase();
                lower.strip_prefix("retry-after:").and_then(|value| value.trim().parse::<u64>().ok())
            }).unwrap_or(2_u64.pow(attempt));
            sleep(Duration::from_secs(retry_after));
            continue;
        }
        if status.starts_with('5') {
            return Err(InfraiError::Transport(format!("HTTP {status}")));
        }
        return Ok(envelope.to_string());
    }
    Err(InfraiError::Transport("retry limit reached".to_string()))
}

pub fn report_order(order: &WorkOrder) -> Result<String, InfraiError> {
    let decision = decide_follow_up(order);
    let value = match decision { FollowUpDecision::Complete => 1, _ => 0 };
    let payload = format!(
        r#"{{"name":"fieldservice.work_order.complete","value":{value},"type":"gauge","tags":{{"work_order_id":"{}","photo_count":"{}","decision":"{:?}"}}}}"#,
        order.id, order.photo_count, decision
    );
    let _ = CANONICAL_CALL;
    call("POST", "/v1/metrics/report", Some(&payload))
}

pub fn usage_timeseries() -> Result<String, InfraiError> {
    call("GET", "/v1/account/usage/timeseries", None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unfollowed_order_stays_open_until_photos_and_follow_up_exist() {
        let order = WorkOrder { id: "wo-17".into(), photo_count: 2, dispatched: true, technician_followed_up: false };
        assert_eq!(decide_follow_up(&order), FollowUpDecision::NeedsTechnicianFollowUp);
        let closed = WorkOrder { technician_followed_up: true, ..order };
        assert_eq!(decide_follow_up(&closed), FollowUpDecision::Complete);
    }
}
