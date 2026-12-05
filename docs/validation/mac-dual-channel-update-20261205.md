# Mac dual-channel update, 2026-12-05

Both local channels use Runtime `75dade55a17c9a5c811216f036f7e0a1789d098a`, including the merged AMD64 work and the shared-zero-page atomic repair. Mac execution remains AArch64 on AArch64 through HVF. This update does not add cross-ISA execution.

## HVF cancellation repair

The signed product poweroff test passed at four CPUs but hung at twelve. Sampling identified a vCPU inside `finish_run` while the other executors waited for its mm checkpoint. A new run had cleared the mailbox completion marker, then was canceled on the branch immediately after the preceding private HVC. The save-range classifier treated that PC as a pending exception save and resumed it with the timer masked. The branch could restore EL0 and enter a compute loop without returning to the canceled assignment.

The assembly now names this return branch. When its completion marker is clear, the C adapter treats cancellation/timer interruption there as an interrupted restore and returns the authoritative input bank without reentering the guest. The next entry uses the existing complete restore path. No shared Runtime scheduling, guest memory ordering, lock or service-thread changes are required.

The existing deterministic signed adapter test now injects this exact PC/marker combination. Before the repair it failed at phase 9: guest PC advanced from `0x10004` to `0x10008`, executing a SVC despite cancellation. The repaired case passes with the other save/restore phases. The hardware checker also preserves partial test output and a failed report row on timeout, retaining its original 60-second limit.

## Validation

- Signed Apple Silicon product tests: **26 passed**, including 4/12-CPU guest poweroff, signals, dormant tasks, file operations and memory-pressure cases.
- Signed HVF tests: **58 passed**, including deterministic interrupted context, cross-thread cancellation, SME, mapping/reclamation and register preservation.
- Previously hanging poweroff test: **100/100 process runs passed**, each exercising both four and twelve guest CPUs.
- Full-feature workspace unit tests: **33 passed**, 84 hardware tests explicitly ignored by this unsigned unit invocation; those 84 passed separately above. Doc tests passed (zero cases).
- Apple workspace/all-target/all-feature Clippy passed with `-D warnings`.
- Linux ARM64 musl workspace/all-target/all-feature compilation passed. The first attempt lacked the default cross C compiler; the successful check used the existing clang/musl-header/LLVM-ar configuration. This is a compile check, not Linux execution acceptance.
- Changed Rust file formatting, Python syntax, Runtime revision/boundary checks and 139 reviewed dependency notices passed. Existing vendor/manifest warnings remain; dependency source was not modified.
- Shared Runtime atomic validation is recorded in [the Runtime report](../../runtime/docs/validation/atomic-zero-publication-20261205.md); unchanged results are reused.

Raw validation logs and signed test executable hashes are in [the evidence directory](mac-dual-channel-update-20261205/results.json).

## Local installation

Both release channels were rebuilt with the embedded static MoltenVK driver and ad-hoc Hypervisor signatures, then installed through `scripts/install-mac.sh` into `~/Applications/Trames.app` and `~/Applications/Trames Dev.app`. Both report version `1.5.5` and Runtime `75dade55`, with their respective immutable `stable`/`dev` identity.

Deep/strict signature verification passed before and after installation. Each installed runner hash matches its built bundle; both existing CLI symlinks resolve to the appropriate installed application. Version, help and JSON environment listing succeeded in both channels. A temporary 12-thread guest-only poweroff ELF then exited successfully through each **installed release executable**, with networking/windows disabled and a five-second Runtime timeout. No existing environment was started by this smoke check.

Existing environment registry entries and all **19 recorded configuration files** have identical content before/after replacement. Generated shell launchers and PATH registration were updated by the normal installer. The installation receipt includes exact runner hashes in [mac-dual-install-results.json](mac-dual-channel-update-20261205/mac-dual-install-results.json).

The minimal ELF is retained as `mac-dual-channel-update-20261205/poweroff-12.elf`, generated from the signed product test's `threaded_image(12, ...)` fixture. To repeat the installed stable smoke test from the repository root:

```sh
~/.local/bin/trames debug run --cpus 12 --timeout 5 --no-pty --no-windows --network none --metrics docs/validation/mac-dual-channel-update-20261205/poweroff-12.elf
```

Use `trames-dev` for the paired Dev invocation. Guest `reboot` terminates the Trames session; it never invokes a host power API.
