# Release QA checkpoint — 2026-12-02

Paired Runtime: `e5287cff37e8e0c6ae50ccd20869e38dfbd928d5`. Runtime source is the same source used by the
isolated current Mac test bundle, with documentation/checker-only integration
updates. Original controls acceptance passed all 51 operations, including live
and offline byte streams, 64MiB binary hashes, denials, timeouts and cancellation.
The shared Host wire schema now accepts the CLI user field; seven Host tests
passed on both Apple and Linux. CLI integration passed with the automatic login
shell represented as an empty configured override.

Fixtures now use the canonical network mode none and debug env-run for foreground
commands. The full network-enabled packages flow and systemd prompt followup are
still pending; no all-pass release claim is made. Current-state boundary and
Runtime pin checks passed. Whole-workspace formatting drift and final full QA
remain recorded in the main release QA checkpoint. No installed application,
release tag or store submission is changed.
