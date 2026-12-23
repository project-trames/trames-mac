#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the two Hosted mapping transitions in an entitled HVF process."""

import json
import platform
import plistlib
import shutil
import subprocess
import tempfile
from pathlib import Path


def main():
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        print("::notice::HVF mapping tests skipped. Apple Silicon is required.")
        return
    # Virtual macOS runners can omit this OID altogether. -i ignores only
    # unknown names. Access errors and unexpected values still fail the job.
    support = subprocess.check_output(["sysctl", "-n", "-i", "kern.hv_support"], text=True).strip()
    if not support:
        print("::notice::HVF mapping tests skipped. This runner does not expose kern.hv_support.")
        return
    if support == "0":
        print("::notice::HVF mapping tests skipped. This runner has no Hypervisor support.")
        return
    if support != "1":
        raise RuntimeError(f"Unexpected kern.hv_support value {support!r}")

    # Keep Cargo's cached executable untouched. Request only the entitlement
    # needed to open a VM, independently of the application signing profile.
    build = subprocess.check_output(
        ["cargo", "test", "--locked", "--all-features", "-p", "trames-hvf",
         "--lib", "--no-run", "--message-format=json"], text=True
    )
    (binary,) = [
        item["executable"] for item in map(json.loads, build.splitlines())
        if item["reason"] == "compiler-artifact"
        and item["target"]["name"] == "trames_hvf"
        and item["profile"]["test"] and item["executable"]
    ]
    with tempfile.TemporaryDirectory(prefix="trames-hvf-") as temp:
        runner = Path(temp) / "hvf"
        shutil.copy(binary, runner)
        entitlements = Path(temp) / "test.plist"
        entitlements.write_bytes(plistlib.dumps({"com.apple.security.hypervisor": True}))
        subprocess.run(["codesign", "--force", "-s", "-", "--entitlements",
                        entitlements, runner], check=True)
        args = [runner, "--ignored", "kernel::hardware_remap::"]
        listing = subprocess.check_output([*args, "--list"], text=True)
        if listing.count(": test") < 2:
            raise RuntimeError(f"Missing hardware mapping coverage\n{listing}")
        subprocess.run([*args, "--test-threads=1"], check=True)


if __name__ == "__main__":
    main()
