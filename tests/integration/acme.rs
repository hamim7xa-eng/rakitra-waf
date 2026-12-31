// SPDX-License-Identifier: AGPL-3.0-only
//! Runs against Pebble, the test server of Let's Encrypt:
//!
//! ```sh
//! go install github.com/letsencrypt/pebble/v2/cmd/pebble@v2.10.3
//! go install github.com/letsencrypt/pebble/v2/cmd/pebble-challtestsrv@v2.10.3
//! RAKITRA_WAF_TEST_PEBBLE=$(go env GOPATH)/bin cargo test -p rakitra-waf -- --ignored
//! ```

use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use openssl::ssl::{SslConnector, SslMethod, SslVerifyMode};
use openssl::x509::X509;

use crate::certificates::Authority;
use crate::harness::{Waf, connect, eventually, exchange, free_addresses};

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn served_certificate(waf: &Waf) -> Option<X509> {
    certificate_at(waf.tls, "shop.test")
}

/// Whether an authority made it, and not the server itself.
fn is_issued(certificate: &X509) -> bool {
    certificate.issued(certificate) != openssl::x509::X509VerifyResult::OK
}

fn certificate_at(address: SocketAddr, name: &str) -> Option<X509> {
    let mut connector = SslConnector::builder(SslMethod::tls()).unwrap();
    // Pebble makes up a new root each time. The names are checked below instead.
    connector.set_verify(SslVerifyMode::NONE);
    let stream = connector.build().connect(name, connect(address)).ok()?;
    stream.ssl().peer_certificate()
}

#[test]
#[ignore = "needs Pebble, see the top of this file"]
fn obtains_and_keeps_a_certificate() {
    let tools = PathBuf::from(std::env::var_os("RAKITRA_WAF_TEST_PEBBLE").unwrap());
    let [directory, management, dns, panel] = free_addresses();
    let mut processes = Vec::new();
    let remote = format!(", remote: {{listen: '{panel}', names: [waf.test], acme: true}}");
    let waf = Waf::launch_with(
        |_| remote,
        |setup| {
            let authority = Authority::new();
            let ca = authority.write(&setup.directory);
            let (certificate, key) = authority.issue(&setup.directory, "pebble", &["localhost"]);
            let config = serde_json::json!({ "pebble": {
                "listenAddress": directory.to_string(),
                "managementListenAddress": management.to_string(),
                "certificate": certificate,
                "privateKey": key,
                "httpPort": setup.proxy.port(),
                "tlsPort": 1,
                "profiles": { "default": { "description": "", "validityPeriod": 7_776_000 } },
            }});
            let path = setup.directory.join("pebble.json");
            std::fs::write(&path, config.to_string()).unwrap();
            let dns_server = Command::new(tools.join("pebble-challtestsrv"))
                .args([
                    "-defaultIPv4",
                    "127.0.0.1",
                    "-defaultIPv6",
                    "",
                    "-http01",
                    "",
                    "-https01",
                    "",
                ])
                .args([
                    "-tlsalpn01",
                    "",
                    "-doh",
                    "",
                    "-management",
                    "",
                    "-dnsserver",
                    &dns.to_string(),
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            processes.push(Process(dns_server.unwrap()));
            let pebble = Command::new(tools.join("pebble"))
                .arg("-config")
                .arg(&path)
                .args(["-dnsserver", &dns.to_string()])
                .env("PEBBLE_VA_NOSLEEP", "1")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            processes.push(Process(pebble.unwrap()));
            assert!(eventually(
                || std::net::TcpStream::connect(directory).is_ok()
            ));
            format!(
                "acme: {{accept_terms: true, directory: 'https://localhost:{}/dir', ca: '{}', \
             storage: '{}'}}\n\
             storage: {{path: '{}'}}\n\
             apps: [{{name: shop, domains: [shop.test, www.shop.test], upstreams: ['{}'], \
             tls: {{acme: true}}}}]",
                directory.port(),
                ca.display(),
                setup.directory.join("acme").display(),
                setup.directory.join("data/waf.db").display(),
                setup.upstream
            )
        },
    );

    // Until there is a certificate, the site stays reachable over HTTP, and over HTTPS for a CDN.
    assert!(waf.get("shop.test", "/", "").starts_with("HTTP/1.1 200"));

    let list = || String::from_utf8(waf.cli(&["app", "list"]).stdout).unwrap();
    assert!(
        eventually(|| served_certificate(&waf).as_ref().is_some_and(is_issued)),
        "{}\n{}",
        list(),
        waf.logs()
    );
    let certificate = served_certificate(&waf).unwrap();
    let names = certificate.subject_alt_names().unwrap();
    let names: Vec<_> = names.iter().filter_map(|name| name.dnsname()).collect();
    assert_eq!(names, ["shop.test", "www.shop.test"]);
    assert!(
        list().contains("valid for 89 days") || list().contains("valid for 90 days"),
        "{}",
        list()
    );
    assert!(waf.get("shop.test", "/", "").starts_with("HTTP/1.1 308"));

    let stored = waf.config().with_file_name("acme");
    assert_eq!(
        std::fs::metadata(&stored).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let file = std::fs::metadata(stored.join("shop.pem")).unwrap();
    assert_eq!(file.permissions().mode() & 0o777, 0o600);

    // The panel starts with its own certificate, and takes the issued one within a minute.
    let issued = || is_issued(&certificate_at(panel, "waf.test").unwrap());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
    while !issued() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let status = String::from_utf8(waf.cli(&["panel", "status"]).stdout).unwrap();
    assert!(issued(), "{status}\n{}", waf.logs());
    assert!(status.contains("from Let's Encrypt"), "{status}");

    // The stored certificate is used again instead of ordering a new one.
    assert!(waf.cli(&["reload"]).status.success());
    std::thread::sleep(std::time::Duration::from_secs(3));
    let after = served_certificate(&waf).unwrap();
    assert_eq!(after.to_der().unwrap(), certificate.to_der().unwrap());

    let request = b"GET /.well-known/acme-challenge/../../x HTTP/1.1\r\nHost: shop.test\r\n\r\n";
    assert!(exchange(connect(waf.proxy), request).starts_with("HTTP/1.1 308"));
}
