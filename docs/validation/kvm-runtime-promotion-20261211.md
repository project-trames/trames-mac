# KVM Runtime ownership promotion pin

2026-12-11. Mac pairs published Runtime `01248276`, including the single common
ARM table crate and Linux-isolated KVM transport. KVM is not in the Mac product
dependency closure. The original HVF page-table algorithms remain unchanged;
66 signed HVF cases plus 8 common ARM cases were accepted at Stage 0. The
subsequent formatter-only source and compiler/test portability updates do not
change HVF execution or guest memory policy. No Geekbench result is relabelled
as this pin and no Dev/Stable install is replaced for a namespace-only change.

Full Apple Runtime workspace/all-target check and formatter check pass; Linux
amd64/aarch64 strict workspace Clippy, actual Linux default tests and 13 amd64
KVM hardware cases pass. See the paired Runtime Stage 1 validation and hashed
evidence for exact source identities and the explicit missing ARM KVM coverage.
