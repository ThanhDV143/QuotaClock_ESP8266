# QuotaClock

**QuotaClock** turns an **SD Pro** desk clock (`ESP8266` + `240×240` screen) into a live monitor for your **Codex** and **Claude** AI usage limits.

- **Always at a glance:** Shows remaining quota percentages, color-coded progress bars, and reset countdowns on your desk.
- **Automatic standby clock:** Switches cleanly to a large digital clock 45 seconds after your PC turns off or sleeps.
- **Ultra-lightweight on Windows:** Runs silently in the system tray (~16 MB RAM when the window is closed) and starts automatically with Windows.
- **Phone-friendly setup & LAN updates:** Configure Wi-Fi from your phone, pair with a 6-digit PIN, and update clock firmware directly over home Wi-Fi.

---

## Quick Setup Guide

### Step 1: Connect the clock to your home Wi-Fi

When the clock is powered on for the first time (or after a reset), its screen displays a **QR code** linking to this guide while broadcasting a temporary Wi-Fi network named **`QuotaClock-XXXXXX`**.

1. On your **phone**, open Wi-Fi settings and connect to **`QuotaClock-XXXXXX`** (no password needed).
2. A setup page will open automatically. If it doesn't, open your browser and go to **`http://192.168.143.98`**.
3. Tap **Scan nearby Wi-Fi**, pick your **2.4 GHz** home Wi-Fi *(5 GHz networks are not supported by the clock)*, enter the password, and choose your timezone.
4. Tap **Save & Connect**. The clock will restart, join your home Wi-Fi, and show the current time.

> *Tip: If your PC has Wi-Fi, you can also connect your PC to `QuotaClock-XXXXXX` and send your home Wi-Fi from **Device → Setup new clock (Wi-Fi)** inside the QuotaClock app.*

---

### Step 2: Install QuotaClock on Windows

1. Download and run **`QuotaClock_1.0.0_x64-setup.exe`** from the [**Latest Release**](https://github.com/ThanhDV143/QuotaClock_ESP8266/releases/latest).
2. Open **QuotaClock** from the Start Menu.
   *(Auto-start with Windows and background tray mode are enabled by default. Closing the window keeps the clock synced in the background.)*

---

### Step 3: Pair the clock with your PC

Make sure your PC and clock are on the **same home network** (Wi-Fi or Ethernet on the same router).

1. Open the **Device** tab in QuotaClock.
2. Your clock will appear automatically as `SD Pro · XXXXXX` (click **Scan Wi-Fi** if it doesn't appear immediately).
3. Click **Connect** — a **6-digit PIN** will appear on the clock screen.
4. Enter the 6-digit PIN in the app and click **Pair clock**. The top-right status will turn **Connected**.

---

### Step 4: Turn on Codex & Claude

Open the **Sources** tab:

1. If a CLI tool is not installed yet, click **Install Codex CLI** or **Install Claude Code** right inside the app.
2. Click **Sign in** to log in through the official OpenAI / Anthropic page in your browser.
3. Toggle **Read Codex quota** and/or **Read Claude quota** on.

Your clock will now display live quota automatically.

---

## Everyday Tips

- **Customize the screen:** Go to the **Display** tab to change timezone, 24h/12h format, brightness, and night-dimming schedule, then click **Apply to clock**.
- **Update clock firmware:** Download the latest `.bin` file (e.g., `SDPro_QuotaClock_2.0.6-qc_STANDALONE.bin`) from [**Releases**](https://github.com/ThanhDV143/QuotaClock_ESP8266/releases/latest), then go to **Device → Update firmware** in the app and select it. Keep the clock powered on for ~10 seconds while it restarts.
- **Changed your home Wi-Fi? (Reset):** Unplug and plug the clock back in **3 times in a row** (a few seconds apart). It will reopen **`QuotaClock-XXXXXX`** (`http://192.168.143.98`) so you can enter your new Wi-Fi.

---

## For Developers

### Prerequisites
- **Rust** (stable, Windows MSVC) & **Node.js** (Tauri v2 + React/Vite)
- **Python + `uv` / PlatformIO** (ESP8266 firmware)

### Test & Build

```powershell
# Core Rust tests & lint
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings

# Windows installer (v1.0.0)
cd desktop
npm install
npm run tauri build -- --bundles nsis

# Standalone ESP8266 firmware (<= 504 KiB OTA ceiling)
uv run --with platformio python -m platformio run -d firmware/standalone -e esp12e
```

### Technical Docs
- [Standalone Firmware Architecture](docs/adr/0002-standalone-firmware.md)
- [Device Protocol v1 (`/qc/v1`)](docs/protocols/device-v1.md)
- [SD Pro Hardware Notes](docs/hardware/sdpro.md)
- [Design Overview](docs/DESIGN.md)
