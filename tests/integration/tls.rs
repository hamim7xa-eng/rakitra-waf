// SPDX-License-Identifier: AGPL-3.0-only

use openssl::ssl::SslVersion;

use crate::certificates::{Authority, Client};
use crate::harness::{Setup, Waf, exchange};

const GET: &[u8] = b"GET /a?b=1 HTTP/1.1\r\nHost: shop.test\r\nConnection: close\r\n\r\n";

/// Applications `shop.test` with HSTS, and `ketat.test`, which requires TLS 1.3.
fn launch(authority: &Authority) -> Waf {
    Waf::launch(
        |Setup {
             directory,
             upstream,
             ..
         }| {
            let app = |name: &str, settings: &str| {
                let (certificate, key) =
                    authority.issue(directory, name, &[&format!("{name}.test")]);
                format!(
                    "- {{name: {name}, domains: [{name}.test], upstreams: ['{upstream}'], \
                 tls: {{certificate: '{}', key: '{}', {settings}}}}}\n",
                    certificate.display(),
                    key.display()
                )
            };
            format!(
                "apps:\n{}{}",
                app("shop", "hsts: true"),
                app("ketat", "min_version: 1.3")
            )
        },
    )
}

#[test]
fn serves_each_name_its_own_certificate() {
    let authority = Authority::new();
    let waf = launch(&authority);
    // The client verifies that the certificate belongs to the name.
    let stream = authority
        .connect(waf.tls, "shop.test", Client::default())
        .unwrap();
    let response = exchange(stream, GET);
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let response = response.to_lowercase();
    assert!(
        response.contains("strict-transport-security: max-age="),
        "{response}"
    );
    assert!(response.contains("x-forwarded-proto: https"), "{response}");

    authority
        .connect(waf.tls, "ketat.test", Client::default())
        .unwrap();
    assert!(
        authority
            .connect(waf.tls, "other.test", Client::default())
            .is_err()
    );
    assert!(!waf.logs().contains("handshake"), "{}", waf.logs());
}

#[test]
fn a_connection_only_reaches_the_application_it_was_opened_for() {
    let authority = Authority::new();
    let waf = launch(&authority);
    let stream = authority
        .connect(waf.tls, "ketat.test", Client::default())
        .unwrap();
    let response = exchange(stream, GET);
    assert!(response.starts_with("HTTP/1.1 421"), "{response}");
    assert_eq!(waf.upstream_requests(), 0);
}

#[test]
fn old_protocol_versions_are_refused() {
    let authority = Authority::new();
    let waf = launch(&authority);
    let up_to = |max_version| Client {
        max_version: Some(max_version),
        ..Client::default()
    };
    authority
        .connect(waf.tls, "shop.test", up_to(SslVersion::TLS1_2))
        .unwrap();
    assert!(
        authority
            .connect(waf.tls, "ketat.test", up_to(SslVersion::TLS1_2))
            .is_err()
    );
    assert!(
        authority
            .connect(waf.tls, "shop.test", up_to(SslVersion::TLS1_1))
            .is_err()
    );
}

#[test]
fn http_is_redirected() {
    let authority = Authority::new();
    let waf = launch(&authority);
    let response = waf.get("SHOP.test:80", "/a?b=1", "");
    assert!(response.starts_with("HTTP/1.1 308"), "{response}");
    let location = format!("https://shop.test:{}/a?b=1\r\n", waf.tls.port());
    assert!(response.contains(&location), "{response}");
    assert_eq!(waf.upstream_requests(), 0);
}

/// One WAF in front of another also shows HTTP/2 towards an upstream.
#[test]
fn verifies_upstream_certificates() {
    let authority = Authority::new();
    let inner = launch(&authority);
    let front = |trusted: &Authority| {
        let port = inner.tls.port();
        Waf::launch(|setup| {
            format!(
                "apps: [{{name: a, domains: [shop.test], upstreams: ['https://127.0.0.1:{port}'], \
                 upstream_http2: true, upstream_tls: {{server_name: shop.test, ca: '{}'}}}}]",
                trusted.write(&setup.directory).display()
            )
        })
    };
    let response = front(&authority).get("shop.test", "/a", "");
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let logs = || inner.logs();
    assert!(
        crate::harness::eventually(|| logs().contains("HTTP/2.0")),
        "{}",
        logs()
    );

    let response = front(&Authority::new()).get("shop.test", "/a", "");
    assert!(response.starts_with("HTTP/1.1 502"), "{response}");
}
