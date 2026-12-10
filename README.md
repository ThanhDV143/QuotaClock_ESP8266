# QuotaClock

QuotaClock is a Windows-first companion for the SD Pro ESP8266 clock. It includes a desktop app, a pinned firmware overlay, provider adapters and local release tooling. The desktop demo works independently of a clock. Live device sync requires the QuotaClock overlay and its hardware acceptance checks.

## Run the core checks

Use a Rust stable toolchain with the Windows MSVC target. The integration test executable also serves as the fake child process. It uses synthetic account and quota fixtures.

```powershell
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

## Read live quota once

With consent to read the account already signed in to the official Codex CLI, pass its executable to the read-only example. The output contains the normalized quota snapshot.

`used_percent` is the percentage already consumed. To compare with Codex's “left” indicator, subtract it from 100.

```powershell
$codex = Get-Command codex -CommandType Application
cargo run --locked --example codex_live -- $codex.Source
```

## Build the Windows installer and firmware lab image

```powershell
.\scripts\build-windows.ps1
.\scripts\smoke-windows.ps1
python firmware/prepare.py --build --stage
```

Use the Python environment containing the pinned PlatformIO dependencies for the firmware command. The generated local files are under `artifacts/`. The Windows installer starts in demo mode. The firmware lab image requires a matching test unit and verified recovery before use.

- [Hướng dẫn bắt đầu](docs/QUICKSTART.vi.md)
- [Design handoff](docs/DESIGN.md)
- [Verification log](docs/verification.md)
- [SD Pro hardware and installed firmware](docs/hardware/sdpro.md)
- [Firmware integration decision](docs/adr/0001-firmware-track.md)
- [Device protocol](docs/protocols/device-v1.md)
- [Release checklist](docs/release-checklist.md)
