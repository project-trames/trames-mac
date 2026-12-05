# Waydroid recovery — 2026-12-05

> Follow-up: the cold-start regression below was subsequently fixed; see
> [Android startup validation](android-startup-vdso-20261205.md).

Closing the full Waydroid UI writes `waydroid.active_apps=none` while its Android
daemon remains running. Open Desktop and APK launch previously only ensured the
daemon existed, so reopening could leave zero windows. Both entry points now
request `waydroid.active_apps=Waydroid` on the existing console after starting or
reusing the daemon. A cold daemon keeps its original initialization path.

On the existing Mac Android environment, the repaired CLI changed active apps
from `none` to `Waydroid` and window count from 0 to 1. SurfaceFlinger PID 106 and
system_server PID 219 stayed unchanged. The native Mac window subsequently
rendered Android Calculator. This validates window reopening independently of
cold-boot readiness.

Runtime pin: `292524251c10eb284843dcb4b980822b40cde7c6`. It includes the disk
O_TMPFILE object identity repair and coherent proc maps reads. Eight original
tombstone objects were recovered by copying their complete retained predecessor
objects to the inode identities referenced by the manifest; no manifest rewrite
or application-data reset was used. A complete stopped environment clone was
retained before repair. Newly created diagnostic files now reopen normally.

The original Android Bionic BacktraceMap stress probe (1200 mapping segments,
concurrent mmap/mprotect/munmap) failed 100/100 creations on the previous Runtime.
The repaired native HVF executable passed 400/400 creations across four runs.
Android subsequently produced a complete 491789-byte ANR trace, and its crash
buffer remained empty during the observed boot. SurfaceFlinger/system_server
remained stable instead of the earlier Signal Catcher crash/restart cycle.

Validation: Apple VFS 1333 passed / 2 ignored; VFS all-target/all-feature Clippy
with warnings denied; Linux ARM64-musl VFS check. Mac CLI change: workspace
Clippy with warnings denied, 33 unit tests passed, 84 hardware-dependent tests
ignored, Linux ARM64-musl workspace check. Both embedded-Vulkan stable and Dev
release bundles built and were installed with the same Runtime revision.
Unchanged hardware acceptance results were reused.

Cold startup still exceeds Android's normal service deadlines on this environment:
SystemUI and LatinIME emitted startup ANRs, although the processes continued to
initialize and Calculator eventually rendered. This is a remaining performance
limitation; a boot-completed property alone is not counted as a healthy desktop.
A local `ro.hw_timeout_multiplier=5` experiment also emitted SystemUI and phone
service startup ANRs. It was withdrawn and the original property file was
restored byte-for-byte. A single-CPU isolated startup did not improve readiness
and was stopped; the production CPU setting remains `all`. Read the complete
event buffer when checking ANRs: applying `-t` before tag filtering can miss
earlier events. The Vulkan HAL was refreshed from the current
project source. CPU/memory environment configuration and app data were retained.
Debian/Alpine daemons and the existing collector schedule were left running.

Local raw logs, probes, screenshots, recovery receipts and backup:
`trames/target/mac-waydroid-20261205/` (not committed).

Both installed bundle signatures were verified with deep/strict checks and the
installed executables matched their build hashes. Stable SHA-256:
`fd40edf2702a23f297f313862e5c4b72b13f6b97296cd880be1e3d17e4fbfe0f`;
Dev: `b5385d21939b71a11deb7fb76ac5939dcb4797aac06aded6372f8adce4423671`.
The Debian `techo-collect.timer` remained active/waiting for 23:00 HKT; no extra
collection was requested. Its daemon PID 59947 and Alpine PID 56795 were retained.

Final recovery state: system_server PID 209 and SurfaceFlinger PID 103 remained
running throughout the last cold boot. After initialization, SystemUI alone was
restarted once (374 to 1589) to remove its earlier ANR dialog. The final screenshot
(`warm-ui-final.png`, 10:25 UTC) shows the full Launcher with wallpaper, clock,
dock and navigation and no ANR overlay. This is recovery of the current session,
not evidence that the cold-start latency/ANR limitation is fixed. The on-disk
Waydroid property file was compared byte-for-byte with its original backup; the
already running process retains its boot-time property until the next restart.
The old idle Mac manager was replaced with a newly launched updated manager;
Android, Debian and Alpine daemons were retained. Native AX inspection could
read Calculator during the first repaired boot, but later binds returned
no-windows/timeouts, so the final frame was verified using Android screencap.
