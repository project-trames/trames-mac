// SPDX-License-Identifier: GPL-3.0-or-later
#![recursion_limit = "512"]
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "../../../runtime/tests/abi/revocation.rs"]
mod common;

#[test]
#[ignore = "requires an executable signed with the Hypervisor entitlement"]
fn joined_mapping_revocation() {
    common::arm::<trames_hvf::kernel::Cpu>(&mut Default::default());
}
