// SPDX-License-Identifier: AGPL-3.0-only
//! A crashing engine must not let requests through (NF-05), and configuration can be replaced
//! while the proxy is running (NF-02).
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use pingora::prelude::Server;
use pingora::server::configuration::ServerConf;
use rakitra_engine::{Check, Detector, Effect, Inspection, Match, Mode, Rule};
use rakitra_proxy::{Finished, Gateway, Observation, Observer, add_to_server};
use rakitra_rules::{Config, ProxyConfig, Snapshot};

struct Nobody;
impl Observer for Nobody {
    fn observe(&self, _: &Observation<'_>) {}
    fn finish(&self, _: &Finished<'_>) {}
}

struct Panics;
impl Detector for Panics {
    fn inspect(&self, _: &Inspection<'_>) -> Result<Option<Match>, String> {
        panic!("simulated detector bug")
    }
}

fn snapshot(upstream: SocketAddr, on_engine_error: &str) -> Snapshot {
    let config = Config::parse(&format!(
        "version: 1\nproxy: {{listen: ['127.0.0.1:1']}}\n\
         apps: [{{name: a, domains: [a.test], upstreams: ['{upstream}'], mode: block, \
         on_engine_error: {on_engine_error}}}]"
    ))
    .unwrap();
    let mut snapshot = Snapshot::compile(&config).unwrap();
    snapshot.apps[0].policy.rules.push(Rule {
        id: "broken".into(),
        name: "broken".into(),
        effect: Effect::Score(1),
        expires: None,
        mode: Mode::Block,
        check: Check::Request(Box::new(Panics)),
    });
    snapshot
}

fn get(address: SocketAddr) -> String {
    let mut stream = (0..100)
        .find_map(|_| {
            TcpStream::connect(address)
                .inspect_err(|_| std::thread::sleep(Duration::from_millis(50)))
                .ok()
        })
        .expect("proxy did not start");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: a.test\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn rejects_when_the_engine_panics() {
    let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream_address = upstream.local_addr().unwrap();
    let served = Arc::new(AtomicUsize::new(0));
    let counter = served.clone();
    std::thread::spawn(move || {
        for stream in upstream.incoming() {
            let mut stream = stream.unwrap();
            counter.fetch_add(1, Ordering::SeqCst);
            let _ = stream.read(&mut [0; 4096]);
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });

    let address = {
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        probe.local_addr().unwrap()
    };
    let (gateway, _) =
        Gateway::new(snapshot(upstream_address, "reject"), Arc::new(Nobody)).unwrap();
    let handle = gateway.clone();
    std::thread::spawn(move || {
        let mut server = Server::new_with_opt_and_conf(None, ServerConf::default());
        server.bootstrap();
        let listen = ProxyConfig {
            listen: vec![address],
            listen_tls: vec![],
            https_port: 443,
            body_memory_mb: 1,
        };
        add_to_server(&mut server, gateway, &listen).unwrap();
        server.run(Default::default());
    });

    let response = get(address);
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    assert!(response.contains("RKT-"), "{response}");
    assert_eq!(
        served.load(Ordering::SeqCst),
        0,
        "request reached the application"
    );

    handle.replace(snapshot(upstream_address, "pass")).unwrap();
    let response = get(address);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
}
