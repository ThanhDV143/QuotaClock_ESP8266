# Smart Display Studio — Technical Design & Implementation Handoff

**Revision:** 0.1 · 2026-12-10 (UTC+7)  
**Status:** Proposed design, ready for discovery/implementation; no physical hardware or integration acceptance test has passed yet.  
**Audience:** Owner and coding agents (primarily Codex).  
**Working name:** Smart Display Studio (temporary; do not spend time on branding).  
**Language:** Vietnamese for the design; English identifiers, protocol fields, source code and preferably repository documentation.  
**Primary target:** JUZIPi-style SD Pro Smart Weather Clock, ESP8266, nominally 240 × 240, with a Windows-first desktop companion built in Rust/Tauri.  
**Product principle:** A useful standalone clock with optional developer-focused live widgets; never a device that risks the recipient's AI accounts.

---

## 0. READ FIRST — contract for the implementation agent

Read this entire file before writing production code. Treat this as the product/architecture specification, not evidence that any code already exists. The owner wants AI to implement the project, and chose Rust for desktop development. Do not assume the owner will manually complete a complex toolchain or reverse-engineer hardware.

### 0.1 Status vocabulary

- **DECIDED:** user-selected direction or hard requirement from the discussion.
- **DESIGN:** recommended implementation decision in this document; agent may change it with an explicit ADR and rationale if a simpler or safer implementation is demonstrated.
- **EVIDENCE:** directly observed in the supplied binary or documented by an identified source. Third-party reports are evidence about their devices, not proof about our unit.
- **VERIFY:** unresolved; must be investigated before relying on it. Never silently turn this into a confirmed fact.
- **DEFERRED:** not necessary for the gift-ready release; do not implement speculatively.

### 0.2 Operating rules

1. Start with repository and hardware discovery, upstream license review, flash/recovery plan, and provider PoCs. Do not start with a comprehensive widget framework or elaborate UI.
2. Reopen primary sources listed in §22; pin actual commits and tool versions. If a source is unavailable or has changed, record that fact; don't invent interfaces or pins.
3. No undocumented AI authentication or quota endpoints. No copying access/refresh tokens, reading provider credential files, scraping private browser cookies, impersonating an official client, bypassing rate/access restrictions, or using dummy inference to obtain quota.
4. The app must never act as an AI coding agent itself. It may call official account/status/rate-limit interfaces only, not initiate conversations, execute coding tools, redeem limit-reset credits, or buy credits.
5. Do not flash, erase, repartition, format, or irreversibly alter the recipient's hardware without explicit owner approval and an independently validated recovery path. Never run write commands merely to test whether they work. Use a spare/test unit for destructive tests.
6. No production credential or stock activation data in Git, fixtures, diagnostics, screenshots, firmware, or chat. Do not inspect secrets unnecessarily. Use mocks to develop and test.
7. Make small changes, run tests, preserve existing upstream behavior, commit logical milestones locally if authorized. Do not push, publish, or distribute until approved.
8. Every phase ends with reproducible commands, actual output, known failures, and updated `docs/verification.md`. Do not claim physical or end-to-end tests when only mocks ran.
9. If blocked by missing hardware, tool access or account authorization, proceed with safe offline tasks and record a blocker; do not simulate a pass. Ask the owner for the smallest required action.
10. Respect scope: minimum giftable vertical slice first, extensibility second. No speculative abstraction, plug-in marketplace, hosted service or custom OAuth implementation.

### 0.3 First response expected from Codex

- Identify actual repository state (including whether it is empty); preserve existing uncommitted work.
- Produce a short plan: discovery → proof of feasibility → vertical slice → test/release.
- Populate an evidence/verification matrix with actual upstream commit IDs and local environment versions.
- Identify tasks that can run unattended versus hardware/consent gates. Begin reversible discovery and desktop/provider mock implementation without waiting for all physical tests.
- Ask before any operation that can modify real account state, existing Claude status-line configuration, or device flash.

## 1. Product context and scope

### 1.1 Background

The project originated as a ~150,000 VND Secret Santa desk-clock gift for a developer. The interesting feature is AI subscription usage at a glance, together with practical clock/weather/photo capabilities. The stock firmware image identifies the device family as SD Pro on ESP8266, rather than ESP32. Earlier ideas involved standalone OAuth on the MCU; those were rejected for the gift because the interfaces and account-safety implications are not sufficiently supported. The approved direction is a PC companion that manages device configuration, obtains supported AI usage data, and publishes only display data to the device. AI coding agents will do implementation; C++ firmware is retained rather than forcing Rust onto ESP8266.

### 1.2 Goals (DECIDED)

- Standalone digital and analog clock, optional weather and custom background/photo, display brightness/night settings, usable when PC is asleep/offline.
- Companion app: configure and preview the display, connect/pair a device, choose clock/layout/theme, import assets, manage optional data sources, push configuration, and support safe firmware updates.
- Developer widget: Codex subscription limit windows, percentage used, reset time, status/freshness. Official Codex App Server on PC is the selected approach.
- Claude quota only if sourced safely through the documented Claude Code status-line interface. It is passive and optional; no forced Claude request.
- No Docker, cloud relay, hosted backend or dedicated server needed. A desktop process may stay in the tray while live data is enabled.
- Local-first: data stays on the user's computer/device; no application telemetry by default, no developer-operated account system, no external account token on the clock.
- Easy to install and use by gift recipient; account login occurs with the recipient on their own PC, never with owner's credentials.
- Firmware reuse from an exact compatible upstream wherever practical. Desktop Rust/Tauri + frontend web UI; firmware C++/Arduino/PlatformIO.

### 1.3 Non-goals / explicitly deferred

- Reading live AI quota when PC is off; do not imply otherwise.
- Standalone Claude/Codex OAuth on ESP8266 or direct calls to `/backend-api/wham/usage`, Anthropic private OAuth usage endpoints, or inference-header probing.
- Running Codex, Claude, browser, a full web rendering engine, or general Rust desktop runtime on MCU.
- Remote shell/ADB/AI commands, arbitrary executable widgets, cloud sync, external remote control, publicly exposed LAN endpoints, port forwarding, subscriptions, mobile app, fleet management, voice assistant, full animation editor, touch support unless hardware proves it exists.
- For MVP, no drag-and-drop widget editor required; template parameters and preview are sufficient. Later arbitrary layout editing must remain bounded.
- No assumption that an unrelated SmallTV/Ultra/ESP32 board is compatible. Only support verified board profiles.

### 1.4 Delivery scope and priorities

| Release | Must deliver | Optional if easy and verified |
|---|---|---|
| P0 feasibility | hardware identity/recovery, upstream boot, Codex supported read PoC, secure LAN communication PoC | Claude passive data PoC |
| V1 gift-ready | clock offline, setup, PC config and preview, single device, Codex widget, safe install/reset, display stale data correctly | upstream weather/photo, Claude if verification passes |
| V1.1 | analog/digital/flip/photo/weather templates and theme settings (reuse upstream), passive Claude status-line integration, device diagnostics | Windows tray and auto-start refinements |
| V2 | multiple profiles/devices, advanced widget editor, additional system/weather data sources, macOS package | Linux, extensible layout schema, additional hardware |

For V1, preserve upstream clock/weather/photo functionality where available; do not remove it to implement AI widgets. If safe Codex integration cannot pass, ship a normal clock only with owner approval or postpone the modified gift. Do not fall back to unauthorized access to make the demo work.

## 2. Evidence and hardware identification

### 2.1 Supplied stock firmware (EVIDENCE)

File: `SDPro_V1.0.6_20260525_174828(1).bin`  
Size: 488,304 bytes (`0x77370`).  
SHA-256: `058e2ebcb9a35bc6a8c4e18a5441a26a88fae74d0e7684053a3bdea496cf529b`.

Observed headers, rechecked from the supplied file:

```text
Offset 0x0000: e9 01 02 40 5c f4 10 40
Offset 0x1000: e9 05 02 40 b8 00 10 40
```

ESP8266 image format [R1] gives magic `0xE9`, flash mode `0x02` (DIO), size/frequency field `0x40` (4 MB / 40 MHz). This establishes intended image configuration, not the actual JEDEC flash size on a particular device. Two header locations suggest a bootloader/application arrangement, not a complete flash dump; exact segment boundaries and linker layout require tooling.

Directly observed strings (offsets hex, from earlier binary analysis):

| Offset | String / evidence |
|---|---|
| `0x6b610` | `Firmware ONLY supports ESP8266!!!` |
| `0x6d6b4` | `ESP8266HTTPClient` |
| `0x6d868` | `core_esp8266_main.cpp` |
| `0x6ba21` | SDK compile date string (2019-07-03) |
| `0x7588c` | `2.2.2-dev(38a443e)` (likely SDK version string; verify interpretation) |
| `0x75d42` | `--- OTA Update Start ---` |
| `0x75d69` | `Error: Filename must start with 'SDP'.` |
| `0x7610b` | `SD Pro V1.0.6` |
| `0x7630f` | `/config` |
| `0x76317` | `/api/set` |
| `0x76320` | `/scanwifi` |
| `0x7632a` | `/restart` |
| `0x76340` | `/update_ota` |
| `0x76484` | OpenWeatherMap forecast HTTP URL |
| `0x766f3` | `visibility` (weather parser) |
| `0x76ce1` | LittleFS mount error text |
| `0x76d0f` | `Smart weather clock Pro` |
| `0x76df0` onward | Classic/Weather/Photo/Simple/Weather forecast/Flip Clock |

Stock also contains image/GIF filenames, config and theme routes, Wi-Fi credentials fields, and device-key/licence strings. These do not establish how activation or authentication works. Do not read, export or bypass vendor activation secrets. Do not reuse stock firmware code/assets or distribute its binary unless permitted. The image is an update file of ~477 KiB, **not a full 4 MB backup**. There is no proof it contains filesystem, device-specific activation, RF calibration, boot settings or other necessary restoration data.

### 2.2 Hardware profile

| Parameter | Current expectation | Status |
|---|---|---|
| MCU family | ESP8266, Xtensa LX106 | binary EVIDENCE; actual chip ID VERIFY |
| Module | ESP-12 family, exact suffix unknown | VERIFY physical PCB |
| CPU | 80/160 MHz supported by family | VERIFY current build config; use upstream default |
| Flash | header says 4 MB DIO @ 40 MHz | actual size/layout VERIFY |
| Display | 240×240 IPS, likely ST7789 | upstream reports; VERIFY driver, rotation, color, offsets |
| Bus | SPI | VERIFY exact pins from board-specific source |
| Backlight | likely PWM | VERIFY pin/polarity/range/boot behavior |
| Wi-Fi | 2.4 GHz | ESP8266 family; VERIFY practical network compatibility |
| USB-C | may be power-only | VERIFY; never assume USB serial |
| Buttons/touch | unknown | VERIFY; design usable without them |
| RTC | unknown; assume no battery-backed RTC | VERIFY; time may be unknown after power loss |
| RAM | highly constrained, heap varies with build | measure at all key states |

Do not copy the provisional pinout mentioned in chat into production. Earlier assistant claims about GPIOs/module/display were not measured on the actual unit. Read upstream `include/pins.h`, PlatformIO config, schematic/board photos, and validate against actual board. Especially GPIO0/2/15 are boot-strapping pins; avoid accidental states at reset. Record validated pin map and board revision in `docs/hardware/sdpro.md` before writing custom drivers.

### 2.3 Reference firmware selection

Primary candidate: [michaeldale/smartclock-oss](https://github.com/michaeldale/smartclock-oss) [R2]. Available indexed README reports SD Pro V1.0.6 support, compatible OTA, standalone faces, weather, photo, a local settings UI, recovery, and optional JSON face/live-value integration. It also reports GPL-3.0 and that reverting to stock requires wired serial. **Canonical repo could not be opened during design verification; indexed mirror evidence is not a substitute for cloning and inspecting the current canonical commit.**

Secondary: [giovi321/smalltv-mod](https://github.com/giovi321/smalltv-mod) [R3]. Current indexed README identifies an SDPro variant requiring a specific loader/two-stage update. Treat that as an alternative procedure for that particular firmware, not a universal requirement. Never mix it with SmartClock-OSS install instructions. Other SmallTV models have different pinouts/layouts. The existence of a Claude meter is not permission to reuse its auth method.

Additional research leads: JUZIPi-tech/SD_PRO (vendor), `piotrkochan/homeassistant-minidisplay`, `giovi321/smalltv-studio` (theme editor). Verify licensing, provenance and board applicability before copying anything. `ai-usage-monitor`, `GeekMagic-Clawdmeter`, T3 Code are research leads only, not required dependencies. Do not reuse unsupported auth flows even if public.

### 2.4 Discovery gate H0

- Inspect product label, stock UI version, screen orientation, USB/power characteristics, PCB only if approved; photograph non-secret identifiers.
- Clone candidate upstream, pin commit SHA, read README/install/recovery/flash layout/license/integration specifications and tests. Capture actual board config and pin map. Prefer existing integration API and stock-independent standalone features.
- Run image analysis using locally installed/pinned `esptool` with command syntax from its help, e.g. `esptool --chip esp8266 image-info <binary>` (older versions use underscore). Offline read only. Record output and verify flash segment sizes; do not treat filename as security.
- If hardware access permitted, inspect serial enumeration; if external adapter needed, use proper 3.3 V UART logic, common ground and a board-appropriate power supply. Do not drive ESP pins at 5 V, guess boot pins or short unknown pads. Hardware owner supervises wiring.
- Verify actual flash ID and read-only full flash backup. See §15. Confirm stock functionality before changing anything.
- Test candidate firmware on spare device, validate screen colors, brightness, time, network, persistence, recovery, and exact OTA migration route.
- Report `PASS`, `FAIL`, or `BLOCKED` for each step. No hardware access = blocked, not success.

## 3. System architecture

```mermaid
flowchart TD
  UI[Desktop UI: Tauri webview / React / TypeScript]
  CORE[Rust core: registry, configuration, polling, sync]
  STORE[(Local app storage)]
  COD[Official Codex App Server process]
  CLA[Official Claude Code statusLine helper]
  OS[Optional OS sensors / weather data]
  LAN[Authenticated, narrow local device API]
  FW[ESP8266 firmware: network + config + renderer]
  FS[(LittleFS / local time state)]
  SCREEN[240x240 TFT]
  UI -->|Typed Tauri IPC| CORE
  CORE <--> STORE
  CORE <-->|JSON-RPC stdio| COD
  CLA -->|Sanitized snapshot| CORE
  OS --> CORE
  CORE <-->|LAN only| LAN
  LAN <--> FW
  FW <--> FS
  FW --> SCREEN
  COD <-->|Official auth and quota| OAI[OpenAI]
  CC[Claude Code] -->|Documented stdin JSON| CLA
  FW -.->|NTP and upstream weather if enabled| NET[External time / weather]
```

### 3.1 Architecture decisions

| Decision | Rationale |
|---|---|
| Rust desktop, Tauri 2, React + TypeScript | owner wants Rust; small desktop/tray workflow, separation of native OS work from UI; verify actual resource footprint |
| Firmware C++/Arduino/PlatformIO | existing ESP8266 ecosystem and board-specific drivers; no Rust rewrite |
| Upstream firmware as first implementation choice | board compatibility, recovery, standalone modes already solved by others; inspect integration API first |
| PC push to device | avoids hosting an always-open PC listener and keeps OAuth off device; device continues independently |
| Official Codex subprocess over stdio | no LAN exposure of powerful App Server; official process owns auth/storage/networking |
| Passive Claude helper | documented source; no third-party OAuth; data freshness limited |
| Templates first, layout later | faster delivery, fewer MCU resource risks, easier acceptance testing |
| Local-only, no cloud app account | privacy and reliability; optional provider internet access still required |
| One active profile/device initially | complexity and token collisions avoided; design stable IDs to extend later |
| Explicit freshness and missing states | prevent misleading display of stale, unavailable, or reset quota |

### 3.2 Two implementation tracks (decision after spike)

**Track A — preferred:** companion calls existing upstream integration APIs (possibly JSON faces/live values), no firmware fork unless a gap requires it. Reuse upstream setup, config, assets, recovery, and weather. Implement narrow adapter in Rust. Verify actual security, payload limits, schema, offline behavior, and version compatibility. If existing upstream API covers V1, do not add redundant endpoints.

**Track B — conditional:** small GPL-compliant fork adding only the missing bounded display/config interfaces, auth improvements and AI layout. Keep upstream layout and recovery. Isolate changes in modules, avoid vendor binary dependencies. New application-layer protocol in §9 is the desired logical contract; do not assume upstream implements it. Map to actual upstream endpoints or implement a minimal documented extension after security review.

Don't build both tracks. Choose after H0/protocol PoC, record ADR with compatibility evidence. If upstream is abandoned/unusable, evaluate secondary upstream on a spare board first. A ground-up firmware rewrite is last resort.

### 3.3 Data ownership

- App owns user templates/profile mapping, asset originals, normalized snapshots, provider preferences, paired device identity, sync queue and logs.
- Device owns committed active configuration, bounded assets, Wi-Fi and local time state. It can operate without app. No AI tokens, email, chat content, session transcript, raw provider payload or PC file path.
- Official AI tools own AI credentials and their renewal. App does not copy or migrate them. App can ask supported process to login/logout after user explicitly requests it; no silent changes.
- Provider data is optional. Display state does not depend on successful account login. Device fallback never fabricates a percent.

## 4. Desktop technology and repository

### 4.1 Proposed stack (DESIGN; pin after discovery)

| Layer | Choice |
|---|---|
| Rust | stable toolchain, Cargo lockfile, `rust-toolchain.toml` only after selecting compatible MSRV |
| Runtime | Tokio (tasks, time, process IO); Tauri runtime integration; no nested runtimes |
| HTTP | reqwest or equivalent small audited Rust client; explicit timeouts; LAN transport handled natively |
| Serialization | serde / serde_json; shared versioned contracts; JSON Schema for cross-language tests |
| State | plain app-local JSON + atomic write for small config; secret store for device key; no DB until needed |
| Logs | tracing / tracing-subscriber with field allowlists and bounded rotation |
| Frontend | Tauri 2 + Vite + React + TypeScript; choose one package manager and commit lockfile |
| Editor | simple forms and Canvas/SVG preview; no heavy design-system requirement |
| Assets | Rust image crate or vetted equivalent; decoding limits, strip metadata, convert to known firmware format |
| Discovery | mDNS optional; manual IP always available; verify Windows firewall and multi-NIC behavior |
| Packaging | Tauri Windows MSI/NSIS choose one; macOS/Linux later; no silently installed service |
| Firmware | PlatformIO + ESP8266 Arduino Core + compatible display driver / LittleFS from upstream |
| Tests | cargo test, frontend unit/component tests, mocked device/provider, PlatformIO native tests if supported, hardware manual/HIL |

Use official Codex CLI installed by the user for MVP. No downloading executable from untrusted third parties or shipping a repackaged binary by default. Verify executable path, supported command/flags, binary origin and architecture. Bundle only if distribution terms, integrity, size, and update strategy explicitly approved. Avoid shell invocation/command injection; spawn executable + argument vector. Windows `.cmd`/package manager shims require tested safe handling; prefer resolved official executable rather than passing user data to a shell.

### 4.2 Suggested repository organization

```text
smart-display-studio/
  README.md
  AGENTS.md                         # short durable agent rules + link to this spec
  LICENSE                           # explicit license per component, see §21
  THIRD_PARTY_NOTICES.md
  docs/
    DESIGN.md                       # this file, track changes
    verification.md                 # living evidence matrix
    hardware/sdpro.md
    protocols/device-v1.md
    providers/codex.md
    providers/claude.md
    recovery.md
    release-checklist.md
    adr/0001-firmware-track.md
  desktop/
    package.json
    src/
      app/                        # routing, shell
      features/devices/
      features/editor/
      features/providers/
      features/settings/
      preview/                    # pure preview renderer
      contracts/                  # generated or validated against schema
    src-tauri/
      Cargo.toml
      tauri.conf.json
      capabilities/
      src/
        lib.rs                    # composition root
        commands/                 # narrow IPC surface
        app_state.rs
        device/                   # discovery, pairing, adapter, sync
        providers/                # Codex, Claude, mock
        config/                   # atomic persistence, migration
        assets/
        diagnostics/
        security/
        tray.rs
  tools/statusline-helper/         # small Rust binary, if Claude approved
  firmware/                       # fork/submodule only after Track B decision
  contracts/
    schema/                       # layout, snapshot, device info
    fixtures/                     # synthetic and sanitized only
  tests/
    fake-codex/
    fake-device/
    integration/
  scripts/                        # reproducible build/test/packaging scripts
  .github/workflows/
```

If an upstream fork requires separate repository, keep it separate and reference pinned commit/tag, not a copied directory with lost history. Avoid empty crates/modules created solely to match diagram. Use a Rust workspace for core/helper only if code reuse justifies it; a single Rust crate with clear modules is sufficient at V1.

### 4.3 Desktop lifetime and concurrency

One interactive user process with tray, not a system daemon. Closing window hides it only after user sees/accepts tray behavior; Quit shuts down background tasks and owned subprocesses. Explicit enable/disable auto-start via OS user login [R8], default OFF. Single-instance guard, bring window to front on repeated launch; avoid two pollers/profile writers. Pause provider polling if no interested display/UI, configurable; don't keep PC awake. Sleep/resume: invalidate in-flight deadlines and refresh once with jitter. Reconnect with bounded exponential backoff. Use cancellation tokens or owned task handles; no unbounded Tokio spawn/queues. One writer per device and one process owner per provider profile. Do not hold async locks across network/IPC calls; use channels or short lock scopes.

## 5. Desktop UX and functional requirements

### 5.1 First-run flow

1. Start app with no provider or network permission beyond required local actions. Show brief local-first privacy summary. User can explore using a visibly labeled demo device/fixture.
2. Add device: discover mDNS or manual IP; direct user to physical clock setup AP if not joined to Wi-Fi. Do not auto-scan all subnets or ask for PC administrator rights.
3. Identify device: verify board ID / protocol support, show device name + screen code, user explicitly pairs. Reject incompatible boards for writes/OTA.
4. Choose default face. Preview in 240×240 logical pixels; commit and verify actual device revision. Setup without any AI login is complete.
5. Optional Codex provider: check official CLI presence and version, show existing session vs explicit isolated profile choice; login using supported flow if needed. Explain that monitoring requires app running and that this is subscription quota, not API billing.
6. Optional Claude provider: explain passive nature, only install status line with explicit approval and safe preservation of existing settings. No need to sign in through our app.
7. Choose AI dashboard face; send sanitized usage snapshot when available. Test by switching app off and confirming stale/fallback behavior.

### 5.2 Main screen / navigation

- **Devices:** connected/offline/unpaired, device name, model, firmware version, last seen, active face, IP (diagnostics), sync status. Add/manual IP, identify, reconnect, unpair. Single device V1, no fleet workflows.
- **Display:** template list + 240×240 live preview; settings inspector; Apply/Cancel with clear dirty state; reset to default, optional export/import theme (no credentials). Show actual vs draft revision. No silent write on every keystroke.
- **Data sources:** Codex/Claude cards, profile aliases, account status (no full email on device), last source observation, last successful fetch, quota windows, reset times, error reason, refresh when supported, enable/disable, account login/logout with confirmation. Demo data explicitly labeled.
- **Settings:** auto-start, tray behavior, default timezone, polling, log privacy, local storage, reset/unpair. Advanced developer diagnostics hidden by default.
- **Firmware:** current board and version, exact release artifact/verification status, instructions, progress/cancellation semantics, recovery link. V1 may be a safe manual workflow if desktop OTA not ready; no automatic upgrade.

### 5.3 Display templates

| Template | Requirements |
|---|---|
| Digital | hour/minute, optional seconds, date/day, 12/24h, foreground/background, optional offline icon |
| Analog | hour/minute hands, optional seconds, ticks/numerals, timezone, redraw old hand regions safely |
| Simple | large time, minimal status; default fallback |
| Weather | temperature, condition, location alias, last update; use upstream implementation if safe/compatible |
| Photo | static cropped background, optional clock overlay; no full-resolution decode on device |
| AI dashboard | small time top, one/two provider sections, 5h/7d labels where appropriate, progress bars, reset countdown optional, clear stale/unavailable labels |
| Flip | reuse upstream; do not write new animation engine for V1 |

Proposed AI layout at 240×240: margins 10 px; time region y=8..52; provider cards y=62..136 and 144..218; footer y=224..236. Adapt number of rows to actual provider windows and model; labels must fit. Choose readable system-like bitmap fonts, use high contrast. Percentage displays used (not remaining) by default, with explicit label `USED`; do not silently invert. Thresholds <60 normal, 60–84 warning, ≥85 high (design defaults); text communicates state independently of color. Unknown is `—`, not `0%`. A real zero stays `0%`. When one provider disabled, show single larger card rather than blank second card.

Sample visual (not exact typography):

```text
┌────────────────────────┐
│         20:29          │
│       THU · DEC 10     │
│────────────────────────│
│ CODEX            LIVE  │
│ 5H  ████░░░░░░    42% │
│ 7D  ██████░░░░    65% │
│ Reset in 1h 12m        │
│────────────────────────│
│ CLAUDE          STALE  │
│ 5H  ██░░░░░░░░    23% │
│ 7D  ████░░░░░░    41% │
│ Updated 38m ago        │
└────────────────────────┘
```

### 5.4 Editor details

V1: choose face + font from built-in list, colors RGB888 canonical (firmware converts RGB565), clock format, orientation from board capabilities, brightness %, optional night schedule, wallpaper crop/fit, provider mapping. Preview uses same data contract, coordinate system top-left, logical pixels, no remote JS or font fetch. Preview must indicate that MCU font metrics/quantization may differ; compare test screenshots from hardware before claiming pixel match. Template-specific controls only. Commit all settings atomically, with feedback and conflict handling. Support undo for uncommitted draft. Device-specific network secrets never enter layout export.

V2: constrained drag/drop snap grid, rectangular bounds, widget allowlist, z-order, per-widget properties, maximum widget count, no scripting. Reject overlap or permit only explicitly defined layering. See layout schema in §8; implement only when actual device supports custom faces and memory budget passes.

### 5.5 Offline behavior

| State | Clock | Weather | AI data | PC controls |
|---|---|---|---|---|
| PC alive / Wi-Fi OK | local NTP-backed | upstream/cache | live when valid | available |
| PC off / sleeping | unchanged | device provider or cache | stale, then hide/fallback | unavailable |
| Internet down, LAN works | monotonic time from last sync | stale | last known stale | config available |
| Wi-Fi down | clock continues after valid sync | stale | stale/offline | unavailable |
| Reboot without time source | unknown/time setup state until sync | unavailable/stale marked | no invented data | reconnect when possible |
| Provider disabled/unpaired | normal clock | unaffected | hide/clear provider data | available if paired |

Default: show cached AI values in RAM with freshness marker; after configurable 30 minutes without heartbeat, show clock fallback (user may choose always show stale). Reset countdown never implies new usage after elapsed time. No continuous writes for AI quota; after MCU reboot it is acceptable to show unavailable until next PC sync. Standalone time/weather logic must not wait on PC.

## 6. AI provider model and policy

### 6.1 Security boundary (DECIDED)

The purpose is to **display subscription usage metadata**. Supported providers only. The desktop app calls official published mechanisms. The ESP8266 is only a consumer of normalized values. Do not use ChatGPT/Claude login cookies, hidden usage URLs, copied CLI token, reverse-engineered OAuth client IDs, private API, traffic interception, browser automation, or account switching to evade limits. No dummy inference. No guarantee of zero provider policy/account risk; use official documented surfaces, check current terms at release, and stop if access is denied. Terms change; do not automatically fall back to unsupported mechanisms.

### 6.2 Provider abstraction

```rust
// Conceptual shape; implement only methods required by the selected transport.
trait UsageProvider {
    // Describe availability, provider kind and supported actions.
    // fetch: active for Codex; passive cache read for Claude.
    // observe: optional event stream; normalize into UsageSnapshot.
    // health: typed reason; never expose tokens or raw process output.
}
```

Use small typed enums/structs instead of dynamic plugin system; optional async trait or concrete providers. `ProviderKind`: `codex`, `claude_code`, `mock`, later `system`, `weather` are separate metric sources. `ProfileId` is random UUID or local identifier, not email/account ID. Store user-visible aliases like `Codex` / `Claude Max`; actual plan when available is separate metadata, not an inferred promise. Profiles can be disabled; providers not connected must not poll or call inference. Distinguish tool version, auth mode, and plan status. Provider errors map to typed states, not transport-level strings on device.

### 6.3 Normalization rules

- Preserve each source window's actual `duration_seconds` and reset timestamp. 5h/7d are common, not guaranteed. Render labels based on durations or documented window semantics; no assumptions for other products, tier/model-specific caps or additional limits.
- Use percent used, floating point 0..100 if valid. Unknown/missing = null or omitted; invalid/NaN/negative/>100 rejected or represented explicitly according to verified source semantics (do not clamp away a real overage without preserving it in UI). If upstream supports >100 legitimately, show `100%+` and saturate bar after documented ADR.
- Use Unix epoch **seconds UTC** across normalized protocol; parse provider units carefully. Do not use current wall clock as reset value when absent. Derive remaining display as `max(0, reset_at - now)` only if time valid.
- `source_observed_at` = actual trustworthy observation time if available. `received_at` = when PC ingested source. Re-render/resend must not make old provider observations fresh. If source doesn't provide its own time, document inference and distinguish event received from guaranteed backend update.
- After reset time passes, mark `awaiting_refresh` if no newer real snapshot. Do not reset percent to zero automatically.
- Missing one window doesn't invalidate the other. Do not merge independent observations from different account profiles or unrelated limit buckets.
- Model-specific rate limits, API key billing limits, context window, token usage, paid credits/reset credits are different concepts. V1 only subscription windows; do not combine them into a misleading total.

## 7. Official provider implementations

### 7.1 Codex — P0 critical path

**EVIDENCE:** Official App Server docs [R4] describe account management, login flows, `account/rateLimits/read`, and notification-based updates. The App Server process can handle authentication rather than firmware. Prior discussion identified T3 Code as an example, but this design does not depend on its internal source or exact behavior. Do not conflate Codex app-server managed auth with separate Sign in with ChatGPT preview/token sharing [R5]. Read current integration/terms and use documented app-server account operations for our scenario; prove actual subscription quota works for the installed version before release.

#### Process model

- Resolve approved official Codex binary/version (`codex --version`, `codex app-server --help`). Use normal managed auth with the supported stdio transport. Example command `codex app-server --listen stdio://` only if version supports it; otherwise documented stdio default. Never open WebSocket on LAN.
- Use `tokio::process::Command`, explicit args, piped stdin/stdout/stderr; current user privileges, clean known working directory, avoid auto-loading unrelated project config. Audit environment and inherited config; do not pass provider secrets through UI/CLI args. Never log environment.
- Determine actual account/profile config rules and whether isolation using supported `CODEX_HOME` is appropriate. Do not copy `auth.json`, override existing user home or silently log out shared CLI. V1 may reuse existing official CLI account with user consent; warn about logout affecting other tools and avoid doing it unless explicit. If isolated profile supported and tested, app creates private directory, official process logs in there. Never use same refresh token in two independent auth stores.
- Keep one owned subprocess per active profile. Use line framing as documented, message byte cap (e.g. 1 MiB initially, verify), bounded pending map, monotonically allocated unique IDs, request timeout, parse errors handled without leaking payload. Reader continuously drains stdout/stderr; avoid pipe deadlock. On exit, fail pending requests and back off. Shutdown closes input and waits bounded time, terminates only owned child if necessary. Test Windows child/process tree behavior.
- Use generated schema/types from pinned Codex release if supported (inspect `generate-json-schema` help); otherwise handwrite minimal typed contract and fixtures with version pin. Protocol supports notifications and possibly server requests. Handle unknown optional fields; unexpected request requiring approval or tool action must be denied per documented protocol or fail closed. Never auto-approve.

#### Initialization and read sequence (illustrative; confirm exact installed schema)

```mermaid
sequenceDiagram
  participant A as Rust companion
  participant C as Official Codex app-server
  participant B as System browser
  participant O as OpenAI
  A->>C: spawn stdio
  A->>C: initialize (client info)
  C-->>A: initialize response
  A->>C: initialized notification
  A->>C: account/read (supported parameters)
  C-->>A: account state
  opt user requests login
    A->>C: account/login/start (chatgpt)
    C-->>A: login ID + auth URL
    A->>B: open official URL after user action
    B->>O: user signs in
    O-->>C: supported callback
    C-->>A: login completed / account updated
  end
  A->>C: account/rateLimits/read
  C-->>A: rate limits result
  C-->>A: account/rateLimits/updated (if emitted)
  A->>A: validate and normalize; send display values only
```

Example message skeletons (not guaranteed for every version; inspect [R4] and generated schema):

```json
{"id":1,"method":"initialize","params":{"clientInfo":{"name":"smart-display-studio","version":"0.1.0"}}}
```

```json
{"method":"initialized"}
```

```json
{"id":2,"method":"account/read","params":{"refreshToken":false}}
```

```json
{"id":3,"method":"account/rateLimits/read"}
```

Official docs include browser login via `account/login/start` with `type: chatgpt` and completion notification. Use returned authorization URL, validate HTTPS and documented official host/flow, do not construct arbitrary redirect URL or use embedded password prompt. If callback flow unsuitable, only offer official App Server `chatgptDeviceCode` variant if supported and tested. Display official verification URL/code to user; never send login code to MCU, never log it. Login/cancel/logout semantics must follow pinned schema. On account changed: clear previous quota immediately, only repopulate after verifying new profile state. Cancel login without changing other applications.

A rate-limit result may include primary/secondary windows, multiple limit buckets, credits/plan metadata, reset fields, nulls. Exact response keys/casing and primary meaning must come from schema and live sanitized PoC. Do not hardcode guessed field paths from old chat. Keep only selected subscription limit bucket; if ambiguous, surface unsupported/choose explicitly rather than incorrectly display model caps. Do not call mutation methods like rate-limit reset or credits redeem.

#### Scheduling and errors

- On provider enable / startup / resume / successful login: one read. Baseline interval 5 minutes (DESIGN), optional event-driven update and manual refresh with min 60 seconds; no aggressive retries. Verify official recommendations / actual behavior and adjust.
- Coalesce concurrent requests. Notifications may indicate changed limits; use verified payload or trigger bounded refresh. No synthetic turn to provoke notification. Stop when user disables source, account logged out or denied. Polling not required when no consumer; tray state visible.
- Handle 401/403 or policy-denied as `auth_required` / `access_denied`: stop polling until user intervention or official process recovery, no bypass. Rate-limited: honor exposed backoff if available, else 5/10/20 minute backoff (cap 60), no bursts. Transient network/timeout: jittered exponential 30s–10m (cap) and stale cache. Unsupported method: `unsupported_version` and instructions. Distinguish API key auth (subscription data may not exist).
- Default request deadline 15s, init 15s, login user-controlled deadline/cancel per official API; benchmark. Error state never contains OAuth token, auth URL, email, raw stderr, or provider raw response.

#### Codex acceptance gate C0 (must run with owner's consent)

1. Confirm official documentation applicable to current integration/release and read current terms; record supported methods and version. If docs restrict scenario, stop.
2. Use official installed CLI; prove stdio handshake/account read with no credentials copied.
3. Test existing ChatGPT account session and browser login if required; no real login unless owner explicitly consents. Verify plan type and quota availability, compare selected windows with official Codex UI or `/status` at same time. Tolerance: displayed integer rounding ≤1 percentage point, matching reset timestamps within UI granularity. No paid inference to force usage change.
4. Prove rate-limit polling works without creating a coding thread/turn; no unintended provider mutation. Capture sanitized schema fixture, never full account/credential info.
5. Test expiry/re-auth using mock and supported real flow only if safe; confirm no unexpected logout of other Codex clients. Multi-profile support remains disabled until isolation verified.
6. Test 24h provider process lifetime (or longer enough to observe normal session refresh if practical), sleep/resume, CLI missing/update, kill/restart, offline, access denied. No claim of ban-proofing; passing tests prove behavior only.
7. Confirm no raw credentials in app data/logs/firmware/LAN captures. Record all account-related changes.

### 7.2 Claude Code — optional passive provider

**EVIDENCE:** official status-line documentation [R6] shows `rate_limits.five_hour.used_percentage`, `rate_limits.five_hour.resets_at`, and equivalent `seven_day` fields in stdin JSON. Data may be absent independently per window, is available for supported subscriber sessions after an API response, and is not a general on-demand quota endpoint. The refresh interval of a status-line command does not prove a fresh quota fetch. Current policy [R7] must be checked before release. Do not substitute unofficial OAuth.

#### Proposed architecture

```text
Claude Code (recipient's official installation & login)
    -> configured statusLine command (opt-in)
    -> small Rust helper reads bounded stdin JSON
    -> extract allowlisted usage fields only
    -> atomic local snapshot file under app-owned user directory
    -> desktop app watches/polls this file and normalizes
    -> device snapshot
```

No local TCP/HTTP listener required. Helper exits quickly, does not contact internet or read Claude token files. Use stdin length limit (e.g. 256 KiB, tune with actual docs), parse allowlist, ignore extra fields. Do not store full input (can contain cwd, session metadata, cost, context etc.). Capture observed/received timestamp semantics; identical data repeated from a timer should not advance source freshness unless a reliable new observation indicator is available. Use `last_seen` separately. Document that freshness may be approximate or unknown; after stale threshold label it. No new quota polling outside official Claude Code.

#### Installation and coexistence

- Detect installed Claude Code and supported version using official commands; do not discover user secrets. User selects profile config path; verify supported configuration scope and precedence, including `CLAUDE_CONFIG_DIR` if used. Do not assume profile isolation if env vars are same.
- First show manual instructions / generated command. Automated installation only after explicit user approval, backup settings, diff preview, atomic targeted update of `statusLine`, preserve all unrelated keys. Respect managed policy and project overrides. Never edit corporate/managed settings. User can uninstall/restore previous config safely.
- Existing status-line command is valuable; MVP must not overwrite it blindly. If absent, offer helper command printing useful short quota status. If present, offer manual composition or documented wrapper after validation, or decline installation. Do not run arbitrary existing shell content on behalf of app. If wrapper chosen, preserve original stdout/exit behavior, quote correctly, pass original input without logging, prevent recursion. Test Windows PowerShell/cmd paths with spaces and macOS shell; never interpolate untrusted input as shell commands.
- Helper file output should have user-only permissions/ACL where possible; lock or atomic replace unique temporary file, bound writes (only changed data or controlled heartbeat, not every UI redraw). Use unique profile ID explicitly provided in trusted config; concurrent Claude sessions may race, use timestamp/sequence and avoid mixing different accounts. Watch file with robust fallback polling/debounce. Validate symlink/path ownership, schema, size; don't ingest arbitrary files.
- Read missing/invalid values as unavailable. If no Claude session active, last data goes stale. No way to guarantee immediate refresh when idle; show this in desktop UI and README. If user's actual Claude Desktop/T3 Code sessions do not invoke status line, data is not available through this integration. Do not promise full coverage.
- On disconnect/uninstall, stop ingesting and clear cache from device/PC; restore config only if still matches installed value (avoid overwriting later user changes), otherwise offer manual diff.

#### Claude gate CL0

- Confirm current official docs and legal conditions for using status-line output for personal display.
- Confirm actual supported versions, plan, timestamps/units/missing cases, and whether callback fires in user workflows (CLI vs embedded T3 Code/desktop, multiple profiles). Verify with real session only during normal user-initiated use, not a dummy request.
- Test helper offline/no network, output minimal and privacy-safe; existing status line preservation, path/quoting, multi-session atomic writes, profile separation, config rollback, no overwrite of user modifications.
- Compare quota with official UI during normal session. If data unavailable, mark unsupported and keep feature optional. Do not replace with hidden HTTP call.

### 7.3 Optional future providers

`sysinfo` or native OS API for CPU/memory (define utilization sampling, total memory, units); GPU availability and vendor APIs separate, no admin required. PC weather provider only if upstream weather unsuitable, lawful API with clear attribution and no secret on MCU; local/device weather independently if approved. User custom HTTP widgets deferred: risk of SSRF, credentials, arbitrary local data exposure; if implemented allowlist endpoints, no arbitrary code, explicit authorization. No generic plugin execution V1.

## 8. Data contracts and configuration

### 8.1 Canonical usage model

Logical JSON example, invented fixture, not a real account. This is our contract, **not** the provider response shape or an existing firmware endpoint. Desktop Rust types are canonical; generate/check JSON Schema and frontend types, plus shared fixtures for MCU. Avoid code generation toolchain on MCU if hand-written bounded parser is simpler.

```json
{
  "schema_version": 1,
  "profile_id": "codex-default",
  "provider": "codex",
  "label": "Codex",
  "status": "ok",
  "source_observed_at": 1796905740,
  "received_at": 1796905741,
  "freshness_basis": "provider_read",
  "windows": [
    {"key":"primary","duration_seconds":18000,"used_percent":42.0,"reset_at":1796910000},
    {"key":"secondary","duration_seconds":604800,"used_percent":65.0,"reset_at":1797200000}
  ]
}
```

State enum: `disabled`, `not_configured`, `auth_required`, `connecting`, `ok`, `stale`, `offline`, `awaiting_refresh`, `rate_limited`, `access_denied`, `unsupported`, `error`. Distinguish transport state (device online/offline) and provider state; `ok` means actual observed valid data, never mere connection. `source_observed_at` nullable. `freshness_basis`: `provider_read`, `source_timestamp`, `passive_event`, `unknown`. The desktop may retain richer diagnostic state; wire contract sends compact safe enum, short alias, at most two displayed windows per provider, no raw server error. Profile IDs are locally generated; never actual OAuth identifiers. `used_percent: null` means unknown; missing window remains absent. `reset_at: null` means no countdown.

`observed_at` must be nondecreasing per profile within a session or otherwise handle documented source semantics; if computer time moves backward, use monotonic duration for local freshness and mark wall time uncertainty. A newer source response can legitimately report lower utilization; never enforce monotonic percent. Account change clears old snapshot; provider disable sends explicit deletion/clear. All enum values validated, unknown future status maps to unavailable and warning, no fatal crash.

### 8.2 Device settings (logical schema)

```json
{
  "schema_version": 1,
  "revision": 7,
  "active_face": "developer",
  "fallback_face": "digital",
  "timezone": {"iana":"Asia/Ho_Chi_Minh","posix":"ICT-7"},
  "clock": {"hour_format":24,"show_seconds":false,"show_date":true},
  "display": {"brightness_percent":65,"rotation":0,"foreground":"#F0F3F5","background":"#11151A"},
  "night": {"enabled":true,"start_minute":1380,"end_minute":420,"brightness_percent":12},
  "wallpaper": {"asset_id":null,"fit":"cover"},
  "weather": {"enabled":false,"location_id":null,"units":"metric"},
  "developer": {"profiles":["codex-default"],"stale_after_seconds":900,"fallback_after_seconds":1800,"show_reset":true},
  "rotation_playlist": {"enabled":false,"interval_seconds":30,"faces":["digital","developer"]}
}
```

This object represents committed logical state; device-local network settings/secrets are a separate storage domain, never exported as part of theme. Night minutes use local wall time and support crossing midnight. Equal start/end means disabled or all-day according to explicit UI option; don't interpret silently. `rotation` is integer degrees in allowed capability set (0/90/180/270 only if hardware confirmed). Timezone rules: use tested IANA → POSIX mapping where firmware requires POSIX, verify DST test fixtures; Vietnam ICT UTC+7 no DST. Never pass arbitrary shell-like strings to OS. Unknown timezone invalid, no fallback to arbitrary region. Validate length, allowed range, face existence, asset presence, stale < fallback, playlist length. When PC and upstream web UI can both edit, use optimistic revision check; if upstream lacks revisions, warn that desktop and browser edits can conflict and refetch before apply. No last-write-wins across incompatible schemas.

### 8.3 Asset format

- Import JPEG/PNG on PC, max source compressed 10 MiB and decoded max 16 megapixels (initial limits, verify), reject unsupported/oversized/corrupt input. Strip EXIF and metadata. Preview crop with 240×240 target, optional fit/letterbox. Resize and encode on PC to board-supported JPEG or RGB565 raw; confirm upstream format and limits. No GIF/animated upload initially except existing upstream stock feature.
- For raw RGB565, exact 115,200 bytes at 240×240, explicitly choose little/big endian per firmware driver, no header ambiguity. JPEG preferred if upstream streaming decoder already validated. Device must never allocate full decoded RGB888/framebuffer. Asset ID content hash (SHA-256), store only whitelisted file names generated from ID; no user-supplied paths. Validate hash/length/media type/dimensions. Upload chunked/streaming with timeout and max size, temp file then commit, reserve space for existing asset/config and cleanup on failure.
- Proposed max wallpaper encoded 96 KiB, max total user assets 256 KiB or lower based on measured filesystem capacity. This is a provisional budget, not a guaranteed board capability. Device reports actual `free_bytes`, `max_asset_bytes`, accepted formats. Keep current asset until successful config commit; only garbage collect unreferenced assets with confirmed revision. Avoid writing same hash repeatedly.
- Exports: versioned JSON or ZIP with manifest and assets later; no network/account secrets, no arbitrary path extraction, reject symlinks, zip bombs and external URLs. V1 may use JSON only and refer to existing local asset IDs; indicate portability limits.

### 8.4 Bounded layout extension (DEFERRED, design direction)

Use upstream face format if suitable, never invent a second DSL just for fun. If needed, an allowlisted declarative object: canvas 240×240; `widgets` array with stable `id`, `type`, `x`, `y`, `width`, `height`, `z`, typed `props`, source key. Types: digital_clock, analog_clock, date, text, image, weather, quota_bar, quota_reset, status_icon. Max 12 widgets initially, max 2 images, bounded string length (64 UTF-8 bytes or less per widget), no arbitrary scripting, no URLs, no off-screen bounds, no nested recursive structure, no infinite animations. Validate on desktop and independently on device. For overlap, define explicit background first and stable z-order; V1 avoid dynamic overlap. Rendering uses a dirty-region strategy; complex layouts can be rejected by capability check. No generic JSON expression eval. If device doesn't support a widget, reject whole configuration with useful error; retain active config.

## 9. Device protocol and synchronization

### 9.1 Preferred actual upstream adapter

Before implementing any HTTP route, read upstream integration docs and actual source; document exact authentication, endpoints, caps, layout/value schema, error handling, default enable state. Build adapter tests with fixtures matching real upstream. If an endpoint only supports runtime values, do not force config schema through it. For V1 upstream config UI may be opened from companion for setup operations not safely exposed via API. Do not add a public HTTP proxy to the desktop or expose unrestricted App Server.

### 9.2 Proposed narrow protocol (only Track B or adapter facade)

Names below are proposed for our implementation, not upstream facts. HTTP/1.1 request-response over local Wi-Fi, authenticated mutating operations. Use HTTP client in Rust, bounded server handlers in firmware. No persistent WS in V1 unless measured need; polling/push at minutes scale is sufficient. Security transport choice is a gate in §14. Version via prefix `/v1`, schema versions in bodies, capabilities advertised. All responses JSON except assets, strict `Content-Type`, explicit content length, no server-side fetch from arbitrary URLs.

| Method + path | Purpose | Auth |
|---|---|---|
| `GET /v1/info` | board/product/protocol range, nonce/challenge if used, safe capability summary, not secrets | minimal public discovery metadata only |
| `POST /v1/pair` | time-limited physical-screen pairing handshake; see §14 | setup mode only, rate-limited |
| `GET /v1/config` | current sanitized committed settings + revision | paired |
| `PUT /v1/config` | validated settings with expected revision; atomic commit | paired |
| `POST /v1/live` | replace runtime usage snapshot; idempotent by session/sequence | paired |
| `POST /v1/identify` | harmless short visual identification | paired (or physical pairing flow) |
| `PUT /v1/assets/{sha256}` | upload approved asset, verify length/hash/type | paired |
| `GET /v1/health` | uptime, heap/storage metrics, version, current revision, time status, no secrets | paired |
| `POST /v1/unpair` | forget companion key/data; physical confirmation or approved local workflow | paired |
| firmware endpoints | use vetted upstream OTA or separate explicitly documented secure updater | privileged user-approved flow |

Example info response:

```json
{"protocol_min":1,"protocol_max":1,"device_id":"demo-device-01","board_id":"sdpro-esp8266-verified","firmware_version":"0.1.0-dev","width":240,"height":240,"capabilities":{"faces":["digital","developer"],"live_values":true,"max_body_bytes":8192,"max_asset_bytes":98304,"asset_formats":["image/jpeg"]}}
```

`device_id` stable random installation ID (not auth key; do not derive secret from MAC). `board_id` actual verified hardware profile ID; do not use this example literal for unverified devices. On discovery, no full network credentials, serial details, quota/profile info. Public capabilities only if necessary; more detailed info authenticated. Hostname `smartdisplay-<short-id>.local` or actual upstream service name. Discovery must treat responses as untrusted, require identity/pairing for writes. Manual address accepts local IPv4/IPv6 if supported, validate allowed local subnet/link-local; reject arbitrary external targets, SSRF, credentials in URL, redirects to unknown host. mDNS advisory, not proof of identity. Device re-IP recovered through stable paired identity, never silently trust another device with same IP/name. Corporate guest Wi-Fi may block peers; show network troubleshooting and allow hotspot/private LAN, no bypass of IT policy.

### 9.3 Runtime payload

```json
{
  "schema_version": 1,
  "sender_session": "d6af2850-1136-46fd-b4fa-bc3334562ca9",
  "sequence": 18,
  "sent_at": 1796905750,
  "profiles": [
    {"profile_id":"codex-default","provider":"codex","label":"Codex","status":"ok","source_observed_at":1796905740,"received_at":1796905741,"freshness_basis":"provider_read","windows":[{"key":"primary","duration_seconds":18000,"used_percent":42,"reset_at":1796910000},{"key":"secondary","duration_seconds":604800,"used_percent":65,"reset_at":1797200000}]}
  ]
}
```

Full replacement means omitted profiles are removed; empty profiles clears AI data. A heartbeat may repeat same source data with new delivery sequence, but **never renew source freshness**. Session ID changes only on companion process restart/explicit re-sync; accept new session only after authenticated negotiation, prevent replay of old session (see §14). Bound profiles ≤2 in V1, windows ≤2 each, labels ≤32 UTF-8 bytes, ID ≤64 ASCII, body ≤8 KiB initial. Validate nesting/depth and numeric range. No account IDs, email, API key, provider token, filesystem path, chat content. Device stores latest in RAM; repeated delivery should not write flash. Use receive-monotonic time and real observation age if valid time available; when clock unsynced, show freshness unknown rather than misleading countdown. Device response acknowledges sequence, current revision, `accepted_at` if time valid. On duplicates return success without repeating side effects. On older sequence reject/ignore; no rollback of displayed values due to delayed packet.

### 9.4 Revision/commit/error behavior

Config PUT includes `expected_revision` (or HTTP `If-Match` with revision) and complete draft; MCU validates all, writes temp file safely, verifies parse/CRC or hash if used, commits via tested LittleFS semantics, updates active state only after success. Use generation/backup slots if upstream rename power-loss behavior insufficient. Revision generated by device, monotonically increasing within device install, changes only on actual write. Device restart returns committed config; app re-fetches after timeout before retrying. Preserve prior config/asset if write fails; no autoformat on filesystem error. If config depends on asset, upload asset first, then commit reference. Serialize config/OTA/asset mutations so no concurrent flash writes. Runtime messages during OTA may receive busy; no queue growth. Errors:

| HTTP | Code examples | Behavior |
|---|---|---|
| 400/422 | `invalid_schema`, `invalid_value` | show validation, no retry until fixed |
| 401/403 | `not_paired`, `invalid_auth`, `pairing_closed` | stop writes, require explicit re-pair |
| 409 | `revision_conflict`, `stale_sequence`, `busy` | refetch/resolve or backoff |
| 413 | `payload_too_large` | show device cap, no retry identical input |
| 415 | `unsupported_format` | choose supported asset encoding |
| 429 | `too_many_requests` | respect backoff |
| 507 | `insufficient_storage` | no auto-delete active assets; offer cleanup |
| 5xx | `internal_error`, `storage_error` | retain previous state, diagnostics, bounded retry |

Return small typed `{"code":"invalid_value","field":"display.brightness_percent"}`; no stacktrace or echo of sensitive payload. Response body cap. Do not use generic retries on mutation without idempotency/readback. Desktop sync state: `idle → pending → sending → applied` or `conflict/error`; UI marks draft not applied until device confirms. Queue latest desired snapshot only; no offline backlog of stale updates.

### 9.5 Timings and reconnect

Provisional defaults: discovery timeout 3s; HTTP connect 3s, request 5s for small JSON, asset 30s with progress/inactivity deadline; heartbeat every 60s if live face enabled; poll Codex every 5m; device offline after 3 missed heartbeats; source stale 15m; clock fallback after 30m of no live connection or unusably stale data. All tune after measurements. Claude stale threshold may be longer or explicit event-only label; do not misrepresent. Backoff with jitter for network failure 1, 2, 4, 8, 16, 30, 60s cap (per device), slow idle retry; stop after user unpairs. No repeated modal alerts. PC LAN reconnect triggers info/identity check then config revision read and fresh snapshot. Clock's Wi-Fi connection manager works independently, no blocking infinite retry.

## 10. Firmware implementation design

### 10.1 Module responsibilities (Track B only; map existing upstream first)

- `BoardProfile`: build-time model, display driver, pins/rotation/color order/backlight behavior, flash layout ID. Only verified hardware builds. No runtime guessing GPIO.
- `Boot/Recovery`: verify config, initialize screen early, safe default face, watchdog/yield, boot failure counter/recovery if upstream verified. Never auto-format stock data, preserve recovery route.
- `NetworkManager`: AP provisioning, STA reconnect, mDNS, local IP state, NTP clock integration; use existing code if secure. Boot offline must not block renderer.
- `SettingsStore`: schema validation, atomic persist, migration/rollback strategy. Separate volatile live values. Flash wear limits.
- `DeviceApi`: bounded handlers, authentication/session replay defense, size/time/rate limits, protocol compatibility. No arbitrary filesystem paths/remote shell. Asset and OTA state machine.
- `ClockService`: maintain monotonic-based time after sync, timezone conversion, NTP cadence, invalid-time state. Local tick independent of PC. Handle millis wrap and wall-clock corrections, night schedule recalculation.
- `DataStore`: immutable/bounded snapshot with provider windows, time/freshness, sequence/clear; update without fragmentation. Use fixed arrays or preallocated small structures if practical.
- `Renderer`: built-in clock faces, AI template, text/line/bar primitives, dirty regions; no full framebuffer. UI input from validated config and normalized data only; avoid drawing from network callback concurrently.
- `AssetStore`: stream verified assets, file limits, temporary files, GC after config commit. Prefer tested upstream JPEG streaming path.
- `UpdateManager`: vetted upstream OTA/recovery with authenticated approval, board/layout verification, image integrity, safe power-loss behavior; see §15.
- `Diagnostics`: safe serial debug only, build version, heap/free flash, reset reason, uptime, last network/API error enum; no secrets.

Single-threaded cooperative loop likely sufficient on ESP8266 Arduino. No RTOS assumption. Use millis-based schedulers rather than long blocking delays. Yield/watchdog in long uploads, decoding, SPI rendering. Keep web request processing responsive; expensive work sliced or deferred to loop, not ISR. No network in display interrupt; no blocking NTP during boot. Measure CPU and display flicker. Avoid dynamic String churn, recursion and large stack allocations. Build warnings treated as errors only for own code, not blindly external upstream dependencies.

### 10.2 Rendering strategy

- RGB565 physical buffer full-size is 240×240×2 = 115,200 bytes; RGB888 is 172,800 bytes. Do not allocate either. Use direct TFT draw + small line/tile buffers or existing sprite implementation bounded to dirty region (e.g. 240×16 RGB565 = 7,680 bytes, validate contiguous heap). Use existing fonts/driver/rotation after hardware confirmation.
- Digital update once per changed second/minute; do not repaint entire screen continuously. Analog erase/redraw hands carefully with background restoration, test ghosting. AI bars update when snapshot/status/countdown changes. Night brightness ramp optional; avoid flicker and all-white screen on boot.
- Full face redraw only on switch, configuration, asset change, or recovery. If background JPEG needs redraw beneath text, use an opaque overlay/solid band in V1; transparent text over arbitrary images can be deferred. Firmware renders bounded labels with ellipsis/unsupported glyph fallback; desktop warns if chosen font doesn't support Vietnamese characters. English widget labels sufficient for gift; Vietnamese UI on PC optional.
- Round used percent consistently (e.g. nearest integer, specify half-up), draw bar width with clamped visual range, preserve raw valid percentage if necessary. No overflow. Contrast and legibility on physical 1.54-inch-ish screen must be evaluated at normal desk distance, actual size VERIFY.
- NTP external sync optional network availability; default periodic sync based on upstream (verify). Use timezone setting, no fixed UTC+7 assumption outside Vietnam. If time is not valid, render `--:--`, setup hint, no bogus epoch date.

### 10.3 Memory/flash/performance budget (targets, not measurements)

| Resource | Initial target / guard |
|---|---|
| Firmware image | fit actual OTA slot and staging space with ≥10% headroom where achievable; exact max from linker and runtime |
| Free heap | target ≥20 KiB idle and ≥12 KiB during ordinary live/config operation; adjust only with measured fragmentation, max alloc block, no OOM |
| Largest alloc | measure at boot, after Wi-Fi, request, image decode, OTA; design so no alloc exceeds safe block |
| Runtime JSON | ≤8 KiB input; stream/filter or fixed-capacity parse; avoid holding duplicate raw/DOM/normalized copies |
| Profiles/windows | ≤2 profiles × ≤2 windows for screen contract |
| Display scratch | ≤8 KiB preferred; measure stack and heap |
| Flash writes | only configuration/assets/pairing/version change; no per-minute quota/clock writes |
| Time update | visible once per second if enabled; no missed clock tick >2s under normal load |
| API response | LAN p95 <500ms for small requests when not busy; asset/OTA separate |
| Soak | ≥24h clock+live; target 72h with reconnects; no watchdog reset, OOM, sustained heap decline |

If upstream HTTPS weather and API overlap causes heap pressure, serialize operations or use PC weather optional; keep time local. Do not use `setInsecure()` to fit TLS. Avoid raising caps without tests. Track free heap and max contiguous block, not just total; log low-water marks without secrets. Build size guard checks both raw binary and effective slot limits; OTA availability depends on actual filesystem/flash layout, not just 4 MB header.

## 11. Desktop implementation specifics

### 11.1 Rust state and IPC

Core state owns device registry, settings, provider registry, sync worker, asset store and diagnostics. Frontend should only call narrow validated commands, not arbitrary HTTP or shell. Suggested Tauri commands: `list_devices`, `discover_devices`, `add_device`, `pair_device`, `get_device_state`, `load_layout`, `validate_layout`, `apply_layout`, `import_wallpaper`, `set_provider_enabled`, `get_provider_state`, `start_codex_login`, `cancel_codex_login`, `request_codex_refresh`, `preview_claude_setup`, `install_claude_statusline`, `remove_claude_statusline`, `set_autostart`, `export_diagnostics`, `unpair_device`, `quit_app`. Define small request/response Rust types. `start_codex_login` and destructive operations require visible user action and explicit confirmation when affecting other clients. Do not provide `run_command`, `read_file(path)`, `fetch_url(url)`, `execute_json_rpc(method)`, arbitrary OTA URL IPC. File import through picker/approved paths only.

Use bounded events such as `device_state_changed`, `provider_state_changed`, `sync_progress`, `config_applied`; no full secrets/large assets sent in event. Frontend loads initial state, subscribes on mount, unsubscribes on unmount, handles missed event by refetch. Repeated clicks coalesce, buttons disabled with pending state. No heavy polling UI while tray hidden.

### 11.2 Storage layout (example, use Tauri OS-resolved directories)

```text
<app config>/settings.json
<app config>/devices.json              # non-secret identity/address/protocol data
<app config>/layouts/<uuid>.json
<app data>/assets/<sha256>.jpg
<app data>/provider-cache/<profile>.json # optional sanitized cache, TTL
<app data>/claude-inbox/<profile>.json   # sanitized statusline output, user-only
<app logs>/app.log (rotated)
OS keychain/credential vault: local device pairing secret only
```

Use `schema_version`, validate reads, migrate via backup/temp+atomic replace (test Windows replacement semantics), preserve unrelated settings, never auto-reset on corruption without warning. On malformed config, safe default/draft and explicit restore. Keep previous generation and bounded files; no secrets in JSON logs. Keychain implementation (e.g. keyring crate) must be tested Windows and macOS; if unavailable, require user to re-pair per session or choose documented local protection; no silently insecure plaintext fallback. Firmware may store pairing key/Wi-Fi secret in flash (physical extraction possible); this is distinct from provider credentials. Deleting device removes key/cache, not official CLI account unless user separately asks.

### 11.3 Desktop background cost and packaging

- Initial resource goals: idle companion (including webview) <150 MB RSS and <1% typical CPU on reference PC, measure app vs Codex subprocess separately; no promised figure before benchmarking. Evaluate hidden webview cost, release UI window on hide only if it doesn't disrupt state. Avoid polling sensors when no display consumes them. Startup <3s visible window excluding first-time dependencies/login (target).
- Windows 10/11 x64 first; verify WebView2 runtime availability, installer behavior, standard user access, firewall and unsigned app/SmartScreen warnings. Do not suppress OS security prompts; explain unsigned private build. Optional Windows ARM later. macOS Apple Silicon later, Gatekeeper/signing/notarization and shell PATH differences; Linux AppImage/deb/tray support later. Do not claim cross-platform until tested on real OS.
- Installer installs companion and own helper only. Detect Codex/Claude official tools, link to official installation docs rather than auto-install/login. No admin requirement for ordinary usage; no startup enabled without consent; uninstall removes own auto-start and offers to remove own config/helper only, preserves provider account and other tools. Claude wrapper restoration safe/explicit. Portable build optional, document tradeoffs.
- Version app, firmware and protocol separately. Compatibility matrix, min/max protocol, feature flags; not all combinations supported. New app with old firmware shows upgrade guidance, never forces OTA. Auto-update deferred or signed app updater after explicit review. Dependencies pinned (Cargo.lock, JS lock, PlatformIO versions/commit). No secret environment in release pipeline.

## 12. UX details: state, localization and errors

- Every live card shows source, status, last observation, last connection where different, and reset windows. `Login required` separate from `No data from this session`. Clock screen has concise text: `OFFLINE`, `STALE`, `WAITING`, `--`, `RESET PENDING`. Do not display old account values after switch/unpair. Color not sole indicator.
- User settings show local timezone and units; app stores UTC internally. Time countdown rounds down to nonnegative minutes/seconds; elapsed reset -> awaiting refresh. Device invalid time -> unknown reset. Date/clock locale configurable, avoid Unicode font unsupported on MCU. First gift default Vietnam time/24h is convenience, not mandatory.
- Device password/QR/physical setup instructions explain network limitations: 2.4 GHz, same LAN, guest AP isolation, no public Wi-Fi. If setup AP remains always on upstream, verify protection and prefer disable outside recovery/setup if safe; do not weaken recovery. PC not always on and no live AI quota when off clearly shown before enable.
- No provider connection popup unless user selects provider. Re-auth errors in UI and optionally one tray indicator; no spam. Never request provider password or 2FA in our app. No ambiguous "connected" when provider CLI account missing. Real status and demo status visibly distinct.
- Diagnostics show actionable category (`CLI not installed`, `unsupported version`, `permission denied`, `network timeout`, `pairing mismatch`, `stale data`); avoid leaking account IDs, raw URLs/tokens, system paths unless user separately opts into local debug. Export redacted logs and versions after user previews.

## 13. Provisioning and discovery

1. Preserve upstream recovery/provisioning if sufficient. Clock on boot shows IP or temporary setup AP instructions. Verify AP security (random per-device password, not universal default), actual timeout/always-on tradeoffs and physical access. User joins AP using OS Wi-Fi; desktop does not silently change network. Input home Wi-Fi credentials through protected upstream local setup route or vetted direct workflow, never send to cloud or log.
2. Join 2.4 GHz Wi-Fi; show success, get IP; app discovery via mDNS (verify service type from upstream) with manual IP fallback. Discovery may not work across VLANs; do not implement scanning or tunneling in V1.
3. Pairing: device user initiates pairing via existing physical control or secure setup UI. Screen displays temporary verification code or QR if feasible. If no button, use documented recovery/setup interaction, not unauthenticated LAN trigger. Verify identity using code and expected board. Pair timeout 2 minutes, attempts limited (e.g. 5, cooldown); no universal secret, no cloud handshake. Security protocol selection in §14 mandatory before gift.
4. Owner can name device, forget pairing, reset own config and display data. Factory reset requires confirmation and safe recovery path, not generic `erase_flash`. Device should not accidentally leave AP open or display previous owner's quota after reset. Re-pair after reset, new installation ID/keys as needed.
5. Support troubleshooting instructions for Wi-Fi client isolation, DNS/mDNS failure, DHCP change, PC sleep/hibernation, firewall prompts. User must approve corporate network use; no instructions to evade restrictions. Device should remain useful on offline home setup after provisioned.

## 14. Security design and threat model

### 14.1 Assets / boundaries

High value: recipient AI accounts and credentials, PC filesystem/process privileges, Wi-Fi credentials. Lower sensitivity but private: quota/account aliases, home network address, layout/photos. Device flash physically accessible and ESP8266 has no assumed secure storage/secure boot; do not store AI credentials. LAN may have malicious peers, spoofed mDNS, MITM, replay, untrusted HTTP, stolen device. Upstream firmware or dependency may expose config/passwords or unsafe OTA. App webview XSS could reach Tauri IPC. Supply-chain or malicious binary could modify account state. Threats include accidental owner credentials retained in gift.

### 14.2 Mandatory protections

| Threat | Requirement |
|---|---|
| Account compromise or suspension | official provider process/status-line only; no raw tokens outside provider; read-only method allowlist; deny unexpected calls; check current terms |
| LAN spoofing, unauthorized config/live/OTA | authenticated device identity, authenticated writes and reads of private data; no default password, restrict pairing window; verify replay protection |
| LAN interception | prefer verified encrypted/authenticated transport; do not send secrets over clear HTTP; if constrained use explicit trusted-LAN limitation and reviewed alternative below |
| Device physical extraction | no AI secrets on device; disclose local Wi-Fi/pair key risk, reset/revoke when lost |
| Untrusted payload/asset | bounds, schema, length/hash checks, no path traversal, no external fetch, no scripting |
| OTA hijack | verified trusted artifact, hardware checks, auth, signature where feasible, recovery; not just filename/hash supplied by attacker |
| PC privileged actions | Tauri capabilities least privilege, no remote web content, strong CSP, no generic shell/HTTP IPC, subprocess allowlist |
| Log leaks | structured allowlisted fields, redaction tests, no raw auth/provider stdin/stderr/config, no telemetry |
| Denial of service | bounded body/queue/tasks, deadlines, rate limits, backoff, watchdog; never block standalone clock |

### 14.3 Transport decision gate S0

Prefer using upstream security scheme only after inspecting source and verifying its actual protection. Basic authentication over HTTP is not confidential; do not describe it as secure transport. If upstream API uses password/basic auth or unauthenticated updates, evaluate alternatives:

**A (preferred if feasible):** HTTPS with pinned per-device certificate/public key or another reviewed authenticated encrypted channel, pairing via verified out-of-band fingerprint/secret. Validate peer identity, no insecure TLS flag, measure RAM/TLS concurrency, provision unique keys safely. ESP8266 TLS server cost may be prohibitive; this is a PoC, not a claim it fits. TLS protects traffic only after authenticated identity. Self-signed certificate accepted only via intentional pin verified by user, not accept-all. Device cert lifetime/rotation/reset documented.

**B (conditional constrained LAN design):** narrow HTTP API with authenticated request integrity/replay defense using standard reviewed crypto and a high-entropy per-device key securely provisioned out of band (e.g. QR/USB or reviewed PAKE). Use HMAC-SHA-256 over version, method, canonical path, device ID, challenge/session, request sequence and hash of body, constant-time compare, one-time challenge/monotonic counter within authenticated session. Authenticate responses or independently verify signed/nonce-bound acknowledgement. Fresh boot/session nonces from verified entropy; reject prior boot/session replay, duplicates handled idempotently. Never transmit key in HTTP or derive HMAC key directly from six-digit screen PIN. A PIN alone is low entropy; a plain challenge/HMAC exchange with PIN can be guessed offline. Use reviewed PAKE or high-entropy secret provisioning; don't invent crypto. Separate pairing from ongoing key use. HMAC does **not** encrypt data; usage, images and network metadata can be observed. Do not send Wi-Fi secrets or other sensitive info over this channel. Document trusted private LAN only and obtain owner acceptance; if not sufficient, restrict V1 to upstream manually configured clock or encrypted channel.

**C (temporary development only):** unpaired/mock endpoints on loopback or isolated lab network; compile out or disable in release. Never give recipient a build with unauthenticated write/OTA. Do not publish full App Server port, use router port forwarding, or tunnel device to Internet. If upstream lacks secure provisioning/recovery and cannot be fixed safely, block gift release.

Agent must choose one actual supported design, document threat/residual risk, test attack cases with controlled fixtures, and obtain owner sign-off for LAN tradeoffs. No requirement to implement multiple crypto schemes. Do not overengineer cryptography instead of using vetted upstream implementation. Distinguish transport security from application authorization. For upstream setup AP, verify unique password and local access conditions; protect sensitive setup from network MITM as practical and clearly disclose limitations.

### 14.4 Desktop hardening

- Tauri bundled local UI only, restrictive CSP, capabilities per window, no remote pages granted IPC. Open official login links in system browser only; validate scheme and host using documented auth flows. Avoid unsafe HTML insertion; labels/weather/assets untrusted. No user-controlled filesystem paths beyond explicit picker; canonicalize, enforce allowed directories, no arbitrary file reads/writes.
- Rust core controls subprocess executable + fixed method allowlist; do not allow provider response to trigger shell execution or launch arbitrary URL. Read only account/status/rate limit and explicit login/logout/cancel operations. No turns, tool approvals, workspace access or arbitrary JSON-RPC forwarded from MCU/frontend. Stop on unexpected privileged requests. Never pass secrets to JS webview.
- Use OS credential store for local pairing key if app stores it; restrict app files/permissions and cleanup. Never embed common key across devices. No analytics, crash uploads or automatic support bundle upload. Logs include version, durations, error category, counts, not full request/response. `.gitignore` local firmware dumps, profiles, app data, `.env`, `auth.json`; secrets scanner in CI. Ensure no accidental recording of user account in screenshots or GitHub actions.
- Firmware `/config` must never return Wi-Fi password or API credentials even authenticated unless strictly necessary; no plaintext diagnostics with passwords. Stock firmware contains fields that suggest possible password exposure; verify actual implementation and avoid reproducing it. If upstream still exposes them, fix or block release. Wi-Fi credentials are never handled through ordinary desktop config sync.
- Weather API use: verify terms/attribution/rate limits (Open-Meteo conditions differ for commercial/non-commercial), no third-party key embedded in shipped firmware. No external data requests except user-enabled time/weather and official AI processes. No promise of fully offline weather.

### 14.5 Gift safety rules

Use recipient's own official tool login only after they choose enable. Do not preload owner's profile, quota, Wi-Fi, photos, keys, credentials or logs. Wipe only our app/device user data via validated reset, not original firmware activation regions without permission. Provide plain instructions explaining PC required, Claude passive, local LAN privacy, unofficial hardware firmware risks, uninstall/recovery. No guarantee against future policy changes; disable unsupported providers gracefully. If official quota method unavailable or policy unclear, disable provider, no hidden fallback. Owner may gift a verified normal clock with feature off after explicit approval.

## 15. Flashing, OTA, recovery and rollback

**CRITICAL:** Do not use previous chat's claim that OTA is safe as permission. Stock firmware filename check `SDP` is not a security or compatibility check. An image that boots on one SD Pro may brick another; stock restore over Wi-Fi may not be supported. Upstream-specific migration steps differ. No flash operation until H0 and owner approval.

### 15.1 Read-only discovery and backup

- Verify actual MCU, flash ID/size, boot mode, UART access, board variant, driver/pins and stock version. Stock UI screenshot (redacted) and nonsecret metadata. Inspect actual serial port, use appropriate voltage, avoid opening gift unit unless approved. USB-C may power only; do not assume enumerates serial.
- Use vetted esptool version, confirm exact command help. Example read-only syntax **illustrative**, after identifying port/size:

```sh
esptool --chip esp8266 --port <VERIFIED_PORT> flash-id
esptool --chip esp8266 --port <VERIFIED_PORT> read-flash 0x0 <VERIFIED_FLASH_SIZE> <LOCAL_PRIVATE_BACKUP>
```

Older versions may use `flash_id` / `read_flash`. Read full flash twice if practical and compare hash (some regions may change if device boots between reads; investigate differences). Record length, SHA-256, tool, board ID, date, layout evidence. Protect dump as sensitive: it may include Wi-Fi passwords, activation data and unique keys. Local encrypted storage, never commit/upload/share. Preserve supplied update BIN separately; it is not backup. Verify recovery procedure on spare hardware, including power/serial connection and restoring correct ranges. A backup without tested recovery is not proof of reversibility.
- If no UART or backup/recovery cannot be obtained without unacceptable risk, do not overwrite gift unit. Get spare device or owner explicit decision after risk disclosure; release cannot be marked safe without validated recovery gate.

### 15.2 Candidate migration

Inspect actual SmartClock-OSS pinned install instructions/board checks, flash layout, OTA payload format, size and filesystem migration. Use exact artifact from trusted release or reproducible local build. Verify hash and source provenance; check image header, expected target/format, maximum slot. The indexed README reports direct OTA for SD Pro stock V1.0.6 and serial-only stock rollback [R2]; smalltv-mod reports a loader path for its own SDPro variant [R3]. Do not mix the two. Test first on spare hardware with stable power, no interruption. Record before/after screenshots, serial logs (redacted), version, flash map, filesystem/config behavior, boot/recovery path. Never try arbitrary rename to get past checks. A board mismatch, `Not Enough Space`, checksum error, unknown activation state or unsupported version blocks migration.

### 15.3 Subsequent updates

Use upstream verified updater if possible. PC shows board, current/target version, artifact source, size, hash, compatibility, power warning, backup status. No auto-updates V1. Explicit user selects update and confirms; validate model/layout/protocol/image type on both PC and device, check actual OTA available space and streaming requirements. Signed manifest/artifact with trusted public key preferred if feasible; SHA-256 only verifies integrity relative to trusted manifest, not publisher authenticity. If upstream cannot verify signatures, limit release OTA to controlled local user-authorized uploads from trusted artifacts, document residual risk, do not expose unauthenticated firmware endpoint. Consider signed updater later after MCU budget verification.

Progress phases: `preflight → uploading → verifying → staging → rebooting → reconnecting → verified`; `failed/recovery_required` if appropriate. Cancel only before unsafe stage; do not imply cancel mid-flash is safe. No concurrent config/assets/OTA writes; do not interrupt power. Post reboot verify firmware version, board identity, config schema, display, Wi-Fi and device API, then commit successful app state. If timeout, report unknown state, check recovery; do not retry flash blindly.

### 15.4 Rollback and recovery

ESP8266 Arduino OTA layout may use staging/copy and not true dual-slot A/B with automatic rollback; verify upstream bootloader and exact flash layout [R9]. Do not promise automatic rollback. Recovery candidates: upstream safe AP/recovery face, documented power-cycle pattern (if verified), wired serial restore of full correct backup on same unit with proper procedure. No universal `erase-flash` command or generic addresses in this design. Agent must create `docs/recovery.md` with verified device-specific procedure, restore commands only after actual flash layout known and owner approval; distinguish app config restore from firmware stock restore. Test power interruption only on spare device in controlled safe conditions; if recovery fails, block release. Protect device-specific calibration/license regions. Do not distribute vendor dump.

## 16. Implementation roadmap and exit gates

Milestones are sequential for risky dependencies; offline work can parallelize. Each task includes code/tests/docs, actual evidence and commit. No date/effort promises; target gift by Noel only if gates pass. Avoid introducing general framework before MVP.

### M0 — Discovery / ADR (no writes to hardware or accounts)

- [ ] Inventory repo, local toolchain, platform, available physical devices, permissions. Preserve stock BIN hash; inspect `esptool image-info` offline.
- [ ] Clone/read canonical SmartClock-OSS and secondary only as needed; pin SHA/license, actual pin map, flash/update/recovery, integration API/auth. Record current provider docs, CLI schema and official policy. Check hardware board identity, obtain owner approval for backup.
- [ ] Choose Track A/B and exact adapter contracts, security strategy PoC, actual board profile. Create `docs/verification.md` and ADR.
- **Exit:** hardware expectations clearly marked; exact known blockers; no production writes before physical/recovery gates. Mock-only work allowed when hardware inaccessible.

### M1 — Provider + protocol spikes (small CLI tools, no polished UI)

- [ ] Rust fake Codex child tests: handshake, read, notifications, timeout, invalid JSON, cancellation, no tool execution. Minimal real Codex read spike after consent (C0).
- [ ] Claude helper fixture-only PoC; confirm official fields and passive workflow; actual session with owner consent (CL0) optional.
- [ ] Fake device HTTP + shared fixtures; upstream integration API proof with safe read operations first, then authorized test unit writes. Prove pairing/security choice (S0) and RAM viability. Log sanitized evidence.
- **Exit:** Codex quota matches official UI or blocker identified; device can accept sanitized value in authorized test; no raw tokens in app. If unavailable, stop feature, don't implement hidden endpoint.

### M2 — Baseline firmware / standalone

- [ ] Full backup and recovery on spare unit, board profile, baseline upstream boot, digital/analog/timezone/brightness/night/Wi-Fi, asset/weather where upstream supports.
- [ ] If Track A, keep stock replacement upstream with version pin; if B, minimal fork adding missing AI display/live protocol, build size guard. No unrelated rewrites.
- [ ] Verify OTA route, recover from invalid config/disconnect, standalone clock after PC off and Wi-Fi lost. Verify hardware text/readability, no secret exposure, no unnecessary writes.
- **Exit:** H0/H1 pass on actual matching test unit, recovery verified, safe network interface; otherwise no gift flashing.

### M3 — Vertical slice desktop

- [ ] Tauri skeleton with Devices/Display/Providers/Settings, mock mode, actual device add/pair, config read/apply, preview digital + developer face.
- [ ] Rust provider state/poll + app lifecycle, official Codex integration, sync bounded live snapshots and stale/fallback behavior; tray/polling when enabled.
- [ ] Assets/settings reuse upstream if supported, basic analog/weather/photo/clock options. Defer rich layout editor. Verify offline/no-PC use.
- **Exit:** fresh install → configure clock → authorize recipient-style test account → display real Codex quota → PC off stale/fallback → reconnect. No account token on device, no unnecessary cloud dependency.

### M4 — Product polish and gift packaging

- [ ] Optional Claude only if CL0 passes; preserve status-line config, clear UI caveat. Add night brightness, layout choices, photo import, recovery diagnostics if gaps remain.
- [ ] Windows standard user package, no auto-start by default, privacy and setup docs, reset/unpair, uninstall, safe manual OTA or approved app workflow.
- [ ] Run test matrix and soak, release license/source/notices, exact firmware/desktop compatibility, checksum, gift recipient quick start. Reset gift device with verified procedure; no owner data.
- **Exit:** release gate GIFT-READY pass (see §20), owner approves installation/distribution. If blocker remains, ship only verified subset with explicit owner approval.

### M5 — Post-gift (DEFERRED)

Multiple devices/profiles, additional templates, widget editor, system monitoring, cross-platform macOS/Linux, signed auto-updater, richer themes/asset packs, contribution workflow. Only build once MVP reliable. Do not introduce backend/server or direct AI auth to MCU.

## 17. Test strategy and automation

### 17.1 Test levels

- Unit (Rust): typed JSON mapping, null/invalid/rounding, timestamps, freshness, state transitions, retry schedule with fake time, profile separation, revisions, input sanitization, process method allowlist, error redaction, asset constraints, persistence migration, crypto library use/known vectors if Track B.
- Unit (frontend): form validation, preview state, missing/stale/demo labels, apply conflict, provider disabled/unsupported, no hidden login, keyboard navigation, responsive window, import preview, no unsafe HTML.
- Contract: JSON Schema fixtures shared Rust/TS/firmware; golden sanitized provider examples from pinned CLI and documented status line. Test backward compatibility and unknown fields, malformed/oversized inputs, no secret fields. Fuzz parser/property test if practical, especially MCU input bounds.
- Integration: fake Codex executable emitting out-of-order/malformed/large/error lines, duplicate IDs, unexpected server requests, process crash/timeouts; fake device with revision, delayed ack, unauthorized, bad body, low storage, offline, re-IP. Claude helper uses synthetic stdin, concurrent writes, existing settings restore. Test only local mocks in CI; no real login or network credentials.
- Hardware-in-loop/manual: actual matching SD Pro, power cycles, screen tests, Wi-Fi setup, real LAN, recovery, OTA, performance/memory, long soak. Record evidence with board/firmware/version and redacted screenshots. Mark blocked if unavailable.
- Provider real tests: only user-approved accounts, official CLI normal use, compare UI quota, no dummy inference, no attempts to trigger ban/rate-limit via abuse. Mock error paths instead of intentionally causing provider enforcement. Policy review separate from functional testing.
- Release test: clean Windows user profile, installer/uninstaller, firewall, no provider installed, official CLI installed, no internet, same subnet, reset gift, source availability/license, artifact integrity.

### 17.2 Verification matrix (initial — all physical/live tests PENDING)

| ID | Priority | Check / method | Pass criteria | Initial |
|---|---|---|---|---|
| H01 | P0 | Parse supplied BIN with esptool and compare hash/header | expected size/header, segment/layout evidence recorded | PARTIAL: hash/header rechecked |
| H02 | P0 | Physical MCU/flash ID/module, PCB/pin map, USB/UART | exact verified board profile, 3.3 V recovery connection | PENDING |
| H03 | P0 | Canonical upstream commit/license/integration API | pin SHA, board support, auth/caps, actual source inspected | PENDING |
| H04 | P0 | Full flash backup + restore on spare | exact size/hash, successful boot/recovery; secure storage | PENDING |
| H05 | P0 | Upstream migration from matching stock | boot, colors, orientation, brightness, Wi-Fi, no unwanted loss | PENDING |
| H06 | P0 | Recovery from failed update/invalid settings | verified documented procedure on spare | PENDING |
| H07 | P1 | Actual OTA slot and LittleFS capacity | build/upload size guard, available space measured | PENDING |
| H08 | P1 | Display physical readability | no clipping, correct font/colors, acceptable flicker | PENDING |
| H09 | P1 | Time after power/Wi-Fi loss, timezone/DST | valid clock when synced, unknown after unsynced boot | PENDING |
| H10 | P1 | Night mode/power/temperature | schedule crosses midnight, stable safe power/thermal behavior | PENDING |
| H11 | P1 | No full frame allocation + heap profile | memory budget measured, no OOM/fragmentation trend | PENDING |
| H12 | P1 | 24h/72h soak | no unintended reset, stable clock and heap, no periodic flash writes | PENDING |
| C01 | P0 | Official Codex docs/terms and actual CLI version | current supported usage path documented | PARTIAL: published methods located |
| C02 | P0 | App Server stdio init/account read | supported schema, no copied credentials | PENDING |
| C03 | P0 | Real rate limit read vs official UI | correct windows/percent/reset, no turns created | PENDING |
| C04 | P0 | Login/cancel/logout scope | consent, no silent other-client logout, clear account data | PENDING |
| C05 | P1 | Provider refresh/lifetime and sleep/resume | recover safely, stale on failure, no token leakage | PENDING |
| C06 | P0 | Unsupported/denied/401/403 mock | stop or official reauth; no hidden fallback | PENDING |
| C07 | P1 | 429/timeout/crash mock | bounded retries, no duplicate poller, correct status | PENDING |
| C08 | P2 | Multi-account profile isolation | no shared token/cross-account values; defer until tested | DEFERRED |
| CL01 | P1 | Official status-line schema/plan/version | documented fields parsed independently, missing safe | PARTIAL: docs located |
| CL02 | P1 | Real normal CLI session / T3 Code behavior | source emits data; record unsupported workflows | PENDING |
| CL03 | P0 if shipped | Existing statusLine preserve/install/uninstall | no unrelated changes, opt-in, rollback works | PENDING |
| CL04 | P0 if shipped | Helper privacy/no network | only sanitized fields in file/log; no auth access | PENDING |
| CL05 | P1 | Repeated/idle/concurrent sessions | stale time not faked; no mixed profiles/corruption | PENDING |
| S01 | P0 | Authenticated pairing, identity & transport | threat model review, unique key, no unauthorized writes | PENDING |
| S02 | P0 | Replay, MITM/spoofed discovery, wrong device | reject or explicitly documented trusted-LAN residual risk | PENDING |
| S03 | P0 | OTA authorization, integrity, wrong board/image | reject all unsafe update attempts | PENDING |
| S04 | P0 | No provider secrets in device/PC app/log/LAN | scan redacted fixtures/config/network, no raw tokens | PENDING |
| S05 | P0 | Wi-Fi credentials / stock config privacy | no secret exposed by API/logs; setup protected | PENDING |
| S06 | P0 | IPC allowlist, process args, malicious payload | no arbitrary shell/HTTP/fs, no unintended provider methods | PENDING |
| S07 | P0 | Device reset/unpair/gift wipe | owner keys/data gone, recipient onboarding works | PENDING |
| D01 | P1 | mDNS/manual IP, DHCP change, wrong network | reliable reconnect/manual path, identity checked | PENDING |
| D02 | P1 | Config apply/conflict/timeout/readback | consistent revision, no partial update, no flash on no-op | PENDING |
| D03 | P1 | Bad body/schema/bounds/large asset | bounded reject, prior settings intact, no crash | PENDING |
| D04 | P1 | Power loss config/asset write | recover prior or valid new generation on spare | PENDING |
| D05 | P1 | PC off / LAN down / internet down | clock unaffected, stale/unknown and fallback correct | PENDING |
| D06 | P1 | Source old but heartbeat alive | source stays stale, reset not fabricated | PENDING |
| D07 | P1 | Reordered/duplicate snapshots/account switch | no stale overwrite, old profile removed | PENDING |
| D08 | P1 | Photo crop/encode/hash/low space | preview reasonably matches device; safe limits and cleanup | PENDING |
| D09 | P1 | Windows fresh install/standard user | setup works, no mandatory admin/provider login | PENDING |
| D10 | P1 | Tray, quit, auto-start and sleep/resume | explicit opt-in, no orphan process, no duplicate worker | PENDING |
| D11 | P1 | Uninstall/reinstall/config migration | preserves unrelated tools, no corrupt state | PENDING |
| D12 | P1 | Performance/CPU/RSS/LAN latency | measured against targets; exceptions documented | PENDING |
| L01 | P0 | Licenses/source/notices/asset terms | compliant distribution artifacts, no vendor dump | PENDING |
| G01 | P0 | Recipient clean setup + documented limitations | independent clock, safe optional quota, reset/recovery | PENDING |

Priority: P0 = release blocker when applicable; P1 = acceptance requirement unless owner explicitly accepts a documented limitation that is not a security/account/recovery risk; P2 = defer. `PARTIAL` is not PASS. Mark `PASS/FAIL/BLOCKED/SKIPPED (reason)` with date, platform, commit, command/result and evidence file. Keep sanitized fixtures in repo; sensitive backup remains private.

### 17.3 Representative edge-case fixtures

| Fixture | Expected behavior |
|---|---|
| Valid 0% / 100% | render exact, no missing confusion |
| One window missing / both missing | render available only / unavailable |
| Null reset, reset in past, unknown time | `—` or awaiting refresh, no fake reset |
| Invalid percent string/NaN/negative/overflow | reject invalid field, safe previous state/error |
| New response lower usage | accept legitimate reset/change |
| Old response arrives late | ignore by profile/session/sequence rules |
| Codex API key plan | subscription unavailable, no fake zero |
| Claude repeated timer event | no false freshness |
| Process unexpectedly requests approval | reject/stop; no execution |
| Device IP now different unit | refuse writes until verified identity |
| Device reboot before config ack | readback, no blind duplicate mutation |
| PC clock moves backward / DST | monotonic freshness, safe countdown |
| Oversize JSON/JPEG/path traversal | reject without excessive allocation or writes |
| Corrupt settings/low flash | recovery/default safe, no destructive autoformat |
| Stolen/forgotten device | revoke key, remove snapshots, no provider logout |

### 17.4 Commands and CI (adjust to actual repo)

```sh
# Discovery / desktop
rustc --version
cargo --version
node --version
codex --version
codex app-server --help
# Rust workspace or desktop crate (choose actual paths)
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
# Frontend use chosen package manager lockfile, e.g. npm ci
npm ci
npm run typecheck
npm run test
npm run build
# Firmware only if actual pinned env exists
pio run -e <VERIFIED_BOARD_ENV>
pio test -e <VERIFIED_TEST_ENV>
```

These are proposed baseline commands, not claims that scripts/env exist. Agent creates scripts and documents exact commands. CI runs on clean runner (Windows desktop build/test and Linux firmware compile if supported), mock tests only, no account login, no device flash, no secrets. Upload build artifacts with hashes for review; release/publish manual approval. Use dependency audit (cargo audit/npm audit or equivalent) and secret scanning; triage actual advisories rather than auto-upgrade blindly. Lock upstream revisions and tool versions; validate generated contract types/fixtures drift. Hardware logs are manual evidence or dedicated approved HIL runner, not fabricated CI jobs.

## 18. Acceptance requirements by feature

| ID | Feature | Acceptance test |
|---|---|---|
| FR-01 | Standalone clock | disconnect PC/internet after sync; time continues and UI usable; cold boot unknown time handled |
| FR-02 | Setup | clean reset → Wi-Fi → pair via supported secure method; no cloud account requirement |
| FR-03 | Desktop config | change face/colors/format/brightness; preview; apply; reboot retains valid settings |
| FR-04 | Analog/photo/weather | reuse compatible upstream; demonstrate physical display and offline/stale behavior; document any deferred feature |
| FR-05 | Codex quota | official read matches official UI, update on schedule without coding turn, show resets and missing windows correctly |
| FR-06 | Claude optional | normal session emits status-line data, helper sanitizes, no OAuth, passive caveat and stale behavior; disable if unsupported |
| FR-07 | Live sync | latest snapshot received, no account secret, stale/fallback when PC off; reconnect restores current data |
| FR-08 | Gift reset | all owner display/config secrets and personal data cleared by verified method, recipient signs in themselves |
| FR-09 | Recovery/OTA | approved exact hardware/firmware update + known recovery tested on spare; incompatible image rejected |
| FR-10 | Packaging | Windows installer/launch/uninstall works with no coding tools; explicit auto-start/tray; instructions include official CLI setup |
| NFR-01 | Local privacy | no telemetry/cloud relay, account auth only official tools, no raw creds in app/device |
| NFR-02 | Reliability | 24h minimum soak, no unintended resets/OOM, stable clock during network failure |
| NFR-03 | Security | S01–S07 pass for shipped features, no unauthenticated writes/OTA, no arbitrary commands |
| NFR-04 | Maintainability | pinned versions, reproducible build, shared fixtures, documented adapter and license, minimal fork |
| NFR-05 | Performance | measured and documented memory/CPU/latency/flash; no full framebuffer; no frequent flash writes |

## 19. Risk register and open decisions

| Risk | Impact / probability estimate | Mitigation / trigger | Owner decision |
|---|---|---|---|
| Actual SD Pro board differs | Critical / unknown | H02 exact profile, spare, reject mismatches | approve physical inspection/backup |
| OTA bricks or cannot restore stock | Critical / real possibility | H04/H06, upstream instructions, no gift flash until recovery | approve risk only after evidence |
| Canonical upstream API absent/insecure/changed | High / unknown | H03, prefer minimal fork, security review | choose A/B based on PoC |
| Flash/heap insufficient | High / unknown | measure, smaller payload/renderer, remove nonessential features | accept scope reduction, not insecure TLS |
| Codex official method unavailable for installed auth/version | High / unknown | C0, current docs, supported upgrade or disable | no hidden fallback |
| Provider policy changes | High / ongoing | release policy re-check, disable on denial, official-only path | decide if feature may ship |
| Claude statusLine not invoked by actual workflow | Medium / likely for some clients | passive label, CL0, optional feature | don't force integration |
| Shared CLI account logout or refresh conflict | High / unknown | official single process, supported isolation, explicit consent | choose reuse vs isolated after test |
| Device LAN authentication weak / no TLS capacity | High / unknown | S0, reviewed transport, private LAN limitation or block | explicit sign-off for residual risk |
| Corporate network peer isolation/IT restrictions | Medium / environment-dependent | manual IP/private home LAN, no tunnel/bypass | recipient uses allowed network |
| Stock activation data lost | High / unknown | private full dump, preserve protected regions, no bypass | owner consent |
| Windows installer unsigned / firewall | Medium / expected for private builds | clear instructions, standard user, no disabling OS security | signing later if distribution |
| Scope grows into widget platform before gift | High / likely | milestone vertical slice, defer advanced editor | freeze V1 scope |
| GPL/source/asset terms misunderstood | High / avoidable | L01, inspect actual license, notices/source offer | choose desktop license after review |
| Owner's credentials remain on gift | Critical / avoidable | G01/S07 reset, inspect sanitized state, recipient login | approve final handover |

### 19.1 Explicit open decisions to resolve with evidence

1. Exact board/pinout/flash layout/serial availability, and whether there is a spare device. No hardware benchmark completed.
2. Canonical SmartClock-OSS commit and supported API; actual security and compatibility; Track A vs B. Do not assume two-hop loader is required for SmartClock-OSS.
3. Whether upstream integration can render AI widgets without modification; if yes, keep firmware unmodified. Existing theme editor may be reusable; inspect license/scope before creating new one.
4. Secure pairing and transport viable on measured MCU budget; if trusted-LAN compromise, owner must explicitly accept residual privacy limitations, not provider-secret leakage.
5. Official Codex version, exact schema, account-mode/plan behavior, supported profile isolation, how login/logout affects other apps. No real account test yet.
6. Claude status-line compatibility with actual recipient use, Windows/macOS config behavior and source freshness; optional if absent. Current docs confirm fields, not that Claude Desktop/T3 Code invokes them.
7. Actual available assets/clock faces/weather API terms, UI fonts/localization, physical readability and storage limits.
8. Desktop installer type, final product name, desktop license, release/distribution scope (private gift vs open source). Do not publish before owner approves.
9. Whether automatic desktop OTA is needed for V1 versus a safe manual upstream workflow. Prefer manual if rushed.
10. Multi-account/device support and advanced editor timing: defer until single vertical slice verified. User wants flexibility eventually, not a reason to block gift.

## 20. Definition of Done / release gate

### 20.1 Per-task DoD

Implementation compiles; tests for normal/edge/error path; no unrelated changes; bounded memory/network operations; no secrets logged; docs updated; actual test output attached (sanitized); unresolved issues marked. Agent must not use `TODO` to hide a broken acceptance requirement or claim a mock is actual hardware. Explicitly distinguish skipped/blocked hardware tests. No broad refactor without ADR.

### 20.2 Gift-ready gate (all P0 applicable must pass)

- [ ] Exact hardware identified, trusted upstream commit/board config, actual install/restore tested on matching spare or validated authorized device, private backup safe.
- [ ] Standalone digital clock/normal features function without PC; provisioning/reconnect/power behavior tested; no unacceptable heat or unstable power.
- [ ] Secure pairing/device access, no open unsafe endpoints/OTA, privacy and replay checks; residual LAN risk explicitly disclosed and accepted if applicable.
- [ ] Codex official supported path verified real account with owner consent; no copied auth, no hidden endpoint, no inference, no unauthorized actions. If not passed, disable and obtain explicit owner approval of reduced gift scope.
- [ ] Claude off by default, shipped only if CL0/privacy/config preservation passes; no dummy inference/third-party auth.
- [ ] App install/uninstall, tray/quit, auto-start opt-in, device offline/fallback/reset/clear, correct stale data and no account mix tested.
- [ ] No owner account/Wi-Fi/photos/keys/logs left in gift. Recipient can configure own network and optional official CLI account. No hardcoded developer access.
- [ ] Minimum soak test, hardware memory/flash measurements, acceptance matrix with evidence and any explicitly approved limitations. Security/account/recovery P0 cannot be waived by a casual “works on my machine”.
- [ ] License/source/notices, artifact hashes, version compatibility, recovery/quick start complete. Owner reviews and approves distribution/flash.

### 20.3 Recipient quick start content (deliver as separate README when implementation exists)

1. Power device, configure Wi-Fi using screen instructions; standalone clock works by default.
2. Install companion from trusted artifact, pair on same permitted private LAN, choose layout/brightness/wallpaper.
3. Optional Codex: install official CLI from official source, authorize on PC via official login, enable usage display. Companion runs in tray if user chooses. No credentials on clock.
4. Optional Claude: official Claude Code status-line configuration, only with consent; passive data, may be stale/offline. No separate password/login to companion.
5. PC off: ordinary clock stays, live quota stale/fallback. Network troubleshooting and disable provider/unpair/reset instructions.
6. Firmware updates: use approved compatible artifacts only, keep stable power, refer to recovery docs; never use generic SmallTV firmware. Explain modified firmware and stock restoration limitations. Source/license and privacy notice included.

## 21. Licensing, privacy, release artifacts

- SmartClock-OSS indexed README reports GPL-3.0 [R2]. Confirm canonical exact license and third-party notices; if distribute modified firmware, comply with corresponding-source, notices, build scripts and applicable GPL obligations even for gift distribution; seek legal clarification if uncertain. Keep fork history and exact release source/tag. Do not assume desktop separate-process/client code must or must not inherit GPL; review coupling and actual licenses before choosing license. Prefer clear separate components and documented protocol. Desktop license not decided by user; proposal MIT/Apache-2.0 only if compatible and approved. Avoid mixing code from alternative projects with incompatible terms. No vendor firmware assets or proprietary activation mechanisms reused.
- Verify TFT/font/image/asset licenses and weather data terms/attribution. Do not include copyrighted sample wallpapers without rights. Use own/generated/licensed demo assets. Provider names descriptive, not official branding/endorsement; no misrepresentation of affiliation.
- Privacy notice: local data, what device receives, official CLI auth/network, optional weather/time, retention/reset, LAN trust limits. No analytics/ads/subscription/cloud. Quota values may be sensitive, no account identifiers. Use local logs with bounded retention (e.g. 7 days / 5 MiB), user-controlled clear. No crash uploads without separate explicit consent.
- Release artifact set: Windows installer and SHA-256 manifest; pinned firmware artifact only for verified board + board/flash layout ID and SHA; exact source and build steps, compatibility table, changelog, setup/recovery docs, third-party notices, sanitized test report. Never publish private flash dump, stock vendor binary, auth cache or user logs. If signing unavailable, disclose unsigned artifact and verify provenance; do not tell recipient to disable security controls.

## 22. Reference sources and verification notes

Sources consulted for this design on 2026-12-10. Primary source URLs are included so Codex can inspect the current canonical content and pin versions. Links may redirect or change. Indexed repo evidence is secondary where canonical access failed; no unsupported claim should be upgraded without verification. Technical choices, thresholds, schemas and proposed endpoints in this design are ours, not copied vendor contracts.

| Ref | Source | Relevance / current evidence |
|---|---|---|
| R1 | [Espressif ESP8266 firmware image format](https://docs.espressif.com/projects/esptool/en/latest/esp8266/advanced-topics/firmware-image-format.html) | header layout, magic, DIO, 4 MB/40 MHz interpretation; confirmed against supplied bytes |
| R2 | [SmartClock-OSS canonical repository](https://github.com/michaeldale/smartclock-oss), [indexed README mirror](https://tvwatch.su/michaeldale/smartclock-oss) | candidate SD Pro-specific firmware, standalone faces, live-value integrations, direct stock V1.0.6 OTA claim, serial stock recovery, GPL-3.0; canonical direct fetch failed, clone/inspect required; mirror is reference only, not download source |
| R3 | [smalltv-mod](https://github.com/giovi321/smalltv-mod), [README](https://github.com/giovi321/smalltv-mod/blob/main/README.md) | alternative multiple-board firmware, SDPro-specific loader path per indexed current README; inspect actual commit and do not mix procedures |
| R4 | [Codex App Server](https://developers.openai.com/codex/app-server/) (redirected to [ChatGPT Learn](https://learn.chatgpt.com/docs/app-server)), [official Codex source](https://github.com/openai/codex) | official stdio/account/login/rate-limit methods; actual installed schema, behavior and version still require PoC |
| R5 | [Sign in with ChatGPT token sharing for open source](https://developers.openai.com/siwc/token-sharing-open-source), [App Server configuration](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server), [OpenAI terms](https://openai.com/policies/terms-of-use/) | separate documented integration/preview; not proof that internal usage endpoints are public; current terms review at release |
| R6 | [Claude Code status line](https://code.claude.com/docs/en/statusline), [settings](https://code.claude.com/docs/en/settings) | documented stdin usage fields, independent missing windows, passive data availability, settings precedence; verify actual version |
| R7 | [Claude Code legal and compliance](https://code.claude.com/docs/en/legal-and-compliance) | current auth/use restrictions; review before release, do not infer permission for private endpoints |
| R8 | [Tauri 2 system tray](https://v2.tauri.app/learn/system-tray/), [autostart](https://v2.tauri.app/plugin/autostart/), [sidecar](https://v2.tauri.app/develop/sidecar/), [capabilities](https://v2.tauri.app/security/capabilities/) | desktop lifecycle/security/packaging research; pin current compatible versions, verify OS behavior |
| R9 | [ESP8266 Arduino OTA](https://arduino-esp8266.readthedocs.io/en/latest/ota_updates/readme.html), [ESP8266 BearSSL](https://arduino-esp8266.readthedocs.io/en/latest/esp8266wifi/bearssl-client-secure-class.html) | OTA architecture and TLS constraints; actual upstream linker/flash/RAM measurements required |
| R10 | [smalltv-studio](https://github.com/giovi321/smalltv-studio), [JUZIPi SD_PRO](https://github.com/JUZIPi-tech/SD_PRO), [homeassistant-minidisplay](https://github.com/piotrkochan/homeassistant-minidisplay) | theme editor and alternate board references; investigate only when necessary; no compatibility claim |
| R11 | [T3 Code](https://github.com/t3tools/t3code) | example of Codex front-end integration discussed earlier; no dependency; inspect exact source only if needed |
| R12 | [Open-Meteo](https://open-meteo.com/) | potential upstream weather source; inspect usage/attribution before distribution |

**Direct local evidence:** supplied binary, size/hash/header and extracted ASCII strings in §2. Rechecked size/hash/header at design creation. No actual device, UART, real account, firmware build, runtime benchmark, or installation test performed by design author. All non-observed device details are explicit VERIFY tasks. No repository changes, external account changes or flashing performed while writing this design.

## 23. Suggested AGENTS.md seed (copy into repository after review)

```markdown
# AGENTS.md

Read docs/DESIGN.md and docs/verification.md before implementation.
Primary target: verified SD Pro ESP8266; Windows-first Tauri/Rust companion.
Prioritize M0 discovery, official provider PoCs, existing upstream integration,
then a small gift-ready vertical slice. Do not build a general widget platform first.

Hard constraints:
- AI credentials remain in official provider tools. No private quota endpoints,
  copied tokens, browser cookie scraping, dummy inference, or bypassing restrictions.
- Codex official App Server stdio, allowlisted account/rate-limit methods only.
  Claude optional passive documented statusLine; never overwrite existing settings silently.
- Device receives only sanitized display values, no provider secrets or arbitrary commands.
- No public LAN App Server, cloud relay, Docker requirement, or unauthenticated write/OTA.
- No destructive flash, account changes, publication or provider config edits without
  explicit owner authorization and verified recovery when applicable.
- Preserve existing repo work, upstream licenses and history. Pin dependencies/commits.
- Tests must distinguish mocks, actual hardware, and actual provider tests.
  Mark untested/blocked honestly. Record evidence, commands, decisions and failures.
- If uncertain, verify current docs/source; no guessed pins, schema, slot size, or auth flow.
- Keep changes scoped, simple and reversible. Run lint/tests and update verification matrix.
```

## 24. Initial task for Codex (ready to paste)

```text
Read the entire SmartDisplay_Technical_Design.md before coding. Treat it as the
project specification; DECIDED constraints are mandatory, DESIGN choices may be
revised with documented evidence, VERIFY items are not confirmed facts.

Start with M0 and safe parts of M1. Inspect current repository and toolchain,
then inspect canonical SmartClock-OSS and official Codex App Server documentation
and source/schema. Pin upstream commits and create docs/verification.md,
docs/hardware/sdpro.md and the initial ADR for Track A vs Track B. Determine whether
existing upstream JSON face/live-value APIs can avoid a firmware fork. Inspect the
supplied stock firmware BIN offline if available; do not flash or erase hardware.

Implement only the smallest testable Rust Codex stdio rate-limit adapter with a
fake child process and normalized snapshot fixtures, plus a fake device transport
contract. Do not start a real login, change any account, edit Claude configuration,
flash a device, or publish anything without explicit owner approval. Do not use
private provider endpoints or access/refresh tokens directly.

At the end of this milestone report actual files changed, commands/test outputs,
source versions, verified vs blocked items, design changes and the smallest next
hardware/consent action required. Continue safe local work if hardware is absent.
Do not report mock success as real integration success. Prioritize a reliable,
standalone clock + optional official Codex quota over advanced editor features.
```

---

**End of design.** The immediate objective is to prove a safe, supported PC-to-display path and preserve standalone behavior; only then build the remaining product. The highest risks are physical firmware migration/recovery, actual upstream interface security, and supported provider behavior — not drawing the quota bars.
