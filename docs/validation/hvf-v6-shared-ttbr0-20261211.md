# v6 Stage 4A: shared HVF TTBR0 and ARM BBM

2026-12-11. Implementation and affected correctness validation are complete.
The matched Release comparison passes the Mac Stage 4A gate: multi-core rises
18.84% and reaches 88.32% of this host's current native result.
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

## Matched Release performance

Geekbench **6.7.1**, Apple M6 **12 cores**, 24GiB, macOS 27.0.1. Both guest
runs use the same existing Dev Debian store, all 12 CPUs, memory auto, unchanged
normal GPU support and original Linux AArch64 workload. The host uses the same
version's unmodified official macOS workload. Linux Preview versus macOS is a
cross-OS comparison, not an identical executable. No CPU cap, third registry,
extra environment, ETW, HVF diagnostics, trace or sustained sampler is used.
Power observations are sparse; all recorded start/end samples show nominal
thermal state and low power mode OFF. No concurrent compiler or benchmark runs.

The private-table control overlays only the original eight HVF implementation
files from `e69395c` into the same checkout, keeping the final Cargo manifest,
lockfile, Runtime and native driver. It is built/installed by the normal Dev
scripts, then all shared source bytes are restored and the shared Release is
built/installed. Source receipts preserve this precisely; the control is not
mislabelled as a clean historical checkout. Both contain the same checksum-
verified native MoltenVK static library; hardware GPU support was not disabled
to complete the build. Guest runs enable normal metrics in both variants;
native has no Trames metrics. All 32 workload announcements complete and all
three processes exit zero and upload successfully.

| Run | Single | Multi | Full command elapsed |
|---|---:|---:|---:|
| [Private TTBR0 A](https://browser.geekbench.com/v6/cpu/19583292) | 4348 | 15322 | 257.278 s |
| [Shared TTBR0 B](https://browser.geekbench.com/v6/cpu/19583325) | 4386 | 18209 | 231.057 s |
| [Native macOS](https://browser.geekbench.com/v6/cpu/19583337) | 4577 | 20616 | 230.218 s |

Official result tables are visibly verified using native Firefox accessibility,
including all single/multi component scores. No score is inferred from elapsed
or upload time. Shared versus private: **+0.87% single, +18.84% multi**. Shared
versus this current native result: **95.83% single, 88.32% multi**. The Mac Stage
4A full-suite/significant-multi-uplift gate and ideal >=80% multi target pass.
The current matched control is already 74.32% of current native; the historical
67.6% uses a different run and is not a causal A/B baseline. One sequential
A/B/native set does not establish statistical confidence or eliminate all
OS/compiler/scheduling differences. Full command duration includes upload and
lifecycle, so it is not a substitute for the official scores.

| Multi component | Private A | Shared B | Change | Native |
|---|---:|---:|---:|---:|
| File Compression | 11426 | 12227 | +7.01% | 14660 |
| Navigation | 15146 | 16190 | +6.89% | 21123 |
| HTML5 Browser | 19603 | 22417 | +14.35% | 24610 |
| PDF Renderer | 13757 | 17890 | +30.04% | 20031 |
| Photo Library | 16268 | 23191 | +42.56% | 24760 |
| Clang | 35218 | 35162 | -0.16% | 33670 |
| Text Processing | 3298 | 4906 | +48.76% | 5781 |
| Asset Compression | 22324 | 25668 | +14.98% | 26897 |
| Object Detection | 9202 | 17210 | +87.02% | 19325 |
| Background Blur | 18757 | 19542 | +4.19% | 20677 |
| Horizon Detection | 22353 | 23413 | +4.74% | 28239 |
| Object Remover | 18457 | 18683 | +1.22% | 21591 |
| HDR | 20621 | 20989 | +1.78% | 25323 |
| Photo Filter | 10029 | 12371 | +23.35% | 18250 |
| Ray Tracer | 23866 | 25706 | +7.71% | 27384 |
| Structure from Motion | 20281 | 22294 | +9.93% | 22425 |

Clang multi changes **-0.16%**, the only lower multi component in this pair;
small single-component regressions are retained in the complete score JSON.
In particular, a guest component beating native is not evidence of universal
parity across different OS binaries. Object improves **87.02%**, while Text
improves **48.76%**; neither result is reused as a Windows width claim.

| Normal metrics | Private A | Shared B |
|---|---:|---:|
| Observed peak CPUs | 12 | 12 |
| Syscalls | 3,595,208 | 3,255,102 |
| mm checkpoint groups / spaces | 49,588 / 49,588 | 681 / 681 |
| Checkpoint quiescence | 0.514620 s | 0.047733 s |
| Checkpoint syscall phase | 24.192919 s | 0.032641 s |
| Checkpoint rebuild phase | 0.673725 s | 0.075307 s |
| Checkpoint resume phase | 0.472404 s | 0.005192 s |
| Parallel-memory accounting | 0.911566 s | 1.908851 s |

Checkpoint groups fall **98.63%**. These are Runtime's original group-duration
scopes, not exclusive CPU time; disjoint groups may overlap, so their sum is not
session wall time. Timed workloads execute different operation counts, so raw
counts are observations rather than a fixed-work normalized microbenchmark.
Parallel-memory accounting rises by 0.997285s and is retained, not hidden;
this set does not isolate its cause. No extra sampling was added to explain it.
EL0 cancellation's cold full-register exports remain the explicitly recorded
cost above; the pure TLBI entry alone is not a claim that all exits are free.

Exact executable SHA-256 identities:

- Private A: `87612c065ef9138163ad8fc2b7824e346e582a48adb5fff3292618f909fd4770`.
- Shared B: `56ac6b813e71c97e426979f8d37218422973b8dbe79e95a413158624d903e925`.
- Native: `f82d24a42623019d4c1b349636278409b271e4384ffbb1293d6072dd90a1895c`.

Shared B is built from clean Mac `6e3a87ef108500f81a69afbdcfa1b8f691d69495`
and Runtime `a9f6bafb830c6fdb23fd2f76cb6df30324213d5c`, and remains installed
in the existing Mac Dev channel. Source is restored exactly; all Dev guests
finish stopped, with the same original all-CPU/memory-auto config. The later
evidence commit changes documentation only; no repeat build or CPU suite is
needed. Windows aggregate/width, active-peer latency and Firefox's 3s goal
remain open in its own Stage 4B record; this Mac result does not close them.

[Hashed performance evidence](hvf-v6-shared-ttbr0-20261211/performance-evidence.sha256)
contains sanitized raw logs, all 96 component scores, comparison calculations,
original metrics, official build/install output, source/restore/executable
receipts, benchmark runner and native-driver restoration audit. Claim ownership
URLs are excluded. Complete correctness evidence remains separately hashed.
