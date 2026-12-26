#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Local-only SDK components. Do not bundle the system image or its libraries.
set -euo pipefail
: "${ANDROID_NDK_HOME:?select your Android NDK}"
: "${1:?offline Trames Android 13 ARM64 environment}"
: "${2:?path to local API 33 default ARM64 r02 system/lib64 directory}"
here=$(cd "$(dirname "$0")" && pwd)
cli=${TRAMES_CLI:-trames-dev}
tmp=$(mktemp -d)
trap 'rm -f "$tmp/trames-player" "$tmp/lib/libmediaplayerservice.so" "$tmp/lib/libstagefright_httplive.so"; rmdir "$tmp/lib" "$tmp"' EXIT
mkdir -m 755 "$tmp/lib"
for lib in libmediaplayerservice.so libstagefright_httplive.so; do
    install -m 644 "$2/$lib" "$tmp/lib/$lib"
done
(cd "$tmp/lib" && shasum -a 256 -c - <<'SUMS'
28d0e03951dbe1033c01052ff16f35226e77686e91cccfc8c5b7214f9889cf30  libmediaplayerservice.so
28a79e0bfe263ec82bfd9165185fdd1b265c1b0dbe8f3793b7d64ca2e402bc3f  libstagefright_httplive.so
SUMS
)
"$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android33-clang" \
    -O2 -Wall -Werror "$here/trames-player.c" -ldl -o "$tmp/trames-player"
chmod 755 "$tmp/trames-player"
"$cli" env list --json | python3 -c '
import json, sys
env = next(e for e in json.load(sys.stdin) if e["name"] == sys.argv[1])
if env["state"] != "stopped" or env["config"]["boot"]["mode"] != "android":
    raise SystemExit("Expected a stopped Android environment")
' "$1"
# Install the init entry last so an incomplete copy cannot start the service.
"$cli" -e "$1" files cp -r "$tmp/lib" guest:/system/lib64/trames-player
"$cli" -e "$1" files cp "$tmp/trames-player" guest:/system/bin/trames-player
"$cli" -e "$1" files cp "$here/trames-player.rc" guest:/system/etc/init/trames-player.rc
