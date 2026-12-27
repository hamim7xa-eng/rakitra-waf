// SPDX-License-Identifier: AGPL-3.0-only
//! Optional observation by eBPF (OP-18). A problem here is logged and changes nothing else.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use rakitra_ebpf::{Counters, Monitor};
use rakitra_rules::EbpfConfig;

#[derive(Default)]
pub(super) struct Observer(Mutex<(Option<PathBuf>, Option<Monitor>)>);

impl Observer {
    /// Loads or removes the program when the configuration changed it.
    pub fn configure(&self, config: &EbpfConfig) {
        let wanted = config.program.clone().filter(|_| config.enabled);
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if state.0 == wanted {
            return;
        }
        state.1 = wanted.as_deref().and_then(|program| {
            Monitor::load(program)
                .map_err(|error| tracing::warn!(%error, "eBPF is not used"))
                .ok()
        });
        state.0 = wanted;
    }

    pub fn counters(&self) -> Option<Counters> {
        let state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.1.as_ref()?.read().ok()
    }
}
