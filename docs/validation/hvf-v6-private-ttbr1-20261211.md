# v6 Stage 4A prerequisite: private HVF TTBR1

2026-12-11. This completes monitor isolation only. Shared user tables, concurrent
ARM BBM/shootdown and Stage 4A performance acceptance remain outstanding.

## Change

Source inspection disproved the plan's starting assumption: the old adapter
mapped every CPU's EL1 vector/context into each of that CPU's TTBR0 user roots,
with TCR.EPD1=1. Those roots cannot safely become shared between CPUs.

The adapter now maps its vector and mailbox at upper-canonical
`0xffffffffffe00000` in a distinct, permanently private TTBR1 root. TTBR0 roots
contain no monitor/context mapping. Both halves use 48-bit addresses, 4K stage-one
granules and inner-shareable WBWA walks. A1=0 retains the original per-CPU TTBR0
ASID for non-global entries in both halves. CPU destruction retains ownership
of both roots until after `hv_vcpu_destroy`.

The existing EL0 read/write/execute rejection test caught an address-classification
bug after the move: TTBR0's top-byte stripping was also applied to private TTBR1
fault addresses. Private TTBR1 faults are now classified before the independent
TBI0 rule, preserving their original canonical fault address. TBI1 stays disabled.

## Validation

- Signed Apple hardware binary: 63 unchanged tests passed in the initial complete
  64-test run. The single private-context rejection failure above was fixed and
  rerun successfully; the new root/context-isolation test also passed again.
  Combined coverage: **64 passed**, zero outstanding failures.
- The new native probe reads actual TTBR0, TTBR1 and TCR, verifies the private
  EL1 context leaf and absence of a user-root alias, and verifies distinct upper
  roots/mailboxes on two creator-thread CPUs.
- Strict HVF all-target Clippy: passed (`--no-deps`, `-D warnings`).
- Linux x86_64 `cargo check -p trames-hvf`: passed with the existing cross-C
  toolchain; Apple module/API/linking stays behind the existing target cfg.
- Initial Linux invocation lacked the cross-C environment and failed building
  OpenSSL (`x86_64-linux-gnu-gcc` missing); no source workaround was introduced.
- The Runtime pin is unchanged. No app installation or Geekbench performance
  claim is part of this prerequisite.

[Hashed evidence](hvf-v6-private-ttbr1-20261211/evidence.sha256) records source,
base/pin, signed binary SHA and the original failures plus affected reruns.
