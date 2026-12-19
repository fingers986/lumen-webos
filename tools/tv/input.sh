#!/bin/sh
# Resolve the foreground at the press. Never open Home over another app.
native=com.fingers986.lumen.native
overlay=$native.overlay
apps=/media/developer/apps/usr/palm/applications
[ ! -f /var/lib/homehook/overlay-inputs-off ] || exit 0
out=$(luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null 2>/dev/null)
launch=; params=
if printf '%s' "$out" | grep -Eq '"appId"[[:space:]]*:[[:space:]]*"com[.]fingers986[.]lumen[.]native"'; then
  launch=$native
  params='{"view":"inputs"}'
elif [ -r "$apps/$overlay/appinfo.json" ]; then
  launch=$overlay
  params='{"mode":"inputs"}'
fi
[ -n "$launch" ] || exit 0
exec luna-send -n 1 luna://com.webos.applicationManager/launch "{\"id\":\"$launch\",\"params\":$params}" </dev/null >/dev/null 2>&1
