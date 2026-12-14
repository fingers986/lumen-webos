"""Own just Settings and Home while their Lumen shortcuts are enabled."""
import json
import os
from pathlib import Path
import re
import sys
import tempfile

TARGETS = {
    "139": {"action": "launch", "id": "com.fingers986.lumen.shortcut.settings"},
    "773": {"action": "launch", "id": "com.fingers986.lumen.shortcut.home"},
}
LEGACY = {
    "139": {"action": "exec", "command": "sh /var/lib/homehook/gear.sh"},
    "773": {"action": "exec", "command": "sh /var/lib/homehook/home.sh"},
}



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


def backup_of(key, value):
    # Do not restore an older Lumen binding for a feature the user just turned off.
    return None if value == LEGACY[key] else value


def reconcile(config, ownership, enabled):
    want = dict(config)
    acquired = dict(ownership)
    settled = dict(ownership)
    for key, target in TARGETS.items():
        current = config.get(key)
        if key in enabled:
            if key not in ownership:
                backup = backup_of(key, current)
                acquired[key] = {"previous": None if current == target else backup,
                                 "pending": True, "original": current}
                want[key] = target
            elif ownership[key].get("pending") and current == ownership[key]["original"]:
                # Complete an interrupted write only if nobody else edited this key.
                want[key] = target
            if key in acquired:
                settled[key] = {"previous": acquired[key]["previous"]}
        elif key in ownership:
            if current == target:
                previous = ownership[key]["previous"]
                if previous is None:
                    want.pop(key, None)
                else:
                    want[key] = previous
            settled.pop(key)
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


def apply(config_path, state_path, enabled):
    raw, config = read(config_path)
    state_raw, state = read(state_path)
    for key, entry in state.items():
        if key not in TARGETS or not isinstance(entry, dict) or "previous" not in entry:
            raise ValueError("invalid Lumen shortcut backup; left bindings unchanged")
        if entry.get("pending") and "original" not in entry:
            raise ValueError("invalid pending Lumen shortcut backup")
    want, acquired, settled = reconcile(config, state, enabled)
    # Save earlier bindings before claiming a key, and keep them until after
    # releasing it. Never touch an unrelated key or an intervening user edit.
    if acquired != state:
        state_raw = write_state(state_path, acquired, state_raw)
    if want != config:
        atomic(config_path, encode_bindings(want, raw), raw)
    if settled != acquired:
        write_state(state_path, settled, state_raw)
    if not settled and state_path.exists():
        state_path.unlink()


if __name__ == "__main__":
    if len(sys.argv) != 5 or any(value not in ("0", "1") for value in sys.argv[3:]):
        sys.exit("usage: mahta-keys.py keybinds backup have-quick(0|1) have-dock(0|1)")
    requested = {k for k, flag in zip(TARGETS, sys.argv[3:]) if flag == "1"}
    try:
        apply(Path(sys.argv[1]), Path(sys.argv[2]), requested)
    except (OSError, ValueError) as error:
        sys.exit("Lumen Mahta shortcuts: " + str(error))
