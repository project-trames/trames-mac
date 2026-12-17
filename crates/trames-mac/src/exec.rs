// SPDX-License-Identifier: GPL-3.0-or-later
//! Mac lifecycle uses the shared host server and independent CLI client.
pub use trames_cli_common::exec::{
    capture, run, run_input, run_interactive_streams_deadline as run_streams_deadline, Request,
};
pub use trames_host::exec::{path, Server};
const _: () = {
    assert!(trames_cli_common::exec::LIMIT == trames_host::exec::LIMIT);
    assert!(
        u64::from_be_bytes(*trames_cli_common::exec::MAGIC)
            == u64::from_be_bytes(*trames_host::exec::MAGIC)
    );
};

use std::io;
use trames_cli_common::{
    signals::Signals,
    terminal::{window_size, RawTerminal},
};
use trames_linux::{HostWait, TerminalEvent};

pub(super) struct ForegroundConsole {
    _raw: RawTerminal,
    signals: Signals,
    pub size: (u16, u16),
}
impl ForegroundConsole {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            signals: Signals::install()?,
            _raw: RawTerminal::enter(true)?,
            size: window_size().unwrap_or((24, 80)),
        })
    }
    fn ready(fd: i32, events: i16) -> io::Result<bool> {
        let mut entry = libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        // SAFETY: one local entry, checked without waiting.
        loop {
            if unsafe { libc::poll(&mut entry, 1, 0) } >= 0 {
                return Ok(entry.revents != 0);
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}
impl trames_host::terminal::Frontend for ForegroundConsole {
    fn interest(&mut self, wait: &mut HostWait, input: bool, output: bool) -> io::Result<()> {
        wait.watch(&self.signals, false)?;
        if input && !Self::ready(0, libc::POLLIN)? {
            wait.watch(io::stdin(), false)?;
        }
        if output && !Self::ready(1, libc::POLLOUT)? {
            wait.watch(io::stdout(), true)?;
        }
        Ok(())
    }
    fn event(&mut self) -> Option<TerminalEvent> {
        self.signals.drain();
        if let Some(signal) = self.signals.take_signal() {
            return Some(TerminalEvent::Signal(signal as u32));
        }
        let (rows, columns) = window_size()?;
        if self.size == (rows, columns) {
            return None;
        }
        self.size = (rows, columns);
        Some(TerminalEvent::Resize { rows, columns })
    }
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if !Self::ready(0, libc::POLLIN)? {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        // SAFETY: sole foreground reader. Avoid hiding bytes in stdio.
        let n = unsafe { libc::read(0, bytes.as_mut_ptr().cast(), bytes.len()) };
        usize::try_from(n).map_err(|_| io::Error::last_os_error())
    }
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !Self::ready(1, libc::POLLOUT)? {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        // SAFETY: transfer at most one writable pipe unit per readiness check.
        let n = unsafe { libc::write(1, bytes.as_ptr().cast(), bytes.len().min(libc::PIPE_BUF)) };
        usize::try_from(n).map_err(|_| io::Error::last_os_error())
    }
}
