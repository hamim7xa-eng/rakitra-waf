// SPDX-License-Identifier: AGPL-3.0-only
//! Counts events of TCP. The context of a tracepoint is read directly, so no helper that is
//! reserved for GPL programs is needed.

#![no_std]
#![no_main]

use aya_ebpf::EbpfContext;
use aya_ebpf::macros::{map, tracepoint};
use aya_ebpf::maps::PerCpuArray;
use aya_ebpf::programs::TracePointContext;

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

#[tracepoint]
pub fn retransmitted(_context: TracePointContext) -> u32 {
    count(RETRANSMITTED);
    0
}

#[tracepoint]
pub fn state_changed(context: TracePointContext) -> u32 {
    // The layout of sock/inet_sock_set_state: oldstate at 16, newstate at 20.
    // SAFETY: both lie within the record of this tracepoint.
    let (old, new) = unsafe {
        let record = context.as_ptr().cast::<u8>();
        (
            record.add(16).cast::<i32>().read_volatile(),
            record.add(20).cast::<i32>().read_volatile(),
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
