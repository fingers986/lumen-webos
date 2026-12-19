"""Manage Lumen remote bindings, preserving any Press explicitly borrowed from Mahta."""
import fcntl
import json
import os
from pathlib import Path
import re
import sys
import tempfile

GEAR_KEY = "139"
INPUT_KEY = "241"
HOME_KEY = "773"
GEAR_HOLD_STATE = "139-hold"


def script(name, args=""):
    return {"action": "exec", "command": "sh /var/lib/homehook/" + name + ".sh" + args}


GEAR_PRESS = script("gear")
GEAR_HOLD = script("gear", " hold")
GEAR_BINDING = dict(GEAR_PRESS, hold_command=GEAR_HOLD["command"])
INPUT_BINDING = script("input")
HOME_BINDING = script("home")
HOME_IDS = {
    "com.fingers986.lumen.native", "com.samrenfrew.lumen.native",
    "com.samrenfrew.lumen", "com.samrenfrew.lumen.dev",
    "com.ammar027.lumen", "com.ammar027.lumen.dev",
}
DIRECT_HOME_BINDINGS = [script("home", " direct " + app) for app in HOME_IDS]


def read(path):
    try:
        raw = path.read_bytes()
    except FileNotFoundError:
        return None, {}
    data = json.loads(raw)
    if not isinstance(data, dict):
        raise ValueError("expected a JSON object: " + path.name)
    return raw, data


def atomic(path, raw, expected):
    fd, name = tempfile.mkstemp(prefix="." + path.name + "-", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as handle:
            if path.exists():
                st = path.stat()
                os.fchmod(handle.fileno(), st.st_mode & 0o777)
                if os.geteuid() == 0:
                    os.fchown(handle.fileno(), st.st_uid, st.st_gid)
            handle.write(raw)
            handle.flush()
            os.fsync(handle.fileno())
        current = path.read_bytes() if path.exists() else None
        if current != expected:
            raise ValueError("another editor changed " + path.name + "; will retry")
        os.replace(name, path)
    finally:
        if os.path.exists(name):
            os.unlink(name)


def plan_gear_hold(config, want, ownership, acquired, settled, active):
    target = GEAR_HOLD
    if not active and GEAR_HOLD_STATE not in ownership:
        return
    holds = config.get("hold_bindings", {})
    if not isinstance(holds, dict):
        raise ValueError("invalid hold_bindings; left bindings unchanged")
    new_holds = dict(holds)
    old = holds.get(GEAR_KEY)
    saved = ownership.get(GEAR_HOLD_STATE)
    if active and saved is None:
        saved = {"previous": None if old == target else old, "assigned": target,
                 "original": old, "pending": True}
        acquired[GEAR_HOLD_STATE] = saved
        new_holds[GEAR_KEY] = target
    elif active and saved.get("pending") and old == saved["original"]:
        new_holds[GEAR_KEY] = saved["assigned"]
    if active:
        settled[GEAR_HOLD_STATE] = {"previous": saved["previous"], "assigned": saved["assigned"]}
    elif saved is not None:
        if old == saved["assigned"]:
            prior = saved["previous"]
            if prior is None:
                new_holds.pop(GEAR_KEY, None)
            else:
                new_holds[GEAR_KEY] = prior
        settled.pop(GEAR_HOLD_STATE, None)
    if new_holds != holds:
        if new_holds:
            want["hold_bindings"] = new_holds
        else:
            want.pop("hold_bindings", None)


def plan_gear(config, state, enabled):
    want, acquired, settled = dict(config), dict(state), dict(state)
    press = config.get(GEAR_KEY)
    owned = (isinstance(press, dict) and press.get("action") == "exec"
             and press.get("command") == GEAR_PRESS["command"])
    saved = state.get(GEAR_KEY)
    if enabled and saved is None and (GEAR_KEY not in config or owned):
        previous = None if press in (GEAR_PRESS, GEAR_BINDING) else press
        saved = {"previous": previous, "original": press, "pending": True}
        acquired[GEAR_KEY] = saved
        want[GEAR_KEY] = GEAR_BINDING
    elif enabled and saved is not None and saved.get("pending") and press == saved["original"]:
        want[GEAR_KEY] = GEAR_BINDING
    if saved is not None:
        if enabled:
            settled[GEAR_KEY] = {"previous": saved["previous"]}
        else:
            if press == GEAR_BINDING:
                if saved["previous"] is None:
                    want.pop(GEAR_KEY, None)
                else:
                    want[GEAR_KEY] = saved["previous"]
            settled.pop(GEAR_KEY, None)
    elif not enabled and press in (GEAR_PRESS, GEAR_BINDING):
        want.pop(GEAR_KEY, None)
    active = enabled and want.get(GEAR_KEY) == GEAR_BINDING
    plan_gear_hold(config, want, state, acquired, settled, active)
    return want, acquired, settled


def encode_bindings(bindings, old_raw):
    # Match Mahta's writer: put numeric buttons ahead of flags and the reload
    # marker. Otherwise older Mahta builds may mistake that marker for a button.
    ordered = {key: bindings[key] for key in sorted(
        (key for key in bindings if re.fullmatch(r"[0-9]+", key)), key=int)}
    ordered.update((k, v) for k, v in bindings.items() if k not in ordered and k != "reload")
    if "reload" in bindings:
        ordered["reload"] = bindings["reload"]
    raw = (json.dumps(ordered, indent=4) + "\n").encode()
    # Mahta checks file size before rereading. Force a new size, without changing
    # the user's reload marker or other values, even for equal-length edits.
    if old_raw is not None and len(raw) == len(old_raw):
        raw += b"\n"
    return raw


def write_state(state_path, state, raw):
    data = (json.dumps(state) + "\n").encode()
    atomic(state_path, data, raw)
    return data


def input_press(entry):
    if not isinstance(entry, dict):
        return entry
    press = {k: v for k, v in entry.items() if not k.startswith("hold_")}
    return press or None


def set_input_press(want, row, press):
    # Mahta has a separate Hold map. Older releases can also keep a hold
    # command inside the Press row; carry those fields through verbatim.
    hold = {k: v for k, v in row.items() if k.startswith("hold_")} if isinstance(row, dict) else {}
    if hold:
        if press is not None and not isinstance(press, dict):
            raise ValueError("cannot combine the saved Input Press with its current Hold")
        want[INPUT_KEY] = dict(press or {}, **hold)
    elif press is None:
        want.pop(INPUT_KEY, None)
    else:
        want[INPUT_KEY] = press


def plan_input(config, state, want, acquired, settled, mode):
    row = config.get(INPUT_KEY)
    current = input_press(row)
    saved = state.get(INPUT_KEY)
    if mode in ("enable", "1"):
        # Boot and foreground changes never take over a custom shortcut.
        # The settings click "enable" may do so, saving exactly that Press.
        if mode == "enable" or saved is None and current is None:
            prior = saved["previous"] if saved is not None and current == INPUT_BINDING else current
            if prior == INPUT_BINDING:
                prior = None
            saved = {"previous": prior, "pending": True, "original": current}
            acquired[INPUT_KEY] = saved
        if saved is not None and (current == INPUT_BINDING or
                saved.get("pending") and current == saved["original"] or
                saved.get("parked") and current == saved["previous"]):
            set_input_press(want, row, INPUT_BINDING)
            settled[INPUT_KEY] = {"previous": saved["previous"]}
        return

    if current == INPUT_BINDING:
        set_input_press(want, row, saved["previous"] if saved is not None else None)
    if mode == "0":
        settled.pop(INPUT_KEY, None)
    elif saved is not None and (current == INPUT_BINDING
            or (saved.get("parked") or saved.get("pending")) and current == saved["previous"]):
        # Without Overlay, give the old key back outside Lumen, without
        # forgetting the explicitly enabled binding for the next return.
        settled[INPUT_KEY] = {"previous": saved["previous"], "parked": True}


def plan_keys(config, state, gear, inputs, home):
    if gear is None:
        want, acquired, settled = dict(config), dict(state), dict(state)
    else:
        want, acquired, settled = plan_gear(config, state, gear)
    plan_input(config, state, want, acquired, settled, inputs)
    if home is None:
        return want, acquired, settled

    prior_home = config.get(HOME_KEY)
    plain_launch = (isinstance(prior_home, dict) and set(prior_home) == {"action", "id"}
                    and prior_home["action"] == "launch" and isinstance(prior_home["id"], str)
                    and prior_home["id"] in HOME_IDS)
    if HOME_KEY not in config or prior_home in [HOME_BINDING, *DIRECT_HOME_BINDINGS] or plain_launch:
        if home == "dock":
            want[HOME_KEY] = HOME_BINDING
        elif home in HOME_IDS:
            want[HOME_KEY] = script("home", " direct " + home)
        else:
            want.pop(HOME_KEY, None)
    return want, acquired, settled


def apply(config_path, state_path, gear, inputs, home, flag=None):
    # Settings and the foreground watcher share the same state directory.
    # Serialize the read/write pair without introducing a new state file.
    lock = os.open(state_path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX)
        apply_locked(config_path, state_path, gear, inputs, home, flag)
    finally:
        os.close(lock)


def apply_locked(config_path, state_path, gear, inputs, home, flag):
    raw, config = read(config_path)
    state_raw, state = read(state_path)
    for key, entry in state.items():
        if key not in (GEAR_KEY, GEAR_HOLD_STATE, INPUT_KEY) or not isinstance(entry, dict) or "previous" not in entry:
            raise ValueError("invalid Lumen remote binding state; left bindings unchanged")
        if key == GEAR_HOLD_STATE and entry.get("assigned") != GEAR_HOLD:
            raise ValueError("invalid Lumen Gear Hold state; left bindings unchanged")
        if entry.get("pending") and "original" not in entry:
            raise ValueError("invalid pending Lumen remote binding state")
    if isinstance(inputs, bool):
        inputs = "1" if inputs else "0"
    explicit = gear is None
    if explicit and inputs == "enable" and config.get("enable_commands") not in (True, 1):
        raise ValueError("In Mahta > Remote, turn on Enable Run command shortcuts.")
    if not explicit and flag is not None and flag.is_file():
        inputs = "0"
    want, acquired, settled = plan_keys(config, state, gear, inputs, home)
    if acquired != state:
        state_raw = write_state(state_path, acquired, state_raw)
    if want != config:
        atomic(config_path, encode_bindings(want, raw), raw)
    if settled != acquired:
        write_state(state_path, settled, state_raw)
    if not settled and state_path.exists():
        state_path.unlink()
    if explicit and flag is not None:
        if inputs == "enable":
            try:
                flag.unlink()
            except FileNotFoundError:
                pass
        else:
            flag.touch()


if __name__ == "__main__":
    args = sys.argv[1:]
    try:
        if len(args) == 5 and args[2] == "input" and args[3] in ("on", "off"):
            apply(Path(args[0]), Path(args[1]), None, "enable" if args[3] == "on" else "0", None, Path(args[4]))
        elif (len(args) in (5, 6) and args[2] in ("0", "1") and args[3] in ("0", "1", "park")
                and args[4] in HOME_IDS | {"dock", "off"}):
            apply(Path(args[0]), Path(args[1]), args[2] == "1", args[3], args[4],
                  Path(args[5]) if len(args) == 6 else None)
        else:
            sys.exit("usage: remote-keys.py keybinds state gear(0|1) inputs(0|1|park) home(dock|off|app-id) [input-off-flag], or keybinds state input on|off input-off-flag")
    except (OSError, ValueError) as error:
        sys.exit("Lumen remote bindings: " + str(error))
