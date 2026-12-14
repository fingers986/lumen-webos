import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

path = Path(__file__).resolve().parents[1] / "tv" / "mahta-keys.py"
spec = importlib.util.spec_from_file_location("mahta_keys", path)
keys = importlib.util.module_from_spec(spec)
spec.loader.exec_module(keys)


class MahtaShortcutTest(unittest.TestCase):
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

    def apply(self, *desired):
        keys.apply(self.config, self.backup, set(desired))

    def test_only_two_keys_are_owned_and_each_can_be_restored(self):
        manual_home = {"action": "launch", "id": "chosen.home"}
        original = dict(self.unrelated, **{"139": keys.LEGACY["139"], "773": manual_home})
        self.write(original)
        self.apply("139", "773")
        self.assertEqual(self.read(), dict(self.unrelated, **keys.TARGETS))
        self.assertEqual(list(self.read())[-1], "reload")
        before = self.config.read_bytes()
        self.apply("139", "773")
        self.assertEqual(self.config.read_bytes(), before)
        self.apply("773")
        self.assertEqual(self.read(), dict(self.unrelated, **{"773": keys.TARGETS["773"]}))
        self.apply()
        self.assertEqual(self.read(), dict(self.unrelated, **{"773": manual_home}))
        self.assertFalse(self.backup.exists())

    def test_both_original_manual_mappings_are_preserved(self):
        original = dict(self.unrelated, **{
            "139": {"action": "replace", "keycode": 4},
            "773": {"action": "launch", "id": "com.samrenfrew.lumen.native"},
        })
        self.write(original)
        self.apply("139", "773")
        self.apply()
        self.assertEqual(self.read(), original)

    def test_manual_remap_after_enable_is_not_overwritten(self):
        self.write(self.unrelated)
        self.apply("139")
        data = self.read()
        data["139"] = {"action": "launch", "id": "personal.setting"}
        data["362"] = {"action": "disable"}
        self.write(data)
        self.apply("139", "773")
        self.assertEqual(self.read()["139"], data["139"])
        self.apply()
        self.assertEqual(self.read(), data)
        self.assertFalse(self.backup.exists())

    def test_turning_off_does_not_remove_a_mapping_never_owned(self):
        original = dict(self.unrelated, **keys.TARGETS)
        self.write(original)
        self.apply()
        self.assertEqual(self.read(), original)

    def test_interrupt_between_backup_and_assign_can_resume_and_restore(self):
        orig = dict(self.unrelated, **{"139": {"action": "disable"}})
        self.write(orig)
        _, acquired, _ = keys.reconcile(orig, {}, {"139"})
        self.backup.write_text(json.dumps(acquired))
        self.apply("139")
        self.assertEqual(self.read()["139"], keys.TARGETS["139"])
        self.apply()
        self.assertEqual(self.read(), orig)

    def test_invalid_files_are_left_intact(self):
        self.config.write_text("{invalid")
        with self.assertRaises(ValueError):
            self.apply("139")
        self.assertEqual(self.config.read_text(), "{invalid")
        self.write(self.unrelated)
        self.backup.write_text('{"unexpected":123}')
        with self.assertRaises(ValueError):
            self.apply("139")
        self.assertEqual(self.read(), self.unrelated)

    def test_mahta_reloads_even_if_serialized_length_would_match(self):
        base = keys.encode_bindings(self.unrelated, None)
        different = keys.encode_bindings(self.unrelated, base)
        self.assertNotEqual(len(base), len(different))
        self.assertEqual(json.loads(different), self.unrelated)


if __name__ == "__main__":
    unittest.main()
