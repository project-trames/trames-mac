# v6 Stage 4A: shared HVF TTBR0 and ARM BBM

2026-12-11. Implementation and affected correctness validation are complete.
Release Geekbench comparison remains pending; no performance gate is claimed.
Windows Stage4B aggregate/width failures remain open and are not relabelled.

## Ownership and execution

Every original Memory owns one shared TTBR0 L0–L3 tree. Fork starts a separate
owner; CLONE_VM and CPU Views use the original one. The old per-worker root LRU,
weak page/block caches, repeated validation walks and C user-table editor API
are removed. Every CPU retains its private TTBR1 vector/context root.

Control pages belong to the process VM, independent of their allocating CPU and
outside pageable guest RAM. A failed stage-two withdrawal quarantines its stable
VA/GPA rather than returning either to reuse. The selected mm lease retains all
hardware page owners. A root switch keeps the previous lease until the raw
TTBR0 selection and real full-ASID TLBI finish; failed switches retain it until
CPU destruction. The mm/last native-root lease also retains the original VM.

Cold faults use 64 object shards selected by the 2MiB key, with a cold upper
allocation lock only for new branches. Race hits skip Memory lookup/allocation.
New descriptors use aligned AtomicU64 publication and DSB ISHST. Existing
physical, permission or block/table changes break descriptors to zero, retain
old owners by generation, and make replacements only after active walkers
acknowledge TLBI or stop behind mandatory preentry TLBI. A second edit of an
already-broken leaf joins its outstanding barrier. Sparse edits enumerate only
affected/existing chunks; retired owners drop outside shard/retirement locks.
This is the ARM-specific BBM implementation, separate from amd64 replacement.
The architecture rule is documented in
[Arm AArch64 memory management](https://documentation-service.arm.com/static/68e680a2587fd957f5efd742).

HVF reuses common Requests, TlbDomain and HardwareWrites rather than duplicating
another coordination protocol. There is no new service/reclaimer thread, guest
load/store check or software polling bus. The pure EL1 TLBI entry reads no
mailbox before invalidation, including after ASID reuse; it performs no user
register-bank import/export. Ordinary exits do not lock the TLB wait mutex, and
already-completed generations skip redundant peer requests. Private empty write
publication keeps its no-lock/no-clock fast path. Unaffected writable leaves
retain their publication membership while another leaf waits for BBM.

## Validation and limitations

- Signed Apple hardware and logical tests: **74 passed**, zero outstanding
  failures, 1.12 seconds in the final complete run. This includes all existing
  register, SME, pressure, COW, code-cache, permission and private-context cases.
- Actual concurrent probe: **12 vCPUs**, one observed TTBR0, **12 distinct
  TTBR1 roots**, **96 live original-mm edits**, all 31 GPR/32 SIMD, TLS/FP banks
  preserved, every CPU observes each post-discard value, old hardware/software
  owners release after their original scopes finish. No heavyweight View return
  or scheduler checkpoint is introduced by these edits.
- That final probe records **1389 full invalidations and 981 cold exports**.
  The flush entry itself has no GPR/SIMD transfers. Cancellation from EL0 still
  uses HVF's existing cold register export path; this cost is explicitly open,
  not misreported as zero register traffic.
- Eight platform-independent ARM table/BBM tests pass on Apple and native Linux,
  including same-page admission, independent shards, physical replacement,
  sparse retirement, block split/promotion, pending edit barriers, execute-only
  permissions and unaffected writable publication membership.
- Strict HVF Clippy passes on Apple and Linux, all targets, `--no-deps`, including
  native-code Memory. The product execution-boundary/pin guard passes.
- Final changes format only new/rewritten functions. Operation tokens and string
  literals are checked against the accepted source; the evidence preserves both
  identities. Unchanged full CPU/Linux/network/GUI suites are reused.

The first native run found early `memory.check` materialization disabling 2MiB
range admission; range admission now precedes that original 4KiB check. Review
also caught pending-BBM status incorrectly removing unrelated write tokens;
separate logical membership retains those tokens, with native/unit regressions.
Old direct View/SME fixtures now call the unified prepare hook. Lifetime and
stopped-request assertions follow the new actual ownership/admission contract,
including exact native cancellation count from its atomic admission result.

Runtime production sources are identical to tested `72a1a46d`; the paired final
pin adds only boundary guards/notices. Declared product version metadata matches
the Git submodule. Missing locked attribution records are restored from exact
Cargo archive hashes and original notices; dependency versions are unchanged.

[Hashed correctness evidence](hvf-v6-shared-ttbr0-20261211/correctness-evidence.sha256)
contains source closure, accepted/published archives, initial failures, fixes,
complete native output, cross-host checks and the formatting-only receipt.
