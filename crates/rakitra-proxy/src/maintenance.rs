// SPDX-License-Identifier: AGPL-3.0-only
//! Recurring work. Both services always look at the current configuration, so a reload needs no
//! coordination with them.

use std::time::Duration;

use async_trait::async_trait;
use pingora::server::ShutdownWatch;
use pingora::services::background::BackgroundService;

use crate::acme::Manager;
use crate::gateway::Gateway;

pub(crate) struct Upstreams(pub Gateway);

#[async_trait]
impl BackgroundService for Upstreams {
    async fn start(&self, mut shutdown: ShutdownWatch) {
        loop {
            let state = self.0.state();
            for index in 0..state.snapshot.apps.len() {
                let state = state.clone();
                // Not awaited: a slow upstream must not delay the checks of others.
                tokio::spawn(async move {
                    if let Some(app) = state.app(index) {
                        app.runtime.pool.maintain().await;
                    }
                });
            }
            drop(state);
            if stopped(&mut shutdown, Duration::from_secs(1)).await {
                return;
            }
        }
    }
}

pub(crate) struct Certificates(pub Gateway);

#[async_trait]
impl BackgroundService for Certificates {
    async fn start(&self, mut shutdown: ShutdownWatch) {
        let mut manager = Manager::default();
        loop {
            // The proxy must be listening before the authority checks the domain.
            if stopped(&mut shutdown, Duration::from_secs(2)).await {
                return;
            }
            tokio::select! {
                () = manager.run(&self.0) => {}
                _ = shutdown.wait_for(|stop| *stop) => return,
            }
        }
    }
}

async fn stopped(shutdown: &mut ShutdownWatch, pause: Duration) -> bool {
    tokio::time::timeout(pause, shutdown.wait_for(|stop| *stop))
        .await
        .is_ok()
}
