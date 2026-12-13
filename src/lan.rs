use std::{
    collections::BTreeMap,
    net::{Ipv4Addr, SocketAddr, UdpSocket},
    time::{Duration, Instant},
};

use hmac::{Hmac, Mac};
use reqwest::{Client, Response, redirect::Policy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::usage::UsageSnapshot;

const PATH: &str = "/qc/v1";
const DISCOVERY_PORT: u16 = 41234;
const DISCOVERY_PROBE: &[u8] = b"QC1-DISCOVER";
const MAX_BODY: usize = 4096;
const STALE_SECONDS: i64 = 900;
const EXPIRE_SECONDS: i64 = 1800;
type Tag = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Digital,
    Analog,
    Simple,
    Weather,
    Forecast,
    Photo,
    Flip,
    Developer,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DisplaySettings {
    pub revision: u32,
    pub face: Face,
    pub brightness: u8,
    pub night_brightness: u8,
    pub night_start: u8,
    pub night_end: u8,
    pub night_enabled: bool,
    pub hour12: bool,
    pub timezone: String,
    pub accent: u16,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            revision: 0,
            face: Face::Digital,
            brightness: 60,
            night_brightness: 15,
            night_start: 22,
            night_end: 7,
            night_enabled: false,
            hour12: false,
            timezone: "ICT-7".into(),
            accent: 0x07ef,
        }
    }
}

impl DisplaySettings {
    pub fn valid(&self) -> bool {
        self.brightness <= 100
            && self.night_brightness <= 100
            && self.night_start < 24
            && self.night_end < 24
            && (!self.night_enabled || self.night_start != self.night_end)
            && matches!(
                self.timezone.as_str(),
                "ICT-7"
                    | "UTC0"
                    | "JST-9"
                    | "SGT-8"
                    | "AEST-10AEDT,M10.1.0,M4.1.0/3"
                    | "GMT0BST,M3.5.0/1,M10.5.0"
                    | "CET-1CEST,M3.5.0/2,M10.5.0/3"
                    | "EST5EDT,M3.2.0,M11.1.0"
                    | "PST8PDT,M3.2.0,M11.1.0"
            )
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Hello {
    pub protocol: u8,
    pub model: String,
    pub device: String,
    pub boot: String,
    pub next: u32,
    pub version: String,
    #[serde(default)]
    pub pin_pairing: bool,
    #[serde(default)]
    pub lan_ota: bool,
    #[serde(default)]
    pub standalone: bool,
}

impl Hello {
    fn valid(&self) -> bool {
        self.protocol == 1
            && self.model == "sdpro-esp8266"
            && self.next > 0
            && is_hex(&self.device, 6)
            && is_hex(&self.boot, 32)
            && self.version.len() <= 24
            && self
                .version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
    }
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Discovery {
    Compatible {
        device: String,
        version: String,
        pin_pairing: bool,
    },
    Upstream {
        version: String,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct DiscoveredClock {
    pub address: String,
    pub device: String,
    pub version: String,
    #[serde(default)]
    pub pin_pairing: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PinChallenge {
    pub device: String,
    pub nonce: String,
    #[serde(alias = "expires_in")]
    pub expires: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanError {
    Address,
    Network,
    Incompatible,
    Secret,
    Pin,
    Expired,
    Busy,
    Untrusted,
    Invalid,
    Conflict,
    Device,
}

impl LanError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Address => "Enter a private IPv4 address on your local network.",
            Self::Network => "The clock did not reply on the local network.",
            Self::Incompatible => "This clock does not expose the required QuotaClock protocol.",
            Self::Secret => "Enter the 32 hexadecimal characters shown on the clock.",
            Self::Pin => "Wrong 6-digit PIN. Check the clock screen and try again.",
            Self::Expired => "The pairing PIN expired. Request a new PIN on the clock.",
            Self::Busy => "A pairing PIN is already shown on the clock. Wait a few seconds and try again.",
            Self::Untrusted => "The clock identity or signed reply could not be verified.",
            Self::Invalid => "The display settings are outside the supported range.",
            Self::Conflict => "The clock settings changed. Read them again before applying.",
            Self::Device => "The clock could not complete the request.",
        }
    }
}

#[derive(Serialize)]
pub struct LiveProfile {
    pub provider: &'static str,
    pub age: u16,
    pub windows: Vec<LiveWindow>,
}

#[derive(Serialize)]
pub struct LiveWindow {
    pub minutes: Option<u32>,
    pub used: Option<u8>,
    pub reset: Option<i64>,
}

impl LiveProfile {
    pub fn from_snapshot(snapshot: &UsageSnapshot, now: i64) -> Option<Self> {
        let age = now.checked_sub(snapshot.source_observed_at)?;
        if !(0..EXPIRE_SECONDS).contains(&age) || snapshot.windows.len() > 2 {
            return None;
        }
        Some(Self {
            provider: snapshot.provider,
            age: age as u16,
            windows: snapshot
                .windows
                .iter()
                .map(|window| LiveWindow {
                    minutes: window
                        .duration_seconds
                        .and_then(|duration| u32::try_from(duration / 60).ok()),
                    used: window.used_percent.filter(|used| *used <= 100),
                    reset: window.reset_at,
                })
                .collect(),
        })
    }
}

pub fn snapshot_state(snapshot: &UsageSnapshot, now: i64) -> &'static str {
    match now.checked_sub(snapshot.source_observed_at) {
        Some(age) if (0..STALE_SECONDS).contains(&age) => "live",
        Some(age) if (STALE_SECONDS..EXPIRE_SECONDS).contains(&age) => "stale",
        _ => "expired",
    }
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Operation<'a> {
    Status,
    Set { config: &'a DisplaySettings },
    Live { profiles: &'a [LiveProfile] },
    Unpair,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ClockState {
    pub config: DisplaySettings,
    pub storage_ready: bool,
    pub heap: u32,
    pub time_ok: bool,
}

pub struct PairedClock {
    client: Client,
    origin: String,
    key: [u8; 16],
    pub device: String,
    pub version: String,
    pub lan_ota: bool,
}

fn origin(address: &str) -> Result<String, LanError> {
    let ip: Ipv4Addr = address.parse().map_err(|_| LanError::Address)?;
    // Keep the device adapter off public interfaces and the local application loopback.
    if !ip.is_private() && !ip.is_link_local() {
        return Err(LanError::Address);
    }
    Ok(format!("http://{ip}"))
}

fn client() -> Result<Client, LanError> {
    Client::builder()
        .no_proxy()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|_| LanError::Network)
}

async fn read_body(mut response: Response) -> Result<Vec<u8>, LanError> {
    if response
        .content_length()
        .is_some_and(|size| size > MAX_BODY as u64)
    {
        return Err(LanError::Untrusted);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| LanError::Network)? {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(LanError::Untrusted);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

async fn hello(client: &Client, origin: &str) -> Result<Hello, LanError> {
    let response = client
        .get(format!("{origin}{PATH}/hello"))
        .send()
        .await
        .map_err(|_| LanError::Network)?;
    if !response.status().is_success() {
        return Err(LanError::Incompatible);
    }
    let hello: Hello =
        serde_json::from_slice(&read_body(response).await?).map_err(|_| LanError::Incompatible)?;
    if !hello.valid() {
        return Err(LanError::Incompatible);
    }
    Ok(hello)
}

pub async fn discover(address: &str) -> Result<Discovery, LanError> {
    let origin = origin(address)?;
    let client = client()?;
    match hello(&client, &origin).await {
        Ok(found) => Ok(Discovery::Compatible {
            device: found.device,
            version: found.version,
            pin_pairing: found.pin_pairing,
        }),
        Err(LanError::Incompatible) => {
            let response = client
                .get(format!("{origin}/version"))
                .send()
                .await
                .map_err(|_| LanError::Network)?;
            if !response.status().is_success() {
                return Err(LanError::Incompatible);
            }
            let bytes = read_body(response).await?;
            let version = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|v| v.trim().strip_prefix("SmartClock-OSS V"))
                .filter(|v| {
                    !v.is_empty()
                        && v.len() < 24
                        && v.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                })
                .ok_or(LanError::Incompatible)?;
            Ok(Discovery::Upstream {
                version: version.into(),
            })
        }
        Err(error) => Err(error),
    }
}

#[derive(Deserialize)]
struct DiscoveryPacket {
    protocol: u8,
    #[serde(default)]
    model: String,
    device: String,
    version: String,
    ip: String,
    #[serde(default)]
    pin_pairing: bool,
}

fn scan_clocks_blocking() -> Vec<DiscoveredClock> {
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else {
        return Vec::new();
    };
    let _ = socket.set_broadcast(true);
    let _ = socket.set_read_timeout(Some(Duration::from_millis(150)));
    let target: SocketAddr = SocketAddr::from(([255, 255, 255, 255], DISCOVERY_PORT));
    let _ = socket.send_to(DISCOVERY_PROBE, target);

    let start = Instant::now();
    let mut resent = false;
    let mut found: BTreeMap<String, DiscoveredClock> = BTreeMap::new();
    let mut buf = [0u8; 512];
    while start.elapsed() < Duration::from_millis(1200) {
        if !resent && start.elapsed() >= Duration::from_millis(300) {
            let _ = socket.send_to(DISCOVERY_PROBE, target);
            resent = true;
        }
        match socket.recv_from(&mut buf) {
            Ok((len, src)) => {
                let Ok(packet) = serde_json::from_slice::<DiscoveryPacket>(&buf[..len]) else {
                    continue;
                };
                if packet.protocol != 1
                    || (!packet.model.is_empty() && packet.model != "sdpro-esp8266")
                    || !is_hex(&packet.device, 6)
                    || packet.version.len() > 24
                {
                    continue;
                }
                let address = packet
                    .ip
                    .parse::<Ipv4Addr>()
                    .ok()
                    .filter(|ip| ip.is_private() || ip.is_link_local())
                    .or_else(|| match src.ip() {
                        std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() => {
                            Some(ip)
                        }
                        _ => None,
                    });
                let Some(ip) = address else {
                    continue;
                };
                found.insert(
                    packet.device.clone(),
                    DiscoveredClock {
                        address: ip.to_string(),
                        device: packet.device,
                        version: packet.version,
                        pin_pairing: packet.pin_pairing,
                    },
                );
            }
            Err(_) => continue,
        }
    }
    let mut list: Vec<_> = found.into_values().collect();
    list.sort_by(|a, b| a.address.cmp(&b.address));
    list
}

pub async fn scan_clocks() -> Vec<DiscoveredClock> {
    tokio::task::spawn_blocking(scan_clocks_blocking)
        .await
        .unwrap_or_default()
}

#[derive(Serialize)]
struct SetupWifiRequest<'a> {
    ssid: &'a str,
    password: &'a str,
    tz: &'a str,
}

#[derive(Deserialize)]
struct SetupWifiReply {
    ok: bool,
    device: String,
    key: String,
}

pub async fn setup_new_clock(
    ssid: &str,
    password: &str,
    tz: &str,
) -> Result<(String, String), LanError> {
    let ssid = ssid.trim();
    if ssid.is_empty() || ssid.len() > 32 || password.len() > 64 {
        return Err(LanError::Invalid);
    }
    let client = client()?;
    let body = serde_json::to_vec(&SetupWifiRequest { ssid, password, tz })
        .map_err(|_| LanError::Invalid)?;
    let response = client
        .post("http://192.168.143.98/qc/v1/setup/wifi")
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| LanError::Network)?;
    if response.status().as_u16() != 200 {
        return Err(LanError::Device);
    }
    let bytes = read_body(response).await?;
    let reply: SetupWifiReply =
        serde_json::from_slice(&bytes).map_err(|_| LanError::Untrusted)?;
    if !reply.ok || !is_hex(&reply.device, 6) || !is_hex(&reply.key, 32) {
        return Err(LanError::Untrusted);
    }
    Ok((reply.device, reply.key))
}

pub async fn start_pin_pairing(address: &str) -> Result<PinChallenge, LanError> {
    let origin = origin(address)?;
    let client = client()?;
    let response = client
        .post(format!("{origin}{PATH}/pair/start"))
        .send()
        .await
        .map_err(|_| LanError::Network)?;
    match response.status().as_u16() {
        200 => {
            let body = read_body(response).await?;
            let challenge: PinChallenge =
                serde_json::from_slice(&body).map_err(|_| LanError::Incompatible)?;
            if !is_hex(&challenge.device, 6) || !is_hex(&challenge.nonce, 32) {
                return Err(LanError::Incompatible);
            }
            Ok(challenge)
        }
        404 | 405 => Err(LanError::Incompatible),
        429 => Err(LanError::Busy),
        _ => Err(LanError::Device),
    }
}

#[derive(Serialize)]
struct PinFinishRequest<'a> {
    nonce: &'a str,
    pin: &'a str,
}

#[derive(Deserialize)]
struct PinFinishReply {
    device: String,
    key: String,
}

fn normalize_pin(pin: &str) -> Option<String> {
    let digits: String = pin
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()) {
        Some(digits)
    } else {
        None
    }
}

impl PairedClock {
    pub async fn pair_with_pin(
        address: &str,
        nonce: &str,
        pin: &str,
    ) -> Result<(Self, String, ClockState), LanError> {
        if !is_hex(nonce, 32) {
            return Err(LanError::Invalid);
        }
        let pin = normalize_pin(pin).ok_or(LanError::Pin)?;
        let origin = origin(address)?;
        let client = client()?;
        let body = serde_json::to_vec(&PinFinishRequest { nonce, pin: &pin })
            .map_err(|_| LanError::Invalid)?;
        let response = client
            .post(format!("{origin}{PATH}/pair/finish"))
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|_| LanError::Network)?;
        match response.status().as_u16() {
            200 => {
                let bytes = read_body(response).await?;
                let reply: PinFinishReply =
                    serde_json::from_slice(&bytes).map_err(|_| LanError::Untrusted)?;
                if !is_hex(&reply.device, 6) || !is_hex(&reply.key, 32) {
                    return Err(LanError::Untrusted);
                }
                let (clock, state) = Self::pair(address, &reply.key).await?;
                if clock.device != reply.device {
                    return Err(LanError::Untrusted);
                }
                Ok((clock, reply.key, state))
            }
            403 => Err(LanError::Pin),
            410 => Err(LanError::Expired),
            400 => Err(LanError::Invalid),
            _ => Err(LanError::Device),
        }
    }

    pub async fn pair(address: &str, displayed_key: &str) -> Result<(Self, ClockState), LanError> {
        let displayed_key = displayed_key.trim();
        if displayed_key.len() != 32 || !displayed_key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(LanError::Secret);
        }
        let key = hex::decode(displayed_key)
            .ok()
            .and_then(|key| key.try_into().ok())
            .ok_or(LanError::Secret)?;
        let origin = origin(address)?;
        let client = client()?;
        let found = hello(&client, &origin).await?;
        let clock = Self {
            client,
            origin,
            key,
            device: found.device.clone(),
            version: found.version.clone(),
            lan_ota: found.lan_ota,
        };
        let state = clock.request(found, Operation::Status).await?;
        Ok((clock, state))
    }

    pub async fn exchange(&self, operation: Operation<'_>) -> Result<ClockState, LanError> {
        let found = hello(&self.client, &self.origin).await?;
        if found.device != self.device {
            return Err(LanError::Untrusted);
        }
        self.request(found, operation).await
    }

    pub async fn ota_update(&self, image: &[u8]) -> Result<(), LanError> {
        if image.len() < 16384 || image.len() > 0x7E000 || image[0] != 0xE9 {
            return Err(LanError::Invalid);
        }
        let found = hello(&self.client, &self.origin).await?;
        if found.device != self.device {
            return Err(LanError::Untrusted);
        }
        if !found.lan_ota {
            return Err(LanError::Incompatible);
        }
        let sha = hex::encode(Sha256::digest(image));
        let tag = message_tag(&self.key, "ota", "POST", &found, sha.as_bytes());
        let boundary = "----QuotaClockOTA7d3a9f";
        let mut body = Vec::with_capacity(image.len() + 256);
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"firmware\"; filename=\"firmware.bin\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(image);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let ota_client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(60))
            .build()
            .map_err(|_| LanError::Network)?;
        let response = ota_client
            .post(format!("{}{PATH}/ota", self.origin))
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .header("X-QC-Sequence", found.next.to_string())
            .header("X-QC-Tag", hex::encode(tag.finalize().into_bytes()))
            .header("X-QC-Sha256", sha)
            .body(body)
            .send()
            .await
            .map_err(|_| LanError::Network)?;
        if response.status().as_u16() == 200 {
            Ok(())
        } else {
            Err(LanError::Device)
        }
    }

    async fn request(
        &self,
        found: Hello,
        operation: Operation<'_>,
    ) -> Result<ClockState, LanError> {
        if matches!(&operation, Operation::Set { config } if !config.valid()) {
            return Err(LanError::Invalid);
        }
        let body = serde_json::to_vec(&operation).map_err(|_| LanError::Invalid)?;
        if body.len() > MAX_BODY {
            return Err(LanError::Invalid);
        }
        let tag = message_tag(&self.key, "request", "POST", &found, &body);
        let response = self
            .client
            .post(format!("{}{PATH}", self.origin))
            .header("Content-Type", "application/json")
            .header("X-QC-Sequence", found.next.to_string())
            .header("X-QC-Tag", hex::encode(tag.finalize().into_bytes()))
            .body(body)
            .send()
            .await
            .map_err(|_| LanError::Network)?;
        let status = response.status().as_u16();
        let reply_tag = response
            .headers()
            .get("X-QC-Tag")
            .and_then(|v| v.to_str().ok())
            .filter(|v| is_hex(v, 64))
            .and_then(|v| hex::decode(v).ok())
            .ok_or(LanError::Untrusted)?;
        let reply = read_body(response).await?;
        message_tag(&self.key, "response", &status.to_string(), &found, &reply)
            .verify_slice(&reply_tag)
            .map_err(|_| LanError::Untrusted)?;
        match status {
            200 => serde_json::from_slice(&reply).map_err(|_| LanError::Untrusted),
            400 => Err(LanError::Invalid),
            409 => Err(LanError::Conflict),
            _ => Err(LanError::Device),
        }
    }
}

fn message_tag(key: &[u8; 16], kind: &str, verb: &str, hello: &Hello, body: &[u8]) -> Tag {
    let hashed = hex::encode(Sha256::digest(body));
    let message = format!(
        "qc1\n{kind}\n{verb}\n{PATH}\n{}\n{}\n{}\n{hashed}\n",
        hello.device, hello.boot, hello.next
    );
    let mut tag = Tag::new_from_slice(key).expect("HMAC accepts 16-byte keys");
    tag.update(message.as_bytes());
    tag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_public_loopback_and_url_inputs() {
        for address in [
            "127.0.0.1",
            "8.8.8.8",
            "192.168.0.2:80",
            "http://192.168.0.2",
        ] {
            assert_eq!(origin(address), Err(LanError::Address));
        }
        assert_eq!(origin("192.168.0.107").unwrap(), "http://192.168.0.107");
    }

    #[test]
    fn tags_bind_boot_counter_direction_and_body() {
        let key = [0x5a; 16];
        let mut hello = Hello {
            protocol: 1,
            model: "sdpro-esp8266".into(),
            device: "00cafe".into(),
            boot: "00112233445566778899aabbccddeeff".into(),
            next: 7,
            version: "0.1.0".into(),
            pin_pairing: true,
            lan_ota: true,
            standalone: true,
        };
        let valid = message_tag(&key, "request", "POST", &hello, b"{}")
            .finalize()
            .into_bytes();
        assert!(
            message_tag(&key, "request", "POST", &hello, b"{}")
                .verify_slice(&valid)
                .is_ok()
        );
        assert!(
            message_tag(&key, "response", "200", &hello, b"{}")
                .verify_slice(&valid)
                .is_err()
        );
        assert!(
            message_tag(&key, "request", "POST", &hello, b"{ }")
                .verify_slice(&valid)
                .is_err()
        );
        hello.next += 1;
        assert!(
            message_tag(&key, "request", "POST", &hello, b"{}")
                .verify_slice(&valid)
                .is_err()
        );
    }

    #[test]
    fn checks_a_signed_response_over_loopback_http() {
        use std::{
            io::{BufRead, BufReader, Read, Write},
            net::TcpListener,
        };

        let key = [0x5a; 16];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let challenge = Hello {
            protocol: 1,
            model: "sdpro-esp8266".into(),
            device: "00cafe".into(),
            boot: "00112233445566778899aabbccddeeff".into(),
            next: 7,
            version: "1.3.2-qc.1".into(),
            pin_pairing: false,
            lan_ota: false,
            standalone: false,
        };
        let server_hello = challenge.clone();
        let server = std::thread::spawn(move || {
            for tamper in [false, true] {
                let (stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                assert!(line.starts_with("POST /qc/v1 HTTP/1.1"));
                let mut tag = None;
                let mut length = None;
                loop {
                    line.clear();
                    assert!(reader.read_line(&mut line).unwrap() > 0);
                    if line == "\r\n" {
                        break;
                    }
                    let (name, value) = line.trim_end().split_once(':').unwrap();
                    if name.eq_ignore_ascii_case("x-qc-tag") {
                        tag = Some(hex::decode(value.trim()).unwrap());
                    }
                    if name.eq_ignore_ascii_case("content-length") {
                        length = Some(value.trim().parse::<usize>().unwrap());
                    }
                }
                let mut request = vec![0; length.unwrap()];
                reader.read_exact(&mut request).unwrap();
                assert_eq!(request, br#"{"op":"status"}"#);
                message_tag(&key, "request", "POST", &server_hello, &request)
                    .verify_slice(&tag.unwrap())
                    .unwrap();
                let mut response = serde_json::to_vec(&ClockState {
                    config: DisplaySettings::default(),
                    storage_ready: true,
                    heap: 29320,
                    time_ok: true,
                })
                .unwrap();
                let signed = message_tag(&key, "response", "200", &server_hello, &response)
                    .finalize()
                    .into_bytes();
                if tamper {
                    response.push(b' ');
                }
                let mut stream = reader.into_inner();
                write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\nX-QC-Tag: {}\r\n\r\n", response.len(), hex::encode(signed)).unwrap();
                stream.write_all(&response).unwrap();
            }
        });
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let clock = PairedClock {
                client: client().unwrap(),
                origin: format!("http://{address}"),
                key,
                device: challenge.device.clone(),
                version: challenge.version.clone(),
                lan_ota: false,
            };
            let trusted = clock
                .request(challenge.clone(), Operation::Status)
                .await
                .unwrap();
            assert_eq!(trusted.heap, 29320);
            assert!(matches!(
                clock.request(challenge, Operation::Status).await,
                Err(LanError::Untrusted)
            ));
        });
        server.join().unwrap();
    }

    #[test]
    fn normalizes_six_digit_pins() {
        assert_eq!(normalize_pin("123 456").as_deref(), Some("123456"));
        assert_eq!(normalize_pin("004-912").as_deref(), Some("004912"));
        assert_eq!(normalize_pin(" 987654 ").as_deref(), Some("987654"));
        assert_eq!(normalize_pin("12345"), None);
        assert_eq!(normalize_pin("12345a"), None);
    }
}
