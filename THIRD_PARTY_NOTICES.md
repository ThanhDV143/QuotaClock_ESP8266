# Third-party components

The SD Pro firmware incorporates [SmartClock-OSS](https://github.com/michaeldale/smartclock-oss) at `b214f309943307f74587251d7144b11a9f604c11`. Its GPL-3.0 license is included under `firmware/LICENSE`. The overlay, PlatformIO dependency selections and build script are under `firmware/`. Upstream identifies ESP8266 Arduino core, TFT_eSPI, ArduinoJson, TJpgDec and Open-Meteo in its component and attribution notices.

Windows packaging uses Tauri and WebView2. The Rust and npm lockfiles identify the exact direct and transitive dependencies used by the local build. Codex and Claude are separately installed provider tools and remain responsible for their credentials.

A public release calls for the full applicable component notices and the matching firmware source. The desktop licensing and distribution approval are tracked in the release checklist.

