// SPDX-License-Identifier: AGPL-3.0-only
//! Protection against bots and abuse (M5). Tokens of another address and manipulated time are
//! tested in `rakitra-bot`.

use openssl::sha::sha256;

use crate::harness::{Waf, connect, exchange};

fn start(settings: &str) -> Waf {
    Waf::launch(|setup| {
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             {settings}}}",
            setup.upstream
        )
    })
}

fn post(waf: &Waf, target: &str, form: &str) -> String {
    let request = format!(
        "POST {target} HTTP/1.1\r\nHost: shop.test\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{form}",
        form.len()
    );
    exchange(connect(waf.proxy), request.as_bytes())
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).unwrap();
    rest.split_once(end).unwrap().0
}

fn solve(challenge: &str, bits: u32) -> String {
    (0_u64..)
        .find(|number| {
            let hash = sha256(format!("{challenge}:{number}").as_bytes());
            let first = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]);
            first.leading_zeros() >= bits
        })
        .unwrap()
        .to_string()
}

#[test]
fn a_challenge_cannot_be_skipped_or_used_twice() {
    let waf = start("challenge: {mode: block, when: always, difficulty: low}");
    // A client without JavaScript only ever gets the page.
    let page = waf.get("shop.test", "/", "");
    assert!(page.starts_with("HTTP/1.1 403"), "{page}");
    assert_eq!(waf.upstream_requests(), 0);
    let challenge = between(&page, "name=\"challenge\" value=\"", "\"");

    let wrong = post(
        &waf,
        "/.rakitra-waf/challenge",
        &format!("challenge={challenge}&solution=x&back=%2F"),
    );
    assert!(wrong.starts_with("HTTP/1.1 403"), "{wrong}");

    let form = format!(
        "challenge={challenge}&solution={}&back=%2F",
        solve(challenge, 14)
    );
    let solved = post(&waf, "/.rakitra-waf/challenge", &form);
    assert!(solved.starts_with("HTTP/1.1 303"), "{solved}");
    let cookie = between(&solved, "rakitra_pass=", ";");
    let again = post(&waf, "/.rakitra-waf/challenge", &form);
    assert!(again.starts_with("HTTP/1.1 403"), "{again}");

    let cookies = format!("Cookie: rakitra_pass={cookie}; shop=1\r\n");
    let through = waf.get("shop.test", "/", &cookies);
    assert!(through.starts_with("HTTP/1.1 200"), "{through}");
    // The application gets its own cookies only.
    assert!(through.contains("shop=1") && !through.contains("rakitra_pass"));
    let forged = waf.get("shop.test", "/", "Cookie: rakitra_pass=9999999999..00\r\n");
    assert!(forged.starts_with("HTTP/1.1 403"), "{forged}");
}

#[test]
fn limits_requests_and_failed_logins() {
    let waf = start(
        "rate_limits: [{name: api, path: '/api/*', requests: 2, seconds: 60, mode: block}], \
         login_protection: [{name: login, path: /login, failure_status: [200], attempts: 2, \
         username_field: user, mode: block}]",
    );
    for _ in 0..2 {
        assert!(
            waf.get("shop.test", "/api/a", "")
                .starts_with("HTTP/1.1 200")
        );
    }
    let limited = waf.get("shop.test", "/api/a", "");
    assert!(limited.starts_with("HTTP/1.1 429"), "{limited}");

    for _ in 0..2 {
        assert!(post(&waf, "/login", "user=ana").starts_with("HTTP/1.1 200"));
    }
    assert!(post(&waf, "/login", "user=ana").starts_with("HTTP/1.1 429"));
    assert!(post(&waf, "/login", "user=alex").starts_with("HTTP/1.1 200"));

    let locks = waf.ask(&["app", "locks", "shop"]);
    assert_eq!(locks[0]["account"], "a***", "{locks}");
    let id = locks[0]["id"].as_str().unwrap();
    waf.ask(&["app", "unlock", "shop", id]);
    assert!(post(&waf, "/login", "user=ana").starts_with("HTTP/1.1 200"));
}

#[test]
fn a_replayed_request_is_refused() {
    let waf = start("anti_replay: {mode: block, path: /bayar}");
    assert!(post(&waf, "/bayar", "a=1").starts_with("HTTP/1.1 403"));
    // Without a page to get a token from, the first one is never there.
    let token = "Cookie: rakitra_once=9999999999..00\r\n";
    assert!(waf.get("shop.test", "/", token).starts_with("HTTP/1.1 200"));

    // Every HTML page brings a token, which works for one request.
    let page = waf.get("shop.test", "/error", "");
    let token = between(&page, "rakitra_once=", ";");
    let pay = |token: &str| {
        let request = format!(
            "POST /bayar HTTP/1.1\r\nHost: shop.test\r\nCookie: rakitra_once={token}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\nContent-Length: 3\r\n\
             Connection: close\r\n\r\na=1"
        );
        exchange(connect(waf.proxy), request.as_bytes())
    };
    let forged = format!("9{token}");
    assert!(pay(&forged).starts_with("HTTP/1.1 403"));
    let paid = pay(token);
    assert!(paid.starts_with("HTTP/1.1 200"), "{paid}");
    assert!(pay(token).starts_with("HTTP/1.1 403"));
    // The answer has a new one.
    let next = between(&paid, "rakitra_once=", ";");
    assert!(pay(next).starts_with("HTTP/1.1 200"));
}

#[test]
fn a_shared_password_guards_the_application() {
    let waf = start("threshold: 5");
    let file = waf.path("password");
    std::fs::write(&file, "shared-secret\n").unwrap();
    waf.ask(&[
        "app",
        "set",
        "shop",
        "gate.kind=password",
        "--gate-password-file",
        file.to_str().unwrap(),
        "--yes",
    ]);
    let refused = waf.get("shop.test", "/report", "");
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    let wrong = post(&waf, "/.rakitra-waf/login", "password=wrong&back=%2Freport");
    assert!(wrong.starts_with("HTTP/1.1 401"), "{wrong}");
    let form = "password=shared-secret&back=%2F%2Fjahat.test";
    let accepted = post(&waf, "/.rakitra-waf/login", form);
    assert!(accepted.starts_with("HTTP/1.1 303"), "{accepted}");
    // Only addresses of the site itself are returned to.
    assert!(accepted.to_lowercase().contains("location: /\r\n"));
    let cookie = between(&accepted, "rakitra_gate=", ";");
    let cookies = format!("Cookie: rakitra_gate={cookie}\r\n");
    assert!(
        waf.get("shop.test", "/report", &cookies)
            .starts_with("HTTP/1.1 200")
    );
}
