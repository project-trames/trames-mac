// SPDX-License-Identifier: GPL-3.0-or-later
use std::{ffi::c_void, marker::PhantomData, ptr::NonNull, rc::Rc, sync::Arc, time::Duration};
use trames_execution::{
    run_request::{Requests, MEMORY, ORDINARY, TLB},
    Aarch64State, ExecutionExit, ExitReason, Features, InstructionCount, SmeState,
};
use trames_memory::{Access, HardwareWait, Memory, MemoryError, TaskMemory, PAGE_SIZE};
#[cfg(feature = "diagnostics")]
#[path = "diagnostics.rs"]
pub(crate) mod diagnostics;
#[path = "machine.rs"]
mod machine;
use machine::Machine;
#[path = "space.rs"]
mod space;
pub use machine::{
    paging_stats, pressure_interest, reclaim, reclaim_request, set_resident_limit,
    take_memory_pressure, PagingStats, Reclaim,
};
use space::SharedSpace;
use trames_aarch64::shared_tables::Map;
const VECTOR_VA: u64 = 0xffffffffffe00000;
#[repr(C)]
#[derive(Default)]
struct HostExit {
    kind: u64,
    syndrome: u64,
    address: u64,
    pc: u64,
}
unsafe extern "C" {
    fn trames_hvf_clock_frequency() -> u64;
    fn trames_hvf_clock_counter() -> u64;
    fn trames_hvf_features(hwcap: *mut u64, hwcap2: *mut u64);
    fn trames_hvf_sme_input(host: *mut c_void, state: *const SmeState, vl: u64) -> i32;
    fn trames_hvf_sme_active(host: *mut c_void) -> u64;
    fn trames_hvf_sme_output(host: *mut c_void, state: *mut SmeState);

    fn trames_hvf_register_stats(host: *mut c_void, stats: *mut RegisterStats);
    fn trames_hvf_cpu_identifier(host: *mut c_void) -> u64;
    fn trames_hvf_request_exit(cpu: u64) -> i32;

    fn trames_hvf_max_vcpus() -> u32;
    fn trames_hvf_select_root(host: *mut c_void, root: u64) -> i32;
    fn trames_hvf_flush_user(host: *mut c_void) -> i32;
    fn trames_hvf_cpu_slot(host: *mut c_void) -> u32;
    fn trames_hvf_map(host: *mut c_void, memory: *mut c_void, gpa: u64, size: usize) -> i32;
    fn trames_hvf_unmap(host: *mut c_void, gpa: u64, size: usize) -> i32;
    fn trames_hvf_icache(memory: *mut c_void, size: usize);
    fn trames_hvf_run(
        host: *mut c_void,
        state: *mut Aarch64State,
        nanos: u64,
        continue_fault: bool,
        reuse_timer: bool,
        result: *mut HostExit,
    ) -> i32;
}
pub fn clock_sample() -> Option<trames_engine::ClockSample> {
    static FREQUENCY: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    // SAFETY: queries public clock metadata without guest memory or retained pointers.
    let frequency = *FREQUENCY.get_or_init(|| unsafe { trames_hvf_clock_frequency() });
    if frequency == 0 || frequency > u64::MAX / 1_000_000_000 {
        return None;
    }
    // SAFETY: public, process-local Mach clock, no retained pointer or authority.
    Some(trames_engine::ClockSample {
        ticks: unsafe { trames_hvf_clock_counter() },
        frequency,
        includes_suspend: false,
    })
}
pub fn features() -> Features {
    static FEATURES: std::sync::OnceLock<Features> = std::sync::OnceLock::new();
    *FEATURES.get_or_init(|| {
        let mut result = Features {
            hwcap: 3,
            hwcap2: 0,
        };
        // SAFETY: the C helper writes two local u64s using HVF's configuration
        // query and never retains the pointers or creates a running vCPU.
        unsafe { trames_hvf_features(&mut result.hwcap, &mut result.hwcap2) };
        result
    })
}
pub fn feature_names() -> &'static str {
    static NAMES: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let feature = features();
        let mut names = vec!["fp", "asimd"];
        for (bit, name) in [
            (3, "aes"),
            (4, "pmull"),
            (5, "sha1"),
            (6, "sha2"),
            (7, "crc32"),
            (8, "atomics"),
            (9, "fphp"),
            (10, "asimdhp"),
            (12, "asimdrdm"),
            (20, "asimddp"),
            (23, "asimdfhm"),
        ] {
            if feature.hwcap & (1 << bit) != 0 {
                names.push(name);
            }
        }
        for (bit, name) in [
            (13, "i8mm"),
            (14, "bf16"),
            (23, "sme"),
            (24, "smei16i64"),
            (25, "smef64f64"),
            (26, "smei8i32"),
            (27, "smef16f32"),
            (28, "smeb16f32"),
            (29, "smef32f32"),
            (37, "sme2"),
        ] {
            if feature.hwcap2 & (1 << bit) != 0 {
                names.push(name);
            }
        }
        names.join(" ")
    })
}
/// Thread-local transport counts, read only on the owning executor thread.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisterStats {
    pub mailbox: u64,
    pub fallback: u64,
    pub completions: u64,
    pub entries: u64,
    pub invalidations: u64,
    pub full_invalidations: u64,
    pub restore_interruptions: u64,
    pub fault_continuations: u64,
    pub timer_programs: u64,
    pub publications: u64,
    pub cancellations: u64,
}
#[derive(Debug)]
pub enum Error {
    Host(i32),
    Io(std::io::Error),
    Memory(MemoryError),
    Unsupported(&'static str),
    Fault {
        pc: u64,
        address: u64,
        syndrome: u64,
    },
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
impl From<MemoryError> for Error {
    fn from(value: MemoryError) -> Self {
        Self::Memory(value)
    }
}
fn check(value: i32) -> Result<(), Error> {
    if value == 0 {
        Ok(())
    } else {
        Err(Error::Host(value))
    }
}
#[cfg(test)]
#[derive(Default, Debug, Clone, Copy)]
struct TranslationStats {
    faults: usize,
    inspections: usize,
    exports: usize,
    withdrawals: usize,
    blocks: usize,
}
/// Cross-thread exit authority, separate from the !Send executor. The object
/// lock excludes CPU destruction/ID reuse while a request enters the framework;
/// it never covers guest execution, bytes or a native algorithm.
pub struct Interrupt {
    cpu: std::sync::Mutex<Option<u64>>,
    requested: Requests,
}
impl Interrupt {
    fn request(&self, reason: u8) -> bool {
        // Scheduler kicks are best-effort. The reason stays published until
        // the user run exits, including when HVF has already cancelled it.
        self.requested
            .interrupt_once(reason, || self.kick())
            .unwrap_or(true)
    }
    fn kick(&self) -> Result<(), Error> {
        let cpu = self.cpu.lock().unwrap();
        // A sender can be descheduled after observing Running. Once the
        // owner has left it there is no user run to interrupt. In particular
        // a pending TLB flush must be allowed to finish on the same vCPU.
        if !self.requested.running() {
            return Ok(());
        }
        if let Some(cpu) = *cpu {
            // SAFETY: the object lock excludes CPU destruction/ID reuse. The
            // request belongs to this native run, never a later worker binding.
            check(unsafe { trames_hvf_request_exit(cpu) })?;
        }
        Ok(())
    }
}
impl trames_memory::TlbInterrupt for Interrupt {
    type Error = Error;
    fn request_tlb(&self) -> Result<bool, Error> {
        self.requested.interrupt_once(TLB, || self.kick())
    }
    fn running(&self) -> bool {
        self.requested.running()
    }
}
impl trames_engine::ExecutionInterrupt for Interrupt {
    fn request_exit(&self) {
        self.request(ORDINARY);
    }
    fn request_memory_exit(&self) {
        self.request(MEMORY);
    }
}

/// A thread-affine vCPU with persistent address-space tables in the shared VM.
/// Canonical physical pages, VFS and native access share one byte authority.
pub struct Executor {
    host: NonNull<c_void>,
    machine: Arc<Machine>,
    interrupt: Arc<Interrupt>,
    current_space: Option<Arc<SharedSpace>>,
    // Retain a previous root until a successful raw-root switch and real TLBI.
    // On transport failure it survives until this executor destroys the CPU.
    retiring_space: Option<(Arc<SharedSpace>, trames_memory::TlbLease<Interrupt>)>,
    tlb_lease: Option<trames_memory::TlbLease<Interrupt>>,
    acked_tlb_gen: u64,
    slot: usize,
    #[cfg(test)]
    translations: TranslationStats,
    wait: Option<Arc<HardwareWait>>,
    assignment: bool,
    deadline: Option<std::time::Instant>,
    _same_thread: PhantomData<Rc<()>>,
}
impl Executor {
    pub fn new() -> Result<Self, Error> {
        assert_eq!(std::mem::size_of::<Aarch64State>(), 816);
        let machine = Machine::shared()?;
        let host = machine.cpu()?;

        let interrupt = Arc::new(Interrupt {
            cpu: std::sync::Mutex::new(Some(unsafe { trames_hvf_cpu_identifier(host.as_ptr()) })),
            requested: Requests::default(),
        });
        #[cfg(feature = "diagnostics")]
        diagnostics::cpu_created(
            unsafe { trames_hvf_cpu_identifier(host.as_ptr()) },
            host.as_ptr(),
        );
        Ok(Self {
            host,
            machine,
            interrupt,
            current_space: None,
            retiring_space: None,
            tlb_lease: None,
            acked_tlb_gen: 0,
            slot: unsafe { trames_hvf_cpu_slot(host.as_ptr()) } as usize,
            #[cfg(test)]
            translations: TranslationStats::default(),

            wait: None,
            assignment: false,
            deadline: None,
            _same_thread: PhantomData,
        })
    }
    pub fn begin_assignment(&mut self) -> Result<(), Error> {
        if self.assignment {
            return Err(Error::Unsupported("nested HVF worker assignment"));
        }
        self.assignment = true;
        self.deadline = None;
        Ok(())
    }
    pub fn finish_assignment(&mut self) {
        self.assignment = false;
        self.deadline = None;
    }
    pub fn interrupt_handle(&self) -> Arc<dyn trames_engine::ExecutionInterrupt> {
        self.interrupt.clone()
    }
    pub fn register_stats(&self) -> RegisterStats {
        let mut stats = RegisterStats::default();
        // SAFETY: a live creator-thread host and matching register-stats C layout.
        unsafe { trames_hvf_register_stats(self.host.as_ptr(), &mut stats) };
        stats
    }
    #[cfg(test)]
    fn translation_stats(&self) -> TranslationStats {
        let mut stats = self.translations;
        if let Some(space) = &self.current_space {
            stats.inspections = space
                .metrics
                .inspections
                .load(std::sync::atomic::Ordering::Relaxed);
            stats.withdrawals = space
                .metrics
                .changes
                .load(std::sync::atomic::Ordering::Relaxed);
        }
        stats
    }
    pub fn features(&self) -> Features {
        features()
    }
    pub fn mapped_bytes(&self) -> usize {
        self.current_space
            .as_ref()
            .map_or(0, |space| space.tables.mapped_pages() * PAGE_SIZE as usize)
    }
    pub fn take_wait(&mut self) -> Option<Arc<HardwareWait>> {
        self.wait.take()
    }
    pub fn prepare_memory(memory: &mut Memory) -> Result<(), MemoryError> {
        SharedSpace::prepare(memory)
    }
    /// Withdraw a stopped original mm's aliases before its next execution.
    pub fn synchronize(&mut self, memory: &Memory) -> Result<(), Error> {
        if !memory.tasks_idle() {
            return Err(Error::Unsupported("active execution Views"));
        }
        if let Some(space) = memory.execution_state::<SharedSpace>() {
            let generation = space
                .tables
                .invalidate(
                    0..<trames_execution::Aarch64Abi as trames_execution::GuestAbi>::ADDRESS_LIMIT,
                    || space.vm.control_page(),
                )
                .map_err(|_| Error::Unsupported("ARM table withdrawal"))?;
            space.complete(generation)?;
        }
        Ok(())
    }
    fn space(&self) -> &Arc<SharedSpace> {
        self.current_space.as_ref().expect("prepared HVF mm")
    }
    fn synchronize_task(&mut self, memory: &TaskMemory) -> Result<(), Error> {
        let space = memory
            .mm()
            .execution_state::<SharedSpace>()
            .ok_or(Error::Unsupported("missing prepared HVF SharedSpace"))?;
        space.ensure_prepared(memory.mm())?;
        if !Arc::ptr_eq(&space.vm, &self.machine) {
            return Err(Error::Unsupported("HVF mm belongs to another VM"));
        }
        if self.retiring_space.is_some() {
            return Err(Error::Unsupported("previous HVF root switch failed"));
        }
        if self
            .current_space
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &space))
        {
            #[cfg(feature = "diagnostics")]
            diagnostics::count(diagnostics::Count::RootSwitch, 1);
            let lease = space
                .tlb
                .register_mm(memory.mm(), self.slot, &self.interrupt);
            self.retiring_space = self
                .current_space
                .replace(space.clone())
                .map(|old| (old, self.tlb_lease.take().expect("attached HVF root")));
            self.tlb_lease = Some(lease);
            let generation = space.tables.generation();
            let switched =
                check(unsafe { trames_hvf_select_root(self.host.as_ptr(), space.tables.root()) })
                    .and_then(|()| check(unsafe { trames_hvf_flush_user(self.host.as_ptr()) }));
            if let Err(error) = switched {
                space.poison();
                if let Some((old, _)) = &self.retiring_space {
                    old.poison();
                }
                return Err(error);
            }
            self.retiring_space.take();
            self.acked_tlb_gen = generation;
            self.tlb_lease.as_ref().unwrap().acknowledge(generation);
        }
        self.service_shared(false)
    }
    fn service_shared(&mut self, force: bool) -> Result<(), Error> {
        let requested = self.interrupt.requested.take_tlb();
        let Some(space) = &self.current_space else {
            return Ok(());
        };
        space.check()?;
        let generation = space.tables.generation();
        if force || requested || generation != self.acked_tlb_gen {
            if let Err(error) = check(unsafe { trames_hvf_flush_user(self.host.as_ptr()) }) {
                space.poison();
                return Err(error);
            }
            self.acked_tlb_gen = generation;
            self.tlb_lease.as_ref().unwrap().acknowledge(generation);
        }
        Ok(())
    }
    fn finish_mapping(&mut self, generation: u64) -> Result<(), Error> {
        if generation == 0 {
            return self.service_shared(false);
        }
        let space = self.space().clone();
        let peers = space.tlb.request_peers(Some(self.slot), generation)?;
        space
            .tlb
            .wait_peers(&peers, || self.service_shared(false))?;
        self.service_shared(false)?;
        // SAFETY: original issuer and all possible active walkers flushed;
        // stopped/removed readers are behind mandatory preentry invalidation.
        unsafe {
            space.tables.reclaim(generation);
        }
        Ok(())
    }
    fn fault(&mut self, memory: &mut TaskMemory, event: &HostExit) -> Result<(), Error> {
        #[cfg(feature = "diagnostics")]
        diagnostics::count(diagnostics::Count::Fault, 1);
        #[cfg(test)]
        {
            self.translations.faults += 1;
        }
        let ec = event.syndrome >> 26;
        let status = event.syndrome & 63;
        if status == 0x21 {
            return Err(MemoryError::Alignment(event.address).into());
        }
        // Cache-maintenance aborts can set WnR even on RX memory (IC IVAU).
        // As in Linux arm64, CM excludes these from ordinary write admission.
        let access = if ec == 0x20 {
            Access::Execute
        } else if event.syndrome & 64 != 0 && event.syndrome & 256 == 0 {
            Access::Write
        } else {
            Access::Read
        };
        #[cfg(feature = "diagnostics")]
        diagnostics::count(
            match access {
                Access::Write => diagnostics::Count::FaultWrite,
                Access::Read => diagnostics::Count::FaultRead,
                Access::Execute => diagnostics::Count::FaultExecute,
            },
            1,
        );
        if !(4..=15).contains(&status) {
            return Err(Error::Fault {
                pc: event.pc,
                address: event.address,
                syndrome: event.syndrome,
            });
        }
        // TTBR1 has TBI1=0. Classify its private canonical addresses before
        // applying the independent tagged-pointer rule for user TTBR0 faults.
        if (VECTOR_VA..VECTOR_VA + 65536).contains(&event.address) {
            return Err(MemoryError::Unmapped(event.address).into());
        }
        let address = event.address & 0x00ff_ffff_ffff_ffff;
        let va = address & !(PAGE_SIZE - 1);
        let mut retried = false;
        loop {
            let space = self.space().clone();
            let task = memory.fault();
            let mapped = task.mm().with_hosted_root(|memory| {
                let mut chunk = space.tables.lock(va);
                if let Some(generation) = chunk.pending() {
                    return Ok(Map::Flush(generation));
                }
                if chunk.satisfies(va, access) {
                    return Ok(Map::Present);
                }
                let allocation_error = std::cell::Cell::new(None);
                if access != Access::Execute
                    && memory.mm().hardware_ranges_enabled()
                    && self.machine.native_ranges_enabled()
                {
                    // SAFETY: hardware-only TaskMemory admission, retained canonical
                    // RAM, mapping read gate and the original 2MiB shard guard.
                    let range = unsafe {
                        memory.export_hardware_range(va, || {
                            self.machine.allocate_range().map_err(|error| {
                                allocation_error.set(Some(error));
                                MemoryError::BackingIo(5)
                            })
                        })
                    }
                    .map_err(|error| allocation_error.take().unwrap_or(Error::Memory(error)))?;
                    if let Some(range) = range {
                        let mapped = chunk
                            .map_2m(
                                va & !(trames_memory::HARDWARE_MAPPING_CHUNK_SIZE - 1),
                                range,
                                || self.machine.control_page(),
                            )
                            .map_err(|_| Error::Unsupported("ARM block admission"))?;
                        #[cfg(test)]
                        if mapped == Map::Installed {
                            self.translations.blocks += 1;
                        }
                        return Ok(mapped);
                    }
                }
                #[cfg(feature = "diagnostics")]
                let created = std::cell::Cell::new(false);
                // SAFETY: the original mapping reader covers installation. The
                // table retains this canonical owner until acknowledged removal.
                let exported = unsafe {
                    memory.resolve_hosted(
                        &task,
                        address,
                        access,
                        |bytes| {
                            #[cfg(feature = "diagnostics")]
                            {
                                created.set(true);
                                diagnostics::count(
                                    if bytes.is_some() {
                                        diagnostics::Count::AllocateCopy
                                    } else {
                                        diagnostics::Count::AllocateZero
                                    },
                                    1,
                                );
                            }
                            self.machine.allocate(bytes).map_err(|error| {
                                allocation_error.set(Some(error));
                                MemoryError::BackingIo(5)
                            })
                        },
                        |mapping| {
                            #[cfg(feature = "diagnostics")]
                            {
                                created.set(true);
                                diagnostics::count(diagnostics::Count::ImportStorage, 1);
                            }
                            self.machine.import(mapping).map_err(|error| {
                                allocation_error.set(Some(error));
                                MemoryError::BackingIo(5)
                            })
                        },
                    )
                };
                let trames_memory::HardwareAdmission {
                    owner: storage,
                    info,
                    write,
                } = exported
                    .map_err(|error| allocation_error.take().unwrap_or(Error::Memory(error)))?;
                if info.permissions.execute {
                    self.machine.publish_code(storage.physical_address())?;
                }
                // Register publication before a writable descriptor is visible.
                #[cfg(feature = "diagnostics")]
                diagnostics::count(
                    if created.get() {
                        diagnostics::Count::FaultNewStorage
                    } else {
                        diagnostics::Count::FaultRetainedStorage
                    },
                    1,
                );
                space.record_write(va, write);
                let mapped = chunk
                    .map_4k(va, storage, info, || self.machine.control_page())
                    .map_err(|_| Error::Unsupported("ARM page admission"))?;
                #[cfg(any(test, feature = "diagnostics"))]
                if mapped == Map::Installed {
                    #[cfg(test)]
                    {
                        self.translations.exports += 1;
                    }
                    #[cfg(feature = "diagnostics")]
                    diagnostics::count(diagnostics::Count::Export, 1);
                }
                Ok::<_, Error>(mapped)
            });
            if let Err(Error::Memory(error)) = &mapped {
                if !retried {
                    let failed = std::cell::Cell::new(None);
                    // SAFETY: the current registered vCPU has stopped, with
                    // mandatory TLB service before return to user mode.
                    let retry = unsafe {
                        self.tlb_lease.as_ref().unwrap().retry_private_write(
                            &task,
                            error,
                            |bytes| {
                                self.machine.allocate(Some(bytes)).map_err(|error| {
                                    failed.set(Some(error));
                                    MemoryError::BackingIo(5)
                                })
                            },
                        )
                    };
                    let retry = retry.map_err(|e| failed.take().unwrap_or(Error::Memory(e)))?;
                    if retry {
                        retried = true;
                        continue;
                    }
                }
            }
            match mapped? {
                Map::Flush(generation) => self.finish_mapping(generation)?,
                Map::Installed | Map::Present => return self.service_shared(false),
            }
        }
    }
    pub fn run(
        &mut self,
        state: &mut Aarch64State,
        memory: &mut Memory,
        quantum: Duration,
    ) -> Result<ExecutionExit, Error> {
        SharedSpace::prepare(memory)?;
        let mut view = memory
            .task_memory()
            .ok_or(Error::Unsupported("hardware view admission"))?;

        let result = self.run_parallel(state, &mut view, quantum);
        drop(view);
        memory.publish_joined()?;
        result
    }
    pub fn run_parallel(
        &mut self,
        state: &mut Aarch64State,
        memory: &mut TaskMemory,
        quantum: Duration,
    ) -> Result<ExecutionExit, Error> {
        if state.tpidr2_el0 != 0 {
            return Err(Error::Unsupported(
                "raw execution requires an explicit SME context",
            ));
        }
        // Baseline callers have no extended register owner and cannot enable SME.
        check(unsafe { trames_hvf_sme_input(self.host.as_ptr(), std::ptr::null(), 0) })?;
        self.run_parallel_inner(state, memory, quantum)
    }
    /// The movable task owns registers; the creator-thread executor owns only
    /// its private EL1 mailbox. Ordinary tasks allocate no extension buffer.
    pub fn run_parallel_sme(
        &mut self,
        state: &mut Aarch64State,
        registers: &mut Option<Box<SmeState>>,
        vl: u16,
        memory: &mut TaskMemory,
        quantum: Duration,
    ) -> Result<ExecutionExit, Error> {
        if registers
            .as_ref()
            .is_some_and(|r| !r.valid() || r.vl != vl as u64)
        {
            return Err(Error::Unsupported("invalid SME context"));
        }
        // SAFETY: the stopped creator-thread CPU copies the bounded context;
        // it retains no pointer into task storage while executing guest code.
        check(unsafe {
            trames_hvf_sme_input(
                self.host.as_ptr(),
                registers.as_deref().map_or(std::ptr::null(), |r| r),
                if registers.is_some() { vl as u64 } else { 0 },
            )
        })?;
        let mut result = self.run_parallel_inner(state, memory, quantum);
        if registers.is_none()
            && matches!(&result, Err(Error::Fault { syndrome, .. }) if sme_access_trap(*syndrome))
        {
            // SME/TPIDR2 is initially denied, so ordinary tasks execute the
            // baseline adapter. Enable only this task's first actual access,
            // keep its faulting PC, and retry on the same creator thread.
            let saved = registers.insert(Box::new(SmeState {
                vl: vl as u64,
                ..Default::default()
            }));
            check(unsafe { trames_hvf_sme_input(self.host.as_ptr(), saved.as_ref(), vl as u64) })?;
            result = self.run_parallel_inner(state, memory, quantum);
        }
        // Capture on every exit, including a guest fault that may deliver a
        // signal. Immediate handled faults never copy through movable storage.
        let active = unsafe { trames_hvf_sme_active(self.host.as_ptr()) };
        if active != 0 {
            #[cfg(feature = "diagnostics")]
            {
                diagnostics::count(diagnostics::Count::SmeContext, 1);
                diagnostics::count(
                    diagnostics::Count::SmeStreaming,
                    usize::from(active & 1 != 0),
                );
            }
            let saved = registers.get_or_insert_with(|| Box::new(SmeState::default()));
            unsafe { trames_hvf_sme_output(self.host.as_ptr(), saved.as_mut()) };
            if matches!(
                result,
                Ok(ExecutionExit {
                    reason: ExitReason::Syscall,
                    ..
                })
            ) {
                saved.syscall();
            }
        } else if let Some(saved) = registers.as_mut() {
            // Retain the first-use marker, not live matrix contents. A later
            // access needs no second permission trap or zeroed allocation.
            saved.svcr = 0;
        }
        result
    }
    pub fn run_sme(
        &mut self,
        state: &mut Aarch64State,
        registers: &mut Option<Box<SmeState>>,
        vl: u16,
        memory: &mut Memory,
        quantum: Duration,
    ) -> Result<ExecutionExit, Error> {
        SharedSpace::prepare(memory)?;
        let mut view = memory
            .task_memory()
            .ok_or(Error::Unsupported("hardware view admission"))?;

        let result = self.run_parallel_sme(state, registers, vl, &mut view, quantum);
        drop(view);
        memory.publish_joined()?;
        result
    }
    fn run_parallel_inner(
        &mut self,
        state: &mut Aarch64State,
        memory: &mut TaskMemory,
        quantum: Duration,
    ) -> Result<ExecutionExit, Error> {
        let mut ran = false;
        let result = self.run_memory(state, memory, quantum, &mut ran);
        if let Some(space) = &self.current_space {
            if result.is_err() {
                space.tlb.notify();
            }
            if ran {
                return space.publish(memory.mm()).and(result);
            }
        }
        result
    }
    fn run_memory(
        &mut self,
        state: &mut Aarch64State,
        memory: &mut TaskMemory,
        quantum: Duration,
        ran: &mut bool,
    ) -> Result<ExecutionExit, Error> {
        self.wait = None;
        let requested = self.interrupt.requested.take();
        self.service_shared(requested & TLB != 0)?;
        if requested & !TLB != 0 {
            return Ok(ExecutionExit {
                reason: ExitReason::Yield,
                instructions: InstructionCount::Unavailable,
            });
        }
        let retained = self.deadline.take();
        let requested = std::time::Instant::now() + quantum;
        let deadline = retained.map_or(requested, |end| end.min(requested));
        if deadline <= std::time::Instant::now() {
            return Ok(ExecutionExit {
                reason: ExitReason::Yield,
                instructions: InstructionCount::Unavailable,
            });
        }
        self.synchronize_task(memory)?;
        let reuse_timer = retained == Some(deadline);
        let mut continue_fault = false;
        loop {
            let mut event = HostExit::default();
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Ok(ExecutionExit {
                    reason: ExitReason::Yield,
                    instructions: InstructionCount::Unavailable,
                });
            }
            // SAFETY: retained VM/physical owners, creator-thread vCPU, bounded
            // timer and exact C register layout. No Rust slice spans this call.
            #[cfg(feature = "diagnostics")]
            let measured = diagnostics::start(diagnostics::Work::Run);
            let requested = self.interrupt.requested.take();
            self.service_shared(requested & TLB != 0)?;
            if requested & !TLB != 0 {
                return Ok(ExecutionExit {
                    reason: ExitReason::Yield,
                    instructions: InstructionCount::Unavailable,
                });
            }
            let Some(running) = self.interrupt.requested.enter() else {
                continue;
            };
            let run = unsafe {
                trames_hvf_run(
                    self.host.as_ptr(),
                    state,
                    left.as_nanos().min(100_000_000) as u64,
                    continue_fault,
                    reuse_timer,
                    &mut event,
                )
            };
            #[cfg(feature = "diagnostics")]
            diagnostics::end(diagnostics::Work::Run, measured);
            *ran = true;
            drop(running);
            check(run)?;
            self.service_shared(false)?;
            continue_fault = false;
            match event.kind {
                0 | 1 => {
                    if event.kind == 0 {
                        let requested = self.interrupt.requested.take();
                        self.service_shared(requested & TLB != 0)?;
                        if requested & !TLB == 0
                            && self.acked_tlb_gen != 0
                            && std::time::Instant::now() < deadline
                        {
                            continue;
                        }
                    }
                    // A hardware yield ends this quantum, not necessarily the
                    // worker assignment. Only a completed short call retains it.
                    if event.kind == 1 && self.assignment {
                        self.deadline = Some(deadline);
                    }
                    #[cfg(feature = "diagnostics")]
                    if event.kind == 1 {
                        diagnostics::syscall(state.registers[8] as u32, state.registers[2]);
                    }
                    return Ok(ExecutionExit {
                        reason: if event.kind == 1 {
                            ExitReason::Syscall
                        } else {
                            ExitReason::Yield
                        },
                        instructions: InstructionCount::Unavailable,
                    });
                }
                2 => {
                    #[cfg(feature = "diagnostics")]
                    let measured = diagnostics::start(diagnostics::Work::Fault);
                    self.fault(memory, &event)?;
                    // This handler edits memory/PTEs, never the saved EL0 bank.
                    // Reuse the EL1 context and the slice's absolute timer.
                    continue_fault = true;
                    #[cfg(feature = "diagnostics")]
                    diagnostics::end(diagnostics::Work::Fault, measured);
                }
                4 => {
                    #[cfg(feature = "diagnostics")]
                    let measured = diagnostics::start(diagnostics::Work::Resume);
                    let wait = self.machine.resume(event.address)?;
                    #[cfg(feature = "diagnostics")]
                    diagnostics::end(diagnostics::Work::Resume, measured);
                    if let Some(wait) = wait {
                        self.wait = Some(wait);
                        return Ok(ExecutionExit {
                            reason: ExitReason::Yield,
                            instructions: InstructionCount::Unavailable,
                        });
                    }
                }
                _ => {
                    // Synchronous native/SME traps can continue in this quantum.
                    if self.assignment {
                        self.deadline = Some(deadline);
                    }
                    return Err(Error::Fault {
                        pc: event.pc,
                        address: event.address,
                        syndrome: event.syndrome,
                    });
                }
            }
        }
    }
}
impl Drop for Executor {
    fn drop(&mut self) {
        // Make retained handles inert before the creator destroys this CPU.
        // A request already holding the lock completes before invalidation.
        #[cfg(feature = "diagnostics")]
        diagnostics::cpu_destroying(unsafe { trames_hvf_cpu_identifier(self.host.as_ptr()) });
        *self.interrupt.cpu.lock().unwrap() = None;
        self.machine.destroy_cpu(self.host);
        // HVF may already have recycled this slot. Only retire our leases.
        self.tlb_lease.take();
        self.current_space.take();
        self.retiring_space.take();
    }
}

fn sme_access_trap(syndrome: u64) -> bool {
    let ec = syndrome >> 26;
    // AArch64 trapped system-register ISS, excluding direction and Rt.
    let mask = (3 << 20) | (7 << 17) | (7 << 14) | (15 << 10) | (15 << 1);
    let tpidr2 = (3 << 20) | (5 << 17) | (3 << 14) | (13 << 10);
    ec == 0x1d || ec == 0x18 && syndrome & mask == tpidr2
}

/// One creator-thread vCPU is reserved for joined single-task execution.
pub fn max_parallel_cpus() -> usize {
    (unsafe { trames_hvf_max_vcpus() } as usize)
        .saturating_sub(1)
        .clamp(1, 32)
}

#[cfg(test)]
#[path = "hardware_tests.rs"]
mod hardware_tests;
