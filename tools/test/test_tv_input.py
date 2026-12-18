"""Exercise the Settings command against a fake EIM with real shell/JSON parsing."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SETUP = Path(__file__).resolve().parents[1] / "tv" / "home-setup.sh"
APP = "com.fingers986.lumen.native"
LEGACY = "com.samrenfrew.lumen.native"


class TvInputTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.apps = self.root / "apps"
        self.hh = self.root / "homehook"
        self.hh.mkdir()
        (self.apps / APP).mkdir(parents=True)
        self.appinfo = self.apps / APP / "appinfo.json"
        self.appinfo.write_text(json.dumps({"id": APP, "supportGIP": True}))
        self.override = self.root / "bootd.json"
        self.fake = self.root / "luna"
        self.fake.write_text("""#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path(os.environ["TEST_ROOT"])
with (root / "calls").open("a") as log:
    log.write(json.dumps(sys.argv[3:]) + "\\n")
device = {"appId": "com.fingers986.lumen.native", "id": "MVPD_IP-com.fingers986.lumen.native"}
if sys.argv[3].endswith("/getAllInputStatus"):
    if os.environ.get("BAD_STATUS") == "1":
        print('{"returnValue":true,"devices":null}')
    else:
        devices = [device] if (root / "registered").exists() else [{"appId":"com.webos.app.hdmi3"}]
        if (root / "old-registered").exists():
            devices.append({"appId": "com.samrenfrew.lumen.native", "id": "MVPD_IP-com.samrenfrew.lumen.native"})
        print(json.dumps({"returnValue": True, "devices": devices}))
elif sys.argv[3].endswith("/getSystemSettings"):
    print(json.dumps({"returnValue": True, "settings":{"defaultApps":{"home":"com.webos.app.home"}}}))
elif sys.argv[3].endswith("/addDevice"):
    if os.environ.get("REFUSE") == "1":
        print('{"returnValue":false}')
    else:
        if os.environ.get("HIDE_NEW") != "1":
            (root / "registered").touch()
        print('{"returnValue":true}')
elif sys.argv[3].endswith("/deleteDevice"):
    if os.environ.get("REFUSE") == "1":
        print('{"returnValue":false}')
    else:
        requested = json.loads(sys.argv[4])["appId"]
        flag = "old-registered" if requested == "com.samrenfrew.lumen.native" else "registered"
        if os.environ.get("KEEP_OLD") != "1":
            (root / flag).unlink(missing_ok=True)
        print('{"returnValue":true}')
else:
    sys.exit(71)
""")
        self.fake.chmod(0o755)

    def _run(self, *mode, **extra):
        env = dict(os.environ, HH=str(self.hh), APPS=str(self.apps), OVERRIDE=str(self.override),
                   LOG=str(self.root / "setup.log"), LUNA=str(self.fake), TEST_ROOT=str(self.root), **extra)
        log = self.root / "calls"
        log.unlink(missing_ok=True)
        p = subprocess.run(["sh", str(SETUP), *(mode or ("tv-input", "on"))],
                           env=env, text=True, capture_output=True, timeout=10)
        calls = [(u.rsplit("/", 1)[-1], json.loads(arg)) for u, arg in map(json.loads, log.read_text().splitlines())] if log.exists() else []
        return p, calls

    def set_override(self, owned=True):
        self.override.write_text('{"test":1}')
        if owned:
            (self.hh / "bootd-override.md5").write_text(hashlib.md5(self.override.read_bytes()).hexdigest())

    def test_script_migration_never_changes_the_input_inventory(self):
        (self.root / "old-registered").touch()
        (self.apps / LEGACY).mkdir()
        (self.apps / LEGACY / "appinfo.json").write_text("{}")
        self.set_override(owned=False)
        p, calls = self._run("migrate-id")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertFalse(any(n in ("getAllInputStatus", "addDevice", "deleteDevice") for n, _ in calls))
        self.assertTrue((self.root / "old-registered").exists())
        self.assertFalse((self.root / "registered").exists())
        self.assertTrue((self.apps / LEGACY / "appinfo.json").exists())
        self.assertEqual(self.override.read_text(), '{"test":1}')

    def test_migration_requires_new_overlay_when_needed(self):
        retired = self.apps / (LEGACY + ".overlay")
        retired.mkdir()
        (retired / "appinfo.json").write_text("{}")
        p, calls = self._run("migrate-id")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("Install the new Lumen Overlay", p.stdout)
        self.assertEqual(calls, [])

    def test_migration_switches_only_legacy_routes_and_keeps_foreign_power_on(self):
        source = SETUP.read_text().split('\ncase "$1" in\n  check)', 1)[0]
        # Source production functions and replace their TV calls with local fakes.
        harness = source + r"""
installed () { [ "$1" = "$NATIVE" ] || [ "$1" = "$LEGACY_NATIVE" ]; }
lumen_input_status () { echo absent; }
home_now () { echo "$TEST_HOME"; }
native_on () { printf 'home=%s\n' "$1"; }
ours () { [ "$TEST_BOOT_OURS" = 1 ]; }
override_app () { echo "$TEST_BOOT"; }
power_on () { printf 'boot=%s\n' "$1"; }
migrate_identity
"""
        for home, boot, owned, expected in (
            (LEGACY, LEGACY, "1", [f"home={APP}", f"boot={APP}"]),
            ("com.webos.app.home", LEGACY, "0", []),
            (APP, APP, "1", []),
        ):
            with self.subTest(home=home, boot=boot, owned=owned):
                p = subprocess.run(["sh", "-c", harness], text=True, capture_output=True, timeout=5,
                    env=dict(os.environ, HH=str(self.hh), APPS=str(self.apps), TEST_HOME=home,
                             TEST_BOOT=boot, TEST_BOOT_OURS=owned))
                self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
                self.assertEqual(p.stdout.splitlines(), expected)

    def test_enabling_adds_only_native_and_checks_the_result(self):
        self.set_override(owned=False)
        p, calls = self._run()
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual([n for n, _ in calls], ["getAllInputStatus", "addDevice", "getAllInputStatus"])
        self.assertEqual(calls[1][1], {"appId": APP, "pigImage": "", "mvpdIcon": "", "label": "Home", "description": "Lumen Home"})
        self.assertTrue(self.override.exists())
        self.assertIn("Lumen was added", p.stdout)

    def test_disabling_removes_only_lumens_entry_and_checks_the_result(self):
        (self.root / "registered").touch()
        self.set_override()
        p, calls = self._run("tv-input", "off")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual(calls, [("getAllInputStatus", {}), ("deleteDevice", {"appId": APP}), ("getAllInputStatus", {})])
        self.assertTrue(self.override.exists())
        self.assertIn("Lumen was removed", p.stdout)

    def test_repeated_on_or_off_only_reads_the_inventory(self):
        for mode, present in [("on", True), ("off", False)]:
            with self.subTest(mode=mode):
                flag = self.root / "registered"
                if present:
                    flag.touch()
                else:
                    flag.unlink(missing_ok=True)
                p, calls = self._run("tv-input", mode)
                self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
                self.assertEqual(calls, [("getAllInputStatus", {})])

    def test_rejected_or_unverified_add_and_remove_report_failure(self):
        for mode, key in [("on", "REFUSE"), ("on", "HIDE_NEW"), ("off", "REFUSE"), ("off", "KEEP_OLD")]:
            with self.subTest(mode=mode, key=key):
                if mode == "off":
                    (self.root / "registered").touch()
                p, _ = self._run("tv-input", mode, **{key: "1"})
                self.assertNotEqual(p.returncode, 0)
                self.assertTrue("Could not" in p.stdout or "refused" in p.stdout)

    def test_unreadable_inventory_or_missing_gip_never_writes_to_eim(self):
        p, calls = self._run(BAD_STATUS="1")
        self.assertNotEqual(p.returncode, 0)
        self.assertEqual(calls, [("getAllInputStatus", {})])
        self.appinfo.write_text(json.dumps({"id": APP, "supportGIP": False}))
        p, calls = self._run()
        self.assertNotEqual(p.returncode, 0)
        self.assertEqual(calls, [("getAllInputStatus", {})])

    def test_last_input_never_adds_or_removes_any_source(self):
        self.set_override()
        (self.root / "registered").touch()
        p, calls = self._run("power-on", "off")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertEqual(calls, [])
        self.assertFalse(self.override.exists())
        self.assertTrue((self.root / "registered").exists())


if __name__ == "__main__":
    unittest.main()
