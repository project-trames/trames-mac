# HVF short-call boundary, 2026-12-03

A completed private HVC now resumes through the maintenance prelude without
redundant PC/PSTATE writes. Consecutive short calls retain one absolute quantum
deadline, charging host work and avoiding repeated timer programming. Yield
clears the retained deadline so the same worker assignment can start a new
quantum. Cold/asynchronous restore still uses the full state path.

Compared with `56ce89c`, using identical Runtime `6b8513b4` and static MoltenVK:
full product getpid fell from 1021.8 to 905.2 ns/call (11.4% less time), SVC
boundary 917.9 to 813.9 ns, native HLT 936.2 to 828.1 ns. Large Vulkan tape
batches and a BusyBox gzip pipeline were effectively unchanged. No FPS claim.

Validation: 63 real HVF tests; Apple and Linux all-targets Clippy/cfg builds;
1/4 CPU signal/alternate-stack/autodisarm/counter/privileged integration;
6 real MoltenVK compute/coherent/template/headless-render cases; 16 checksum
verified gzip runs. The first candidate retained expired deadlines after Yield
and failed GPU integration; it was corrected, a direct regression added, and
the final hardware/product/performance checks rerun before publication.

Corrected stale runtime-version.json to match the existing committed gitlink;
no shared Runtime source or dependency revision changed. Metadata-only product
rebuild/version smoke reuses the passed execution checks. Source hashes,
raw samples, failure logs, exact commands and limitations are in the
[paired validation report](https://github.com/project-trames/trames-ipad/blob/main/docs/validation/hardware-boundary-20261203.md).
