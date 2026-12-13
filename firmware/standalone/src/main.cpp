// QuotaClock Standalone Firmware (v2.0.0-qc)
// Target: SD Pro (ESP8266 ESP-12E 4MB + ST7789 240x240 IPS SPI)
// Independent of SmartClock-OSS; compatible with eagle.flash.4m3m.ld OTA layout and /qc/v1 protocol.

#include <Arduino.h>
#include <ArduinoJson.h>
#include <DNSServer.h>
#include <EEPROM.h>
#include <ESP8266WebServer.h>
#include <ESP8266WiFi.h>
#include <LittleFS.h>
#include <TFT_eSPI.h>
#include <Updater.h>
#include <WiFiUdp.h>
#include <bearssl/bearssl_hash.h>
#include <bearssl/bearssl_hmac.h>
#include <time.h>

extern "C" {
#include <user_interface.h>
}

#define FW_VERSION "2.0.6-qc"
#define PIN_BACKLIGHT 5
#define BL_PWM_RANGE 1023
#define CYCLE_MAGIC 0x51435243u
#define CYCLE_LIMIT 3
#define MAX_BODY_LIMIT 4096u
#define DISCOVERY_PORT 41234

// ---- Hardware & Network Globals ----
TFT_eSPI tft;
ESP8266WebServer server(80);
DNSServer dnsServer;
WiFiUDP discoveryUdp;
bool discoveryOpen = false;
bool storageReady = false;
bool recoveryMode = false;
bool bootHealthy = false;
bool apActive = false;
bool staConnected = false;
uint32_t staStartedAt = 0;

// ---- Persistent Config (compatible with /config.json from SmartClock-OSS) ----
struct Config {
  String ssid;
  String password;
  String tz = "ICT-7";
  int brightness = 60;
  int nightBrightness = 15;
  bool nightMode = false;
  int startHour = 22;
  int stopHour = 7;
  bool hour12 = false;
  uint16_t color1 = 0xBFCF;
  String face = "developer";  // "developer" or "simple"
};
Config cfg;

// ---- Pairing & Quota State ----
struct Window {
  int8_t used = -1;
  int minutes = 0;
  long reset = 0;
};
struct Profile {
  bool claude = false;
  uint16_t age = 0;
  uint8_t count = 0;
  Window windows[2];
};

constexpr const char* allowedZones[] = {
  "ICT-7",
  "UTC0",
  "JST-9",
  "SGT-8",
  "AEST-10AEDT,M10.1.0,M4.1.0/3",
  "GMT0BST,M3.5.0/1,M10.5.0",
  "CET-1CEST,M3.5.0/2,M10.5.0/3",
  "EST5EDT,M3.2.0,M11.1.0",
  "PST8PDT,M3.2.0,M11.1.0",
};

uint8_t keyBytes[16] = {};
bool keyLoaded = false;
String bootId;
uint32_t sequence = 0;
Profile profiles[2];
uint8_t profileCount = 0;
uint32_t deliveredAt = 0;
bool displayDirty = true;

// 6-digit PIN pairing state
char pairPin[7] = {};
char pairNonce[33] = {};
uint32_t pairUntil = 0;
uint8_t pairAttempts = 0;
bool showingPin = false;

// Deferred restart
uint32_t restartAt = 0;

// Display tracking
enum ScreenMode { SCR_NONE, SCR_SETUP, SCR_SYNC, SCR_CLOCK, SCR_QUOTA, SCR_PIN };
ScreenMode currentScreen = SCR_NONE;
int lastMinute = -1;
int lastClockSec = -1;
int lastClockDay = -1;
int lastQuotaState = -1;
int lastBrightMin = -1;
bool brightnessDirty = true;

// ---- Utilities ----
String deviceId() {
  uint8_t mac[6];
  WiFi.macAddress(mac);
  char buf[7];
  snprintf(buf, sizeof(buf), "%02x%02x%02x", mac[3], mac[4], mac[5]);
  return String(buf);
}

String apSsid() {
  return "QuotaClock-" + deviceId();
}

void randomBytes(uint8_t* out, size_t len) {
  for (size_t i = 0; i < len; ++i) out[i] = static_cast<uint8_t>(RANDOM_REG32 & 0xFF);
}

String toHex(const uint8_t* bytes, size_t len) {
  static const char digits[] = "0123456789abcdef";
  String out;
  out.reserve(len * 2);
  for (size_t i = 0; i < len; ++i) {
    out += digits[bytes[i] >> 4];
    out += digits[bytes[i] & 0x0F];
  }
  return out;
}

bool fromHex(const String& text, uint8_t* out, size_t len) {
  if (text.length() != len * 2) return false;
  for (size_t i = 0; i < len; ++i) {
    auto nibble = [](char c) -> int {
      if (c >= '0' && c <= '9') return c - '0';
      if (c >= 'a' && c <= 'f') return c - 'a' + 10;
      if (c >= 'A' && c <= 'F') return c - 'A' + 10;
      return -1;
    };
    int hi = nibble(text[i * 2]);
    int lo = nibble(text[i * 2 + 1]);
    if (hi < 0 || lo < 0) return false;
    out[i] = static_cast<uint8_t>((hi << 4) | lo);
  }
  return true;
}

bool sameSecret(const String& a, const String& b) {
  if (a.length() != b.length()) return false;
  uint8_t diff = 0;
  for (unsigned i = 0; i < a.length(); ++i) diff |= static_cast<uint8_t>(a[i] ^ b[i]);
  return diff == 0;
}

String sha256Hex(const String& data) {
  br_sha256_context sc;
  uint8_t digest[32];
  br_sha256_init(&sc);
  br_sha256_update(&sc, data.c_str(), data.length());
  br_sha256_out(&sc, digest);
  return toHex(digest, sizeof(digest));
}

String computeTag(const char* kind, const char* verb, uint32_t seq, const String& payload) {
  String hashed = sha256Hex(payload);
  String message = "qc1\n";
  message += kind;
  message += '\n';
  message += verb;
  message += "\n/qc/v1\n";
  message += deviceId();
  message += '\n';
  message += bootId;
  message += '\n';
  message += String(seq);
  message += '\n';
  message += hashed;
  message += '\n';
  br_hmac_key_context kc;
  br_hmac_context hc;
  uint8_t digest[32];
  br_hmac_key_init(&kc, &br_sha256_vtable, keyBytes, sizeof(keyBytes));
  br_hmac_init(&hc, &kc, 0);
  br_hmac_update(&hc, message.c_str(), message.length());
  br_hmac_out(&hc, digest);
  return toHex(digest, sizeof(digest));
}

bool zoneAllowed(const char* z) {
  if (!z) return false;
  for (const auto* item : allowedZones) {
    if (strcmp(z, item) == 0) return true;
  }
  return false;
}

// ---- Backlight & Power Cycle Recovery ----
void setBacklight(int percent) {
  percent = constrain(percent, 0, 100);
  int duty = BL_PWM_RANGE - (percent * BL_PWM_RANGE) / 100;
  analogWrite(PIN_BACKLIGHT, duty);
}

bool isNight(const struct tm& t) {
  if (!cfg.nightMode) return false;
  if (cfg.startHour < cfg.stopHour) return t.tm_hour >= cfg.startHour && t.tm_hour < cfg.stopHour;
  return t.tm_hour >= cfg.startHour || t.tm_hour < cfg.stopHour;
}

uint8_t readCycles() {
  uint32_t magic = 0;
  EEPROM.get(0, magic);
  return magic == CYCLE_MAGIC ? EEPROM.read(4) : 0;
}

void writeCycles(uint8_t count) {
  uint32_t magic = CYCLE_MAGIC;
  EEPROM.put(0, magic);
  EEPROM.write(4, count);
  EEPROM.commit();
}

bool checkPowerCycleRecovery() {
  const rst_info* reset = ESP.getResetInfoPtr();
  bool powerOn = reset && (reset->reason == REASON_DEFAULT_RST || reset->reason == REASON_EXT_SYS_RST);
  EEPROM.begin(64);
  if (!powerOn) {
    writeCycles(0);
    return false;
  }
  uint8_t count = readCycles();
  if (count < CYCLE_LIMIT) count++;
  bool trigger = count >= CYCLE_LIMIT;
  writeCycles(trigger ? 0 : count);
  return trigger;
}

// ---- Persistent Config & Key ----
void loadConfig() {
  if (!storageReady || !LittleFS.exists("/config.json")) return;
  File f = LittleFS.open("/config.json", "r");
  if (!f) return;
  JsonDocument doc;
  if (!deserializeJson(doc, f)) {
    cfg.ssid = doc["ssid"] | cfg.ssid;
    cfg.password = doc["password"] | cfg.password;
    const char* tz = doc["tz"] | "";
    if (zoneAllowed(tz)) cfg.tz = tz;
    cfg.brightness = constrain(doc["brightness"] | cfg.brightness, 0, 100);
    cfg.nightBrightness = constrain(doc["nightbrightness"] | cfg.nightBrightness, 0, 100);
    cfg.nightMode = doc["nightmode"] | cfg.nightMode;
    cfg.startHour = constrain(doc["starttime"] | cfg.startHour, 0, 23);
    cfg.stopHour = constrain(doc["stoptime"] | cfg.stopHour, 0, 23);
    cfg.hour12 = doc["hour12"] | cfg.hour12;
    if (doc["color1"].is<uint16_t>()) cfg.color1 = doc["color1"].as<uint16_t>();
    const char* customFace = doc["customFace"] | "";
    if (strcmp(customFace, "quotaclock") == 0) cfg.face = "developer";
    else if (doc["face"].is<const char*>()) cfg.face = doc["face"].as<const char*>();
  }
  f.close();
}

bool saveConfig() {
  if (!storageReady) return false;
  JsonDocument doc;
  doc["ssid"] = cfg.ssid;
  doc["password"] = cfg.password;
  doc["tz"] = cfg.tz;
  doc["brightness"] = cfg.brightness;
  doc["nightbrightness"] = cfg.nightBrightness;
  doc["nightmode"] = cfg.nightMode;
  doc["starttime"] = cfg.startHour;
  doc["stoptime"] = cfg.stopHour;
  doc["hour12"] = cfg.hour12;
  doc["color1"] = cfg.color1;
  doc["face"] = cfg.face;
  doc["customFace"] = cfg.face == "developer" ? "quotaclock" : "";
  File f = LittleFS.open("/config.tmp", "w");
  if (!f) return false;
  size_t written = serializeJson(doc, f);
  f.close();
  if (written != measureJson(doc) || !LittleFS.rename("/config.tmp", "/config.json")) {
    LittleFS.remove("/config.tmp");
    return false;
  }
  return true;
}

void loadKey() {
  if (!storageReady || !LittleFS.exists("/qc-key")) return;
  File f = LittleFS.open("/qc-key", "r");
  if (!f) return;
  if (f.size() == 16) {
    keyLoaded = f.read(keyBytes, 16) == 16;
  } else {
    String text = f.readString();
    text.trim();
    keyLoaded = fromHex(text, keyBytes, sizeof(keyBytes));
  }
  f.close();
}

bool saveKey(const uint8_t* raw) {
  if (!storageReady) return false;
  String encoded = toHex(raw, 16);
  File f = LittleFS.open("/qc-key.tmp", "w");
  if (!f) return false;
  size_t written = f.print(encoded);
  f.close();
  if (written != 32 || !LittleFS.rename("/qc-key.tmp", "/qc-key")) {
    LittleFS.remove("/qc-key.tmp");
    return false;
  }
  memcpy(keyBytes, raw, 16);
  keyLoaded = true;
  return true;
}

void applyTime() {
  configTime(cfg.tz.c_str(), "time.cloudflare.com", "time.google.com", "pool.ntp.org");
}

// ---- Display Drawing ----
constexpr uint16_t colCard   = 0x10A3;  // #10151C
constexpr uint16_t colBorder = 0x2186;  // #213038
constexpr uint16_t colTrack  = 0x1925;  // #1C242C
constexpr uint16_t colLabel  = 0xCE9B;  // #CBD5DE
constexpr uint16_t colDim    = 0x528A;  // dim colon dot
constexpr uint16_t colMuted  = 0x9D14;  // muted date text
constexpr uint16_t colClaude = 0xF4ED;  // #F59E6C
constexpr uint16_t colAmber  = 0xFD20;  // #FFA500
constexpr uint16_t colRed    = 0xFB4A;  // #FF6B57

void centerText(const String& s, int y, uint8_t font, uint16_t color, uint16_t bg = TFT_BLACK) {
  tft.setTextColor(color, bg);
  tft.setTextDatum(MC_DATUM);
  tft.drawString(s, 120, y, font);
}

// QR v3-L (29x29) for https://github.com/ThanhDV143/QuotaClock_ESP8266
constexpr uint8_t SETUP_QR_SIZE = 29;
constexpr uint8_t SETUP_QR_ROW_BYTES = 4;
static const uint8_t SETUP_QR_BITS[] PROGMEM = {
  0xFE, 0x4F, 0x73, 0xF8,
  0x82, 0x9B, 0x2A, 0x08,
  0xBA, 0xF9, 0xE2, 0xE8,
  0xBA, 0x73, 0x32, 0xE8,
  0xBA, 0x82, 0xE2, 0xE8,
  0x82, 0xD1, 0x9A, 0x08,
  0xFE, 0xAA, 0xAB, 0xF8,
  0x00, 0xCB, 0xC0, 0x00,
  0xD3, 0x2E, 0xD3, 0xB0,
  0x69, 0xB4, 0xCA, 0x48,
  0x37, 0xEA, 0x1C, 0xF0,
  0x3C, 0x1D, 0x90, 0xB0,
  0x62, 0x84, 0x06, 0x58,
  0x55, 0xA4, 0x6C, 0x00,
  0x7E, 0x7C, 0x0B, 0xF8,
  0x59, 0x2E, 0xCE, 0x50,
  0xB7, 0x45, 0x69, 0x10,
  0x5D, 0x70, 0xAF, 0x48,
  0xBF, 0x6C, 0x25, 0x98,
  0x15, 0x83, 0x6D, 0x98,
  0x9A, 0xF2, 0x3F, 0xA0,
  0x00, 0xA4, 0xF8, 0xB8,
  0xFE, 0xCC, 0x8A, 0x90,
  0x82, 0x45, 0x08, 0xF0,
  0xBA, 0x10, 0x6F, 0x88,
  0xBA, 0xE3, 0x7B, 0xE0,
  0xBA, 0x3C, 0x38, 0xE8,
  0x82, 0xD6, 0xFC, 0x90,
  0xFE, 0xE5, 0x6F, 0xD0,
};

void drawSetupScreen() {
  currentScreen = SCR_SETUP;
  tft.fillScreen(TFT_BLACK);
  centerText("QuotaClock", 18, 4, TFT_WHITE);

  constexpr int scale = 5;
  constexpr int quiet = 15;
  constexpr int qrPx = SETUP_QR_SIZE * scale;
  constexpr int boxSize = qrPx + quiet * 2;
  constexpr int boxX = (240 - boxSize) / 2;
  constexpr int boxY = 38;
  tft.fillRoundRect(boxX, boxY, boxSize, boxSize, 8, TFT_WHITE);

  const int qx = boxX + quiet;
  const int qy = boxY + quiet;
  for (uint8_t r = 0; r < SETUP_QR_SIZE; ++r) {
    for (uint8_t c = 0; c < SETUP_QR_SIZE; ++c) {
      uint8_t byteVal = pgm_read_byte(&SETUP_QR_BITS[r * SETUP_QR_ROW_BYTES + (c >> 3)]);
      if (byteVal & (0x80 >> (c & 7))) {
        tft.fillRect(qx + c * scale, qy + r * scale, scale, scale, TFT_BLACK);
      }
    }
  }

  centerText(recoveryMode ? "Recovery - Scan guide" : "Scan for setup guide", 226, 2, colMuted);
}

void drawSyncScreen() {
  currentScreen = SCR_SYNC;
  tft.fillScreen(TFT_BLACK);
  centerText("QuotaClock", 86, 4, cfg.color1);
  centerText(staConnected ? "Syncing time..." : "Connecting Wi-Fi...", 124, 2, colLabel);
  centerText(staConnected ? WiFi.localIP().toString() : cfg.ssid, 152, 2, colMuted);
}

void drawPinScreen() {
  currentScreen = SCR_PIN;
  char pinDisplay[8];
  snprintf(pinDisplay, sizeof(pinDisplay), "%.3s %.3s", pairPin, pairPin + 3);
  tft.fillScreen(TFT_BLACK);
  centerText("QuotaClock PIN", 36, 4, TFT_WHITE);
  centerText(WiFi.localIP().toString(), 74, 2, cfg.color1);
  centerText(pinDisplay, 130, 6, TFT_YELLOW);
  centerText("Enter in QuotaClock app", 192, 2, colMuted);
}

void drawColon(int cx, int cy, uint16_t c) {
  tft.fillSmoothCircle(cx, cy - 15, 5, c, TFT_BLACK);
  tft.fillSmoothCircle(cx, cy + 15, 5, c, TFT_BLACK);
}

int bigTimeColonX(int cx, int hour) {
  char h[4];
  snprintf(h, sizeof(h), cfg.hour12 ? "%d" : "%02d", hour);
  return cx + (tft.textWidth(h, 8) - 110) / 2;
}

void drawStandbyClock(const tm& now, bool timeValid) {
  bool full = (currentScreen != SCR_CLOCK) || displayDirty;
  if (!full && lastMinute == now.tm_min && lastClockSec == now.tm_sec && lastClockDay == now.tm_yday) {
    return;
  }
  currentScreen = SCR_CLOCK;
  displayDirty = false;

  if (full) {
    tft.fillScreen(TFT_BLACK);
    lastMinute = -1;
    lastClockSec = -1;
    lastClockDay = -1;
  }

  int hour = cfg.hour12 ? (now.tm_hour + 11) % 12 + 1 : now.tm_hour;
  int timeY = cfg.hour12 ? 98 : 104;
  int colonX = timeValid ? bigTimeColonX(120, hour) : 120;

  if (lastMinute != now.tm_min) {
    tft.fillRect(0, timeY - 38, 240, 76, TFT_BLACK);
    char h[4] = "--", m[4] = "--";
    if (timeValid) {
      snprintf(h, sizeof(h), cfg.hour12 ? "%d" : "%02d", hour);
      snprintf(m, sizeof(m), "%02d", now.tm_min);
    }
    tft.setTextColor(TFT_WHITE, TFT_BLACK);
    tft.setTextDatum(MR_DATUM);
    tft.drawString(h, colonX - 10, timeY, 8);
    tft.setTextDatum(ML_DATUM);
    tft.drawString(m, colonX + 10, timeY, 8);
    drawColon(colonX, timeY, TFT_WHITE);
    if (timeValid && cfg.hour12) {
      tft.setTextDatum(MC_DATUM);
      tft.setTextPadding(48);
      tft.setTextColor(cfg.color1, TFT_BLACK);
      tft.drawString(now.tm_hour < 12 ? "AM" : "PM", 120, 150, 2);
      tft.setTextPadding(0);
    }
    lastMinute = now.tm_min;
  }

  if (timeValid && lastClockSec != now.tm_sec) {
    drawColon(colonX, timeY, (now.tm_sec % 2) ? colDim : TFT_WHITE);
    lastClockSec = now.tm_sec;
  }

  if (timeValid && lastClockDay != now.tm_yday) {
    static const char* const dayLong[] = {
      "SUNDAY", "MONDAY", "TUESDAY", "WEDNESDAY", "THURSDAY", "FRIDAY", "SATURDAY"
    };
    static const char* const monthLong[] = {
      "JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE",
      "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"
    };
    char dateText[32];
    snprintf(dateText, sizeof(dateText), "%s  %d %s",
             dayLong[constrain(now.tm_wday, 0, 6)], now.tm_mday,
             monthLong[constrain(now.tm_mon, 0, 11)]);
    tft.setTextColor(colMuted, TFT_BLACK);
    tft.setTextDatum(MC_DATUM);
    tft.setTextPadding(236);
    tft.drawString(dateText, 120, cfg.hour12 ? 178 : 168, 2);
    tft.setTextPadding(0);
    lastClockDay = now.tm_yday;
  }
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
  if (mins >= 1440) return prefix + String(mins / 1440) + "d " + String((mins % 1440) / 60) + "h";
  return prefix + String(mins / 60) + "h " + String(mins % 60) + "m";
}

bool drawQuotaFace(const tm& now, bool timeValid) {
  if (cfg.face != "developer" || profileCount == 0) return false;
  const uint32_t elapsed = (millis() - deliveredAt) / 1000;
  uint8_t mask = 0;
  uint8_t fresh = 0;
  uint8_t activeCount = 0;
  for (uint8_t i = 0; i < profileCount; ++i) {
    if (elapsed < 45 && elapsed + profiles[i].age < 1800) {
      mask |= 1 << i;
      activeCount++;
    }
    if (elapsed < 45 && elapsed + profiles[i].age < 900) fresh |= 1 << i;
  }
  if (!mask) {
    if (elapsed >= 45) profileCount = 0;
    return false;
  }
  const time_t epoch = time(nullptr);
  int state = mask | (fresh << 2) | (timeValid ? 16 : 0);
  if (currentScreen == SCR_QUOTA && !displayDirty && state == lastQuotaState && lastMinute == now.tm_min) {
    return true;
  }
  currentScreen = SCR_QUOTA;
  lastMinute = now.tm_min;
  lastQuotaState = state;
  displayDirty = false;

  tft.fillScreen(TFT_BLACK);
  int hour = cfg.hour12 ? (now.tm_hour + 11) % 12 + 1 : now.tm_hour;
  char timeText[8] = "--:--";
  if (timeValid) snprintf(timeText, sizeof(timeText), "%02d:%02d", hour, now.tm_min);
  tft.setTextColor(TFT_WHITE, TFT_BLACK);
  tft.setTextDatum(TL_DATUM);
  tft.drawString(timeText, 12, 11, 4);
  if (timeValid && cfg.hour12) {
    int tw = tft.textWidth(timeText, 4);
    tft.setTextColor(colMuted, TFT_BLACK);
    tft.drawString(now.tm_hour < 12 ? "AM" : "PM", 15 + tw, 20, 2);
  }
  if (timeValid) {
    static const char* const wdays[] = {"SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"};
    static const char* const months[] = {"JAN", "FEB", "MAR", "APR", "MAY", "JUN",
                                         "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"};
    char dateText[16];
    snprintf(dateText, sizeof(dateText), "%s %02d %s",
             wdays[constrain(now.tm_wday, 0, 6)], now.tm_mday,
             months[constrain(now.tm_mon, 0, 11)]);
    tft.setTextDatum(TR_DATUM);
    tft.setTextColor(colMuted, TFT_BLACK);
    tft.drawString(dateText, 228, 8, 2);
  }
  const bool anyFresh = fresh != 0;
  const uint16_t statusCol = anyFresh ? cfg.color1 : colAmber;
  const char* statusText = anyFresh ? "LIVE" : "STALE";
  tft.setTextDatum(TR_DATUM);
  tft.setTextColor(statusCol, TFT_BLACK);
  tft.drawString(statusText, 228, 26, 2);
  int stW = tft.textWidth(statusText, 2);
  tft.fillCircle(228 - stW - 7, 34, 3, statusCol);
  tft.drawFastHLine(12, 46, 216, colBorder);

  uint8_t slot = 0;
  for (uint8_t i = 0; i < profileCount; ++i) {
    if (!(mask & (1 << i))) continue;
    const auto& profile = profiles[i];
    const bool isFresh = (fresh & (1 << i)) != 0;
    const uint16_t accent = profile.claude ? colClaude : cfg.color1;
    const char* name = profile.claude ? "CLAUDE" : "CODEX";

    if (activeCount == 1) {
      const int cardY = 54;
      tft.fillRoundRect(10, cardY, 220, 176, 12, colCard);
      tft.drawRoundRect(10, cardY, 220, 176, 12, colBorder);
      tft.fillRoundRect(18, cardY + 12, 4, 20, 2, accent);
      tft.setTextDatum(TL_DATUM);
      tft.setTextColor(accent, colCard);
      tft.drawString(name, 30, cardY + 9, 4);
      tft.setTextDatum(TR_DATUM);
      tft.setTextColor(isFresh ? colMuted : colAmber, colCard);
      tft.drawString(isFresh ? "QUOTA LEFT" : "STALE", 220, cardY + 15, 2);

      for (uint8_t j = 0; j < profile.count; ++j) {
        const auto& w = profile.windows[j];
        const int rowY = 98 + j * 64;
        const int rem = w.used < 0 ? -1 : 100 - w.used;
        const uint16_t barCol = rem < 0 ? colMuted : rem <= 10 ? colRed : rem <= 20 ? colAmber : accent;
        const uint16_t pctCol = rem >= 0 && rem <= 10 ? colRed : rem >= 0 && rem <= 20 ? colAmber : TFT_WHITE;

        tft.setTextDatum(TL_DATUM);
        tft.setTextColor(colLabel, colCard);
        tft.drawString(formatSpan(w.minutes, true), 20, rowY, 2);
        String rst = formatReset(w.reset, epoch, timeValid, true);
        if (rst.length()) {
          tft.setTextColor(colMuted, colCard);
          tft.drawString(rst, 20, rowY + 18, 2);
        }
        tft.setTextDatum(TR_DATUM);
        tft.setTextColor(pctCol, colCard);
        tft.drawString(rem < 0 ? "--" : String(rem) + "%", 220, rowY + 6, 4);

        tft.fillRoundRect(20, rowY + 39, 200, 10, 5, colTrack);
        if (rem > 0) {
          int fillW = max(10, rem * 200 / 100);
          tft.fillRoundRect(20, rowY + 39, fillW, 10, 5, barCol);
        }
      }
    } else {
      const int cardY = 52 + slot++ * 94;
      tft.fillRoundRect(10, cardY, 220, 86, 10, colCard);
      tft.drawRoundRect(10, cardY, 220, 86, 10, colBorder);
      tft.fillRoundRect(16, cardY + 8, 3, 14, 1, accent);
      tft.setTextDatum(TL_DATUM);
      tft.setTextColor(accent, colCard);
      tft.drawString(name, 25, cardY + 7, 2);
      tft.setTextDatum(TR_DATUM);
      tft.setTextColor(isFresh ? colMuted : colAmber, colCard);
      tft.drawString(isFresh ? "LEFT" : "STALE", 222, cardY + 7, 2);

      for (uint8_t j = 0; j < profile.count; ++j) {
        const auto& w = profile.windows[j];
        const int rowY = cardY + 27 + j * 28;
        const int rem = w.used < 0 ? -1 : 100 - w.used;
        const uint16_t barCol = rem < 0 ? colMuted : rem <= 10 ? colRed : rem <= 20 ? colAmber : accent;
        const uint16_t pctCol = rem >= 0 && rem <= 10 ? colRed : rem >= 0 && rem <= 20 ? colAmber : TFT_WHITE;

        tft.setTextDatum(TL_DATUM);
        tft.setTextColor(colLabel, colCard);
        tft.drawString(formatSpan(w.minutes, false), 18, rowY, 2);
        String rst = formatReset(w.reset, epoch, timeValid, false);
        if (rst.length()) {
          tft.setTextColor(colMuted, colCard);
          tft.drawString(rst, 46, rowY, 2);
        }
        tft.setTextDatum(TR_DATUM);
        tft.setTextColor(pctCol, colCard);
        tft.drawString(rem < 0 ? "--" : String(rem) + "%", 222, rowY, 2);

        tft.fillRoundRect(18, rowY + 18, 204, 6, 3, colTrack);
        if (rem > 0) {
          int fillW = max(6, rem * 204 / 100);
          tft.fillRoundRect(18, rowY + 18, fillW, 6, 3, barCol);
        }
      }
    }
  }
  return true;
}

// ---- Protocol Helpers ----
uint32_t projectConfig(JsonObject view) {
  view["face"] = cfg.face == "developer" ? "developer" : "simple";
  view["brightness"] = cfg.brightness;
  view["night_brightness"] = cfg.nightBrightness;
  view["night_start"] = cfg.startHour;
  view["night_end"] = cfg.stopHour;
  view["night_enabled"] = cfg.nightMode;
  view["hour12"] = cfg.hour12;
  view["timezone"] = cfg.tz;
  view["accent"] = cfg.color1;
  String encoded;
  serializeJson(view, encoded);
  uint32_t rev = 2166136261u;
  for (unsigned i = 0; i < encoded.length(); ++i) rev = (rev ^ uint8_t(encoded[i])) * 16777619u;
  view["revision"] = rev;
  return rev;
}

void sendSigned(int code, JsonDocument& body) {
  String text;
  serializeJson(body, text);
  String codeStr(code);
  server.sendHeader("X-QC-Sequence", String(sequence));
  server.sendHeader("X-QC-Tag", computeTag("response", codeStr.c_str(), sequence, text));
  server.send(code, "application/json", text);
}

bool onSoftAp() {
  return apActive && server.client().localIP() == WiFi.softAPIP();
}

// ---- HTTP Handlers ----
void handleHello() {
  JsonDocument doc;
  doc["protocol"] = 1;
  doc["model"] = "sdpro-esp8266";
  doc["device"] = deviceId();
  doc["boot"] = bootId;
  doc["next"] = sequence + 1;
  doc["version"] = FW_VERSION;
  doc["pin_pairing"] = true;
  doc["lan_ota"] = true;
  doc["standalone"] = true;
  doc["setup_ap"] = onSoftAp();
  String out;
  serializeJson(doc, out);
  server.send(200, "application/json", out);
}

void handleStatus() {
  JsonDocument doc;
  doc["version"] = FW_VERSION;
  doc["standalone"] = true;
  doc["recovery"] = recoveryMode;
  doc["storageReady"] = storageReady;
  doc["uptime"] = millis() / 1000;
  doc["heap"] = ESP.getFreeHeap();
  doc["connected"] = staConnected;
  doc["ip"] = staConnected ? WiFi.localIP().toString() : "";
  doc["rssi"] = staConnected ? WiFi.RSSI() : 0;
  doc["apActive"] = apActive;
  doc["face"] = cfg.face;
  time_t now = time(nullptr);
  if (now > 1600000000) {
    struct tm t;
    localtime_r(&now, &t);
    char buf[40];
    snprintf(buf, sizeof(buf), "%04d-%02d-%02d %02d:%02d:%02d %s",
             t.tm_year + 1900, t.tm_mon + 1, t.tm_mday,
             t.tm_hour, t.tm_min, t.tm_sec,
             _tzname[t.tm_isdst > 0 ? 1 : 0]);
    doc["time"] = buf;
  }
  String out;
  serializeJson(doc, out);
  server.send(200, "application/json", out);
}

static const char SETUP_HTML[] PROGMEM = R"HTML(<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>QuotaClock Setup</title><style>
*{box-sizing:border-box}body{margin:0;background:#0b1015;color:#e7eef5;font:15px/1.45 -apple-system,Segoe UI,Roboto,sans-serif;padding:18px}
.card{max-width:420px;margin:0 auto;background:#131a22;border:1px solid #243240;border-radius:14px;padding:20px}
h1{margin:0 0 4px;font-size:22px;color:#b8f09c}p{margin:0 0 14px;color:#8fa1b3;font-size:13px}
label{display:block;font-size:13px;color:#c7d4e2;margin:12px 0 6px}
input,select,button{width:100%;padding:11px 12px;border-radius:10px;border:1px solid #2a3a4a;background:#0d131a;color:#eef5fc;font:inherit}
button{background:#b8f09c;color:#0b120d;border:0;font-weight:600;margin-top:14px;cursor:pointer}
button.sec{background:#1b2632;color:#dce7f3;border:1px solid #2b3c4d;margin-top:8px}
button:disabled{opacity:.55;cursor:default}
.nets{display:flex;flex-wrap:wrap;gap:6px;margin-top:8px}.net{width:auto;padding:6px 10px;margin:0;font-size:13px;background:#18232f;color:#dce7f3;border:1px solid #2c3e50}
.msg{margin-top:12px;padding:10px 12px;border-radius:10px;font-size:13px;background:#17242c;border:1px solid #2a4654;display:none}
.msg.ok{border-color:#4b8a42;color:#c8f7b8}.msg.err{border-color:#8a3b3b;color:#ffb4b4}
details{margin-top:18px;border-top:1px solid #21303d;padding-top:12px}summary{color:#8fa1b3;font-size:13px;cursor:pointer}
</style></head><body><div class="card"><h1>QuotaClock</h1><p>Connect your clock to 2.4 GHz home Wi-Fi, then open QuotaClock on your PC to pair with the 6-digit PIN.</p>
<button type="button" class="sec" id="scanBtn">Scan nearby Wi-Fi</button><div class="nets" id="nets"></div>
<form id="f"><label>Wi-Fi name (2.4 GHz SSID)<input id="ssid" maxlength="32" required autocomplete="off" placeholder="HomeWiFi"></label>
<label>Wi-Fi password<input id="pass" type="password" maxlength="64" autocomplete="off" placeholder="Password"></label>
<label>Timezone<select id="tz">
<option value="ICT-7">Hà Nội · UTC+7</option><option value="UTC0">UTC</option><option value="SGT-8">Singapore · UTC+8</option>
<option value="JST-9">Tokyo · UTC+9</option><option value="AEST-10AEDT,M10.1.0,M4.1.0/3">Sydney</option>
<option value="GMT0BST,M3.5.0/1,M10.5.0">London</option><option value="CET-1CEST,M3.5.0/2,M10.5.0/3">Paris · Berlin</option>
<option value="EST5EDT,M3.2.0,M11.1.0">New York</option><option value="PST8PDT,M3.2.0,M11.1.0">Los Angeles</option>
</select></label><button type="submit" id="saveBtn">Save &amp; Connect</button></form>
<div class="msg" id="msg"></div>
<details><summary>Firmware recovery update (.bin)</summary>
<form id="ota"><label>Firmware image (.bin)<input type="file" id="bin" accept=".bin"></label>
<button type="submit" class="sec" id="otaBtn">Upload firmware</button></form></details>
</div><script>
const $=id=>document.getElementById(id),show=(t,c)=>{const m=$('msg');m.textContent=t;m.className='msg '+c;m.style.display='block'};
$('scanBtn').onclick=async()=>{const b=$('scanBtn');b.disabled=true;b.textContent='Scanning...';$('nets').innerHTML='';
try{const r=await fetch('/qc/v1/setup/scan');const list=await r.json();
if(!list.length)show('No 2.4 GHz Wi-Fi found. Enter SSID manually.','');
else list.forEach(n=>{const btn=document.createElement('button');btn.type='button';btn.className='net';btn.textContent=n.ssid+' ('+n.rssi+' dBm)';btn.onclick=()=>{$('ssid').value=n.ssid;$('pass').focus()};$('nets').appendChild(btn)});
}catch{show('Could not scan networks. Enter SSID manually.','err')}finally{b.disabled=false;b.textContent='Scan nearby Wi-Fi'}};
$('f').onsubmit=async e=>{e.preventDefault();const b=$('saveBtn');b.disabled=true;show('Saving Wi-Fi...','');
try{const r=await fetch('/qc/v1/setup/wifi',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({ssid:$('ssid').value.trim(),password:$('pass').value,tz:$('tz').value})});
if(!r.ok)throw new Error(await r.text());
show('Saved! Clock is rebooting onto your home Wi-Fi. Open QuotaClock on your PC and click Connect.','ok');
}catch(err){show(err.message||'Failed to save Wi-Fi.','err');b.disabled=false}};
$('ota').onsubmit=async e=>{e.preventDefault();const f=$('bin').files[0];if(!f)return show('Select a .bin file first.','err');
const b=$('otaBtn');b.disabled=true;show('Uploading firmware... Keep power on.','');
try{const fd=new FormData();fd.append('firmware',f,f.name);const r=await fetch('/qc/v1/setup/ota',{method:'POST',body:fd});
if(!r.ok)throw new Error(await r.text());show('Firmware updated! Clock is rebooting...','ok');
}catch(err){show(err.message||'OTA upload failed.','err');b.disabled=false}};
</script></body></html>)HTML";

void handleSetupPage() {
  if (!onSoftAp()) {
    server.send(404, "text/plain", "Not found");
    return;
  }
  server.send_P(200, "text/html; charset=utf-8", SETUP_HTML);
}

void handleSetupScan() {
  if (!onSoftAp()) {
    server.send(403, "text/plain", "Setup Wi-Fi only");
    return;
  }
  int n = WiFi.scanNetworks(false, false);
  JsonDocument doc;
  JsonArray arr = doc.to<JsonArray>();
  int added = 0;
  for (int i = 0; i < n && added < 12; ++i) {
    String s = WiFi.SSID(i);
    if (s.isEmpty()) continue;
    bool dup = false;
    for (JsonObjectConst item : arr) {
      if (s == (item["ssid"] | "")) { dup = true; break; }
    }
    if (dup) continue;
    JsonObject row = arr.add<JsonObject>();
    row["ssid"] = s;
    row["rssi"] = WiFi.RSSI(i);
    added++;
  }
  WiFi.scanDelete();
  String out;
  serializeJson(doc, out);
  server.send(200, "application/json", out);
}

void handleSetupWifi() {
  if (!onSoftAp()) {
    server.send(403, "text/plain", "Setup Wi-Fi only");
    return;
  }
  JsonDocument doc;
  if (deserializeJson(doc, server.arg("plain"))) {
    server.send(400, "text/plain", "Invalid JSON");
    return;
  }
  const char* ssid = doc["ssid"] | "";
  const char* pass = doc["password"] | "";
  const char* tz = doc["tz"] | "";
  if (!ssid[0] || strlen(ssid) > 32 || strlen(pass) > 64) {
    server.send(400, "text/plain", "Invalid Wi-Fi credentials");
    return;
  }
  cfg.ssid = ssid;
  cfg.password = pass;
  if (zoneAllowed(tz)) cfg.tz = tz;
  if (!saveConfig()) {
    server.send(503, "text/plain", "Could not save Wi-Fi");
    return;
  }
  uint8_t freshKey[16];
  randomBytes(freshKey, sizeof(freshKey));
  if (!saveKey(freshKey)) {
    server.send(503, "text/plain", "Could not save pairing key");
    return;
  }
  JsonDocument out;
  out["ok"] = true;
  out["device"] = deviceId();
  out["key"] = toHex(freshKey, sizeof(freshKey));
  String text;
  serializeJson(out, text);
  server.send(200, "application/json", text);
  restartAt = millis() + 400;
}

void handlePairStart() {
  if (!staConnected) {
    server.send(403, "text/plain", "Connect clock to home Wi-Fi first");
    return;
  }
  uint8_t raw[16];
  randomBytes(raw, sizeof(raw));
  uint32_t num = ((uint32_t(raw[0]) << 16) | (uint32_t(raw[1]) << 8) | raw[2]) % 1000000u;
  snprintf(pairPin, sizeof(pairPin), "%06u", num);
  String nonceHex = toHex(raw, sizeof(raw));
  memcpy(pairNonce, nonceHex.c_str(), 32);
  pairNonce[32] = 0;
  pairAttempts = 0;
  pairUntil = millis() + 90000;
  showingPin = true;
  drawPinScreen();

  JsonDocument out;
  out["device"] = deviceId();
  out["nonce"] = pairNonce;
  out["expires"] = 90;
  String text;
  serializeJson(out, text);
  server.send(200, "application/json", text);
}

void handlePairFinish() {
  if (!staConnected) {
    server.send(403, "text/plain", "Connect clock to home Wi-Fi first");
    return;
  }
  if (!pairUntil || (int32_t)(millis() - pairUntil) >= 0) {
    pairUntil = 0;
    showingPin = false;
    displayDirty = true;
    server.send(410, "text/plain", "PIN expired. Start pairing again.");
    return;
  }
  JsonDocument doc;
  if (deserializeJson(doc, server.arg("plain"))) {
    server.send(400, "text/plain", "Invalid request");
    return;
  }
  const char* nonce = doc["nonce"] | "";
  const char* pin = doc["pin"] | "";
  if (strlen(nonce) != 32 || strlen(pin) != 6) {
    server.send(400, "text/plain", "Invalid PIN format");
    return;
  }
  if (!sameSecret(String(nonce), String(pairNonce)) || !sameSecret(String(pin), String(pairPin))) {
    if (++pairAttempts >= 3) {
      pairUntil = 0;
      showingPin = false;
      displayDirty = true;
      server.send(403, "text/plain", "Too many wrong PINs. Request a new PIN.");
    } else {
      server.send(403, "text/plain", "Wrong PIN");
    }
    return;
  }
  uint8_t freshKey[16];
  randomBytes(freshKey, sizeof(freshKey));
  if (!saveKey(freshKey)) {
    server.send(503, "text/plain", "Could not save pairing key");
    return;
  }
  pairUntil = 0;
  showingPin = false;
  displayDirty = true;
  JsonDocument out;
  out["device"] = deviceId();
  out["key"] = toHex(freshKey, sizeof(freshKey));
  String text;
  serializeJson(out, text);
  server.send(200, "application/json", text);
}

int applyConfigRpc(JsonObjectConst next) {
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
  JsonDocument cur;
  if (next["revision"].as<uint32_t>() != projectConfig(cur.to<JsonObject>())) return 409;

  Config prev = cfg;
  cfg.face = strcmp(faceName, "developer") == 0 ? "developer" : "simple";
  cfg.brightness = day;
  cfg.nightBrightness = night;
  cfg.startHour = start;
  cfg.stopHour = end;
  cfg.nightMode = nightMode;
  cfg.hour12 = next["hour12"];
  cfg.tz = zone;
  cfg.color1 = next["accent"];
  if (!saveConfig()) {
    cfg = prev;
    return 503;
  }
  if (cfg.tz != prev.tz) applyTime();
  brightnessDirty = true;
  displayDirty = true;
  return 200;
}

bool applyPushRpc(JsonArrayConst incoming) {
  if (incoming.isNull() || incoming.size() > 2) return false;
  Profile verified[2];
  uint8_t count = 0;
  uint8_t usedProviders = 0;
  for (JsonObjectConst source : incoming) {
    const char* provider = source["provider"].as<const char*>();
    if (!provider || !source["age"].is<uint16_t>()) return false;
    bool claude = strcmp(provider, "claude") == 0;
    if (!claude && strcmp(provider, "codex") != 0) return false;
    uint8_t m = claude ? 2 : 1;
    if (usedProviders & m) return false;
    usedProviders |= m;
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
  deliveredAt = millis();
  displayDirty = true;
  return true;
}

void handleDispatch() {
  if (!keyLoaded) {
    server.send(403, "text/plain", "Pair the clock first");
    return;
  }
  const String seqText = server.header("X-QC-Sequence");
  const String sig = server.header("X-QC-Tag");
  if (seqText.length() > 10 || sig.length() != 64) {
    server.send(403, "text/plain", "Invalid signature");
    return;
  }
  uint32_t seq = strtoul(seqText.c_str(), nullptr, 10);
  const String& body = server.arg("plain");
  if (body.length() > MAX_BODY_LIMIT) {
    server.send(413, "text/plain", "Request too large");
    return;
  }
  if (sequence == UINT32_MAX || seq != sequence + 1 || seqText != String(seq)
      || !sameSecret(sig, computeTag("request", "POST", seq, body))) {
    server.send(403, "text/plain", "Invalid signature");
    return;
  }
  sequence = seq;
  JsonDocument doc;
  if (deserializeJson(doc, body, DeserializationOption::NestingLimit(6))) {
    JsonDocument empty;
    sendSigned(400, empty);
    return;
  }
  const char* op = doc["op"] | "";
  int code = 200;
  bool forget = false;
  bool doResetWifi = false;
  if (strcmp(op, "status") == 0) {
  } else if (strcmp(op, "set") == 0 || strcmp(op, "set_config") == 0) {
    code = applyConfigRpc(doc["config"].as<JsonObjectConst>());
  } else if (strcmp(op, "live") == 0 || strcmp(op, "push") == 0) {
    code = applyPushRpc(doc["profiles"].as<JsonArrayConst>()) ? 200 : 400;
  } else if (strcmp(op, "clear") == 0) {
    profileCount = 0;
    displayDirty = true;
  } else if (strcmp(op, "unpair") == 0) {
    profileCount = 0;
    displayDirty = true;
    LittleFS.remove("/qc-key");
    forget = true;
  } else if (strcmp(op, "reset_wifi") == 0) {
    cfg.ssid = "";
    cfg.password = "";
    saveConfig();
    doResetWifi = true;
  } else {
    code = 400;
  }
  JsonDocument out;
  projectConfig(out["config"].to<JsonObject>());
  out["storage_ready"] = storageReady;
  out["heap"] = ESP.getFreeHeap();
  out["time_ok"] = time(nullptr) > 1600000000;
  sendSigned(code, out);
  if (forget) {
    memset(keyBytes, 0, sizeof(keyBytes));
    keyLoaded = false;
  }
  if (doResetWifi) restartAt = millis() + 400;
}

// ---- Authenticated LAN OTA & Setup AP OTA ----
struct OtaSession {
  bool active = false;
  bool failed = false;
  bool verifySha = false;
  String expectedSha;
  String error;
  size_t written = 0;
  br_sha256_context sha;
} ota;

void failOta(const char* msg) {
  if (!ota.failed) {
    ota.failed = true;
    ota.error = msg;
    if (ota.active) Update.end(false);
    ota.active = false;
  }
}

void handleOtaUpload(bool requireSigned) {
  HTTPUpload& upload = server.upload();
  if (upload.status == UPLOAD_FILE_START) {
    ota = OtaSession{};
    if (requireSigned) {
      if (!keyLoaded) { failOta("Pair the clock first"); return; }
      String seqText = server.header("X-QC-Sequence");
      String sig = server.header("X-QC-Tag");
      String sha = server.header("X-QC-Sha256");
      uint32_t seq = strtoul(seqText.c_str(), nullptr, 10);
      if (sha.length() != 64 || sig.length() != 64 || seq != sequence + 1 || seqText != String(seq)
          || !sameSecret(sig, computeTag("ota", "POST", seq, sha))) {
        failOta("Invalid OTA signature");
        return;
      }
      sequence = seq;
      ota.verifySha = true;
      ota.expectedSha = sha;
    } else if (!onSoftAp()) {
      failOta("Setup Wi-Fi only");
      return;
    }
    uint32_t maxSpace = (ESP.getFreeSketchSpace() - 0x1000) & 0xFFFFF000;
    if (!Update.begin(maxSpace, U_FLASH)) {
      failOta("Cannot begin OTA update");
      return;
    }
    br_sha256_init(&ota.sha);
    ota.active = true;
    tft.fillScreen(TFT_BLACK);
    centerText("Updating...", 110, 4, cfg.color1);
    centerText("Keep power on", 146, 2, colMuted);
  } else if (upload.status == UPLOAD_FILE_WRITE && ota.active && !ota.failed) {
    if (ota.written == 0 && upload.currentSize > 0 && upload.buf[0] != 0xE9) {
      failOta("Invalid ESP8266 image header");
      return;
    }
    if (Update.write(upload.buf, upload.currentSize) != upload.currentSize) {
      failOta("Flash write failed");
      return;
    }
    br_sha256_update(&ota.sha, upload.buf, upload.currentSize);
    ota.written += upload.currentSize;
  } else if (upload.status == UPLOAD_FILE_END && ota.active && !ota.failed) {
    if (ota.written < 16384) {
      failOta("Firmware too small");
      return;
    }
    if (ota.verifySha) {
      uint8_t digest[32];
      br_sha256_out(&ota.sha, digest);
      if (!sameSecret(toHex(digest, 32), ota.expectedSha)) {
        failOta("SHA-256 mismatch");
        return;
      }
    }
    if (!Update.end(true)) {
      failOta("Update finalize failed");
      return;
    }
  } else if (upload.status == UPLOAD_FILE_ABORTED) {
    failOta("Upload aborted");
  }
}

void finishOta(bool signedReply) {
  bool ok = ota.active && !ota.failed && !Update.hasError();
  int code = ok ? 200 : 400;
  if (signedReply) {
    JsonDocument doc;
    doc["ok"] = ok;
    if (!ok) doc["error"] = ota.error.length() ? ota.error : "OTA failed";
    sendSigned(code, doc);
  } else {
    server.send(code, "text/plain", ok ? "OK" : (ota.error.length() ? ota.error : String("OTA failed")));
  }
  ota.active = false;
  if (ok) restartAt = millis() + 400;
  else displayDirty = true;
}

// ---- UDP Discovery ----
void serviceDiscovery() {
  if (!staConnected) return;
  if (!discoveryOpen) discoveryOpen = discoveryUdp.begin(DISCOVERY_PORT);
  if (!discoveryOpen) return;
  int packetSize = discoveryUdp.parsePacket();
  if (packetSize <= 0 || packetSize > 32) {
    if (packetSize > 32) discoveryUdp.flush();
    return;
  }
  char buf[33];
  int len = discoveryUdp.read(buf, 32);
  if (len <= 0) return;
  buf[len] = 0;
  if (strncmp(buf, "QC1-DISCOVER", 12) != 0) return;
  JsonDocument doc;
  doc["protocol"] = 1;
  doc["model"] = "sdpro-esp8266";
  doc["device"] = deviceId();
  doc["version"] = FW_VERSION;
  doc["pin_pairing"] = true;
  doc["lan_ota"] = true;
  doc["standalone"] = true;
  doc["ip"] = WiFi.localIP().toString();
  String out;
  serializeJson(doc, out);
  discoveryUdp.beginPacket(discoveryUdp.remoteIP(), discoveryUdp.remotePort());
  discoveryUdp.write(reinterpret_cast<const uint8_t*>(out.c_str()), out.length());
  discoveryUdp.endPacket();
}

void startSetupAp() {
  if (apActive) return;
  const IPAddress apIp(192, 168, 143, 98);
  WiFi.softAPConfig(apIp, apIp, IPAddress(255, 255, 255, 0));
  WiFi.softAP(apSsid().c_str());
  dnsServer.start(53, "*", apIp);
  apActive = true;
  drawSetupScreen();
}

// ---- Arduino Entry Points ----
void setup() {
  pinMode(PIN_BACKLIGHT, OUTPUT);
  analogWriteRange(BL_PWM_RANGE);
  setBacklight(0);

  tft.init();
  tft.setRotation(0);
  tft.fillScreen(TFT_BLACK);

  recoveryMode = checkPowerCycleRecovery();
  storageReady = LittleFS.begin();
  loadConfig();
  loadKey();
  setBacklight(cfg.brightness);

  uint8_t b[16];
  randomBytes(b, sizeof(b));
  bootId = toHex(b, sizeof(b));

  WiFi.persistent(false);
  WiFi.hostname("quotaclock-" + deviceId());

  if (recoveryMode || cfg.ssid.isEmpty()) {
    WiFi.mode(WIFI_AP_STA);
    startSetupAp();
  } else {
    WiFi.mode(WIFI_STA);
    WiFi.begin(cfg.ssid.c_str(), cfg.password.c_str());
    staStartedAt = millis();
    drawSyncScreen();
  }

  server.collectHeaders("X-QC-Sequence", "X-QC-Tag", "X-QC-Sha256");
  server.on("/", HTTP_GET, handleSetupPage);
  server.on("/qc/v1/hello", HTTP_GET, handleHello);
  server.on("/status", HTTP_GET, handleStatus);
  server.on("/qc/v1", HTTP_POST, handleDispatch);
  server.on("/qc/v1/pair/start", HTTP_POST, handlePairStart);
  server.on("/qc/v1/pair/finish", HTTP_POST, handlePairFinish);
  server.on("/qc/v1/setup/scan", HTTP_GET, handleSetupScan);
  server.on("/qc/v1/setup/wifi", HTTP_POST, handleSetupWifi);
  server.on("/qc/v1/ota", HTTP_POST, [] { finishOta(true); }, [] { handleOtaUpload(true); });
  server.on("/qc/v1/setup/ota", HTTP_POST, [] { finishOta(false); }, [] { handleOtaUpload(false); });
  server.onNotFound([] {
    if (onSoftAp()) {
      server.sendHeader("Location", "http://192.168.143.98/", true);
      server.send(302, "text/plain", "");
    } else {
      server.send(404, "text/plain", "Not found");
    }
  });
  server.begin();
}

void loop() {
  if (apActive) dnsServer.processNextRequest();
  server.handleClient();

  if (restartAt && (int32_t)(millis() - restartAt) >= 0) {
    ESP.restart();
  }
  if (!bootHealthy && millis() > 10000) {
    bootHealthy = true;
    writeCycles(0);
  }

  if (!recoveryMode && !cfg.ssid.isEmpty()) {
    bool connected = WiFi.status() == WL_CONNECTED;
    if (connected && !staConnected) {
      staConnected = true;
      if (apActive) {
        dnsServer.stop();
        WiFi.softAPdisconnect(true);
        WiFi.mode(WIFI_STA);
        apActive = false;
      }
      applyTime();
      displayDirty = true;
      if (currentScreen == SCR_SYNC) drawSyncScreen();
    } else if (!connected && staConnected) {
      staConnected = false;
      staStartedAt = millis();
      displayDirty = true;
    } else if (!connected && !apActive && millis() - staStartedAt > 20000) {
      WiFi.mode(WIFI_AP_STA);
      startSetupAp();
    }
  }

  if (staConnected) {
    serviceDiscovery();
  }

  if (showingPin && pairUntil && (int32_t)(millis() - pairUntil) >= 0) {
    pairUntil = 0;
    showingPin = false;
    displayDirty = true;
  }

  if (!showingPin && !apActive) {
    time_t now = time(nullptr);
    bool timeValid = now > 1600000000;
    struct tm t;
    localtime_r(&now, &t);

    if (timeValid && (t.tm_min != lastBrightMin || brightnessDirty)) {
      brightnessDirty = false;
      lastBrightMin = t.tm_min;
      setBacklight(isNight(t) ? cfg.nightBrightness : cfg.brightness);
    }

    if (!drawQuotaFace(t, timeValid)) {
      if (timeValid) drawStandbyClock(t, true);
      else if (currentScreen != SCR_SYNC) drawSyncScreen();
    }
  }

  delay(20);
}
