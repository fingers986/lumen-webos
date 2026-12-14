"""Run the real watcher decision with fake power, foreground and launch events."""
from pathlib import Path
import subprocess
import tempfile
import unittest

WATCH = Path(__file__).resolve().parents[1] / "tv" / "watch.sh"


def definition(source, name):
    start = source.index("\n" + name + "() {")
    end = source.index("\n}\n", start)
    return source[start:end + 3]


class WakeFollowTest(unittest.TestCase):
    def run_case(self, body):
        source = WATCH.read_text()
        with tempfile.TemporaryDirectory() as tmp:
            script = """
WAKE_LOG="$1/wake.log"
MANUAL_OPEN="$1/manual-open"
manual_other=0
allow=1
now=101
wake_epoch=100
wakeuntil=130
pwstate=Active
app=com.webos.app.hdmi3
front=''
LGHOME=com.webos.app.home
APPS_HOME=/a-test-mount
mounted=0
wake_wanted() { [ "$allow" = 1 ]; }
opened_by_hand() { [ "$manual_other" = 1 ]; }
wake_open() { printf 'launch over %s\\n' "$1"; }
grep() { [ "$mounted" = 1 ]; }
check_end() { [ "$wakeuntil" = "$1" ] || exit 41; }
""" + definition(source, "opened_from_lumen") + definition(source, "wake_follow") + body
            out = subprocess.run(["sh", "-s", tmp], input=script, text=True, capture_output=True)
            self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
            return out.stdout.splitlines()

    def test_home_seen_once_then_immediate_hdmi_never_reopens_home(self):
        calls = self.run_case("""
front=com.samrenfrew.lumen.native
app=$front
wake_follow
check_end 0
now=102
front=''
app=com.webos.app.hdmi3
wake_follow
check_end 0
""")
        self.assertEqual(calls, [])

    def test_manual_selection_before_foreground_has_changed_ends_wake(self):
        calls = self.run_case("""
printf '101 com.webos.app.hdmi1\\n' > "$MANUAL_OPEN"
app=com.webos.app.hdmi3
wake_follow
check_end 0
now=115
rm "$MANUAL_OPEN"
wake_follow
check_end 0
""")
        self.assertEqual(calls, [])

    def test_app_started_elsewhere_ends_wake_if_recognized(self):
        calls = self.run_case("""
manual_other=1
app=com.example.player
wake_follow
check_end 0
manual_other=0
app=com.webos.app.hdmi3
wake_follow
""")
        self.assertEqual(calls, [])

    def test_no_home_yet_keeps_the_fallback(self):
        calls = self.run_case("""
wake_follow
check_end 130
now=103
wake_follow
check_end 130
""")
        self.assertEqual(calls, ["launch over com.webos.app.hdmi3"] * 2)

    def test_old_selection_sample_does_not_suppress_new_wake(self):
        calls = self.run_case("""
printf '99 com.webos.app.hdmi3\\n' > "$MANUAL_OPEN"
wake_follow
check_end 130
""")
        self.assertEqual(calls, ["launch over com.webos.app.hdmi3"])

    def test_last_input_standby_and_expired_wake_do_not_launch(self):
        calls = self.run_case("""
allow=0
wake_follow
allow=1
pwstate=Standby
wake_follow
pwstate=Active
now=130
wake_follow
""")
        self.assertEqual(calls, [])

    def test_mounted_lg_home_standin_gets_to_open_lumen_itself(self):
        calls = self.run_case("""
app=$LGHOME
mounted=1
wake_follow
check_end 130
mounted=0
wake_follow
""")
        self.assertEqual(calls, ["launch over com.webos.app.home"])

    def test_a_new_wake_can_open_home_again(self):
        calls = self.run_case("""
front=com.samrenfrew.lumen.native
wake_follow
check_end 0
now=200
wake_epoch=200
wakeuntil=230
front=''
wake_follow
check_end 230
""")
        self.assertEqual(calls, ["launch over com.webos.app.hdmi3"])


if __name__ == "__main__":
    unittest.main()
