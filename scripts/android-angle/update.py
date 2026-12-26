#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Install or restore the tested ANGLE set in a stopped Android 13 ARM64 store."""
import argparse
import fcntl
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

CLI = os.environ.get("TRAMES_CLI", "trames-dev")
EGL = "/vendor/lib64/egl/"
FILES = ("libEGL_angle.so", "libGLESv1_CM_angle.so", "libGLESv2_angle.so")
VENDOR = (
    "ead2311fb45f448f3148416423fb8f66da0b1b435e476fd93a270a9e968e8ae5",
    "c9a393625fa02cc2764134b4e1f79ee2ee637827a4f3f92f4b24c4f8cf84e7f7",
    "f54b21bb9603822b756aa758bd340c6d5f64d1bb92079ab98fab72bb25839ffa",
)
SDK = (
    "244fa6f8fb33081298df4bcf878d3fa33ce90c10d8fbff0c3f2f03a22c1a1411",
    "dd04872172f684692009ebef5213465354bd2f2fbdd4acab9ed58d4fdf48efc9",
    "b95da08d0dc11ffc2cd56685a17a9cdd45ae7113b07e04b504693476eb72d693",
)


def environment(name, locked=False):
    rows = json.loads(subprocess.check_output([CLI, "env", "list", "--json"]))
    row = next((r for r in rows if r["name"] == name), None)
    if not row or (not locked and row["state"] != "stopped") or row["config"]["boot"]["mode"] != "android":
        raise SystemExit("Select a stopped Android environment")
    return Path(row["path"])


def checked(data, expected, name):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"Unexpected ANGLE build for {name}")
    return data


PROPERTY = "/vendor/waydroid.prop"
OVERRIDE = b"debug.angle.feature_overrides_disabled=allowMultisampledRenderToTextureEmulation"
PROFILE = b"\n# Trames Mac ANGLE profile\n" + OVERRIDE + b"\n"


def profile(data, restore):
    if restore:
        return data.replace(PROFILE, b"", 1)
    if PROFILE in data:
        return data
    if any(line.startswith(OVERRIDE.split(b"=")[0] + b"=") for line in data.splitlines()):
        raise ValueError("Preserve the existing ANGLE override and reconcile it manually")
    return data + PROFILE


def update(store, source, backup):
    def fs(*args):
        return subprocess.check_output([CLI, "debug", "run", "--storage", store, "--fs", "--", *args])

    def replace(path, data, stage):
        stage.write_bytes(data)
        stage.chmod(0o644)
        fs("put", "--replace", stage, path)
        if fs("cat", path) != data:
            raise IOError(f"Readback failed for {path}")

    # Check the full set before writing anything. A trusted backup also
    # permits resuming after interruption between the per-file renames.
    restore = source is None
    prop = fs("cat", PROPERTY)
    changes = []
    saved = {}
    for name, vendor, sdk in zip(FILES, VENDOR, SDK):
        current = fs("cat", EGL + name)
        if backup.exists() or restore:
            original = checked((backup / name).read_bytes(), vendor, name)
        else:
            original = checked(current, vendor, name)
        if current != original:
            checked(current, sdk, name)
        saved[name] = original
        new = original if restore else checked((source / name).read_bytes(), sdk, name)
        changes.append((EGL + name, current, new))
    changes.append((PROPERTY, prop, profile(prop, restore)))
    if not backup.exists():
        backup.mkdir(mode=0o700)
        for name, data in saved.items():
            (backup / name).write_bytes(data)

    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp) / "upload"
        changed = []
        try:
            for path, current, new in changes:
                if current != new:
                    changed.append((path, current))
                    replace(path, new, stage)
        except (Exception, KeyboardInterrupt):
            for path, data in reversed(changed):
                replace(path, data, stage)
            raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("environment")
    parser.add_argument("backup", type=Path)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--lib64", type=Path, help="extracted API 35 default ARM64 r02 system/lib64")
    group.add_argument("--restore", action="store_true")
    args = parser.parse_args()
    root = environment(args.environment)
    # Mirror the Mac environment lock across the separate offline VFS operations.
    with (root.parent.parent / "locks" / root.name).open("a+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        if environment(args.environment, locked=True) != root:
            raise SystemExit("Environment changed")
        update(root / "store", args.lib64, args.backup)
    print("ANGLE libraries and profile verified. Start the environment normally.")


if __name__ == "__main__":
    main()
