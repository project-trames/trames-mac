# Android startup and SystemUI recovery — 2026-12-05

This follow-up supersedes the cold-start limitation described in
[the earlier recovery report](waydroid-recovery-20261205.md).

## Cause and fix

The live shared vDSO clock introduced in Runtime `1ae09e7a` retained the default
non-isolated mapping commit policy. Zygote's forked processes shared its page
identity, so independent address-space changes unnecessarily checkpointed fork
peers. Android startup spent excessive time rebuilding memory snapshots and
SystemUI missed its normal deadlines.

Runtime `3bec0ac7338061ba280ab4f74bddc6139cd10e89` gives this fixed read-only
allocation a stable metadata domain and isolates mapping commits. Existing
atomic clock writes and seqlock reads are preserved. No locks, service threads,
resource limits, or longer Android timeouts were added.

## Focused validation

The new fork regression fails before the fix and passes afterward. Apple Linux
semantics tests: 621 passed / one ignored, nine integration tests and one
doctest passed. Package Clippy passed with warnings denied. Linux ARM64 musl
all-target/all-feature compilation passed. Existing unchanged product validation
was reused; both final embedded-Vulkan release channels were rebuilt.

With twelve vCPUs on the same private Android store copy, network disabled,
180-second native HVF runs changed aggregate parallel memory time from 116.39 s
to 42.69 s. Checkpointed spaces fell from 561732 / 282701 groups to 257317 /
257317 groups. Domain checks fell from 256721722 to 47771653, page checks from
110723011 to 20479123. These totals include different amounts of guest work;
they establish the removed peer coupling, not a normalized throughput result.
The fixed run ended its boot animation at 53.443 s and displayed a healthy
Launcher. Its collected event/crash buffers contained no ANR or crash.

## Installed bundles

Stable and Dev 1.5.5 are installed with the above Runtime revision. Both deep,
strict signature checks passed; executable hashes match their build outputs.

- stable: `10db967532f6659d592c76c526236fbb6679fe3aa2dc13b8b8358827a31c729b`
- dev: `8c1d2a07246e31ea60b4934ac08eb42adcbf6631bdf688c9a032d0c5881f8fd4`

Existing application data, CPU/memory configuration, and networking configuration
were retained. Only Android was restarted. Debian/Alpine daemon preservation and
the existing 23:00 HKT collector timer are checked separately below. No additional
collection run was started.

Raw local evidence is under
`trames/target/mac-waydroid-20261205/followup/` (not committed).

## Timeout experiment cleanup

The first installed boot still reported the old experimental multiplier of five.
Android setup binds an ephemeral `/run/trames-android/waydroid.prop` over the
vendor property path, so the previous live-file restoration changed only that
boot's overlay. A first attempt to create a replacement under the running vendor
mount correctly failed with EROFS. The normal file-exchange command was also
correctly refused because that environment's file-exchange permission is disabled;
no permission was enabled.

Android was stopped, and the offline store owner's `debug run --fs put --replace`
maintenance path restored the saved original property file. An independent
readback compared byte-for-byte equal. The subsequent boot's timeout multiplier
property was empty (Android default). The private performance-test store was
independently checked and also has no multiplier override. No application data or
other environment configuration was changed.

The first managed start after updating the bundles timed out before readiness;
a retry started immediately. Subsequent default-timeout startup also returned
ready immediately. This transient launchd readiness failure is recorded in
`production-final-restart.log`; no speculative lifecycle code change was made.

## Final installed acceptance (default deadlines)

The production boot started at 12:01:45 UTC. Its complete event/crash buffers
were read at 12:05:00 UTC, over three minutes later: no `am_anr`, `am_crash`, or
native crash records. Boot completion was one, Launcher held focus, and the
actual screencap shows wallpaper, clock, application dock, status bar and
navigation without an ANR overlay. SystemUI PID 371, system_server PID 206 and
SurfaceFlinger PID 89 remained unchanged across the application smoke test.
There was no core-service death event; WebView's startup loader process exited.

Screen enable occurred at 23.548 seconds, and SurfaceFlinger/WindowManager
reported boot-animation completion at 53.575/53.576 seconds. The init bootanim
service property still reported `running`; readiness is established by the
completion events, focused Launcher, actual rendered frames and absence of
ANRs, rather than that property alone.

Calculator opened cold successfully (`TotalTime: 1419 ms`), obtained focus and
rendered its complete keypad. No new ANR/crash appeared. It was then returned
to Launcher. This covers launch/render, not a full input or application suite.

Debian PID 59947 and Alpine PID 56795 were preserved. `techo-collect.timer`
remained active/waiting for 15:00 UTC (23:00 HKT). No extra collection was run.
Production data and its original CPU, memory and networking configuration were
retained; the old timeout experiment alone was removed.

Evidence: `production-default-final-events.log`,
`production-default-desktop.png`, `production-default-calculator-launch.log`,
`production-default-app-final.log`, `production-default-calculator.png`,
`production-return-home.log`, `production-offline-prop-check.txt`,
`production-default-timeout.txt`, `collector-after-final.txt`,
`other-daemons-final.txt` and `final-install-results.json` under the local path
above.
