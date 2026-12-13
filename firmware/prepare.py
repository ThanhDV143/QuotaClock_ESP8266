"""Build a generated SD Pro tree from a pinned GPL upstream and the QuotaClock overlay."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

BASE = "b214f309943307f74587251d7144b11a9f604c11"
UPSTREAM = "https://github.com/michaeldale/smartclock-oss.git"
HERE = Path(__file__).resolve().parent
WORK = HERE / "work" / "smartclock-oss"


def git(*args):
    return subprocess.check_output(["git", "-C", str(WORK), *args])


def replace(text, before, after):
    if text.count(before) != 1:
        raise RuntimeError(f"Upstream insertion point changed: {before[:65]!r}")
    return text.replace(before, after)


def original(path):
    return git("show", f"{BASE}:{path}").decode().replace("\r\n", "\n")


def prepare():
    if not (WORK / ".git").exists():
        if WORK.exists():
            raise RuntimeError("Firmware work directory already exists without Git metadata.")
        WORK.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["git", "clone", "--branch", "v1.3.2", "--depth", "1", UPSTREAM, str(WORK)], check=True)
    if git("rev-parse", "HEAD").decode().strip() != BASE:
        raise RuntimeError("Firmware work tree has an unexpected base revision.")
    main = original("src/main.cpp")
    # Restrict the upstream cookie and OTA UI to the clock's WPA2 setup interface.
    main = replace(main, '#define FW_VERSION "1.3.2"', '#define FW_VERSION "1.3.2-qc.4"')
    main = replace(main, "  if (recoveryMode) return true;\n  String t = requestToken();",
                   "  if (server.client().localIP() != WiFi.softAPIP()) return false;\n  String t = requestToken();")
    main = replace(main, "void handleLogin() {", '''void handleLogin() {
  if (server.client().localIP() != WiFi.softAPIP()) {
    server.send(403, "text/plain", "Use the clock setup Wi-Fi"); return;
  }''')
    main = replace(main, "void handleReveal() {", '''void handleReveal() {
  if (server.client().localIP() != WiFi.softAPIP()) {
    server.send(403, "text/plain", "Use the clock setup Wi-Fi"); return;
  }''')
    main = replace(main, "// Firmware-only OTA.", '#include "qc_impl.h"\n\n// Firmware-only OTA.')
    main = replace(main, "void setupRoutes() {", 'void setupRoutes() {\n'
                   '  server.on("/qc/v1/hello", HTTP_GET, qc::hello);\n'
                   '  server.on("/qc/v1", HTTP_POST, qc::dispatch);\n'
                   '  server.on("/qc/v1/pair/start", HTTP_POST, qc::pairStart);\n'
                   '  server.on("/qc/v1/pair/finish", HTTP_POST, qc::pairFinish);\n'
                   '  server.on("/qc/pair", HTTP_POST, qc::showPairing);')
    main = replace(main, 'server.collectHeaders("Cookie", "X-Api-Key")',
                   'server.collectHeaders("Cookie", "X-QC-Sequence", "X-QC-Tag")')
    main = replace(main, '  integrationsRoutes();', '  // QuotaClock exposes its bounded authenticated LAN interface instead.')
    main = replace(main, '  if (recoveryMode) WiFi.softAP("Smart Weather Clock");\n  else WiFi.softAP("Smart Weather Clock", devicePassword.c_str());',
                   '  WiFi.softAP("Smart Weather Clock", devicePassword.c_str());')
    main = replace(main, '  if (!cfg.tz.isEmpty()) configTime(cfg.tz.c_str(), cfg.ntp.c_str());\n  else configTime(cfg.timezoneMin * 60, 0, cfg.ntp.c_str());',
                   '  if (!cfg.tz.isEmpty()) configTime(cfg.tz.c_str(), cfg.ntp.c_str(), "time.cloudflare.com", "time.google.com");\n'
                   '  else configTime(cfg.timezoneMin * 60, 0, cfg.ntp.c_str(), "time.cloudflare.com", "time.google.com");')
    main = replace(main, '  if (mode == MODE_RUN) {\n    serviceWeather();\n    integrationsLoop();',
                   '  if (mode == MODE_RUN || time(nullptr) > 1600000000) {\n    if (mode == MODE_RUN) { serviceWeather(); qc::serviceDiscovery(); }')
    main = replace(main, '    if (!revealUntil && (int32_t)(millis() - faceHoldUntil) >= 0) faceDraw(cfg.theme, t, timeValid);',
                   '    if (!revealUntil && (int32_t)(millis() - faceHoldUntil) >= 0 && !qc::draw(t, timeValid))\n'
                   '      faceDraw(qc::developer() ? FACE_SIMPLE : cfg.theme, t, timeValid);')
    main = replace(main, '''server.on("/config",   []{ server.send(200, "application/json", configJson()); });''',
                   '''server.on("/config",   []{ if (requireAuth()) server.send(200, "application/json", configJson()); });''')
    main = replace(main, '  doc["ssid"] = linked ? WiFi.SSID() : staSsid;', '  doc["ssid"] = requestAuthorized() ? (linked ? WiFi.SSID() : staSsid) : "";')
    main = replace(main, '  doc["signedIn"] = requestAuthorized();',
                   '  doc["signedIn"] = requestAuthorized();\n  doc["setupAp"] = server.client().localIP() == WiFi.softAPIP();')
    main = replace(main, '  LittleFS.remove("/config.json");\n  server.send(200, "text/plain", "Settings reset. Restarting...");',
                   '  for (const auto name : {"/qc-key.tmp", "/qc-key", "/config.tmp", "/config.json"}) {\n'
                   '    if (LittleFS.exists(name) && !LittleFS.remove(name)) {\n'
                   '      server.send(503, "text/plain", "Settings could not be reset"); return;\n'
                   '    }\n  }\n  server.send(200, "text/plain", "Settings reset. Restarting...");')
    config = original("src/config.h")
    config = replace(config, '''    File f = LittleFS.open("/config.json", "w");
    if (!f) return false;
    serializeJson(doc, f);
    f.close();
    return true;''', '''    File f = LittleFS.open("/config.tmp", "w");
    if (!f) return false;
    size_t written = serializeJson(doc, f);
    f.close();
    if (written != measureJson(doc) || !LittleFS.rename("/config.tmp", "/config.json")) {
      LittleFS.remove("/config.tmp"); return false;
    }
    return true;''')
    # Compatibility endpoints and plain MQTT stay disabled, including imported old settings.
    config = replace(config, '    haCompat    = doc["hacompat"]    | haCompat;', '    haCompat    = false;')
    config = replace(config, '    mqttOn      = doc["mqtt"]        | mqttOn;', '    mqttOn      = false;')
    main = replace(main, 'cfg.haCompat = (val == "1" || val == "true");', 'cfg.haCompat = false;')
    web = original("web/index.html")
    web = replace(web, 'function showLogin(){if(!$(\'login\').hidden)return;$(\'login\').hidden=false;$(\'loginMsg\').textContent=\'\';setTimeout(()=>$(\'loginPass\').focus(),50)}', '''function showLogin(){
  const dialog=$('login'), allowed=st.setupAp===true, wasHidden=dialog.hidden;
  dialog.hidden=false;dialog.querySelector('form').hidden=!allowed;
  dialog.querySelector('.linkbtn').parentElement.hidden=!allowed;
  dialog.querySelector('h1').textContent=allowed?'Sign in':'Use the clock setup WiFi';
  dialog.querySelector('p').textContent=allowed?'Enter the password shown on the clock.':'Join Smart Weather Clock and open http://192.168.4.1/.';
  if(wasHidden){$('loginMsg').textContent='';if(allowed)$('loginPass').focus()}
}''')
    web = replace(web, 'if(s.signedIn===false&&!s.recovery)showLogin();', 'if(s.signedIn===false)showLogin();')
    web = replace(web, "$('wifiNow').innerHTML=", "$('wifiNow').textContent=")
    pair_script = '''window.addEventListener('DOMContentLoaded', () => {
  const section = [...document.querySelectorAll('section')].find(el => el.querySelector('h2')?.textContent.trim() === 'Time & region');
  if (!section) return;
  const button = document.createElement('button');
  button.textContent = 'Show QuotaClock pairing code';
  button.type = 'button';
  button.onclick = async () => {
    button.disabled = true;
    try {
      const res = await fetch('/qc/pair', {method:'POST'});
      button.textContent = res.ok ? 'Read the pairing code on the screen' : 'Sign in on the clock setup Wi-Fi';
    } catch { button.textContent = 'Clock unreachable · try again'; }
    finally { button.disabled = false; }
  };
  section.append(button);
});'''
    # Inline as ordinary upstream web JS with no remote dependency.
    web = replace(web, '</head>', '<script>' + pair_script + '</script>\n</head>')
    ini = original("platformio.ini").replace("platform = espressif8266", "platform = espressif8266@4.2.1")
    ini = replace(ini, "framework = arduino", "framework = arduino\nplatform_packages = platformio/framework-arduinoespressif8266@3.30102.0")
    ini = replace(ini, "extra_scripts = pre:scripts/build_options.py, post:scripts/link_options.py",
                  "extra_scripts = pre:scripts/qc_http_limits.py, pre:scripts/build_options.py, post:scripts/link_options.py")
    for ranged, pinned in (("^2.5.43", "2.5.43"), ("^7.0.4", "7.4.3"), ("^2.1.1", "2.2.3"), ("^1.1.0", "1.1.0"), ("^2.8", "2.8.0")):
        ini = ini.replace(ranged, pinned)
    for path, contents in {"src/main.cpp": main, "src/config.h": config, "web/index.html": web, "platformio.ini": ini}.items():
        (WORK / path).write_text(contents, encoding="utf-8", newline="\n")
    shutil.copyfile(HERE / "qc_impl.h", WORK / "src" / "qc_impl.h")
    shutil.copyfile(HERE / "http_limits.py", WORK / "scripts" / "qc_http_limits.py")
    print(f"Prepared QuotaClock on {BASE} in {WORK}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--stage", action="store_true", help="Place the verified-size lab image and checksum manifest in artifacts/")
    args = parser.parse_args()
    if args.stage and not args.build:
        parser.error("--stage requires --build")
    prepare()
    if args.build:
        env = dict(os.environ, SMARTCLOCK_RELEASE="1", CI="true")
        subprocess.run([sys.executable, "-m", "platformio", "run", "-e", "esp12e"], cwd=WORK, env=env, check=True)
    if args.stage:
        image = (WORK / ".pio/build/esp12e/firmware.bin").read_bytes()
        if not image or len(image) > 0x7E000 or image[0] != 0xE9:
            raise RuntimeError("Candidate image did not pass size and ESP8266 header checks")
        output = HERE.parent / "artifacts"
        output.mkdir(exist_ok=True)
        name = "SDPro_QuotaClock_1.3.2-qc.4_TEST.bin"
        (output / name).write_bytes(image)
        manifest = {"model":"sdpro-esp8266", "version":"1.3.2-qc.4", "protocol":1,
                    "layout":"eagle.flash.4m3m.ld", "upstream":BASE, "file":name,
                    "bytes":len(image), "sha256":hashlib.sha256(image).hexdigest(), "hardware_validated":False}
        (output / "firmware-test.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print(json.dumps(manifest))


if __name__ == "__main__":
    main()

