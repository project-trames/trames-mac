// SPDX-License-Identifier: GPL-3.0-or-later
//! Native hooks for the shared ARM address space.
#[cfg(feature = "diagnostics")]
use super::diagnostics::{self, Count, Work};
use super::{
    machine::{ControlPage, Machine},
    Error, Interrupt,
};
use std::sync::Arc;
use trames_aarch64::space::Transport;
use trames_memory::{HardwareStorage, MemoryError};

pub(super) type SharedSpace = trames_aarch64::space::SharedSpace<Machine>;
#[cfg(test)]
#[derive(Default)]
pub(super) struct Metrics {
    pub inspections: std::sync::atomic::AtomicUsize,
    pub changes: std::sync::atomic::AtomicUsize,
}

impl Transport for Machine {
    type Page = ControlPage;
    type Error = Error;
    type Interrupt = Interrupt;
    #[cfg(test)]
    type Metrics = Metrics;
    #[cfg(not(test))]
    type Metrics = ();

    fn shared_vm() -> Result<Arc<Self>, Error> {
        Self::shared()
    }
    fn allocate_table(self: &Arc<Self>) -> Result<Self::Page, Error> {
        self.control_page()
    }
    fn publish_executable(&self, owner: &dyn HardwareStorage) -> Result<(), Error> {
        self.publish_code(owner.physical_address())
    }
    fn failure(message: &'static str) -> Error {
        Error::Unsupported(message)
    }
    fn memory_error(_: &'static str, error: MemoryError) -> Error {
        Error::Memory(error)
    }
    #[cfg(feature = "diagnostics")]
    fn begin_sync() -> impl FnOnce() {
        let stamp = diagnostics::start(Work::Sync);
        move || diagnostics::end(Work::Sync, stamp)
    }
    #[cfg(any(test, feature = "diagnostics"))]
    fn observe(
        _metrics: &Self::Metrics,
        _ranges: Option<usize>,
        stats: &trames_aarch64::shared_tables::SyncStats,
        _: usize,
    ) {
        #[cfg(feature = "diagnostics")]
        {
            match _ranges {
                Some(count) => diagnostics::count(Count::Delta, count),
                None => diagnostics::count(Count::Fallback, 1),
            }
            diagnostics::count(Count::Inspect, stats.examined);
            diagnostics::count(Count::Retire, stats.changed);
            diagnostics::count(Count::ChunkChecks, stats.chunks);
        }
        #[cfg(test)]
        {
            use std::sync::atomic::Ordering::Relaxed;
            _metrics.inspections.fetch_add(stats.examined, Relaxed);
            _metrics.changes.fetch_add(stats.changed, Relaxed);
        }
    }
}
