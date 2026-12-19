import importlib.util
import json
import subprocess
from unittest.mock import patch
from pathlib import Path
import tempfile
import unittest

path = Path(__file__).resolve().parents[1] / "tv" / "remote-keys.py"
spec = importlib.util.spec_from_file_location("mahta_keys", path)
keys = importlib.util.module_from_spec(spec)
spec.loader.exec_module(keys)


class RemoteKeysTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.config = Path(self.tmp.name) / "keybinds.json"
        self.backup = Path(self.tmp.name) / "backup.json"
        self.unrelated = {
            "362": {"action": "replace", "keycode": 11},
            "787": {"action": "launch", "id": "chosen.guide"},
            "1037": {"action": "launch", "id": "chosen.app"},
            "disable_scroll": True,
            "reload": "36",
        }

    def write(self, data):
        self.config.write_text(json.dumps(data))

    def read(self):
        return json.loads(self.config.read_bytes())

    def apply(self, gear=False, inputs=False, home="off"):
        keys.apply(self.config, self.backup, gear, inputs, home)

    def test_all_enabled_buttons_use_their_own_script_and_release_independently(self):
        self.write(self.unrelated)
        self.apply(True, True, "dock")
        expected = dict(self.unrelated, **{"139": keys.GEAR_BINDING, "241": keys.INPUT_BINDING, "773": keys.HOME_BINDING},
                        hold_bindings={"139": keys.GEAR_HOLD})
        self.assertEqual(self.read(), expected)
        self.assertEqual(list(self.read())[-1], "reload")
        self.apply(False, True, "dock")
        self.assertEqual(self.read(), dict(self.unrelated, **{"241": keys.INPUT_BINDING, "773": keys.HOME_BINDING}))
        self.apply()
        self.assertEqual(self.read(), self.unrelated)

    def test_without_overlay_home_still_calls_home_script(self):
        native = "com.fingers986.lumen.native"
        self.write(dict(self.unrelated, **{"773": {"action": "launch", "id": native}}))
        self.apply(home=native)
        self.assertEqual(self.read()["773"], keys.script("home", " direct " + native))
        self.apply()
        self.assertEqual(self.read(), self.unrelated)

    def test_manual_gear_hold_edit_is_left_intact(self):
        self.write(self.unrelated)
        self.apply(gear=True)
        manual = {"action": "launch", "id": "my.hold"}
        self.write(dict(self.read(), hold_bindings={"139": manual}))
        self.apply(gear=True)
        self.apply()
        self.assertEqual(self.read(), dict(self.unrelated, hold_bindings={"139": manual}))

    def test_resume_after_saving_gear_backup_but_before_assigning(self):
        self.write(self.unrelated)
        atomic = keys.atomic

        def fail_once(path, raw, expected):
            if path == self.config:
                raise OSError("interrupted before the key is assigned")
            return atomic(path, raw, expected)

        with patch.object(keys, "atomic", fail_once), self.assertRaises(OSError):
            self.apply(gear=True)
        self.assertTrue(self.backup.exists())
        self.assertEqual(self.read(), self.unrelated)
        self.apply(gear=True)
        self.assertEqual(self.read()["139"], keys.GEAR_BINDING)
        self.apply()
        self.assertEqual(self.read(), self.unrelated)

    def test_gear_adds_both_actions_and_restores_existing_holds(self):
        original = dict(self.unrelated, **{"139": dict(keys.GEAR_PRESS, hold_command="my prior command")},
                        hold_bindings={"139": {"action": "disable"}, "241": {"action": "disable"}})
        self.write(original)
        self.apply(gear=True)
        self.assertEqual(self.read()["139"], keys.GEAR_BINDING)
        self.assertEqual(self.read()["hold_bindings"]["139"], keys.GEAR_HOLD)
        self.assertEqual(self.read()["hold_bindings"]["241"], original["hold_bindings"]["241"])
        self.apply()
        self.assertEqual(self.read(), original)

    def test_gear_leaves_a_custom_press_and_hold_alone(self):
        original = dict(self.unrelated, **{"139": {"action": "disable"}},
                        hold_bindings={"139": {"action": "launch", "id": "my.hold"}})
        self.write(original)
        self.apply(gear=True)
        self.apply()
        self.assertEqual(self.read(), original)

    def test_gear_hold_script_launches_only_lg_all_settings(self):
        fake = Path(self.tmp.name) / "luna-send"
        log = Path(self.tmp.name) / "luna-calls"
        fake.write_text('#!/bin/sh\nprintf "%s\\n" "$3" "$4" >> "$GEAR_LOG"\n')
        fake.chmod(0o755)
        import os
        subprocess.run(["sh", path.with_name("gear.sh"), "hold"], check=True,
                       env=dict(os.environ, PATH=f"{self.tmp.name}:{os.environ['PATH']}", GEAR_LOG=str(log)))
        uri, payload = log.read_text().splitlines()
        self.assertEqual(uri, "luna://com.webos.applicationManager/launch")
        self.assertEqual(json.loads(payload), {"id": "com.palm.app.settings"})

    def test_invalid_files_are_left_intact(self):
        self.config.write_text("{invalid")
        with self.assertRaises(ValueError):
            self.apply(gear=True)
        self.assertEqual(self.config.read_text(), "{invalid")
        self.write(self.unrelated)
        self.backup.write_text('{"unexpected":123}')
        with self.assertRaises(ValueError):
            self.apply(gear=True)
        self.assertEqual(self.read(), self.unrelated)

    def test_mahta_reloads_even_if_serialized_length_would_match(self):
        base = keys.encode_bindings(self.unrelated, None)
        different = keys.encode_bindings(self.unrelated, base)
        self.assertNotEqual(len(base), len(different))
        self.assertEqual(json.loads(different), self.unrelated)


if __name__ == "__main__":
    unittest.main()
