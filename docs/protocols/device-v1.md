# SD Pro device protocol v1

QuotaClock uses the pinned SD Pro ESP8266 firmware overlay for display control. The installed SmartClock-OSS 1.3.2 release provides read-only version discovery in the companion.

## Setup and trust

### Home Wi-Fi discovery & 6-digit PIN pairing (v1.3.2-qc.2+)

Once the clock is connected to your home Wi-Fi, it listens on UDP port `41234` for `QC1-DISCOVER` broadcasts and replies with its device ID, firmware version, IP, and `pin_pairing: true`.

To pair without switching Wi-Fi networks:
1. The desktop app sends `POST /qc/v1/pair/start` over the private LAN.
2. The clock displays a random 6-digit PIN for 90 seconds and returns `{ device, nonce, expires }` (with a 5-second cooldown to prevent spam).
3. The user enters the 6-digit PIN in the app, which sends `POST /qc/v1/pair/finish` with `{ nonce, pin }` (at most 3 attempts; 3 wrong attempts cancel the session).
4. On match, the clock generates and persists a fresh 128-bit key, returns `{ device, key }`, and immediately clears the PIN screen. The app verifies the key via a signed `status` exchange and stores it in Windows Credential Manager.

### Legacy AP pairing fallback

The setup AP flow remains available: join the clock's WPA2 setup network, open `http://192.168.4.1/`, sign in with the screen password, and choose **Show QuotaClock pairing code** to display the 32-character hex key for two minutes. Unpairing removes the device's stored key and clears live values.

LAN operations use HMAC-SHA-256 over HTTP. The MAC authenticates device responses and application writes. Quota values and display settings are visible to network peers. The pairing key and provider credentials stay outside the LAN protocol. Use the app's explicit private-LAN opt-in. The upstream settings and photo upload pages are available through the protected setup interface.

## Wire format

`GET /qc/v1/hello` gives `protocol`, `model`, `device`, `boot`, `next` and `version`. The client treats this discovery document as untrusted until a signed response verifies it. The model is `sdpro-esp8266`. The device label consists of 6 lowercase hex digits and the boot nonce consists of 32 lowercase hex digits. `next` is a positive decimal sequence.

`POST /qc/v1` carries an operation and the `X-QC-Sequence` and `X-QC-Tag` headers. The tag is lowercase hex HMAC-SHA-256 using the 16-byte key. The signed canonical message is the following newline-separated record with a final newline.

```text
qc1
request
POST
/qc/v1
device
boot
sequence
sha256(body)
```

A reply binds `response` and the decimal HTTP status in place of `request` and `POST`. The body hash covers the exact bytes. The firmware compares the expected sequence and tag before decoding JSON. Invalid signatures get an unsigned rejection. The companion treats it as unverified. A retry fetches a new sequence and an update conflict requires a fresh config read.

Operations are `status`, `set` with the full bounded display config and its last read revision, `live` with a replacement profile array, and `unpair`. The normal reply contains the current config, storage state, free heap and time validity. Display settings use a revision derived from the relevant snapshot. Layout edits from the setup UI therefore cause a conflict when the desired values changed.

Live data has up to two providers and two windows per provider. It contains age in seconds, window duration in minutes, percentage used, and an optional UTC reset timestamp. The screen labels the complement as remaining. The clock marks data stale after 15 minutes and returns to its normal clock after 30 minutes. Delivery of the same observation retains its source age. Runtime observations stay in RAM.

## Verification boundaries

The Rust client limits responses to 4096 bytes and rejects proxying, redirects and public addresses. The build applies a project-local WebServer patch to restrict `/qc/v1` request bodies to 4096 bytes before buffering. A compile-time guard verifies the use of that patched parser. The route checks the actual JSON body length as well. Heap behavior under excessive or concurrent traffic remains a physical security acceptance item.

