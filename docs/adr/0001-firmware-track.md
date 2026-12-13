# 0001. Firmware track for the Codex display

Status: provisional Track B for a gift-ready live display. Continue discovery with the upstream release and synthetic desktop data.

SmartClock-OSS `v1.3.2` at `b214f309943307f74587251d7144b11a9f604c11` provides JSON faces and bounded in-memory variables. The upstream API can draw clock text and quota bars on the existing display. Its variables merge updates and stay in RAM until the device restarts. A desktop that stops sending data cannot update the on-clock freshness indicator. [Integration documentation](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/docs/specifications/integrations-api.md)

The upstream custom-face API accepts a session or an API key over HTTP. Recovery accepts requests without the normal session check. These behaviors leave device identity, delivery protection and recovery access open for the security gate. [Integration handler](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/src/integrations.cpp) · [Recovery and authorization source](https://github.com/michaeldale/smartclock-oss/blob/b214f309943307f74587251d7144b11a9f604c11/src/main.cpp)

For the gift-ready release, plan a minimal fork for device-side stale and expiry behavior plus a reviewed transport and recovery policy. Reuse the clock, photo, weather and renderer from upstream. Finalize this choice after measuring the security and memory requirements on verified hardware. The current Rust spike stores one latest snapshot in a mock display and leaves production transport decisions open.
