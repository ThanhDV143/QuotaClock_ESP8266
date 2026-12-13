"""Apply the 4 KiB request body limit to ESP8266WebServer before buffering /qc/v1."""
from pathlib import Path

Import("env")

framework = Path(env.PioPlatform().get_package_dir("framework-arduinoespressif8266"))
parsing = framework / "libraries" / "ESP8266WebServer" / "src" / "Parsing.cpp"
if parsing.is_file():
    source = parsing.read_text(encoding="utf-8")
    marker = "QuotaClock bounded LAN body limit"
    if marker not in source:
        target = "if (contentLength > 0) {"
        replacement = (
            "if (contentLength > 0) {\n"
            "          // QuotaClock bounded LAN body limit\n"
            '          if (_currentUri.startsWith(F("/qc/v1")) && !_currentUri.endsWith(F("/ota")) && contentLength > 4096) {\n'
            '            send(413, F("text/plain"), F("Request too large"));\n'
            "            return false;\n"
            "          }"
        )
        if target in source:
            parsing.write_text(source.replace(target, replacement, 1), encoding="utf-8", newline="\n")
            print("QuotaClock standalone: applied LAN body limit")
