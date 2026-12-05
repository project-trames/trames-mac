# Mac Debian live Runtime refresh, 2026-12-05

The stable application bundle had been updated to Runtime `75dade55`, but the Debian environment was still hosted by PID 12087, started **2026-11-29 15:23 HKT**. Its executable inode 43714568 remained mapped through the previous-app path after the application installer replaced the bundle. Reading the installed CLI's version did not establish the version of this long-running environment process.

## Diagnosis

PID 1 and existing Docker services were running, while the terminal channel remained `starting`. Original systemd skipped console-getty because `ConditionPathExists=/dev/console` failed. `stat` succeeded, but a static guest probe showed both `faccessat` and `faccessat2` returning **EIO** for `/dev/console` and `/run/console`. The already-installed Runtime includes the existing [console access repair](../../runtime/docs/validation/systemd-console-access-20261202.md), and its focused regression passed.

An isolated copy-on-write QA Debian store booted with the newly installed Mac runner produced a real systemd shell and command marker. This copy's iPad-specific libc payload was first restored to the verified original Debian libc for the Mac hardware backend. The original user environment was not used as a test copy or reset. Temporary nested-mount test exploration was removed after identifying the old live process; there is no new Runtime kernel patch for this incident.

## Recovery and verification

Used the normal `trames env restart debian` lifecycle. The old process stopped normally and the environment started under PID 59947 at **2026-12-05 16:07 HKT**. Its mapped executable inode 53434571 matches the installed stable runner.

- `console-getty.service`: **active**, `ConditionResult=yes`.
- `systemd-analyze condition ConditionPathExists=/dev/console`: succeeded.
- Eight real guest access checks across the console aliases, active PTY and null device: all returned success.
- The actual `trames -e debian shell` interactive client displayed a login prompt, executed `MAC_DEBIAN_SHELL_READY`, reported PID 1 as `systemd` and TTY `/dev/pts/0`, and returned to its prompt. Detached this test terminal normally.
- The existing Docker preview container returned **HTTP 200** from its health endpoint and is healthy. Guest storage and environment settings were preserved.
- A previously running single collection cycle had restart policy `no` and was automatically removed during shutdown. The owner explicitly chose **not** to run another cycle. The original timer remains active/waiting for **23:00 HKT**; no collection/publication command was started by this recovery.

The installer now explicitly tells users to restart running environments at a convenient time to load an update. It does not automatically interrupt running workloads. This is an installer-message/documentation change; the already-validated application executable is unchanged. Shell syntax and diff checks passed; unchanged CPU/Linux/graphics suites were not repeated.

See [the recovery receipt](mac-debian-live-runtime-refresh-20261205.json). Private logs and QA files remain under `target/mac-debian-shell-20261205/` in the paired product workspace.
