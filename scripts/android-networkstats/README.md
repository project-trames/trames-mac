# NetworkStats UID removal on Android 13

The flattened Waydroid image can run without kernel BPF traffic accounting.
Android 13's [map providers](https://android.googlesource.com/platform/packages/modules/Connectivity/+/refs/heads/android13-qpr3-release/service-t/src/com/android/server/net/NetworkStatsService.java#718)
return null independently when the maps cannot be opened. The
[UID removal path](https://android.googlesource.com/platform/packages/modules/Connectivity/+/refs/heads/android13-qpr3-release/service-t/src/com/android/server/net/NetworkStatsService.java#2423)
assumes every map is available. Uninstalling the last package of a UID can
therefore crash system_server while handling UID_REMOVED. This restarts
the Android framework and leaves Guest PID 1 running.

The local build adapter adds a separate null check to each of the five
operations in deleteKernelTagData. Missing cookie tags do not prevent
cleanup of stats A, stats B, the UID counter set or app UID stats. The
final poll, both userspace recorders, normal map operations and their
errno handling are unchanged. This does not enable traffic accounting.

## Build locally

Use JDK 17, Android SDK command-line tools containing dexlib2 3.0.9, and
Android build tools with zipalign and dexdump in PATH. Keep the original
JAR in a private backup directory outside source control. Only the pinned
unsigned service JAR from the flattened system image is accepted. Do not
redistribute the image, build output or backups.

With Android stopped, set STORE to its existing private store directory
and BACKUP to a new private local directory. Run from the Mac repository.

```sh
set -eu
file=/system/apex/com.android.tethering/javalib/service-connectivity.jar
mkdir -m 700 "$BACKUP"
trames-dev debug run --storage "$STORE" --fs -- cat "$file" > "$BACKUP/original.jar"
python3 scripts/android-networkstats/build.py "$BACKUP/original.jar" "$BACKUP/updated.jar"
zipalign -c 4 "$BACKUP/updated.jar"
dexdump -c "$BACKUP/updated.jar"
trames-dev debug run --storage "$STORE" --fs -- put --replace "$BACKUP/updated.jar" "$file"
trames-dev debug run --storage "$STORE" --fs -- cat "$file" | cmp - "$BACKUP/updated.jar"
```

To restore, stop Android and repeat the last two commands using original.jar.
After boot, verify the active copy under /apex/com.android.tethering/javalib.
Exercise install and removal with a disposable package that owns its UID.
Record system_server and launcher PIDs, boot events and the crash buffer.
An absent package alone does not establish success because the notification
follows removal.

## Validation on Mac Dev, 2026-12-27

Two builds were byte-identical. The ZIP, alignment and DEX checksum checks
passed. Comparing the instruction sequences of 12,923 methods found a
change only in deleteKernelTagData. The build rejected an already modified
input.

The first start after updating the image stalled before the desktop and
required terminating the Dev Android monitor. The cause is unknown. After
restart, five install and uninstall cycles with distinct UIDs left the
system_server and launcher PIDs unchanged. A clean shutdown and cold boot
then succeeded. The active JAR matched the build. A sixth uninstall via
Settings also preserved both PIDs, with a single boot event and no crash
or ANR. All six cycles used a disposable package without permissions.
