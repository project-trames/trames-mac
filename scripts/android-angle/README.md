# Android 13 ARM64 graphics on Mac

Use this optional local update for the Trames Android 13 image with ANGLE
353815e0d958, Trames Vulkan and MoltenVK. Use the three original ANGLE
libraries from a locally installed Android SDK API 35 default ARM64 r02
system image. Do not commit or bundle SDK files or local backups.
This leaves Android, the game, the Vulkan HAL and the system C++ runtime in place.

## Updating an existing environment

Use a Runtime with the Android GLES property fix. Before switching ANGLE
versions, finish active work. Old Skia shader caches may be incompatible.
In the running Android shell, move the generated caches aside before the
shutdown. Use a fresh backup suffix on subsequent changes. This only moves
compiled shaders for Android user 0, leaving app databases and settings alone.

```sh
for f in /data/user_de/0/*/code_cache/com.android.skia.shaders_cache /data/user/0/*/code_cache/com.android.skia.shaders_cache
do
    if test -f "$f" && ! test -L "$f" && ! test -e "$f.before-trames-angle35"
    then
        mv "$f" "$f.before-trames-angle35"
    fi
done
```

On the Mac, select a private backup folder outside your checkout and the
extracted system/lib64 directory. Adjust the start flags to match the instance.

```sh
trames-dev env stop android
python3 scripts/android-angle/update.py android "$HOME/angle-backup" --lib64 /path/to/system/lib64
trames-dev env start android --kernel guest --outbound --cpus 4 --memory-mib 4096
```

The tool takes the environment lock, checks the current and replacement
hashes, and verifies each offline file replacement. It preserves existing
property settings and refuses conflicting ANGLE overrides. On an interrupted
update keep the environment stopped and reuse the same backup directory to
resume or restore. To undo the change, stop the environment and run

```sh
python3 scripts/android-angle/update.py android "$HOME/angle-backup" --restore
```

## Why the two changes matter

* With no ro.opengles.version, KorGE in 2048 Open Fun Game selected a legacy
  context and crashed on the GL thread. The Trames Vulkan and ANGLE profile
  now supplies ES 3.1 unless the image has specified a version.
* The old ANGLE build selected a valid framebuffer but used
  VK_ATTACHMENT_UNUSED for the actual presentation resolve. The window
  remained transparent after 97 draws. A diagnostic explicit resolve recovered
  the picture. The updated ANGLE implementation keeps the window resolve
  independent of the discarded multisample attachment. Compare the
  [old resolve selection](https://android.googlesource.com/platform/external/angle/+/353815e0d958/src/libANGLE/renderer/vulkan/vk_cache_utils.cpp#1181)
  and [updated selection](https://android.googlesource.com/platform/external/angle/+/refs/heads/android15-release/src/libANGLE/renderer/vulkan/vk_cache_utils.cpp#6825).
* On this Mac, the optional ANGLE multisampled render-to-texture emulation
  required lazily allocated memory for a transient R8 color and input
  attachment. Its allowed memory type mask was 0x3, excluding the lazy type
  at index 2. The local profile disables only this emulation. Ordinary
  window MSAA, hardware acceleration and the Vulkan API stay enabled.

## Checks

After a cold boot, verify reqGlEsVersion=0x30001 in pm list features, check
the Clock hands in the app drawer, then open 2048 from F-Droid. Confirm
digits, a changing board, score, and a Home and Recents round trip. Check
the crash buffer and logcat for Internal Vulkan error. A successful launch
alone missed the original black screen.

On 2026-12-27, Mac Dev booted with the original Trames Vulkan library at
3840 × 1848. One launcher crash in BlobCache::clean occurred during the first
driver transition. The final run used fresh Skia shader caches. F-Droid
opened 2048, and five Recents, Home, drawer and game round trips including
two cold game starts retained the same launcher process. The final run
recorded no internal Vulkan errors, fatal crashes or app hangs. These checks
do not establish the exact cause of the earlier cache crash.
