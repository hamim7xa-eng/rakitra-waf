// SPDX-License-Identifier: AGPL-3.0-only
//! Who gets in: CAPTCHA, sign-in with OIDC and LDAP, the waiting room, behaviour, and pages that
//! differ on every visit. The providers are pretend servers on this computer.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};

use openssl::base64::encode_block;

use crate::harness::{Setup, Waf, connect, exchange, free_addresses};

fn start(settings: impl FnOnce(&Path) -> String) -> Waf {
    Waf::launch(|setup: &Setup| {
        let settings = settings(&setup.directory);
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{}'], mode: block, \
             {settings}}}",
            setup.upstream
        )
    })
}

fn post(waf: &Waf, target: &str, headers: &str, form: &str) -> String {
    let request = format!(
        "POST {target} HTTP/1.1\r\nHost: shop.test\r\n{headers}\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{form}",
        form.len()
    );
    exchange(connect(waf.proxy), request.as_bytes())
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let (_, rest) = text.split_once(start).expect(text);
    rest.split_once(end).expect(text).0
}

fn status(response: &str) -> &str {
    response.split(' ').nth(1).unwrap_or_default()
}

/// Answers each HTTP request with what `answer` makes of its path and body.
fn provider(answer: impl Fn(&str, &str) -> (u16, String) + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut head = Vec::new();
            let mut byte = [0];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).to_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
                .unwrap_or(0);
            let mut body = vec![0; length];
            stream.read_exact(&mut body).unwrap();
            let path = head.split(' ').nth(1).unwrap_or_default();
            let (status, text) = answer(path, &String::from_utf8_lossy(&body));
            let _ = write!(
                stream,
                "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    address
}

fn captcha(verify: SocketAddr) -> Waf {
    start(|folder| {
        let secret = folder.join("captcha");
        std::fs::write(&secret, "captcha-secret\n").unwrap();
        format!(
            "challenge: {{mode: block, when: always, difficulty: low, captcha: \
             {{provider: hcaptcha, site_key: site-1, secret_file: '{}', \
             verify_url: 'http://{verify}/verify'}}}}",
            secret.display()
        )
    })
}

#[test]
fn a_captcha_is_checked_with_its_provider() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let record = Arc::clone(&asked);
    let waf = captcha(provider(move |_, body| {
        record.lock().unwrap().push(body.to_owned());
        (
            200,
            format!("{{\"success\":{}}}", body.contains("response=right")),
        )
    }));
    let page = waf.get("shop.test", "/", "");
    assert_eq!(status(&page), "403", "{page}");
    assert!(page.contains("site-1"), "{page}");
    assert!(!page.contains("captcha-secret"), "{page}");

    let answer = |text: &str| {
        let form = format!("h-captcha-response={text}&back=%2F");
        post(&waf, "/.rakitra-waf/challenge", "", &form)
    };
    assert_eq!(status(&answer("wrong")), "403");
    let solved = answer("right");
    assert_eq!(status(&solved), "303", "{solved}");
    assert_eq!(waf.upstream_requests(), 0);
    let cookie = between(&solved, "rakitra_pass=", ";");
    let cookie = format!("Cookie: rakitra_pass={cookie}\r\n");
    assert_eq!(status(&waf.get("shop.test", "/", &cookie)), "200");
    let asked = asked.lock().unwrap().concat();
    assert!(asked.contains("secret=captcha-secret"), "{asked}");
}

#[test]
fn proof_of_work_stands_in_for_a_captcha_that_is_away() {
    let [gone] = free_addresses();
    let waf = captcha(gone);
    let form = "h-captcha-response=right&back=%2F";
    let refused = post(&waf, "/.rakitra-waf/challenge", "", form);
    // Nobody gets in because the provider is away.
    assert_eq!(status(&refused), "403", "{refused}");
    let page = waf.get("shop.test", "/", "");
    assert!(page.contains("name=\"challenge\" value=\""), "{page}");
    assert!(!page.contains("site-1"), "{page}");
}

/// An OIDC provider where everyone is signed in as `email`. It gives back the nonce of the
/// address that a visitor was sent to.
fn oidc(email: &'static str, nonce: Arc<Mutex<String>>) -> SocketAddr {
    let own = Arc::new(Mutex::new(String::new()));
    let issuer = Arc::clone(&own);
    let address = provider(move |path, body| {
        let issuer = issuer.lock().unwrap().clone();
        if path == "/.well-known/openid-configuration" {
            let text = format!(
                "{{\"issuer\":\"{issuer}\",\"authorization_endpoint\":\"{issuer}/authorize\",\
                 \"token_endpoint\":\"{issuer}/token\"}}"
            );
            return (200, text);
        }
        if !body.contains("code=code-1") || !body.contains("client_secret=oidc-secret") {
            return (400, String::new());
        }
        let claims = format!(
            "{{\"iss\":\"{issuer}\",\"aud\":\"shop\",\"exp\":9999999999,\"nonce\":\"{}\",\
             \"email\":\"{email}\",\"email_verified\":true,\"sub\":\"1\"}}",
            nonce.lock().unwrap()
        );
        let claims = encode_block(claims.as_bytes())
            .replace('+', "-")
            .replace('/', "_");
        let claims = claims.trim_end_matches('=');
        (200, format!("{{\"id_token\":\"e30.{claims}.x\"}}"))
    });
    *own.lock().unwrap() = format!("http://{address}");
    address
}

/// Goes through the sign-in, and returns the last answer.
fn sign_in(email: &'static str) -> (Waf, String) {
    let nonce = Arc::new(Mutex::new(String::new()));
    let issuer = oidc(email, Arc::clone(&nonce));
    let waf = start(|folder| {
        let secret = folder.join("oidc");
        std::fs::write(&secret, "oidc-secret").unwrap();
        format!(
            "gate: {{kind: oidc, issuer: 'http://{issuer}', client_id: shop, \
             secret_file: '{}', email_domains: [shop.test]}}",
            secret.display()
        )
    });
    let sent = waf.get("shop.test", "/report", "");
    assert_eq!(status(&sent), "302", "{sent}");
    let location = between(&sent, "/authorize?", "\r\n").to_owned();
    assert!(!location.contains("oidc-secret"), "{location}");
    let state = between(&location, "&state=", "&");
    let (_, given) = location.split_once("&nonce=").unwrap();
    *nonce.lock().unwrap() = given.to_owned();

    let back = format!("/.rakitra-waf/oidc?code=code-1&state={state}");
    // Another browser cannot finish it.
    assert_eq!(status(&waf.get("shop.test", &back, "")), "403");
    let cookie = format!("Cookie: rakitra_state={given}\r\n");
    let answer = waf.get("shop.test", &back, &cookie);
    // And it works once.
    assert_eq!(status(&waf.get("shop.test", &back, &cookie)), "403");
    (waf, answer)
}

#[test]
fn people_sign_in_with_their_company_account() {
    let (waf, answer) = sign_in("ana@shop.test");
    assert_eq!(status(&answer), "303", "{answer}");
    assert!(answer.contains("/report\r\n"), "{answer}");
    let cookie = between(&answer, "rakitra_gate=", ";");
    let cookie = format!("Cookie: rakitra_gate={cookie}\r\n");
    assert_eq!(status(&waf.get("shop.test", "/report", &cookie)), "200");
    assert_eq!(waf.upstream_requests(), 1);
}

#[test]
fn accounts_of_other_companies_do_not_get_in() {
    let (waf, answer) = sign_in("ana@other.test");
    assert_eq!(status(&answer), "403", "{answer}");
    assert_eq!(waf.upstream_requests(), 0);
}

#[test]
fn an_ldap_server_decides_who_gets_in() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream: TcpStream = stream.unwrap();
            let mut request = [0; 512];
            let count = stream.read(&mut request).unwrap();
            let text = String::from_utf8_lossy(&request[..count]).into_owned();
            // A name in the password or another place does not count.
            let right = text.contains("uid=ana,dc=shop") && text.ends_with("right-password");
            let code = if right { 0 } else { 49 };
            let answer = [0x30, 12, 2, 1, 1, 0x61, 7, 0x0a, 1, code, 4, 0, 4, 0];
            stream.write_all(&answer).unwrap();
        }
    });
    let waf = start(|_| {
        format!(
            "gate: {{kind: ldap, ldap_url: 'ldap://{address}', \
             bind_dn: 'uid={{username}},dc=shop'}}"
        )
    });
    assert_eq!(status(&waf.get("shop.test", "/", "")), "401");
    let log_in = |name: &str, password: &str| {
        let form = format!("username={name}&password={password}&back=%2F");
        post(&waf, "/.rakitra-waf/login", "", &form)
    };
    assert_eq!(status(&log_in("ana", "wrong")), "401");
    // LDAP servers accept an empty password without checking it.
    assert_eq!(status(&log_in("ana", "")), "401");
    assert_eq!(status(&log_in("ana%2Cdc%3Dshop", "right-password")), "401");
    let accepted = log_in("ana", "right-password");
    assert_eq!(status(&accepted), "303", "{accepted}");
    let cookie = between(&accepted, "rakitra_gate=", ";");
    let cookie = format!("Cookie: rakitra_gate={cookie}\r\n");
    assert_eq!(status(&waf.get("shop.test", "/", &cookie)), "200");
}

#[test]
fn visitors_wait_until_there_is_room() {
    let waf = start(|_| "waiting_room: {max_visitors: 1, session_seconds: 2}".into());
    let first = waf.get("shop.test", "/", "");
    assert_eq!(status(&first), "200", "{first}");
    let cookie = |answer: &str| {
        let visit = between(answer, "rakitra_visit=", ";");
        format!("Cookie: rakitra_visit={visit}\r\n")
    };
    let first = cookie(&first);
    assert_eq!(status(&waf.get("shop.test", "/", &first)), "200");
    let second = waf.get("shop.test", "/", "");
    assert_eq!(status(&second), "503", "{second}");
    let second = cookie(&second);
    assert_eq!(status(&waf.get("shop.test", "/", &second)), "503");
    assert_eq!(waf.upstream_requests(), 2);
    // The first one sends nothing any more.
    let let_in =
        crate::harness::eventually(|| status(&waf.get("shop.test", "/", &second)) == "200");
    assert!(let_in);
}

#[test]
fn addresses_that_cause_many_errors_are_held() {
    // The upstream of this application answers everything with an error.
    let broken = provider(|_, _| (404, String::new()));
    let waf = Waf::launch(|_| {
        format!(
            "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{broken}'], mode: block, \
             behavior: {{mode: block, not_found: 3, seconds: 60, block_seconds: 60}}}}"
        )
    });
    let answers: Vec<String> = (0..6)
        .map(|n| status(&waf.get("shop.test", &format!("/{n}"), "")).to_owned())
        .collect();
    assert_eq!(answers[..3], ["404", "404", "404"], "{answers:?}");
    assert_eq!(answers[5], "403", "{answers:?}");
}

#[test]
fn pages_look_different_on_every_visit() {
    let page = "<!doctype html><title>Shop</title><form id=\"checkout\"></form>";
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let upstream = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0; 2048];
            let _ = stream.read(&mut request);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{page}",
                page.len()
            );
        }
    });
    let launch = |settings: &str| {
        Waf::launch(|_| {
            format!(
                "apps:\n- {{name: shop, domains: [shop.test], upstreams: ['{upstream}'], \
                 mode: block{settings}}}"
            )
        })
    };
    let waf = launch(", dynamic: {html: true}");
    let (one, two) = (waf.get("shop.test", "/", ""), waf.get("shop.test", "/", ""));
    for answer in [&one, &two] {
        assert_eq!(status(answer), "200", "{answer}");
        assert!(!answer.contains("checkout"), "{answer}");
    }
    let body = |answer: &str| answer.split_once("\r\n\r\n").unwrap().1.to_owned();
    assert_ne!(body(&one), body(&two));
    // Only where it was asked for.
    assert!(launch("").get("shop.test", "/", "").ends_with(page));
}
