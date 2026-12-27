// SPDX-License-Identifier: AGPL-3.0-only

use std::fmt;

use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::{Context, Filter, Layer, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;

/// Writes JSON lines to standard output, until the guard is dropped.
///
/// A separate thread does the writing. When it cannot keep up, lines are dropped rather than
/// holding up requests (NF-04).
pub(crate) fn start() -> WorkerGuard {
    let (writer, guard) = tracing_appender::non_blocking(std::io::stdout());
    let filter = EnvFilter::try_from_env("RAKITRA_WAF_LOG")
        .unwrap_or_else(|_| EnvFilter::new("warn,rakitra_waf=info,rakitra_control=info"));
    let lines = tracing_subscriber::fmt::layer().json().with_writer(writer);
    tracing_subscriber::registry()
        .with(filter)
        .with(lines.with_filter(NoHandshakeNoise))
        .init();
    guard
}

/// Drops the error Pingora logs for every failed TLS handshake. Scanners cause them all the
/// time, by asking for unknown names or old protocol versions, and could fill the disk.
struct NoHandshakeNoise;

impl<S: Subscriber> Filter<S> for NoHandshakeNoise {
    fn enabled(&self, _: &tracing::Metadata<'_>, _: &Context<'_, S>) -> bool {
        true
    }

    fn event_enabled(&self, event: &Event<'_>, _: &Context<'_, S>) -> bool {
        let mut message = Message(false);
        event.record(&mut message);
        !message.0
    }
}

struct Message(bool);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.0 |= format!("{value:?}").starts_with("Downstream handshake error");
        }
    }
}
