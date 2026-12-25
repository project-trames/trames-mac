// SPDX-License-Identifier: GPL-3.0-or-later
//! Native macOS AppKit/Metal desktop presenter for the HVF Guest monitor.
//! Reuses the same `windows.rs` + `window.m` presenter as Hosted sessions.
#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

#[path = "../../../runtime/crates/trames-vfs/examples/session_disk.rs"]
mod disk;
#[path = "../../../runtime/crates/trames-vulkan/examples/session_gpu/monitor.rs"]
mod monitor;
#[allow(dead_code)]
#[path = "windows.rs"]
mod windows;

use std::{
    ffi::{c_char, c_int, OsStr},
    sync::{Arc, Mutex},
};

static ACTIVE_BRIDGE: Mutex<Option<Arc<windows::Bridge>>> = Mutex::new(None);

unsafe extern "C" {
    fn trames_monitor_main(argc: c_int, argv: *mut *mut c_char) -> c_int;
}

pub(crate) fn detach() {
    if let Some(bridge) = ACTIVE_BRIDGE.lock().unwrap().as_ref().cloned() {
        bridge.detach();
    }
}

/// # Safety
/// The monitor exclusively owns the device until boot and retains RAM
/// through `session_gpu_close`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn session_gpu_display(
    device: &mut monitor::Monitor,
    ram: *mut u8,
    size: usize,
) -> u64 {
    if std::env::var_os("TRAMES_SESSION_VULKAN").as_deref() != Some(OsStr::new("1")) {
        device.service.restrict_to_display();
    }
    // SAFETY: the monitor holds the RAM lease through session_gpu_close.
    let server = match unsafe { device.attach(ram, size) } {
        Ok(server) => server,
        Err(e) => {
            eprintln!("Desktop attachment failed: {e}");
            return 0;
        }
    };
    let Some(bridge) = ACTIVE_BRIDGE.lock().unwrap().as_ref().cloned() else {
        eprintln!("Desktop attachment failed: AppKit presenter is not initialized");
        return 0;
    };
    let clipboard =
        std::env::var_os("TRAMES_SESSION_CLIPBOARD").as_deref() == Some(OsStr::new("1"));
    bridge.attach(server, clipboard);
    trames_shared::display_wire::VERSION
}

/// # Safety
/// Entry point replacing `arm.c`'s `main` (compiled with `-Dmain=trames_monitor_main`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: c_int, argv: *mut *mut c_char) -> c_int {
    let display = std::env::var_os("TRAMES_SESSION_DISPLAY").as_deref() == Some(OsStr::new("1"));
    if !display {
        return unsafe { trames_monitor_main(argc, argv) };
    }
    let embedded_display =
        std::env::var_os("TRAMES_SESSION_EMBEDDED_DISPLAY").as_deref() == Some(OsStr::new("1"));
    let argv_addr = argv as usize;
    match windows::run_with_bridge(embedded_display, move |bridge| {
        *ACTIVE_BRIDGE.lock().unwrap() = Some(bridge);
        // SAFETY: `argv` lives until `main` returns, after this worker thread is joined.
        let code = unsafe { trames_monitor_main(argc, argv_addr as *mut *mut c_char) };
        let previous = ACTIVE_BRIDGE.lock().unwrap().take();
        if let Some(previous) = previous {
            previous.detach();
        }
        Ok(code)
    }) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("trames-monitor: {error}");
            1
        }
    }
}
