#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
export SDKROOT="$(xcrun --sdk macosx --show-sdk-path)"
export TRAMES_BUILD_CHANNEL="${TRAMES_BUILD_CHANNEL:-dev}"
case "$TRAMES_BUILD_CHANNEL" in
  stable) bundle_name="Trames.app" ;;
  dev) bundle_name="Trames Dev.app" ;;
  *) echo 'TRAMES_BUILD_CHANNEL must be stable or dev' >&2; exit 1 ;;
esac
native_directory="$(python3 scripts/configure-native-vulkan.py)"
if [[ -n "$native_directory" ]]; then
  export TRAMES_MOLTENVK_STATIC_DIR="$native_directory"
  export TRAMES_VULKAN_LINKAGE=embedded
else
  unset TRAMES_MOLTENVK_STATIC_DIR
  export TRAMES_VULKAN_LINKAGE=external
fi
python3 scripts/prepare-third-party-notices.py --check
python3 runtime/scripts/build-guest-cli.py
cargo build -p trames-mac --release --locked
# A minimal agent bundle supplies AppKit identity without a startup window.
# The CLI re-execs this binary in place; stdin/stdout and the PID are retained.
bundle="target/release/$bundle_name"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
xcrun clang -Os -Wall -Wextra crates/trames-mac/src/manager-entry.c -o "$bundle/Contents/MacOS/trames-manager"
# Consume the shared, manifest-verified ARM64 guest ICDs before signing.
python3 - "$bundle/Contents/Resources/GuestVulkan" <<'ICD'
import hashlib, json, os, pathlib, shutil, sys
dest = pathlib.Path(sys.argv[1])
source = pathlib.Path(os.environ.get("TRAMES_GUEST_VULKAN_DIR", "../trames/apps/ios/Trames/GuestVulkan"))
if not source.exists() and "TRAMES_GUEST_VULKAN_DIR" not in os.environ:
    if dest.exists():
        shutil.rmtree(dest)
    print("Guest Vulkan ICDs unavailable. Set TRAMES_GUEST_VULKAN_DIR to bundle them.", file=sys.stderr)
else:
    for libc, prefix, suffix in [("musl", "", ""), ("glibc", "glibc-", "_glibc")]:
        manifest = json.loads((source / (prefix + "manifest.json")).read_text())
        data = (source / ("libtrames_vulkan_icd" + suffix + ".so")).read_bytes()
        if hashlib.sha256(data).hexdigest() != manifest["icd_sha256"]:
            raise SystemExit("Invalid guest Vulkan ICD digest for " + libc)
        directory = dest / "aarch64" / libc
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "libtrames_vulkan_icd.so").write_bytes(data)
ICD
# Bundle only the driver for the matching Linux libc. Explicit SDK directories
# are outputs of runtime/scripts/build-video-guest.sh.
python3 - "$bundle/Contents/Resources/guest/aarch64" <<'VIDEO'
import hashlib, json, os, pathlib, sys
for libc in ("musl", "glibc"):
    variable = "TRAMES_GUEST_VIDEO_" + libc.upper() + "_DIR"
    sdk = os.environ.get(variable)
    target = pathlib.Path(sys.argv[1]) / libc / "trames_drv_video.so"
    default = pathlib.Path("../trames/apps/ios/Trames/GuestVideo")
    if not sdk and (libc != "musl" or not (default / "trames_drv_video.so").is_file()):
        target.unlink(missing_ok=True)
        continue
    source = pathlib.Path(sdk) if sdk else default
    manifest = json.loads((source / "manifest.json").read_text())
    data = (source / target.name).read_bytes()
    needed = manifest["needed"]
    valid_libc = ("[libc.so.6]" in needed if libc == "glibc" else
                  "[libc.so]" in needed or "[libc.musl-aarch64.so.1]" in needed)
    if (manifest["arch"] != "aarch64" or manifest["profile"] != 0x10007
            or hashlib.sha256(data).hexdigest() != manifest["sha256"]
            or not valid_libc):
        raise SystemExit("Invalid guest VA-API driver for " + libc)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
VIDEO
audio="$bundle/Contents/Resources/guest"
bash runtime/scripts/build-android-audio.sh "$PWD/$audio"
if [[ -n "${TRAMES_GUEST_AUDIO_DIR:-}" ]]; then
  python3 runtime/scripts/stage-audio-guest.py aarch64 "$TRAMES_GUEST_AUDIO_DIR" "$audio"
else
  rm -f "$audio"/aarch64/{musl,glibc}/libasound_module_pcm_trames.so
fi
cp THIRD_PARTY_NOTICES.txt "$bundle/Contents/Resources/THIRD_PARTY_NOTICES.txt"
cp -R completions "$bundle/Contents/Resources/"
cp apps/macos/Resources/Trames.icns "$bundle/Contents/Resources/Trames.icns"
cp -R apps/macos/Resources/en.lproj apps/macos/Resources/zh-Hans.lproj "$bundle/Contents/Resources/"
cp target/release/trames-mac-run target/release/trames-mac-package.tmp
rm -f "$bundle/Contents/MacOS/trames-mac-run"
mv target/release/trames-mac-package.tmp "$bundle/Contents/MacOS/trames-mac-run"
python3 - <<'PLIST'
import pathlib,plistlib,re
import os
channel=os.environ['TRAMES_BUILD_CHANNEL']
name='Trames' if channel=='stable' else 'Trames Dev'
path=pathlib.Path('target/release')/(name+'.app')/'Contents/Info.plist'
version=re.search(r'version = "([^"]+)"',pathlib.Path('Cargo.toml').read_text())[1]
path.write_bytes(plistlib.dumps(dict(CFBundleIdentifier='org.trames.Trames.mac'+('' if channel=='stable' else '.dev'),CFBundleName=name,CFBundleDisplayName=name,TramesChannel=channel,TramesVulkanLinkage=os.environ['TRAMES_VULKAN_LINKAGE'],CFBundleExecutable='trames-manager',CFBundlePackageType='APPL',CFBundleIconFile='Trames.icns',CFBundleShortVersionString=version,CFBundleVersion=version,CFBundleDevelopmentRegion='en',CFBundleLocalizations=['en','zh-Hans'],LSUIElement=True,NSHighResolutionCapable=True,NSMicrophoneUsageDescription='Allow Linux applications in Trames to use your microphone when you enable audio input.')))
PLIST
# Include the opt-in monitor before signing the enclosing application bundle.
kernel_dir="$bundle/Contents/MacOS/kernel"
kernel_resources="$bundle/Contents/Resources/kernel"
# Do not silently reuse a prior build's monitor or linked CPU profiles.
if [[ -d "$kernel_dir" && ! -L "$kernel_dir" ]]; then
  rm -f "$kernel_dir/trames-monitor"
fi
if [[ -d "$kernel_resources" && ! -L "$kernel_resources" ]]; then
  rm -f "$kernel_resources"/session-*-*.ram
fi
if [[ -n "${TRAMES_SESSION_IMAGES:-}" ]]; then
  bash scripts/build-session-mac.sh "$TRAMES_SESSION_IMAGES" "$kernel_dir" "$kernel_resources"
fi
identity="${TRAMES_SIGN_IDENTITY:--}"
if [[ "$identity" == "-" ]]; then
  codesign --force --sign - --entitlements apps/macos/Trames.entitlements "$bundle/Contents/MacOS/trames-mac-run"
  codesign --force --sign - --entitlements apps/macos/Trames.entitlements "$bundle"
else
  codesign --force --sign "$identity" --options runtime --timestamp --entitlements apps/macos/Trames.entitlements "$bundle/Contents/MacOS/trames-mac-run"
  codesign --force --sign "$identity" --options runtime --timestamp --entitlements apps/macos/Trames.entitlements "$bundle"
fi
codesign --verify --strict "$bundle"
rm -f target/release/trames-mac-run
ln "$bundle/Contents/MacOS/trames-mac-run" target/release/trames-mac-run
