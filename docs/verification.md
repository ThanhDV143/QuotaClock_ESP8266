# Verification log

## 2026-12-10 · M0 and offline M1

### Evidence

| Check | Result | Evidence |
| --- | --- | --- |
| Desktop environment | Pass | Windows x64, Rust and Cargo `1.100.1` on `x86_64-pc-windows-msvc`, Node `24.22.1`. |
| Firmware environment | Pass | PlatformIO `6.2.0`, esptool `5.7.0`. The upstream PlatformIO build for `esp12e` produced a `504512`-byte image against its `516096`-byte OTA guard. |
| Upstream firmware and hardware | Partial | SmartClock-OSS `v1.3.2`, `b214f309943307f74587251d7144b11a9f604c11`, GPL-3.0. The installed unit answered `/version`, `/status` and selected public `/config` fields on Wi-Fi. Results included `connected: true`, `storageReady: true`, `recovery: false`, `tz: ICT-7` and `facesapi: false`. The PCB, UART and serial recovery remain unverified. |
| Installed Codex protocol | Pass | `codex-cli 0.175.0`. `codex app-server generate-json-schema --out <temp-dir>` generated the installed request, notification and response schemas. The adapter uses `initialize`, `initialized`, `account/read` with `refreshToken: false`, and `account/rateLimits/read`. |
| Codex exchange and normalization | Pass with fixtures | One owned fake process, newline-delimited JSON, bounded frame size, one deadline and a mock ChatGPT account. Subscription windows come from the explicitly identified `codex` bucket. `0%` is preserved. Missing or invalid percentages remain unknown. The fixture preserves reset times in UTC epoch seconds. |
| Device payload | Pass in memory | Serialization contains display fields only. The fake receiver preserves state on duplicate or reordered updates and clears the profile list on a new empty snapshot. |

Upstream references: [SmartClock-OSS v1.3.2](https://github.com/michaeldale/smartclock-oss/releases/tag/v1.3.2), [Codex App Server](https://learn.chatgpt.com/docs/app-server#6-rate-limits-chatgpt).

### Reproduce

```powershell
codex --version
codex app-server generate-json-schema --out <temp-dir>
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
```

Observed results: formatting passed, three unit tests passed, the integration executable passed its end-to-end mock delivery and eleven error or lifecycle scenarios, and Clippy passed with warnings treated as errors.

This spike performs one account check and one quota read per child. The generated schema describes rate-limit notifications as sparse, so the reader waits for the full read result. It stops on an account-change notification during the quota read. Snapshot time comes from receipt of the read result because the response lacks an observation timestamp. The fake receiver models an already-established session in memory. Pairing and transport security require separate verification.

### Open gates

- **C0 · Real provider.** The owner-authorized single-read check is recorded below. The official UI comparison and long-running lifecycle checks remain open before enabling polling.
- **H0 · Recovery.** The initial OTA booted successfully. A copy of the original installed flash and a hardware-validated recovery path are still pending. The original update image was unavailable in the project inputs.
- **S0 · Device integration.** The live-values feature is currently disabled on the unit. Validate authenticated transport, expiry of stale values and heap budget before enabling account-derived data on a real display.

## 2026-12-10 · C0 live read

With owner consent, `codex_live` used the official installed `codex-cli 0.175.0` executable and its existing managed ChatGPT session. The live exchange returned the Codex subscription bucket over stdio using the same read-only method sequence as the fake process.

A separate direct read with the official App Server reported a Plus plan and the same 5-hour and 7-day windows. Both reset timestamps matched exactly. Usage changed by one percentage point in the 5-hour window between samples and remained the same in the 7-day window. This check compared the adapter with the source protocol. The official Codex UI and the 24-hour polling and resume checks remain pending.

The live command, offline tests, formatting and Clippy all passed. Repository fixtures remain synthetic. Device delivery stays gated on S0.

The user's follow-up screenshot labels both windows as percent left. A separate live read confirmed that QuotaClock can represent that view as `100 - used_percent`. The screenshot and the refresh were taken at different times.

## 2026-12-10 · Desktop and SD Pro lab build

| Check | Result | Evidence |
| --- | --- | --- |
| Rust core and protocol | Pass | Seven unit tests, the fake Codex process pipeline and failure cases, Clippy and formatting. A loopback HTTP exchange accepted a signed reply and rejected a modified body. |
| Windows desktop | Pass locally | Locked npm build and TypeScript checking, desktop photo preparation test, and Clippy with warnings treated as errors. |
| Windows packaging | Pass locally | The current-user NSIS smoke test installed the app and Claude helper, launched the app with its WebView2 process, and uninstalled the isolated copy. This PC is the test environment. |
| Firmware build | Pass locally | `esp12e`, 500944 bytes against the 516096-byte OTA guard. Reported static RAM use is 43340 of 81920 bytes. The size guard and upstream host OTA checks passed. |
| Firmware renderer | Pass for upstream faces | The instrumented upstream face-preview suite rendered 27 frames and found zero differences between full and incremental redraws. The QuotaClock overlay renderer still needs a physical display check. |
| Real device discovery | Pass for existing firmware | The companion adapter discovered SmartClock-OSS 1.3.2 as the upstream baseline on the owner's clock. The lab image was built and staged locally for future hardware acceptance. |

### Local artifacts

- `QuotaClock_0.1.0_x64-setup.exe` · SHA-256 `04e22478f4fe35b4923c521fc8908bd25e7e947c3a72619ba9f9c0d0569bb590`
- `SDPro_QuotaClock_1.3.2-qc.1_TEST.bin` · SHA-256 `30144372f94b74a5d215299ca94d6d785db5f353674a4b3633a43dfbb44932c4`

### Remaining acceptance

The clock hardware gate includes a matched spare or an explicitly approved test unit with a tested wired recovery path. Validate pairing, AP authorization, power and Wi-Fi recovery, stale/expiry behavior, heap under real traffic, and the 24-hour soak before release. QuotaClock uses authenticated but visible LAN traffic in its lab protocol. Acceptance requires the owner's private-LAN tradeoff approval and device-side resource verification. The [release checklist](release-checklist.md) tracks M0 through M5 and open distribution work.

## 2026-12-10 · Physical OTA preflight

The owner authorized flashing the physical clock. A read-only check confirmed SmartClock-OSS 1.3.2 in normal mode with mounted storage, home Wi-Fi and ICT time. Both Windows serial enumeration and pySerial reported zero ports. H0 recovery therefore remains pending and no OTA request was sent.

The refreshed lab build adds a 4096-byte request body gate before the ESP8266 WebServer buffers `/qc/v1` requests. The build selected the patched parser, and the upstream host OTA checks and esptool image check passed. This is local firmware evidence. Board-level resource and recovery checks still require the device and UART.

## 2026-12-10 · Owner-authorized QuotaClock OTA

The owner approved a lab flash on their SD Pro before wired recovery was available. The protected setup AP accepted the 500944-byte QuotaClock image with HTTP 200. After restart, the home LAN reported `1.3.2-qc.1`, build `b214f30+ 2026-12-10 23:48`, mounted storage, normal mode and ICT time. The protocol endpoint reported version 1 and model `sdpro-esp8266`. A follow-up status confirmed a Hanoi weather update and four forecast days.

The setup AP returned HTTP 401 for unsigned-in pairing and accepted the same action after login. An unsigned LAN status request returned HTTP 403. A request with a 4097-byte body was disconnected by the early size gate. The clock remained reachable, and its reported uptime continued across these checks. The first post-boot report showed 27672 bytes of free heap. The later status reported 25928 bytes free and a low-water mark of 24264 bytes.

The Rust companion adapter discovered the clock on the home LAN and authenticated a status reply against the pairing code entered by the owner. The clock accepted a signed synthetic Codex snapshot with 5-hour and 7-day windows, then accepted an empty snapshot. A final signed status confirmed the original display settings, time validity and mounted storage. Free heap reported by those replies was 25864 bytes before delivery, 25608 after delivery, and 25864 at the final status.

The flash verifies the installation and reboot path. Wired restore, extended heap measurements, rendering checks and the 24-hour soak remain open. The artifact manifest retains `hardware_validated: false`.
