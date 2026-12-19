"""Exercise the Home & Power command with fake webOS and Mahta state."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

TV = Path(__file__).resolve().parents[1] / "tv"
OVERLAY = "com.fingers986.lumen.native.overlay"
NATIVE = "com.fingers986.lumen.native"
DOCK = {"action": "exec", "command": "sh /var/lib/homehook/home.sh"}
DIRECT = {"action": "exec", "command": f"sh /var/lib/homehook/home.sh direct {NATIVE}"}


@unittest.skipUnless(shutil.which("node"), "the TV scripts use Node")
class HomeButtonTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.apps = self.root / "apps"
        (self.apps / OVERLAY).mkdir(parents=True)
        self.dock_off = self.root / "overlay-dock-off"
        self.choice = self.root / "home-button-lg"
        self.key = self.root / "bindings.json"
        self.events = self.root / "events"
        (self.root / "home.sh").touch()
        watcher = (TV / "watch.sh").read_text().split("\nhome_bind_state() {", 1)[1].split("\n}\n", 1)[0]
        source = (TV / "home-setup.sh").read_text()
        self.script = self.root / "home-setup-test.sh"
        before, entry = source.rsplit('\ncase "$1" in', 1)
        self.script.write_text(before + r'''
HOMEKEY="$HH/home.sh"
OVERLAY_OFF="$HH/overlay"
me_target() { echo "$NATIVE"; }
home_bind_state() {''' + watcher + r'''
}
native_off () {
  if [ "$(home_button_key)" != none ]; then say "Could not release Home before native_off"; return 1; fi
  echo lg >> "$HH/events"
}
native_on () {
  if [ -f "$HH/fail-on" ]; then say "Could not set Lumen Home"; return 1; fi
  echo lumen >> "$HH/events"
}
# Simulate the existing watcher applying the desired Home mapping on its next tick.
sleep () {
  [ ! -f "$HH/watcher-stopped" ] || return 0
  case "$(home_bind_state)" in
    off) printf '{}\n' > "$REMOTE_BINDINGS" ;;
    dock) printf '{"773":{"action":"exec","command":"sh /var/lib/homehook/home.sh"}}\n' > "$REMOTE_BINDINGS" ;;
    *) return 1 ;;
  esac
}
sync () { :; }
case "$1" in
  binding-test) home_bind_state ;;''' + entry)

    def bindings(self, value):
        self.key.write_text(json.dumps({"773": value}))

    def call(self, *args, expect=0):
        out = subprocess.run(
            ["sh", self.script, *args], text=True, capture_output=True,
            env=dict(os.environ, HH=str(self.root), APPS=str(self.apps),
                     REMOTE_BINDINGS=str(self.key), LOG=str(self.root / "log")),
        )
        self.assertEqual(out.returncode, expect, out.stdout + out.stderr)
        return out.stdout.strip()

    def test_cycle_remembers_dock_and_releases_home_before_returning_to_lg(self):
        self.bindings(DOCK)
        inputs = self.root / "overlay-inputs-off"
        inputs.touch()
        self.call("home-button", "off")
        self.assertEqual(self.choice.read_text().strip(), "dock")
        self.assertTrue(self.dock_off.exists())
        self.call("home-button", "on", NATIVE)
        self.assertFalse(self.dock_off.exists())
        self.assertFalse(self.choice.exists())
        self.assertTrue(inputs.exists())
        self.assertEqual(json.loads(self.key.read_text())["773"], DOCK)
        self.assertEqual(self.events.read_text().splitlines(), ["lg", "lumen"])

    def test_dock_already_off_stays_off(self):
        self.dock_off.touch()
        self.call("home-button", "off")
        self.assertEqual(self.choice.read_text().strip(), "off")
        self.call("home-button", "on", NATIVE)
        self.assertTrue(self.dock_off.exists())

    def test_direct_lumen_mapping_released_without_an_overlay(self):
        (self.apps / OVERLAY).rmdir()
        self.bindings(DIRECT)
        self.call("home-button", "off")
        self.assertEqual(self.call("binding-test"), "off")
        self.call("home-button", "on", NATIVE)
        self.assertEqual(self.call("binding-test"), NATIVE)

    def test_custom_mapping_is_not_replaced_or_removed(self):
        custom = {"action": "launch", "id": "com.example.app"}
        self.bindings(custom)
        self.assertIn("assigned in Mahta", self.call("home-button", "off", expect=1))
        self.assertEqual(json.loads(self.key.read_text())["773"], custom)
        self.assertFalse(self.choice.exists())
        self.assertFalse(self.dock_off.exists())
        self.assertFalse(self.events.exists())

    def test_unreleased_dock_does_not_claim_lg_home(self):
        self.bindings(DOCK)
        (self.root / "watcher-stopped").touch()
        self.assertIn("Could not verify", self.call("home-button", "off", expect=1))
        self.assertFalse(self.events.exists())
        self.assertEqual(self.choice.read_text().strip(), "dock")

    def test_reports_if_home_returns_but_dock_binding_does_not(self):
        self.bindings(DOCK)
        self.call("home-button", "off")
        (self.root / "watcher-stopped").touch()
        self.assertIn("could not verify the Dock", self.call("home-button", "on", NATIVE, expect=1))
        self.assertEqual(self.choice.read_text().strip(), "dock")
        self.assertEqual(self.events.read_text().splitlines(), ["lg", "lumen"])

    def test_failed_lumen_home_does_not_enable_dock(self):
        self.bindings(DOCK)
        self.call("home-button", "off")
        (self.root / "fail-on").touch()
        self.call("home-button", "on", NATIVE, expect=1)
        self.assertTrue(self.dock_off.exists())
        self.assertEqual(self.choice.read_text().strip(), "dock")


if __name__ == "__main__":
    unittest.main()
