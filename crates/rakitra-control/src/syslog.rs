// SPDX-License-Identifier: AGPL-3.0-only
//! Sends events and the audit log to a SIEM (OP-12), as RFC 5424.
//!
//! Messages wait in memory while the server cannot be reached. When there are too many, new ones
//! are dropped and counted, because requests must not wait (NF-04).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use arc_swap::ArcSwap;
use rakitra_client::{SyslogStatus, civil_date};
use rakitra_rules::{SyslogConfig, SyslogFormat, SyslogProtocol};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, watch};
use tokio::time::{sleep, timeout};

use crate::outgoing::{self, PATIENCE, Stream, hostname};
use crate::store::{Audit, NewEntry, now};

const QUEUE: usize = 5000;
/// Longest path in a message. Visitors choose it.
const MAX_PATH: usize = 1024;
const RETRY: Duration = Duration::from_secs(1);
const MAX_RETRY: Duration = Duration::from_secs(30);
/// For messages that still wait when the service stops.
const FAREWELL: Duration = Duration::from_secs(2);

const WARNING: u8 = 4;
const NOTICE: u8 = 5;

pub(crate) struct Syslog {
    config: watch::Sender<Option<SyslogConfig>>,
    queue: mpsc::Sender<String>,
    /// Taken by [`Syslog::run`].
    waiting: Mutex<Option<mpsc::Receiver<String>>>,
    sent: AtomicU64,
    dropped: AtomicU64,
    state: ArcSwap<State>,
    host: String,
}

#[derive(Default)]
struct State {
    connected: bool,
    error: Option<String>,
}

enum Connection {
    Stream(Box<dyn Stream>),
    Datagram(UdpSocket),
}

impl Connection {
    async fn open(config: &SyslogConfig) -> Result<Self, String> {
        let (host, port) = config.target().ok_or("invalid address")?;
        let tls = match config.protocol {
            SyslogProtocol::Tls => true,
            SyslogProtocol::Tcp => false,
            SyslogProtocol::Udp => {
                let failed = |error: std::io::Error| format!("cannot connect: {error}");
                let address = tokio::net::lookup_host((host, port))
                    .await
                    .map_err(failed)?;
                let address = { address }.next().ok_or("unknown server name")?;
                let own = if address.is_ipv4() {
                    "0.0.0.0:0"
                } else {
                    "[::]:0"
                };
                let socket = UdpSocket::bind(own).await.map_err(failed)?;
                socket.connect(address).await.map_err(failed)?;
                return Ok(Self::Datagram(socket));
            }
        };
        let stream = outgoing::connect(host, port, tls, config.ca.as_deref()).await?;
        Ok(Self::Stream(stream))
    }

    async fn send(&mut self, message: &str) -> Result<(), String> {
        let sending = async {
            match self {
                Self::Stream(stream) => {
                    // Its length comes first (RFC 5425 and 6587).
                    let framed = format!("{} {message}", message.len());
                    stream.write_all(framed.as_bytes()).await?;
                    stream.flush().await
                }
                Self::Datagram(socket) => socket.send(message.as_bytes()).await.map(drop),
            }
        };
        match timeout(PATIENCE, sending).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(format!("sending failed: {error}")),
            Err(_) => Err("the server did not accept the message".into()),
        }
    }

    /// Returns when the server has closed the connection. It never has anything to say.
    async fn closed(&mut self) {
        match self {
            Self::Stream(stream) => {
                let mut ignored = [0; 256];
                while matches!(stream.read(&mut ignored).await, Ok(1..)) {}
            }
            Self::Datagram(_) => std::future::pending().await,
        }
    }
}

impl Syslog {
    pub fn new(config: Option<SyslogConfig>) -> Self {
        let (queue, waiting) = mpsc::channel(QUEUE);
        Self {
            config: watch::Sender::new(config),
            queue,
            waiting: Mutex::new(Some(waiting)),
            sent: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            state: ArcSwap::default(),
            host: hostname(),
        }
    }

    pub fn configure(&self, config: Option<&SyslogConfig>) {
        self.config.send_if_modified(|current| {
            let changed = current.as_ref() != config;
            if changed {
                *current = config.cloned();
                self.state.store(Arc::default());
            }
            changed
        });
    }

    pub fn status(&self) -> SyslogStatus {
        let state = self.state.load();
        SyslogStatus {
            connected: state.connected,
            error: state.error.clone(),
            waiting: self.queue.max_capacity() - self.queue.capacity(),
            sent: self.sent.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
        }
    }

    pub fn is_on(&self) -> bool {
        self.format().is_some()
    }

    fn format(&self) -> Option<SyslogFormat> {
        self.config.borrow().as_ref().map(|config| config.format)
    }

    /// A masked entry. Only events are sent, not the recordings of ordinary requests.
    pub fn event(&self, entry: &NewEntry) {
        if let Some(format) = self.format()
            && let Some(message) = event(&self.host, format, entry)
        {
            self.add(message);
        }
    }

    pub fn audit(&self, entry: &Audit) {
        if let Some(format) = self.format() {
            self.add(audit(&self.host, format, entry));
        }
    }

    fn add(&self, message: String) {
        if self.queue.try_send(message).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Sends one message over a connection of its own, and tells whether that worked.
    pub async fn test(&self) -> Result<(), String> {
        let config = self.config.borrow().clone();
        let config = config.ok_or("syslog is not set up")?;
        let message = test(&self.host, config.format);
        Connection::open(&config).await?.send(&message).await
    }

    fn report(&self, connected: bool, error: Option<String>) {
        if let Some(error) = &error
            && self.state.load().error.as_ref() != Some(error)
        {
            tracing::warn!(error, "syslog");
        }
        self.state.store(Arc::new(State { connected, error }));
    }

    /// Sends what is added until `shutdown` becomes true.
    pub async fn run(&self, shutdown: watch::Receiver<bool>) {
        let taken = self
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(mut waiting) = taken else { return };
        // The message that is being sent. It is sent again when that fails.
        let mut next = None;
        let mut connection = None;
        tokio::select! {
            () = self.deliver(&mut waiting, &mut next, &mut connection) => {}
            () = crate::stopped(shutdown) => {}
        }
        // Everyone who could add something is stopping as well.
        let rest = async {
            let Some(connection) = &mut connection else {
                return;
            };
            loop {
                let Some(message) = next.take().or_else(|| waiting.try_recv().ok()) else {
                    return;
                };
                if connection.send(&message).await.is_err() {
                    return;
                }
            }
        };
        let _ = timeout(FAREWELL, rest).await;
    }

    async fn deliver(
        &self,
        waiting: &mut mpsc::Receiver<String>,
        next: &mut Option<String>,
        connection: &mut Option<Connection>,
    ) {
        let mut settings = self.config.subscribe();
        let mut pause = RETRY;
        loop {
            if settings.has_changed().unwrap_or(false) {
                *connection = None;
                pause = RETRY;
            }
            let config = settings.borrow_and_update().clone();
            let Some(config) = config else {
                *next = None;
                while waiting.try_recv().is_ok() {}
                if settings.changed().await.is_err() {
                    return;
                }
                continue;
            };
            let Some(open) = connection else {
                match Connection::open(&config).await {
                    Ok(opened) => {
                        *connection = Some(opened);
                        self.report(true, None);
                    }
                    Err(error) => {
                        self.report(false, Some(error));
                        tokio::select! {
                            () = sleep(pause) => pause = (pause * 2).min(MAX_RETRY),
                            _ = settings.changed() => settings.mark_changed(),
                        }
                    }
                }
                continue;
            };
            if next.is_none() {
                tokio::select! {
                    biased;
                    _ = settings.changed() => {
                        settings.mark_changed();
                        continue;
                    }
                    () = open.closed() => {
                        *connection = None;
                        self.report(false, Some("the server closed the connection".into()));
                        sleep(pause).await;
                        pause = (pause * 2).min(MAX_RETRY);
                        continue;
                    }
                    message = waiting.recv() => *next = message,
                }
            }
            let Some(message) = &next else { return };
            match open.send(message).await {
                Ok(()) => {
                    *next = None;
                    pause = RETRY;
                    self.sent.fetch_add(1, Ordering::Relaxed);
                }
                Err(error) => {
                    *connection = None;
                    self.report(false, Some(error));
                    sleep(pause).await;
                    pause = (pause * 2).min(MAX_RETRY);
                }
            }
        }
    }
}

/// `<132>1 2026-12-27T02:14:09.123Z waf-1 rakitra-waf 812 event - {...}`
fn line(host: &str, severity: u8, time: i64, kind: &str, text: &str) -> String {
    /// Facility `local0`.
    const FACILITY: u8 = 16;
    let priority = FACILITY * 8 + severity;
    let process = std::process::id();
    format!(
        "<{priority}>1 {} {host} rakitra-waf {process} {kind} - {text}",
        timestamp(time)
    )
}

fn timestamp(time: i64) -> String {
    let (year, month, day) = civil_date(time);
    let rest = time.rem_euclid(24 * 60 * 60 * 1000);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000
    )
}

fn event(host: &str, format: SyslogFormat, entry: &NewEntry) -> Option<String> {
    let found = entry.event.as_ref()?;
    let action = if found.blocked { "blocked" } else { "flagged" };
    let severity = if found.blocked { WARNING } else { NOTICE };
    let path: String = entry.path.chars().take(MAX_PATH).collect();
    let text = match format {
        SyslogFormat::Json => {
            let rules = found.hits.iter();
            let rules = rules.map(|(rule, place)| json!({ "id": rule, "location": place }));
            json!({
                "type": "event",
                "id": found.code,
                "time": timestamp(entry.time),
                "app": entry.app,
                "action": action,
                "status": found.status,
                "client": entry.client,
                "country": entry.country,
                "asn": entry.asn,
                "method": entry.method,
                "path": path,
                "score": found.score,
                "threshold": found.threshold,
                "rules": rules.collect::<Vec<_>>(),
                "error": found.error,
            })
            .to_string()
        }
        SyslogFormat::Cef => {
            let mut rules: Vec<_> = found.hits.iter().map(|(rule, _)| rule.as_str()).collect();
            rules.dedup();
            let rules = rules.join(",");
            let first = found.hits.first().map_or("event", |(rule, _)| rule);
            let level = if found.blocked { "7" } else { "4" };
            let status = found.status.map(|status| status.to_string());
            cef(
                [first, action, level],
                &[
                    ("rt", Some(&entry.time.to_string())),
                    ("externalId", Some(&found.code)),
                    ("act", Some(action)),
                    ("src", entry.client.as_deref()),
                    ("requestMethod", Some(&entry.method)),
                    ("request", Some(&path)),
                    ("outcome", status.as_deref()),
                    ("cs1Label", Some("app")),
                    ("cs1", Some(&entry.app)),
                    ("cs2Label", Some("rules")),
                    ("cs2", Some(&rules)),
                    ("cn1Label", Some("score")),
                    ("cn1", Some(&found.score.to_string())),
                    ("reason", found.error.as_deref()),
                ],
            )
        }
    };
    Some(line(host, severity, entry.time, "event", &text))
}

fn audit(host: &str, format: SyslogFormat, entry: &Audit) -> String {
    let text = match format {
        SyslogFormat::Json => json!({
            "type": "audit",
            "time": timestamp(entry.time),
            "actor": entry.actor,
            "interface": entry.interface,
            "action": entry.action,
            "object": entry.object,
            "address": entry.address,
            "result": entry.result,
            "detail": entry.detail,
        })
        .to_string(),
        SyslogFormat::Cef => cef(
            [&entry.action, "audit", "3"],
            &[
                ("rt", Some(&entry.time.to_string())),
                ("suser", Some(&entry.actor)),
                ("act", Some(&entry.action)),
                ("outcome", Some(&entry.result)),
                ("cs1Label", Some("object")),
                ("cs1", Some(&entry.object)),
                ("cs2Label", Some("interface")),
                ("cs2", Some(&entry.interface)),
                ("cs3Label", Some("address")),
                ("cs3", Some(&entry.address)),
                ("msg", Some(&entry.detail)),
            ],
        ),
    };
    let severity = if entry.result == "ok" {
        NOTICE
    } else {
        WARNING
    };
    line(host, severity, entry.time, "audit", &text)
}

fn test(host: &str, format: SyslogFormat) -> String {
    const TEXT: &str = "Test message from Rakitra WAF";
    let text = match format {
        SyslogFormat::Json => json!({ "type": "test", "message": TEXT }).to_string(),
        SyslogFormat::Cef => cef(["test", "test", "1"], &[("msg", Some(TEXT))]),
    };
    line(host, NOTICE, now(), "test", &text)
}

/// `CEF:0|Rakitra|Rakitra WAF|1.0.0|sqli-001|blocked|7|src=203.0.113.9 ...`
fn cef(head: [&str; 3], fields: &[(&str, Option<&str>)]) -> String {
    let plain = |text: &str| text.replace('\\', "\\\\").replace(['\n', '\r'], " ");
    let [class, name, level] = head.map(|part| plain(part).replace('|', "\\|"));
    let version = env!("CARGO_PKG_VERSION");
    let mut text = format!("CEF:0|Rakitra|Rakitra WAF|{version}|{class}|{name}|{level}|");
    let known = fields
        .iter()
        .filter_map(|(key, value)| value.map(|value| (key, value)))
        .filter(|(_, value)| !value.is_empty());
    for (index, (key, value)) in known.enumerate() {
        if index > 0 {
            text.push(' ');
        }
        text.push_str(&format!("{key}={}", plain(value).replace('=', "\\=")));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::NewEvent;

    fn entry() -> NewEntry {
        NewEntry {
            time: 1_798_337_649_123,
            app: "shop".into(),
            client: Some("203.0.113.9".into()),
            country: None,
            asn: None,
            method: "GET".into(),
            path: "/a|b=c\\x".into(),
            event: Some(NewEvent {
                code: "RKT-7F3A-91C2".into(),
                blocked: true,
                status: Some(403),
                score: 5,
                threshold: 5,
                hits: vec![("sqli-001".into(), "query:q\"\n".into())],
                error: None,
            }),
            request: None,
        }
    }

    #[test]
    fn writes_events() {
        let text = event("waf-1", SyslogFormat::Json, &entry()).unwrap();
        let (head, body) = text.split_once(" - ").unwrap();
        let process = std::process::id();
        assert_eq!(
            head,
            format!("<132>1 2026-12-27T02:14:09.123Z waf-1 rakitra-waf {process} event")
        );
        // One line, whatever a visitor sends.
        assert!(!text.contains('\n'));
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["id"], "RKT-7F3A-91C2");
        assert_eq!(body["rules"][0]["location"], "query:q\"\n");
        let ordinary = NewEntry {
            event: None,
            ..entry()
        };
        assert!(event("waf-1", SyslogFormat::Json, &ordinary).is_none());
    }

    #[test]
    fn writes_the_common_event_format() {
        let text = event("waf-1", SyslogFormat::Cef, &entry()).unwrap();
        assert!(text.contains("|sqli-001|blocked|7|rt=1798337649123 externalId=RKT-7F3A-91C2"));
        assert!(text.contains(" src=203.0.113.9 "), "{text}");
        // A visitor cannot add fields.
        assert!(text.contains(r" request=/a|b\=c\\x outcome=403 "), "{text}");
    }

    #[test]
    fn requests_never_wait_for_a_server_that_is_down() {
        let syslog = Syslog::new(Some(SyslogConfig {
            address: "127.0.0.1:1".into(),
            protocol: SyslogProtocol::Tcp,
            format: SyslogFormat::Json,
            ca: None,
        }));
        for _ in 0..QUEUE + 3 {
            syslog.event(&entry());
        }
        let status = syslog.status();
        assert_eq!((status.waiting, status.dropped), (QUEUE, 3));
        let off = Syslog::new(None);
        off.event(&entry());
        assert_eq!(off.status().waiting, 0);
    }
}
