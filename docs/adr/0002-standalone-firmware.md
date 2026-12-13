# 0002. Standalone QuotaClock Firmware (Post-Adapter Track)

Status: **Planned** (defer implementation until a 3.3 V USB-UART adapter is available for serial debug and guaranteed recovery).

## Context

Track B (`1.3.2-qc.x`) overlays QuotaClock onto upstream `SmartClock-OSS 1.3.2` (`eagle.flash.4m3m.ld`). Because upstream keeps its 55 KB web UI, 7 weather/photo/GIF faces, Open-Meteo client, and MQTT library, the firmware sits at ~505 KB / 516 KB (98% of the OTA ceiling) and still routes initial setup and OTA through the upstream `Smart Weather Clock` AP web portal.

## Decision

Build a standalone QuotaClock firmware specifically for the SD Pro hardware (ESP8266 + 240×240 ST7789 TFT), removing the SmartClock-OSS runtime and web UI completely.

### 1. Flash Layout & Size
- Re-flash via 3.3 V USB-UART with `eagle.flash.4m1m.ld` (expanding OTA code space from ~504 KiB to ~1 MiB, with 1 MiB LittleFS for fonts/assets and config).
- Standalone binary without weather/photo/GIF/MQTT/web UI is expected to be ~300–350 KB, leaving ample headroom for anti-aliased fonts, icons, and stronger pairing crypto (e.g., X25519 via BearSSL).

### 2. Target User Experience
Because ESP8266 has Wi-Fi only (no BLE), keep the flow as simple as possible:

1. **First boot (no home Wi-Fi configured):**
   - Power on → clock enters **Ready to pair** screen and broadcasts temporary AP `QuotaClock-XXXX` (showing a short PIN on screen).
   - User opens **QuotaClock desktop app** → clicks **Setup new clock**.
   - Desktop app temporarily joins `QuotaClock-XXXX`, transfers home Wi-Fi credentials, and completes key pairing in one guided flow — no browser (`192.168.4.1`) and no manual 32-character hex key.
2. **Normal boot (home Wi-Fi already saved):**
   - Power on → clock joins home Wi-Fi, syncs NTP (`pool.ntp.org`, `time.cloudflare.com`, `time.google.com`), and shows the standby clock face (**Waiting for PC** or last paired state).
   - Desktop app auto-discovers the clock via UDP broadcast (`41234`) → **Connect** + **6-digit PIN** (if unpaired) or automatic reconnect (if already paired).
3. **In-app Firmware Updates (LAN OTA):**
   - Triggered directly from the **QuotaClock desktop app** over home Wi-Fi using authenticated `/qc/v1` session (with SHA-256 verification), eliminating the need to switch back to a setup AP for updates.

## Prerequisites Before Implementation
- 3.3 V USB-UART adapter verified on Windows (`COMx`) + backup dump of stock/current flash via `esptool`.
- Pinout and display init verified from `docs/hardware/sdpro.md`.
