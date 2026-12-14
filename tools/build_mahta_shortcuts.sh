#!/bin/sh
# Optional transparent Lumen shortcuts for Mahta's app-ID-only launch action.
# Builds two small IPKs; does not install anything or change the normal releases.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OUT=${LUMEN_BUILD_DIR:-$ROOT/build/mahta}
PACK=${ARES_PACKAGE:-$ROOT/app/node_modules/.bin/ares-package}
[ -x "$PACK" ] || { echo 'Install the app dependencies or set ARES_PACKAGE.' >&2; exit 1; }
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
for mode in settings home; do
  dir="$WORK/$mode"
  mkdir "$dir"
  cp "$ROOT/tools/mahta-shortcuts/index.html" "$ROOT/tools/mahta-shortcuts/relay.js" "$dir/"
  cp "$ROOT/app/public/icon.png" "$dir/"
  printf "window.LUMEN_SHORTCUT = '%s';\n" "$mode" > "$dir/route.js"
  python3 - "$mode" "$ROOT/native/lumen/appinfo.json" <<'PY' > "$dir/appinfo.json"
import json, sys
mode, base = sys.argv[1:]
with open(base) as f:
    version = json.load(f)["version"]
json.dump({
    "id": "com.fingers986.lumen.shortcut." + mode, "version": version,
    "vendor": "Lumen", "title": "Lumen " + mode.title() + " shortcut",
    "type": "web", "main": "index.html", "icon": "icon.png",
    "visible": False, "transparent": True, "defaultWindowType": "overlay",
    "noSplashOnLaunch": True, "spinnerOnLaunch": False,
}, sys.stdout)
PY
  "$PACK" "$dir" --no-minify -o "$OUT" >&2
done
find "$OUT" -maxdepth 1 -name 'com.fingers986.lumen.shortcut.*_all.ipk' -print
