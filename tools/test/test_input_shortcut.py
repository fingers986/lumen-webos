"""Exercise the real keybind and foreground-router entry points with fake TV state."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

TV = Path(__file__).resolve().parents[1] / "tv"
NATIVE = "com.fingers986.lumen.native"
OVERLAY = NATIVE + ".overlay"


class InputShortcutTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def bind(self, enabled):
        subprocess.run(["python3", TV / "remote-keys.py", self.root / "keys.json",
                        self.root / "gear-backup.json", "0", str(int(enabled)), "off"], check=True)
        return json.loads((self.root / "keys.json").read_text())

    def test_binding_preserves_existing_custom_action_and_other_buttons(self):
        path = self.root / "keys.json"
        custom = {"139": {"action": "launch", "id": "settings"},
                  "241": {"action": "exec", "command": "custom", "hold_command": "held"}}
        path.write_text(json.dumps(custom))
        self.assertEqual(self.bind(True), custom)
        self.assertEqual(self.bind(False), custom)

    def test_binding_is_added_and_removed_only_when_owned_by_lumen(self):
        path = self.root / "keys.json"
        initial = {"139": {"action": "launch", "id": "settings"}, "reload": True}
        path.write_text(json.dumps(initial))
        bindings = self.bind(True)
        self.assertEqual(bindings["241"], {"action": "exec", "command": "sh /var/lib/homehook/input.sh"})
        self.assertEqual(bindings["139"], initial["139"])
        self.assertEqual(self.bind(False), initial)

    def route(self, foreground, overlay, *, quick_off=False, inputs_off=False):
        apps = self.root / "apps"
        if overlay:
            (apps / OVERLAY).mkdir(parents=True)
            (apps / OVERLAY / "appinfo.json").touch()
        if quick_off:
            (self.root / "overlay-quick-off").touch()
        if inputs_off:
            (self.root / "overlay-inputs-off").touch()
        launcher = self.root / "luna-send"
        launcher.write_text(
            '#!/bin/sh\n'
            'case "$3" in */getForegroundAppInfo) printf \'{"appId": "%s"}\\n\' "$FORE";;\n'
            '*/launch) printf \'%s\\n\' "$4" >> "$LOG";; *) exit 2;; esac\n'
        )
        launcher.chmod(0o755)
        log = self.root / "launches"
        script = (TV / "input.sh").read_text().replace(
            "/media/developer/apps/usr/palm/applications", str(apps)).replace(
            "/var/lib/homehook/", str(self.root) + "/")
        subprocess.run(["sh", "-s"], input=script, text=True, check=True,
                       env=dict(os.environ, PATH=f"{self.root}:{os.environ['PATH']}", FORE=foreground, LOG=str(log)))
        return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []

    def test_home_routes_to_native_even_without_overlay(self):
        self.assertEqual(self.route(NATIVE, False),
                         [{"id": NATIVE, "params": {"view": "inputs"}}])

    def test_other_apps_route_to_overlay_without_foregrounding_home(self):
        self.assertEqual(self.route("com.webos.app.hdmi1", True),
                         [{"id": OVERLAY, "params": {"mode": "inputs"}}])

    def test_no_overlay_keeps_home_out_of_other_apps(self):
        self.assertEqual(self.route("com.webos.app.hdmi1", False), [])

    def test_overlay_inputs_still_launch_when_quick_settings_is_off(self):
        self.assertEqual(self.route("com.webos.app.hdmi1", True, quick_off=True),
                         [{"id": OVERLAY, "params": {"mode": "inputs"}}])

    def test_input_off_leaves_other_apps_to_lg(self):
        self.assertEqual(self.route("com.webos.app.hdmi1", True, inputs_off=True), [])

    def test_input_off_leaves_native_to_lg_too(self):
        self.assertEqual(self.route(NATIVE, True, inputs_off=True), [])

    def test_watcher_ignores_the_quick_flag_and_tracks_its_own_flag(self):
        src = (TV / "watch.sh").read_text()
        fn = src.split("\ninput_bind_state() {", 1)[1].split("\n}\n", 1)[0]
        body = """
APPS="$1/apps"
PRIMARY=com.fingers986.lumen.native
OVERLAY=$PRIMARY.overlay
INPUT="$1/input.sh"
OVERLAY_OFF="$1/overlay"
mkdir -p "$APPS/$OVERLAY"
touch "$INPUT" "$APPS/$OVERLAY/appinfo.json" "$OVERLAY_OFF-quick-off"
QUICK=none
""" + "input_bind_state() {" + fn + "\n}\n" + """
input_bind_state com.webos.app.hdmi1
touch "$OVERLAY_OFF-inputs-off"
input_bind_state com.webos.app.hdmi1
input_bind_state "$PRIMARY"
rm "$OVERLAY_OFF-inputs-off" "$APPS/$OVERLAY/appinfo.json"
input_bind_state com.webos.app.hdmi1
input_bind_state "$PRIMARY"
"""
        result = subprocess.run(["sh", "-s", "--", str(self.root)], input=body, text=True,
                                capture_output=True, check=True)
        self.assertEqual(result.stdout, "10001")


if __name__ == "__main__":
    unittest.main()
