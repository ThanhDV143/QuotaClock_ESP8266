"""Apply the QuotaClock body admission limit to a project-local WebServer copy."""
from pathlib import Path
from shutil import copytree

Import("env")  # SCons pre-script

framework = Path(env.PioPlatform().get_package_dir("framework-arduinoespressif8266"))
vendor = framework / "libraries" / "ESP8266WebServer"
local = Path(env.subst("$PROJECT_DIR")) / "lib" / "ESP8266WebServer"
parser = "src/Parsing-impl.h"
marker = "    String plainBuf;\n    if (   !isForm"
original = (vendor / parser).read_text(encoding="utf-8")
if original.count(marker) != 1:
    raise RuntimeError("Unexpected ESP8266 WebServer body parser")
guard = """    if ((url == F("/qc/v1") || url == F("/qc/v1/pair/finish")) && (method != HTTP_POST || isForm || isEncoded ||
        contentLength == 0 || contentLength > QC_MAX_HTTP_BODY)) {
      return CLIENT_MUST_STOP;
    }
    if (url == F("/qc/v1/pair/start") && (method != HTTP_POST || contentLength > 256)) {
      return CLIENT_MUST_STOP;
    }

"""
copytree(vendor, local, dirs_exist_ok=True)
patched = original.replace(marker, guard + marker)
(local / parser).write_text("#define QC_HTTP_LIMITS_ATTACHED 1\n" + patched, encoding="utf-8")
env.Append(CPPDEFINES=[("QC_MAX_HTTP_BODY", 4096)])
print("QuotaClock: applied the LAN body limit before buffering", flush=True)

