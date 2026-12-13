#pragma once

#include <WiFiUdp.h>
#include <bearssl/bearssl.h>

#ifndef QC_HTTP_LIMITS_ATTACHED
#error QuotaClock requires the project-local WebServer request limit
#endif

namespace qc {
constexpr char path[] = "/qc/v1";
constexpr char keyFile[] = "/qc-key";
constexpr char keyTemp[] = "/qc-key.tmp";
constexpr char developerFace[] = "quotaclock";
constexpr size_t bodyLimit = QC_MAX_HTTP_BODY;
constexpr uint16_t discoveryPort = 41234;
constexpr uint32_t pairWindowMs = 90000;
constexpr uint32_t pairCooldownMs = 5000;
uint8_t key[16]{};
bool keyLoaded = false;
String boot;
uint32_t sequence = 0;
WiFiUDP discoveryUdp;
bool discoveryStarted = false;
bool pairActive = false;
uint32_t pairStartedAt = 0;
uint32_t pairUntil = 0;
uint8_t pairAttempts = 0;
char pairPin[7]{};
String pairNonce;

struct Window {
  int minutes = 0;
  int used = -1;
  long reset = 0;
};
struct Profile {
  bool claude = false;
  uint16_t age = 0;
  uint8_t count = 0;
  Window windows[2];
};
Profile profiles[2];
uint8_t profileCount = 0;
uint32_t delivered = 0;
bool previousFace = false;
bool dirty = true;
int previousMinute = -1;
int previousMask = -1;

String hex(const uint8_t* data, size_t size) {
  constexpr char digits[] = "0123456789abcdef";
  String out;
  out.reserve(size * 2);
  for (size_t i = 0; i < size; ++i) {
    out += digits[data[i] >> 4];
    out += digits[data[i] & 15];
  }
  return out;
}
String identity() {
  char buffer[7];
  snprintf(buffer, sizeof(buffer), "%06x", unsigned(ESP.getChipId() & 0xffffff));
  return String(buffer);
}
bool ready() {
  if (!storageReady || recoveryMode) return false;
  if (boot.isEmpty()) {
    uint8_t random[16];
    if (os_get_random(random, sizeof(random)) != 0) return false;
    boot = hex(random, sizeof(random));
  }
  if (!keyLoaded) {
    File saved = LittleFS.open(keyFile, "r");
    if (saved && saved.size() == sizeof(key)) {
      keyLoaded = saved.read(key, sizeof(key)) == sizeof(key);
      saved.close();
    }
  }
  return true;
}
String tag(const char* kind, const String& verb, uint32_t seq, const String& body) {
  uint8_t digest[32], mac[32];
  br_sha256_context hash;
  br_sha256_init(&hash);
  br_sha256_update(&hash, body.c_str(), body.length());
  br_sha256_out(&hash, digest);
  String input;
  input.reserve(160);
  input += "qc1\n"; input += kind; input += '\n'; input += verb; input += '\n';
  input += path; input += '\n'; input += identity(); input += '\n'; input += boot; input += '\n';
  input += String(seq); input += '\n'; input += hex(digest, sizeof(digest)); input += '\n';
  br_hmac_key_context derived;
  br_hmac_context ctx;
  br_hmac_key_init(&derived, &br_sha256_vtable, key, sizeof(key));
  br_hmac_init(&ctx, &derived, sizeof(mac));
  br_hmac_update(&ctx, input.c_str(), input.length());
  br_hmac_out(&ctx, mac);
  return hex(mac, sizeof(mac));
}
void reply(int code, const String& body) {
  server.sendHeader("Cache-Control", "no-store");
  server.sendHeader("X-QC-Tag", tag("response", String(code), sequence, body));
  server.send(code, "application/json", body);
}
void hello() {
  if (!ready()) { server.send(503, "text/plain", "Clock unavailable"); return; }
  JsonDocument doc;
  doc["protocol"] = 1;
  doc["model"] = "sdpro-esp8266";
  doc["device"] = identity();
  doc["boot"] = boot;
  doc["next"] = sequence + 1;
  doc["version"] = FW_VERSION;
  doc["pin_pairing"] = true;
  String body;
  serializeJson(doc, body);
  server.sendHeader("Cache-Control", "no-store");
  server.send(200, "application/json", body);
}
void showPairing() {
  if (!requireAuth()) return;
  if (!ready() || !displayReady || WiFi.status() != WL_CONNECTED) {
    server.send(409, "text/plain", "Connect the clock to Wi-Fi first");
    return;
  }
  uint8_t nextKey[sizeof(key)];
  if (os_get_random(nextKey, sizeof(nextKey)) != 0) {
    server.send(503, "text/plain", "Pairing unavailable");
    return;
  }
  File out = LittleFS.open(keyTemp, "w");
  bool written = out && out.write(nextKey, sizeof(nextKey)) == sizeof(nextKey);
  out.close();
  if (!written || !LittleFS.rename(keyTemp, keyFile)) {
    LittleFS.remove(keyTemp);
    server.send(503, "text/plain", "Pairing unavailable");
    return;
  }
  memcpy(key, nextKey, sizeof(key));
  keyLoaded = true;
  profileCount = 0;
  dirty = true;
  const String code = hex(key, sizeof(key));
  revealUntil = millis() + 120000;
  clockDisplay().fillScreen(TFT_BLACK);
  centerText("QuotaClock pairing", 38, 4, TFT_WHITE);
  centerText(WiFi.localIP().toString(), 81, 2, TFT_CYAN);
  centerText(code.substring(0, 16), 125, 2, TFT_YELLOW);
  centerText(code.substring(16), 152, 2, TFT_YELLOW);
  centerText("Enter both lines in the app", 205, 2, TFT_WHITE);
  server.send(200, "text/plain", "Pairing code shown on the clock");
}

bool saveNewKey(uint8_t outKey[16]) {
  if (os_get_random(outKey, 16) != 0) return false;
  File out = LittleFS.open(keyTemp, "w");
  bool written = out && out.write(outKey, 16) == 16;
  out.close();
  if (!written || !LittleFS.rename(keyTemp, keyFile)) {
    LittleFS.remove(keyTemp);
    return false;
  }
  memcpy(key, outKey, 16);
  keyLoaded = true;
  sequence = 0;
  profileCount = 0;
  dirty = true;
  return true;
}

void clearPairing() {
  pairActive = false;
  pairAttempts = 0;
  memset(pairPin, 0, sizeof(pairPin));
  pairNonce = "";
}

void serviceDiscovery() {
  if (pairActive && (int32_t)(millis() - pairUntil) >= 0) {
    clearPairing();
  }
  if (!discoveryStarted) {
    discoveryStarted = discoveryUdp.begin(discoveryPort);
    if (!discoveryStarted) return;
  }
  int len = discoveryUdp.parsePacket();
  if (len <= 0) return;
  char buf[24];
  int n = discoveryUdp.read(buf, sizeof(buf) - 1);
  if (n < 12) return;
  buf[n] = '\0';
  if (strncmp(buf, "QC1-DISCOVER", 12) != 0 || !ready()) return;
  JsonDocument doc;
  doc["protocol"] = 1;
  doc["model"] = "sdpro-esp8266";
  doc["device"] = identity();
  doc["version"] = FW_VERSION;
  doc["ip"] = WiFi.localIP().toString();
  doc["pin_pairing"] = true;
  String out;
  serializeJson(doc, out);
  discoveryUdp.beginPacket(discoveryUdp.remoteIP(), discoveryUdp.remotePort());
  discoveryUdp.write(reinterpret_cast<const uint8_t*>(out.c_str()), out.length());
  discoveryUdp.endPacket();
}

void pairStart() {
  if (!ready() || !displayReady || WiFi.status() != WL_CONNECTED) {
    server.send(409, "text/plain", "Connect the clock to Wi-Fi first");
    return;
  }
  const uint32_t now = millis();
  if (pairActive && (int32_t)(now - pairStartedAt) < (int32_t)pairCooldownMs) {
    server.send(429, "text/plain", "Pairing already active on clock");
    return;
  }
  uint32_t rawPin = 0;
  uint8_t nonceBytes[16];
  if (os_get_random(reinterpret_cast<uint8_t*>(&rawPin), sizeof(rawPin)) != 0 ||
      os_get_random(nonceBytes, sizeof(nonceBytes)) != 0) {
    server.send(503, "text/plain", "Pairing unavailable");
    return;
  }
  snprintf(pairPin, sizeof(pairPin), "%06u", unsigned(rawPin % 1000000u));
  pairNonce = hex(nonceBytes, sizeof(nonceBytes));
  pairStartedAt = now;
  pairUntil = now + pairWindowMs;
  pairAttempts = 0;
  pairActive = true;
  revealUntil = pairUntil;

  char pinDisplay[8];
  snprintf(pinDisplay, sizeof(pinDisplay), "%.3s %.3s", pairPin, pairPin + 3);
  clockDisplay().fillScreen(TFT_BLACK);
  centerText("QuotaClock PIN", 34, 4, TFT_WHITE);
  centerText(WiFi.localIP().toString(), 74, 2, TFT_CYAN);
  centerText(pinDisplay, 128, 6, TFT_YELLOW);
  centerText("Enter 6 digits in app", 204, 2, TFT_WHITE);

  JsonDocument doc;
  doc["device"] = identity();
  doc["nonce"] = pairNonce;
  doc["expires"] = pairWindowMs / 1000;
  String out;
  serializeJson(doc, out);
  server.sendHeader("Cache-Control", "no-store");
  server.send(200, "application/json", out);
}

void pairFinish() {
  if (!ready() || WiFi.status() != WL_CONNECTED) {
    server.send(409, "text/plain", "Clock unavailable");
    return;
  }
  if (!pairActive || (int32_t)(pairUntil - millis()) <= 0) {
    clearPairing();
    server.send(410, "text/plain", "Pairing expired. Start again.");
    return;
  }
  const String& body = server.arg("plain");
  if (body.length() > bodyLimit) {
    server.send(413, "text/plain", "Request too large");
    return;
  }
  JsonDocument doc;
  if (deserializeJson(doc, body, DeserializationOption::NestingLimit(4))) {
    server.send(400, "text/plain", "Invalid pairing request");
    return;
  }
  const char* nonce = doc["nonce"].as<const char*>();
  const char* pin = doc["pin"].as<const char*>();
  if (!nonce || !pin || strlen(pin) != 6 || !sameSecret(String(nonce), pairNonce)) {
    server.send(400, "text/plain", "Invalid pairing session");
    return;
  }
  pairAttempts++;
  if (!sameSecret(String(pin), String(pairPin))) {
    if (pairAttempts >= 3) {
      clearPairing();
      revealUntil = 0;
      faceInvalidate();
      server.send(403, "text/plain", "Too many wrong PIN attempts. Start again.");
      return;
    }
    server.send(403, "text/plain", "Wrong PIN. Try again.");
    return;
  }
  uint8_t nextKey[16];
  if (!saveNewKey(nextKey)) {
    server.send(503, "text/plain", "Could not save pairing key");
    return;
  }
  clearPairing();
  revealUntil = 0;
  faceInvalidate();
  JsonDocument replyDoc;
  replyDoc["device"] = identity();
  replyDoc["key"] = hex(nextKey, sizeof(nextKey));
  String out;
  serializeJson(replyDoc, out);
  server.sendHeader("Cache-Control", "no-store");
  server.send(200, "application/json", out);
}

constexpr const char* faceNames[] = {"digital", "weather", "photo", "analog", "simple", "forecast", "flip", "developer"};
constexpr const char* zones[] = {"ICT-7", "UTC0", "JST-9", "SGT-8", "AEST-10AEDT,M10.1.0,M4.1.0/3",
  "GMT0BST,M3.5.0/1,M10.5.0", "CET-1CEST,M3.5.0/2,M10.5.0/3",
  "EST5EDT,M3.2.0,M11.1.0", "PST8PDT,M3.2.0,M11.1.0"};
bool zoneAllowed(const char* zone) {
  if (!zone) return false;
  for (const auto allowed : zones) { if (strcmp(zone, allowed) == 0) return true; }
  return false;
}
bool developer() { return cfg.theme == FACE_CUSTOM && cfg.customFace == developerFace; }

uint32_t project(JsonObject view) {
  int face = developer() ? 7 : constrain(cfg.theme, 0, 6);
  view["face"] = faceNames[face];
  view["brightness"] = cfg.brightness;
  view["night_brightness"] = cfg.nightBrightness;
  view["night_start"] = cfg.startHour;
  view["night_end"] = cfg.stopHour;
  view["night_enabled"] = cfg.nightMode;
  view["hour12"] = cfg.hour12;
  if (cfg.tz.isEmpty()) view["timezone"] = "fixed_offset";
  else view["timezone"] = cfg.tz;
  view["accent"] = cfg.color1;
  String encoded;
  serializeJson(view, encoded);
  uint32_t revision = 2166136261u;
  for (unsigned i = 0; i < encoded.length(); ++i) revision = (revision ^ uint8_t(encoded[i])) * 16777619u;
  view["revision"] = revision;
  return revision;
}
int setConfig(JsonObjectConst next) {
  const auto faceName = next["face"].as<const char*>();
  const auto zone = next["timezone"].as<const char*>();
  if (!faceName || !zoneAllowed(zone) || !next["revision"].is<uint32_t>()
      || !next["night_enabled"].is<bool>() || !next["hour12"].is<bool>()
      || !next["accent"].is<uint16_t>()) return 400;
  for (const auto name : {"brightness", "night_brightness", "night_start", "night_end"}) {
    if (!next[name].is<uint8_t>()) return 400;
  }
  int day = next["brightness"], night = next["night_brightness"];
  int start = next["night_start"], end = next["night_end"];
  bool nightMode = next["night_enabled"];
  if (day > 100 || night > 100 || start > 23 || end > 23 || (nightMode && start == end)) return 400;
  int face = -1;
  for (int i = 0; i < 8; ++i) if (strcmp(faceName, faceNames[i]) == 0) { face = i; break; }
  if (face < 0) return 400;
  JsonDocument current;
  uint32_t revision = project(current.to<JsonObject>());
  if (next["revision"].as<uint32_t>() != revision) return 409;
  Config previous = cfg;
  cfg.theme = face == 7 ? FACE_CUSTOM : face;
  cfg.customFace = face == 7 ? developerFace : "";
  cfg.themeInterval = 0;
  cfg.brightness = day; cfg.nightBrightness = night; cfg.startHour = start; cfg.stopHour = end;
  cfg.nightMode = nightMode; cfg.nightAuto = false; cfg.hour12 = next["hour12"];
  cfg.tz = zone;
  cfg.color1 = next["accent"];
  if (!cfg.save()) { cfg = previous; return 503; }
  timeChanged = cfg.tz != previous.tz;
  settingsApplied();
  dirty = true;
  return 200;
}
bool live(JsonArrayConst incoming) {
  if (incoming.isNull() || incoming.size() > 2) return false;
  Profile verified[2];
  uint8_t count = 0;
  uint8_t usedProviders = 0;
  for (JsonObjectConst source : incoming) {
    const char* provider = source["provider"].as<const char*>();
    if (!provider || !source["age"].is<uint16_t>()) return false;
    bool claude = strcmp(provider, "claude") == 0;
    if (!claude && strcmp(provider, "codex") != 0) return false;
    const uint8_t mask = claude ? 2 : 1;
    if (usedProviders & mask) return false;
    usedProviders |= mask;
    uint16_t age = source["age"];
    const JsonArrayConst windows = source["windows"];
    if (age >= 1800 || windows.isNull() || windows.size() == 0 || windows.size() > 2) return false;
    Profile& row = verified[count++];
    row.claude = claude;
    row.age = age;
    for (JsonObjectConst window : windows) {
      if (window.isNull()) return false;
      if (!window["used"].isNull() && (!window["used"].is<uint8_t>() || window["used"].as<int>() > 100)) return false;
      Window& dst = row.windows[row.count++];
      dst.used = window["used"] | -1;
      dst.minutes = constrain(window["minutes"] | 0, 0, 525600);
      dst.reset = window["reset"] | 0L;
    }
  }
  memcpy(profiles, verified, sizeof(profiles));
  profileCount = count;
  delivered = millis();
  dirty = true;
  return true;
}

void dispatch() {
  if (!ready() || !keyLoaded) { server.send(403, "text/plain", "Pair the clock first"); return; }
  const String seqText = server.header("X-QC-Sequence");
  const String signature = server.header("X-QC-Tag");
  if (seqText.length() > 10 || signature.length() != 64) { server.send(403, "text/plain", "Invalid signature"); return; }
  uint32_t seq = strtoul(seqText.c_str(), nullptr, 10);
  const String& body = server.arg("plain");
  if (body.length() > bodyLimit) { server.send(413, "text/plain", "Request too large"); return; }
  if (sequence == UINT32_MAX || seq != sequence + 1 || seqText != String(seq)
      || !sameSecret(signature, tag("request", "POST", seq, body))) {
    server.send(403, "text/plain", "Invalid signature");
    return;
  }
  sequence = seq;
  JsonDocument doc;
  if (deserializeJson(doc, body, DeserializationOption::NestingLimit(6))) { reply(400, "{}"); return; }
  const char* op = doc["op"] | "";
  bool forget = false;
  if (strcmp(op, "set") == 0) {
    const int result = setConfig(doc["config"]);
    if (result != 200) { reply(result, "{}"); return; }
  } else if (strcmp(op, "live") == 0) {
    if (!live(doc["profiles"])) { reply(400, "{}"); return; }
  } else if (strcmp(op, "unpair") == 0) {
    if (!LittleFS.remove(keyFile)) { reply(503, "{}"); return; }
    forget = true;
    profileCount = 0;
    dirty = true;
  } else if (strcmp(op, "status") != 0) { reply(400, "{}"); return; }
  doc.clear();
  project(doc["config"].to<JsonObject>());
  doc["storage_ready"] = storageReady;
  doc["heap"] = ESP.getFreeHeap();
  doc["time_ok"] = time(nullptr) > 1600000000;
  String out;
  serializeJson(doc, out);
  reply(200, out);
  if (forget) { memset(key, 0, sizeof(key)); keyLoaded = false; }
}

String formatSpan(int minutes, bool verbose) {
  if (minutes >= 1440 && minutes % 1440 == 0) {
    int days = minutes / 1440;
    if (verbose && days == 7) return "7d weekly";
    return String(days) + (verbose ? "d window" : "d");
  }
  if (minutes >= 60 && minutes % 60 == 0) {
    int hours = minutes / 60;
    if (verbose && hours == 5) return "5h session";
    return String(hours) + (verbose ? "h window" : "h");
  }
  if (minutes > 0) return String(minutes) + "m";
  return "?";
}

String formatReset(long resetEpoch, time_t epoch, bool timeValid, bool verbose) {
  if (!resetEpoch || !timeValid) return "";
  if (resetEpoch <= epoch) return verbose ? "Reset due" : "due";
  long mins = (resetEpoch - epoch) / 60;
  String prefix = verbose ? "Resets " : "";
  if (mins >= 1440) {
    return prefix + String(mins / 1440) + "d " + String((mins % 1440) / 60) + "h";
  }
  return prefix + String(mins / 60) + "h " + String(mins % 60) + "m";
}

bool draw(const tm& now, bool timeValid) {
  const uint32_t elapsed = (millis() - delivered) / 1000;
  uint8_t mask = 0;
  uint8_t fresh = 0;
  uint8_t activeCount = 0;
  if (developer()) {
    for (uint8_t i = 0; i < profileCount; ++i) {
      if (elapsed < 45 && elapsed + profiles[i].age < 1800) {
        mask |= 1 << i;
        activeCount++;
      }
      if (elapsed < 45 && elapsed + profiles[i].age < 900) fresh |= 1 << i;
    }
  }
  if (!mask) {
    if (previousFace) faceInvalidate();
    previousFace = false;
    if (profileCount && elapsed >= 45) profileCount = 0;
    return false;
  }
  const time_t epoch = time(nullptr);
  int state = mask | (fresh << 2) | (timeValid ? 16 : 0);
  if (previousFace && !dirty && state == previousMask && previousMinute == now.tm_min) return true;
  previousFace = true; previousMinute = now.tm_min; previousMask = state; dirty = false;

  constexpr uint16_t colCard   = 0x10A3;  // #10151C
  constexpr uint16_t colBorder = 0x2186;  // #213038
  constexpr uint16_t colTrack  = 0x1925;  // #1C242C
  constexpr uint16_t colLabel  = 0xCE9B;  // #CBD5DE
  constexpr uint16_t colMuted  = 0x7C52;  // #788896
  constexpr uint16_t colClaude = 0xF4ED;  // #F59E6C
  constexpr uint16_t colAmber  = 0xFD20;  // #FFA500
  constexpr uint16_t colRed    = 0xFB4A;  // #FF6B57

  auto& display = clockDisplay();
  display.fillScreen(TFT_BLACK);

  // Header: clock left, date + live dot right
  int hour = cfg.hour12 ? (now.tm_hour + 11) % 12 + 1 : now.tm_hour;
  char timeText[8] = "--:--";
  if (timeValid) snprintf(timeText, sizeof(timeText), "%02d:%02d", hour, now.tm_min);
  display.setTextColor(TFT_WHITE, TFT_BLACK);
  display.setTextDatum(TL_DATUM);
  display.drawString(timeText, 12, 11, 4);
  if (timeValid && cfg.hour12) {
    int tw = display.textWidth(timeText, 4);
    display.setTextColor(colMuted, TFT_BLACK);
    display.drawString(now.tm_hour < 12 ? "AM" : "PM", 15 + tw, 20, 2);
  }

  if (timeValid) {
    static const char* const wdays[] = {"SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"};
    static const char* const months[] = {"JAN", "FEB", "MAR", "APR", "MAY", "JUN",
                                         "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"};
    char dateText[16];
    snprintf(dateText, sizeof(dateText), "%s %02d %s",
             wdays[constrain(now.tm_wday, 0, 6)], now.tm_mday,
             months[constrain(now.tm_mon, 0, 11)]);
    display.setTextDatum(TR_DATUM);
    display.setTextColor(colMuted, TFT_BLACK);
    display.drawString(dateText, 228, 8, 2);
  }
  const bool anyFresh = fresh != 0;
  const uint16_t statusCol = anyFresh ? cfg.color1 : colAmber;
  const char* statusText = anyFresh ? "LIVE" : "STALE";
  display.setTextDatum(TR_DATUM);
  display.setTextColor(statusCol, TFT_BLACK);
  display.drawString(statusText, 228, 26, 2);
  int stW = display.textWidth(statusText, 2);
  display.fillCircle(228 - stW - 7, 34, 3, statusCol);
  display.drawFastHLine(12, 46, 216, colBorder);

  uint8_t slot = 0;
  for (uint8_t i = 0; i < profileCount; ++i) {
    if (!(mask & (1 << i))) continue;
    const auto& profile = profiles[i];
    const bool isFresh = (fresh & (1 << i)) != 0;
    const uint16_t accent = profile.claude ? colClaude : cfg.color1;
    const char* name = profile.claude ? "CLAUDE" : "CODEX";

    if (activeCount == 1) {
      // Spacious single-provider card
      const int cardY = 54;
      display.fillRoundRect(10, cardY, 220, 176, 12, colCard);
      display.drawRoundRect(10, cardY, 220, 176, 12, colBorder);
      display.fillRoundRect(18, cardY + 12, 4, 20, 2, accent);
      display.setTextDatum(TL_DATUM);
      display.setTextColor(accent, colCard);
      display.drawString(name, 30, cardY + 9, 4);
      display.setTextDatum(TR_DATUM);
      display.setTextColor(isFresh ? colMuted : colAmber, colCard);
      display.drawString(isFresh ? "QUOTA LEFT" : "STALE", 220, cardY + 15, 2);

      for (uint8_t j = 0; j < profile.count; ++j) {
        const auto& w = profile.windows[j];
        const int rowY = 98 + j * 64;
        const int rem = w.used < 0 ? -1 : 100 - w.used;
        const uint16_t barCol = rem < 0 ? colMuted : rem <= 10 ? colRed : rem <= 20 ? colAmber : accent;
        const uint16_t pctCol = rem >= 0 && rem <= 10 ? colRed : rem >= 0 && rem <= 20 ? colAmber : TFT_WHITE;

        display.setTextDatum(TL_DATUM);
        display.setTextColor(colLabel, colCard);
        display.drawString(formatSpan(w.minutes, true), 20, rowY, 2);
        String rst = formatReset(w.reset, epoch, timeValid, true);
        if (rst.length()) {
          display.setTextColor(colMuted, colCard);
          display.drawString(rst, 20, rowY + 18, 2);
        }

        display.setTextDatum(TR_DATUM);
        display.setTextColor(pctCol, colCard);
        display.drawString(rem < 0 ? "--" : String(rem) + "%", 220, rowY + 6, 4);

        display.fillRoundRect(20, rowY + 39, 200, 10, 5, colTrack);
        if (rem > 0) {
          int fillW = rem * 200 / 100;
          if (fillW < 10) fillW = 10;
          display.fillRoundRect(20, rowY + 39, fillW, 10, 5, barCol);
        }
      }
    } else {
      // Compact 2-provider stacked cards
      const int cardY = 52 + slot++ * 94;
      display.fillRoundRect(10, cardY, 220, 86, 10, colCard);
      display.drawRoundRect(10, cardY, 220, 86, 10, colBorder);
      display.fillRoundRect(16, cardY + 8, 3, 14, 1, accent);
      display.setTextDatum(TL_DATUM);
      display.setTextColor(accent, colCard);
      display.drawString(name, 25, cardY + 7, 2);
      display.setTextDatum(TR_DATUM);
      display.setTextColor(isFresh ? colMuted : colAmber, colCard);
      display.drawString(isFresh ? "LEFT" : "STALE", 222, cardY + 7, 2);

      for (uint8_t j = 0; j < profile.count; ++j) {
        const auto& w = profile.windows[j];
        const int rowY = cardY + 27 + j * 28;
        const int rem = w.used < 0 ? -1 : 100 - w.used;
        const uint16_t barCol = rem < 0 ? colMuted : rem <= 10 ? colRed : rem <= 20 ? colAmber : accent;
        const uint16_t pctCol = rem >= 0 && rem <= 10 ? colRed : rem >= 0 && rem <= 20 ? colAmber : TFT_WHITE;

        display.setTextDatum(TL_DATUM);
        display.setTextColor(colLabel, colCard);
        display.drawString(formatSpan(w.minutes, false), 18, rowY, 2);
        String rst = formatReset(w.reset, epoch, timeValid, false);
        if (rst.length()) {
          display.setTextColor(colMuted, colCard);
          display.drawString(rst, 46, rowY, 2);
        }

        display.setTextDatum(TR_DATUM);
        display.setTextColor(pctCol, colCard);
        display.drawString(rem < 0 ? "--" : String(rem) + "%", 222, rowY, 2);

        display.fillRoundRect(18, rowY + 18, 204, 6, 3, colTrack);
        if (rem > 0) {
          int fillW = rem * 204 / 100;
          if (fillW < 6) fillW = 6;
          display.fillRoundRect(18, rowY + 18, fillW, 6, 3, barCol);
        }
      }
    }
  }
  return true;
}
}  // namespace qc
