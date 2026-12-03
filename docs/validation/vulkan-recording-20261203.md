# Vulkan recording runtime pin, 2026-12-03

Runtime `0468a2e2354343dac94cf69094420223d363e273` enables concurrent recording across command pools of one
device, borrows one command capability per tape, and preserves exclusive controls.
[Ownership contract](../../runtime/docs/architecture/vulkan-context.md).

Apple Vulkan 120 and Linux 105 tests passed (reusing unchanged final-code results
and adding one descriptor-interest regression). Session GPU: 16 passed, one
manual timing case ignored. Product GPU: Apple HVF 20/20 and Linux SMCCC/MMIO
40/40; 36 concurrent outputs matched native Vulkan. Four-pool batch-64 host
recording throughput improved 4.756x / 3.896x; these are not FPS measurements.

[Full method and evidence](https://github.com/project-trames/trames-ipad/blob/main/docs/validation/vulkan-recording-20261203.md).
