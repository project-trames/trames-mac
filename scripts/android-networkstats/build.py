#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build an offline no-BPF NetworkStatsService for one flattened Android 13 image."""
import argparse
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
from zipfile import ZipFile

# Only the unsigned Waydroid build verified with the five independent map providers.
ORIGINAL = "4cdd8de6c8508672ee6c3940e08ee136706b657956ba40a47f8c141b8214f09f"


def build(source, destination, sdk):
    if hashlib.sha256(source.read_bytes()).hexdigest() != ORIGINAL:
        raise ValueError("Expected the original Android 13 service-connectivity.jar")
    lib = sdk / "cmdline-tools/latest/lib/external/com"
    dexlib = lib / "android/tools/smali/smali-dexlib2/3.0.9/smali-dexlib2-3.0.9.jar"
    guava, = (lib / "google/guava/guava").glob("*/*.jar")
    tool = Path(__file__).with_name("NetworkStatsMaps.java")
    with tempfile.TemporaryDirectory() as tmp, ZipFile(source) as src:
        before = Path(tmp) / "input.dex"
        after = Path(tmp) / "output.dex"
        before.write_bytes(src.read("classes.dex"))
        subprocess.run(["java", "-classpath", os.pathsep.join(map(str, [dexlib, guava])),
                        tool, before, after], check=True)
        jar = Path(tmp) / "unaligned.jar"
        with ZipFile(jar, "w") as dst:
            for item in src.infolist():
                if item.filename == "classes.dex":
                    dst.writestr(item, after.read_bytes())
                else:
                    dst.writestr(item, src.read(item))
        subprocess.run(["zipalign", "4", jar, destination], check=True)
        with ZipFile(destination) as result:
            if result.testzip() or result.read("classes.dex")[:8] != before.read_bytes()[:8]:
                raise ValueError("Invalid generated JAR")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    build(args.source, args.destination, Path(os.environ["ANDROID_HOME"]))
