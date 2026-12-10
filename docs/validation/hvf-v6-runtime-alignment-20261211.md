# v6 Stage4A preparation: align Mac with the shared Runtime

2026-12-11. Mac's Runtime mirror fast-forwards from `3bec0ac7` to published
`abd2faf8`, preserving the original Stage1–3/4B and common-admission commit
identities. The Mac lock file updates offline for the Runtime's existing
platform/polling dependencies. No app installation, extra registry or branch
was created. This is preparation; shared TTBR0 and ARM BBM remain outstanding.

The updated Runtime passed 63 unchanged HVF hardware tests. One old fixture
assumed that 80 mapping changes would expire a 64-entry journal; the current
shared Runtime deliberately retains 2048 entries. Its observed one-page delta
inspection was correct, but no longer tested expiry. The fixture now produces
2056 cold edits and asserts actual `HardwareMappingReset::HistoryExpired`
before testing that only the changed chunk's 64 leaves are inspected. The
corrected hardware test passes (0.10s). Combined coverage is **64 passed**;
no production scan was introduced merely to satisfy an obsolete test count.

Strict HVF all-target Clippy and Linux-target HVF cfg build pass. The complete
Mac workspace check passes with the final Runtime pin. A missing aarch64 guest
CLI was generated with Runtime's official source-checking producer before the
workspace check; no stale-artifact bypass was used. The subsequently added
common native admission module is not yet consumed by HVF; its own 17 tests
pass on Apple/Linux/Windows, with the 88 WHPX tests and 20-core register canary
also passing, as recorded in the paired Runtime report.

The private TTBR1 change remains Mac `b20e0d7`. No Stage4A performance result is
claimed by this alignment. [Hashed evidence](hvf-v6-runtime-alignment-20261211/evidence.sha256)
retains the initial fixture failure, corrected affected rerun and build logs.
