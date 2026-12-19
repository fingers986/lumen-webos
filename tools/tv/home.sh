#!/bin/sh
# The remote's Home button, bound to this script by watch.sh (LG Input Hook, key 773) while Lumen Overlay is installed and its Dock is
# not switched off (/var/lib/homehook/overlay-dock-off). docs/plans/one-overlay.md, "The Dock over any app".
# While Lumen Overlay's screensaver is showing (a /tmp/lumen-saver-<uid>/showing flag names its process), the press goes to it, and it
# closes. With Lumen or LG Home in front it opens Lumen as before. Over any other app it goes to Lumen Overlay, named in "app": the
# Dock opens and starts on that app, a press over the Dock opens Lumen, and one over the Guide or Quick Settings switches to the Dock.
# One TV query only (the app in front, about 30 ms), as the press waits for it.
HOME_ID=com.fingers986.lumen.native
OVERLAY=com.fingers986.lumen.native.overlay
LAUNCH=luna://com.webos.applicationManager/launch
if [ "${1:-}" = direct ]; then
  case "${2:-}" in
    com.fingers986.lumen.native|com.samrenfrew.lumen.native|com.samrenfrew.lumen|com.samrenfrew.lumen.dev|com.ammar027.lumen|com.ammar027.lumen.dev)
      exec luna-send -n 1 "$LAUNCH" "{\"id\":\"$2\"}" </dev/null >/dev/null 2>&1 ;;
    *) exit 2 ;;
  esac
fi
up=0
for f in /tmp/lumen-saver-*/showing; do
  [ -f "$f" ] || continue
  pid=""; read -r pid 2>/dev/null < "$f"
  case "$pid" in ''|*[!0-9]*) continue ;; esac
  [ -r "/proc/$pid/cmdline" ] || continue
  case "$(tr '\0' ' ' < "/proc/$pid/cmdline")" in *lumen-overlay*) up=1 ;; esac
done
app=$(luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null 2>/dev/null | sed -n 's/.*"appId":"\([^"]*\)".*/\1/p')
# Keep the direct Native route when the Dock is off, if Home is bound
# to this script. A visible Overlay screensaver still gets Home to close.
if [ "$up" = 0 ] && [ -f /var/lib/homehook/overlay-dock-off ]; then
  exec luna-send -n 1 "$LAUNCH" "{\"id\":\"$HOME_ID\"}" </dev/null >/dev/null 2>&1
fi
[ "$up" = 1 ] || case "$app" in
  ''|com.samrenfrew.lumen|com.samrenfrew.lumen.*|com.fingers986.lumen.*|com.webos.app.home) exec luna-send -n 1 $LAUNCH "{\"id\":\"$HOME_ID\"}" </dev/null >/dev/null 2>&1 ;;
esac
printf '%s' "$app" | grep -qE '^[A-Za-z0-9._-]+$' || app=""

# HDMI trial: warm Native without delaying Overlay or opening a visible window.
overlay_native_preload() (
  [ ! -e /var/lib/homehook/no-boot-preload ] || exit 0
  mkdir /tmp/lumen-overlay-preload.lock 2>/dev/null || exit 0
  trap 'rmdir /tmp/lumen-overlay-preload.lock' EXIT
  trial_log=/tmp/lumen-overlay-preload.log
  trial_run=$(timeout 1 luna-send -n 1 luna://com.webos.applicationManager/running '{}') || exit 0
  case "$trial_run" in *'"returnValue":true'*) ;; *) exit 0 ;; esac
  case "$trial_run" in *'"id":"'"$HOME_ID"'"'*) exit 0 ;; esac
  trial_front=$(timeout 1 luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}') || exit 0
  case "$trial_front" in
    *'"appId":"'"$app"'"'*|*'"appId":"'"$OVERLAY"'"'*) ;;
    *) exit 0 ;;
  esac
  read -r trial_up trial_unused < /proc/uptime
  printf '%s request uptime=%s from=%s\n' "$(date +%T)" "$trial_up" "$app" >> "$trial_log"
  trial_reply=$(timeout 3 luna-send -a com.webos.service.preloadmanager -n 1 "$LAUNCH" \
    "{\"id\":\"$HOME_ID\",\"preload\":\"partial\",\"noSplash\":true,\"launchHidden\":true,\"params\":{}}" 2>&1)
  trial_rc=$?
  trial_after=$(timeout 1 luna-send -n 1 luna://com.webos.applicationManager/getForegroundAppInfo '{}')
  trial_running=$(timeout 1 luna-send -n 1 luna://com.webos.applicationManager/running '{}')
  case "$trial_running" in *'"id":"'"$HOME_ID"'"'*) trial_native=yes ;; *) trial_native=no ;; esac
  printf '%s reply rc=%s %s; native running=%s; foreground=%s\n' \
    "$(date +%T)" "$trial_rc" "$trial_reply" "$trial_native" "$trial_after" >> "$trial_log"
)
if [ "$up" = 0 ]; then
  case "$app" in
    com.webos.app.hdmi[1-4]) overlay_native_preload </dev/null >/dev/null 2>&1 & ;;
  esac
fi
exec luna-send -n 1 $LAUNCH "{\"id\":\"$OVERLAY\",\"params\":{\"mode\":\"dock\",\"app\":\"$app\"}}" </dev/null >/dev/null 2>&1
