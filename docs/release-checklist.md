# Release checklist

| Milestone | Local evidence | Acceptance still open |
| --- | --- | --- |
| M0 | Toolchain, pinned upstream, installed baseline and recovery scope recorded. | Physical PCB identification, UART and original flash evidence. |
| M1 | Codex live read, remaining quota comparison, fake subprocess, authenticated loopback and Claude fixture. | Codex sleep/resume and 24-hour soak, Claude recipient workflow, device transport review. |
| M2 | ESP8266 overlay builds inside the OTA guard and boots on the owner's SD Pro after OTA. Storage, home Wi-Fi, ICT time, Hanoi weather and protocol discovery pass. Upstream OTA and face-preview harnesses pass on the PC. | Wired restore, standalone operation, Wi-Fi loss, expiry, physical rendering, extended heap measurements and stress checks. |
| M3 | Windows desktop builds with demo, pairing, chart preview, revisioned settings, live provider controls, photo preparation, tray and startup controls. The Rust adapter paired with the real clock, sent signed synthetic data and cleared it. | Installed desktop workflow, real provider display on an approved private LAN, and physical rendering and expiry. Weather and photo settings use the clock's protected setup UI. |
| M4 | Local x64 NSIS installer, helper and checksums. Install, start and uninstall smoke on this PC. | Clean external Windows profile, recipient setup, HIL soak, recovery, signing and release approval. |
| M5 | Local presets, on-demand PC diagnostics, contribution and build workflows. | Multi-device and multi-account flows, bounded custom firmware layouts, macOS and Linux app artifacts, signed updates and theme packs. These follow validation of the single-device path. |

Recorded tests, exact artifacts and remaining gates are in the [verification log](verification.md). The Windows installer is a private preview. The ESP8266 artifact is a lab image. Keep local release candidates together with their matching checksum and source.

