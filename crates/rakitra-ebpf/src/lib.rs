// SPDX-License-Identifier: AGPL-3.0-only
//! Optional eBPF observability, Linux only (OP-18).
//!
//! Loads the program of the `ebpf/` folder, which counts what the kernel sees of TCP on the whole
//! server: not only the connections of the WAF. It needs `CAP_BPF` and `CAP_PERFMON`.
//! Nothing else depends on it, and it is off unless the configuration turns it on.

#[cfg(not(target_os = "linux"))]
use std::path::Path;

/// What was counted since the program was loaded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counters {
    /// Segments that had to be sent again.
    pub retransmitted: u64,
    /// Connections that others opened to this server.
    pub accepted: u64,
    /// Connections that others started and did not finish.
    pub handshakes_failed: u64,
    /// Connections to others that could not be made.
    pub connects_failed: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("eBPF is only available on Linux")]
    Unsupported,
    #[error("program eBPF: {0}")]
    Program(String),
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::Path;

    use aya::Ebpf;
    use aya::maps::PerCpuArray;
    use aya::programs::RawTracePoint;

    use super::{Counters, Error};

    fn failed(error: impl std::fmt::Display) -> Error {
        Error::Program(error.to_string())
    }

    pub struct Monitor(Ebpf);

    impl Monitor {
        pub fn load(program: &Path) -> Result<Self, Error> {
            let data = std::fs::read(program).map_err(failed)?;
            let mut ebpf = Ebpf::load(&data).map_err(failed)?;
            // Raw tracepoints, because attaching them does not need `tracefs`.
            for (name, event) in [
                ("state_changed", "inet_sock_set_state"),
                ("retransmitted", "tcp_retransmit_skb"),
            ] {
                let tracepoint: &mut RawTracePoint = ebpf
                    .program_mut(name)
                    .ok_or_else(|| failed(format!("{name} is missing")))?
                    .try_into()
                    .map_err(failed)?;
                tracepoint.load().map_err(failed)?;
                tracepoint.attach(event).map_err(failed)?;
            }
            Ok(Self(ebpf))
        }

        pub fn read(&self) -> Result<Counters, Error> {
            let map = self
                .0
                .map("COUNTERS")
                .ok_or_else(|| failed("COUNTERS is missing"))?;
            let map: PerCpuArray<_, u64> = PerCpuArray::try_from(map).map_err(failed)?;
            // Each processor counts for itself.
            let total = |index: u32| -> Result<u64, Error> {
                let values = map.get(&index, 0).map_err(failed)?;
                Ok(values.iter().fold(0, |sum, value| sum.wrapping_add(*value)))
            };
            Ok(Counters {
                retransmitted: total(0)?,
                accepted: total(1)?,
                handshakes_failed: total(2)?,
                connects_failed: total(3)?,
            })
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux::Monitor;

/// Elsewhere there is nothing to load.
#[cfg(not(target_os = "linux"))]
pub enum Monitor {}

#[cfg(not(target_os = "linux"))]
impl Monitor {
    pub fn load(_program: &Path) -> Result<Self, Error> {
        Err(Error::Unsupported)
    }

    pub fn read(&self) -> Result<Counters, Error> {
        match *self {}
    }
}

#[cfg(all(test, target_os = "linux"))]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::net::{TcpListener, TcpStream};
    use std::path::Path;

    use super::*;

    /// As root: `RAKITRA_WAF_TEST_PROBE=ebpf/target/bpfel-unknown-none/release/rakitra-probe
    /// cargo test -p rakitra-ebpf -- --ignored`
    #[test]
    #[ignore = "needs the compiled program and CAP_BPF"]
    fn counts_connections_of_the_kernel() {
        let program = std::env::var_os("RAKITRA_WAF_TEST_PROBE").unwrap();
        let monitor = Monitor::load(Path::new(&program)).unwrap();
        let before = monitor.read().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        for _ in 0..3 {
            let client = TcpStream::connect(address).unwrap();
            drop((listener.accept().unwrap(), client));
        }
        drop(listener);
        // Nothing listens there any more.
        assert!(TcpStream::connect(address).is_err());
        let after = monitor.read().unwrap();
        assert!(
            after.accepted >= before.accepted + 3,
            "{before:?} {after:?}"
        );
        assert!(
            after.connects_failed > before.connects_failed,
            "{before:?} {after:?}"
        );
    }
}
