// SPDX-License-Identifier: AGPL-3.0-only
//! Metrics in the text format of Prometheus (OP-09).

use std::convert::Infallible;
use std::fmt::Write;
use std::pin::pin;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::http::{Method, Request, Response, StatusCode, header};
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use rakitra_rules::MetricsConfig;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

use super::Manager;
use crate::accounts::hash;
use crate::secrets;
use crate::store::{Histogram, now};

pub(crate) const CONTENT_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";
/// Connections at the same time. One program reads this, once every few seconds.
const CONNECTIONS: usize = 16;
/// For a whole connection.
const PATIENCE: Duration = Duration::from_secs(10);
/// Until an address that could not be used is tried again.
const RETRY: Duration = Duration::from_secs(30);

pub(super) struct Listener {
    config: watch::Sender<Option<MetricsConfig>>,
    /// Whether it listens, and why not.
    state: Mutex<(bool, Option<String>)>,
    /// When the process started.
    started: i64,
}

impl Listener {
    pub fn new(config: Option<MetricsConfig>) -> Self {
        Self {
            config: watch::Sender::new(config),
            state: Mutex::default(),
            started: now(),
        }
    }

    pub fn configure(&self, config: Option<&MetricsConfig>) {
        self.config.send_if_modified(|current| {
            let changed = current.as_ref() != config;
            if changed {
                *current = config.cloned();
                self.report(false, None);
            }
            changed
        });
    }

    pub fn state(&self) -> (bool, Option<String>) {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn report(&self, listening: bool, error: Option<String>) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = (listening, error);
    }
}

impl Manager {
    /// Answers Prometheus until `shutdown` becomes true. Follows the configuration.
    pub(super) async fn serve_metrics(&self, shutdown: watch::Receiver<bool>) {
        let mut settings = self.metrics.config.subscribe();
        let mut stop = pin!(crate::stopped(shutdown));
        loop {
            let config = settings.borrow_and_update().clone();
            let serve = async {
                let Some(config) = config else {
                    return std::future::pending().await;
                };
                match TcpListener::bind(config.listen).await {
                    Ok(listener) => {
                        self.metrics.report(true, None);
                        tracing::info!(listen = %config.listen, "metrics");
                        self.accept(listener, &config).await;
                    }
                    Err(error) => {
                        tracing::error!(%error, listen = %config.listen, "metrics unavailable");
                        self.metrics.report(false, Some(error.to_string()));
                        sleep(RETRY).await;
                    }
                }
            };
            tokio::select! {
                () = serve => {}
                _ = settings.changed() => {}
                () = &mut stop => return,
            }
        }
    }

    async fn accept(&self, listener: TcpListener, config: &MetricsConfig) {
        let mut open = FuturesUnordered::new();
        loop {
            tokio::select! {
                accepted = listener.accept(), if open.len() < CONNECTIONS => match accepted {
                    Ok((stream, _)) => open.push(timeout(PATIENCE, self.connection(stream, config))),
                    // For example too many open files.
                    Err(error) => {
                        tracing::warn!(%error, "metrics: accept");
                        sleep(Duration::from_secs(1)).await;
                    }
                },
                Some(_) = open.next() => {}
            }
        }
    }

    async fn connection(&self, stream: TcpStream, config: &MetricsConfig) {
        let service = service_fn(async |request: Request<Incoming>| {
            Ok::<_, Infallible>(self.answer(&request, config).await)
        });
        // Errors are those of the other side.
        let _ = hyper::server::conn::http1::Builder::new()
            .keep_alive(false)
            .serve_connection(TokioIo::new(stream), service)
            .await;
    }

    async fn answer(
        &self,
        request: &Request<Incoming>,
        config: &MetricsConfig,
    ) -> Response<Full<Bytes>> {
        let say = |status: StatusCode, text: String| {
            let mut response = Response::new(Full::new(Bytes::from(text)));
            *response.status_mut() = status;
            let content_type = header::HeaderValue::from_static(CONTENT_TYPE);
            response
                .headers_mut()
                .insert(header::CONTENT_TYPE, content_type);
            response
        };
        if let Some(file) = &config.token_file {
            let token = match secrets::read(file).await {
                Ok(token) => token,
                Err(error) => {
                    tracing::error!(error, "metrics");
                    let text = "the token cannot be read, see the log\n";
                    return say(StatusCode::SERVICE_UNAVAILABLE, text.into());
                }
            };
            let given = request.headers().get(header::AUTHORIZATION);
            let given = given.and_then(|value| value.to_str().ok()?.strip_prefix("Bearer "));
            // Comparing hashes takes the same time however much of it is right.
            if given.is_none_or(|given| hash(given) != hash(&token)) {
                let mut refused = say(StatusCode::UNAUTHORIZED, "token required\n".into());
                let scheme = header::HeaderValue::from_static("Bearer");
                refused
                    .headers_mut()
                    .insert(header::WWW_AUTHENTICATE, scheme);
                return refused;
            }
        }
        if request.uri().path() != "/metrics" {
            return say(StatusCode::NOT_FOUND, "see /metrics\n".into());
        }
        if !matches!(*request.method(), Method::GET | Method::HEAD) {
            return say(StatusCode::METHOD_NOT_ALLOWED, "use GET\n".into());
        }
        say(StatusCode::OK, self.metrics_text(|_| true))
    }

    /// The metrics of the chosen applications, and those of the server.
    pub(crate) fn metrics_text(&self, chosen: impl Fn(&str) -> bool) -> String {
        let mut totals = self.recorder.totals();
        totals.retain(|app, _| chosen(app));
        let mut apps = self.plane.apps();
        apps.retain(|app| chosen(&app.name));
        let mut text = Text::default();

        text.family(
            "requests_total",
            "counter",
            "Requests, by what happened to them",
        );
        for (app, total) in &totals {
            let tally = &total.tally;
            let passed = tally
                .requests
                .saturating_sub(tally.blocked)
                .saturating_sub(tally.flagged);
            let results = [
                ("passed", passed),
                ("flagged", tally.flagged),
                ("blocked", tally.blocked),
            ];
            for (result, count) in results {
                text.sample("", &[("app", app), ("result", result)], count);
            }
        }
        text.family(
            "error_responses_total",
            "counter",
            "Error responses, without blocked requests",
        );
        for (app, total) in &totals {
            let tally = &total.tally;
            for (class, count) in [("4xx", tally.client_errors), ("5xx", tally.server_errors)] {
                text.sample("", &[("app", app), ("class", class)], count);
            }
        }
        text.family("rule_matches_total", "counter", "Matches of each rule");
        for (app, total) in &totals {
            for (rule, count) in &total.matches {
                text.sample("", &[("app", app), ("rule", rule)], count);
            }
        }
        text.family(
            "inspection_duration_seconds",
            "histogram",
            "Time that inspecting a request added",
        );
        for (app, total) in &totals {
            let tally = &total.tally;
            // 64 microseconds to 0.13 seconds.
            text.histogram(app, &tally.inspection, tally.inspection_sum, 6..18);
        }
        text.family(
            "request_duration_seconds",
            "histogram",
            "Time from a request to the end of its answer",
        );
        for (app, total) in &totals {
            let tally = &total.tally;
            // 1 millisecond to 34 seconds.
            text.histogram(app, &tally.total, tally.total_sum, 10..26);
        }

        text.family("upstream_healthy", "gauge", "Whether an upstream answers");
        let upstreams = || {
            apps.iter()
                .flat_map(|app| app.upstreams.iter().map(move |upstream| (app, upstream)))
        };
        for (app, upstream) in upstreams() {
            let labels = [("app", &*app.name), ("upstream", &*upstream.address)];
            text.sample("", &labels, u8::from(upstream.healthy));
        }
        text.family(
            "upstream_active_requests",
            "gauge",
            "Requests in progress at an upstream",
        );
        for (app, upstream) in upstreams() {
            let labels = [("app", &*app.name), ("upstream", &*upstream.address)];
            text.sample("", &labels, upstream.active);
        }
        text.family(
            "certificate_expiry_days",
            "gauge",
            "Days until the certificate ends",
        );
        for app in &apps {
            let days = app
                .certificate
                .as_ref()
                .and_then(|certificate| certificate.days_left);
            if let Some(days) = days {
                text.sample("", &[("app", &app.name)], days);
            }
        }

        let version = env!("CARGO_PKG_VERSION");
        text.family("build_info", "gauge", "Version of the program");
        text.sample("", &[("version", version)], 1);
        text.single(
            "storage_available",
            "gauge",
            "Whether the database can be used",
            u8::from(self.store.get().is_some()),
        );
        text.single(
            "events_dropped_total",
            "counter",
            "Events and recordings that were not stored",
            self.recorder.dropped(),
        );
        text.single(
            "notifications_dropped_total",
            "counter",
            "Notifications that did not fit in the queue",
            self.recorder.alerts.dropped(),
        );
        if self.recorder.syslog.is_on() {
            let syslog = self.recorder.syslog.status();
            text.single(
                "syslog_connected",
                "gauge",
                "Whether the syslog server can be reached",
                u8::from(syslog.connected),
            );
            text.single(
                "syslog_waiting",
                "gauge",
                "Syslog messages that wait to be sent",
                syslog.waiting,
            );
            text.single(
                "syslog_sent_total",
                "counter",
                "Syslog messages that were sent",
                syslog.sent,
            );
            text.single(
                "syslog_dropped_total",
                "counter",
                "Syslog messages that did not fit in the queue",
                syslog.dropped,
            );
        }
        if let Some(seen) = self.observer.counters() {
            for (name, help, count) in [
                (
                    "tcp_retransmitted_total",
                    "TCP segments of the server that were sent again",
                    seen.retransmitted,
                ),
                (
                    "tcp_accepted_total",
                    "TCP connections that were opened to the server",
                    seen.accepted,
                ),
                (
                    "tcp_handshakes_failed_total",
                    "TCP connections to the server that were not finished",
                    seen.handshakes_failed,
                ),
                (
                    "tcp_connects_failed_total",
                    "TCP connections from the server that could not be made",
                    seen.connects_failed,
                ),
            ] {
                text.single(name, "counter", help, count);
            }
        }
        text.process(self.metrics.started);
        text.0
    }
}

/// The last family that was started comes first in the names of its samples.
#[derive(Default)]
struct Text(String, String);

impl Text {
    fn family(&mut self, name: &str, kind: &str, help: &str) {
        self.start(format!("rakitra_waf_{name}"), kind, help);
    }

    fn start(&mut self, name: String, kind: &str, help: &str) {
        // Writing to a string does not fail.
        let _ = writeln!(self.0, "# HELP {name} {help}\n# TYPE {name} {kind}");
        self.1 = name;
    }

    fn sample(&mut self, suffix: &str, labels: &[(&str, &str)], value: impl std::fmt::Display) {
        let labels: Vec<_> = labels
            .iter()
            .map(|(name, value)| {
                let value = value
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n");
                format!("{name}=\"{value}\"")
            })
            .collect();
        let labels = match &*labels.join(",") {
            "" => String::new(),
            labels => format!("{{{labels}}}"),
        };
        let _ = writeln!(self.0, "{}{suffix}{labels} {value}", self.1);
    }

    fn single(&mut self, name: &str, kind: &str, help: &str, value: impl std::fmt::Display) {
        self.family(name, kind, help);
        self.sample("", &[], value);
    }

    /// With a bucket for each doubling: two to these powers, in microseconds.
    fn histogram(
        &mut self,
        app: &str,
        counts: &Histogram,
        sum: Duration,
        powers: std::ops::Range<u32>,
    ) {
        for power in powers {
            let limit = 1_u64 << power;
            let seconds = Duration::from_micros(limit).as_secs_f64().to_string();
            let labels = [("app", app), ("le", &*seconds)];
            self.sample("_bucket", &labels, counts.below(limit));
        }
        self.sample("_bucket", &[("app", app), ("le", "+Inf")], counts.count());
        self.sample("_sum", &[("app", app)], sum.as_secs_f64());
        self.sample("_count", &[("app", app)], counts.count());
    }

    /// With the names that every program uses.
    fn process(&mut self, started: i64) {
        let start = started / 1000;
        self.start(
            "process_start_time_seconds".into(),
            "gauge",
            "When the process started",
        );
        self.sample("", &[], start);
        // Only Linux has these.
        let memory = std::fs::read_to_string("/proc/self/status").ok();
        let memory = memory.and_then(|text| {
            let line = text.lines().find_map(|line| line.strip_prefix("VmRSS:"))?;
            line.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok()
        });
        if let Some(memory) = memory {
            self.start(
                "process_resident_memory_bytes".into(),
                "gauge",
                "Memory in use",
            );
            self.sample("", &[], memory * 1024);
        }
        if let Ok(files) = std::fs::read_dir("/proc/self/fd") {
            self.start(
                "process_open_fds".into(),
                "gauge",
                "Open files and connections",
            );
            self.sample("", &[], files.count());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_prometheus_reads() {
        let mut text = Text::default();
        text.family("requests_total", "counter", "Requests");
        text.sample("", &[("app", "a\"b\\c\nd")], 3);
        assert_eq!(
            text.0,
            "# HELP rakitra_waf_requests_total Requests\n# TYPE rakitra_waf_requests_total \
             counter\nrakitra_waf_requests_total{app=\"a\\\"b\\\\c\\nd\"} 3\n"
        );
    }

    #[test]
    fn buckets_contain_the_smaller_ones() {
        let mut counts = Histogram::default();
        for micros in [10, 100, 1000, 10_000_000] {
            counts.add(Duration::from_micros(micros));
        }
        let mut text = Text::default();
        text.family("x", "histogram", "x");
        text.histogram("shop", &counts, Duration::from_millis(10_001), 6..12);
        for line in [
            "rakitra_waf_x_bucket{app=\"shop\",le=\"0.000064\"} 1",
            "rakitra_waf_x_bucket{app=\"shop\",le=\"0.000128\"} 2",
            "rakitra_waf_x_bucket{app=\"shop\",le=\"0.001024\"} 3",
            "rakitra_waf_x_bucket{app=\"shop\",le=\"+Inf\"} 4",
            "rakitra_waf_x_sum{app=\"shop\"} 10.001",
            "rakitra_waf_x_count{app=\"shop\"} 4",
        ] {
            assert!(
                text.0.lines().any(|found| found == line),
                "{line}\n{}",
                text.0
            );
        }
    }
}
