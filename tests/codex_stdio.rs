use std::io::{self, BufRead, Write};
use std::time::Duration;

use quotaclock::codex::{ReadError, read_usage};
use quotaclock::device::{DeliveryError, FakeDevice, LiveUpdate};
use serde_json::{Value, json};
use tokio::process::Command;

const FIXTURE: &str = include_str!("fixtures/codex_limits.json");
const SESSION: &str = "mock-session";

// The integration executable also plays the fake Codex child. Its child mode only
// reads fixtures from this repository and writes protocol lines to its own stdout.
fn main() {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--fake-codex") {
        serve_fake(&args.next().expect("fake scenario"));
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(run_spike());
}

fn fake(scenario: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--fake-codex", scenario]);
    command
}

async fn run_spike() {
    let deadline = Duration::from_secs(5);
    let snapshot = read_usage(fake("ok"), deadline).await.unwrap();
    assert_eq!(snapshot.windows.len(), 2);
    assert_eq!(snapshot.windows[0].used_percent, Some(42));
    assert_eq!(snapshot.windows[1].used_percent, Some(0));

    let sent_at = snapshot.received_at;
    let make_update = |session, sequence, profiles| LiveUpdate {
        schema_version: 1,
        sender_session: session,
        sequence,
        sent_at,
        profiles,
    };
    let update = make_update(SESSION, 7, vec![snapshot.clone()]);
    let payload = serde_json::to_string(&update).unwrap();
    assert!(payload.len() <= 8192);
    assert!(!payload.contains("mock-account-id"));
    assert!(!payload.contains("example.invalid"));
    assert!(!payload.contains("codex_other"));
    let mut display = FakeDevice::new(SESSION);
    assert_eq!(display.receive(update), Ok(7));
    assert_eq!(display.receive(make_update(SESSION, 7, vec![])), Ok(7));
    assert_eq!(display.profiles(), std::slice::from_ref(&snapshot));
    assert_eq!(
        display.receive(make_update("other-session", 8, vec![])),
        Err(DeliveryError::WrongSession)
    );
    assert_eq!(
        display.receive(make_update(SESSION, 6, vec![])),
        Err(DeliveryError::OutOfOrder)
    );
    assert_eq!(
        display.receive(make_update(SESSION, 8, vec![snapshot; 3])),
        Err(DeliveryError::InvalidUpdate)
    );
    assert_eq!(display.receive(make_update(SESSION, 8, vec![])), Ok(8));
    assert!(display.profiles().is_empty());
    println!("PASS: fake Codex quota normalized and delivered to a fake display");

    for (scenario, expected) in [
        ("invalid-json", ReadError::InvalidMessage),
        ("wrong-id", ReadError::InvalidMessage),
        ("eof", ReadError::Closed),
        ("large-frame", ReadError::FrameTooLarge),
        ("server-request", ReadError::UnexpectedRequest),
        ("account-switch", ReadError::AccountChanged),
        ("no-account", ReadError::AuthenticationRequired),
        ("api-key", ReadError::UnsupportedAccount),
        ("rejected", ReadError::Rejected),
    ] {
        assert_eq!(read_usage(fake(scenario), deadline).await, Err(expected));
        println!("PASS: {scenario}");
    }
    assert_eq!(
        read_usage(fake("timeout"), Duration::from_millis(400)).await,
        Err(ReadError::Timeout)
    );
    println!("PASS: deadline closes a stalled child");
    assert!(
        tokio::time::timeout(
            Duration::from_millis(400),
            read_usage(fake("timeout"), deadline)
        )
        .await
        .is_err()
    );
    println!("PASS: caller can cancel a stalled exchange");
}

fn serve_fake(scenario: &str) {
    let input = io::stdin().lock();
    let mut input = input
        .lines()
        .map(|line| serde_json::from_str::<Value>(&line.unwrap()).expect("valid JSON-RPC request"));
    let mut output = io::stdout().lock();
    let mut reply = |message: Value| {
        writeln!(output, "{message}").unwrap();
        output.flush().unwrap();
    };

    let initialization = input.next().unwrap();
    assert_eq!(initialization["method"], "initialize");
    assert_eq!(initialization["id"], 1);
    match scenario {
        "timeout" => {
            std::thread::sleep(Duration::from_secs(15));
            return;
        }
        "eof" => return,
        "invalid-json" => {
            writeln!(output, "invalid JSON fixture").unwrap();
            return;
        }
        "large-frame" => {
            writeln!(output, "{}", "x".repeat(1024 * 1024 + 1)).ok();
            return;
        }
        "wrong-id" => {
            reply(json!({"id": 99, "result": {}}));
            return;
        }
        _ => reply(json!({"id": 1, "result": {"userAgent": "mock"}})),
    }
    assert_eq!(input.next().unwrap(), json!({"method": "initialized"}));
    assert_eq!(
        input.next().unwrap(),
        json!({"id": 2, "method": "account/read", "params": {"refreshToken": false}})
    );
    let account = match scenario {
        "no-account" => Value::Null,
        "api-key" => json!({"type": "apiKey"}),
        _ => json!({"type": "chatgpt", "email": "fixture@example.invalid", "planType": "plus"}),
    };
    reply(json!({"id": 2, "result": {"account": account, "requiresOpenaiAuth": true}}));
    if matches!(scenario, "no-account" | "api-key") {
        return;
    }
    assert_eq!(
        input.next().unwrap(),
        json!({"id": 3, "method": "account/rateLimits/read"})
    );

    match scenario {
        "server-request" => {
            reply(json!({"id": 9, "method": "item/commandExecution/requestApproval"}))
        }
        "account-switch" => {
            reply(json!({"method": "account/updated", "params": {"authMode": null}}))
        }
        "rejected" => {
            reply(json!({"id": 3, "error": {"code": -32000, "message": "fixture error"}}))
        }
        "ok" => {
            reply(json!({"method": "account/rateLimits/updated", "params": {}}));
            let limits: Value = serde_json::from_str(FIXTURE).unwrap();
            reply(json!({"id": 3, "result": limits}));
        }
        _ => panic!("unknown fake scenario"),
    }
}
