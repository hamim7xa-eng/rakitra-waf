// SPDX-License-Identifier: AGPL-3.0-only
//! Counts events of TCP. These are raw tracepoints: attaching them does not read `tracefs`, which
//! only `root` can. Their arguments are read directly, so no helper that is reserved for GPL
//! programs is needed.

#![no_std]
#![no_main]

use aya_ebpf::EbpfContext;
use aya_ebpf::macros::{map, raw_tracepoint};
use aya_ebpf::maps::PerCpuArray;
use aya_ebpf::programs::RawTracePointContext;

#[map]
static COUNTERS: PerCpuArray<u64> = PerCpuArray::with_max_entries(4, 0);

const RETRANSMITTED: u32 = 0;
const ACCEPTED: u32 = 1;
const HANDSHAKES_FAILED: u32 = 2;
const CONNECTS_FAILED: u32 = 3;

// The states of TCP, as the kernel numbers them.
const ESTABLISHED: i32 = 1;
const SYN_SENT: i32 = 2;
const SYN_RECV: i32 = 3;
const CLOSE: i32 = 7;

fn count(index: u32) {
    if let Some(value) = COUNTERS.get_ptr_mut(index) {
        // SAFETY: the entry belongs to this processor.
        unsafe { *value += 1 };
    }
}

#[raw_tracepoint]
pub fn retransmitted(_context: RawTracePointContext) -> i32 {
    count(RETRANSMITTED);
    0
}

#[raw_tracepoint]
pub fn state_changed(context: RawTracePointContext) -> i32 {
    // The arguments of sock/inet_sock_set_state: the socket, the old state, the new state. Each
    // takes 8 bytes.
    // SAFETY: the tracepoint has these three arguments.
    let (old, new) = unsafe {
        let arguments = context.as_ptr().cast::<u64>();
        (
            arguments.add(1).read_volatile() as i32,
            arguments.add(2).read_volatile() as i32,
        )
    };
    match (old, new) {
        (SYN_RECV, ESTABLISHED) => count(ACCEPTED),
        (SYN_RECV, CLOSE) => count(HANDSHAKES_FAILED),
        (SYN_SENT, CLOSE) => count(CONNECTS_FAILED),
        _ => {}
    }
    0
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}
