// SPDX-License-Identifier: AGPL-3.0-only
//! Accounts through the real binary: created with the CLI, used in the panel.

use serde_json::{Value, json};

use crate::harness::{Waf, eventually};

/// Sends what a browser would, and returns the head and the body of the answer.
fn post(waf: &Waf, path: &str, cookie: &str, body: &Value) -> (String, Value) {
    let body = body.to_string();
    let address = waf.panel;
    let answer = waf.panel_send(&format!(
        "POST /api/v1{path} HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\n\
         Cookie: {cookie}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    ));
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    (head.into(), serde_json::from_str(body).unwrap_or_default())
}

fn me(waf: &Waf, cookie: &str) -> String {
    waf.panel_send(&format!(
        "GET /api/v1/auth/me HTTP/1.1\r\nHost: {}\r\nCookie: {cookie}\r\n\
         Connection: close\r\n\r\n",
        waf.panel
    ))
}

pub const PASSWORD: &str = "correct horse battery";

/// Creates the first account, `ana@shop.test`. Returns the last answer, with the session in the
/// head and the recovery codes in the body.
pub fn enroll(waf: &Waf) -> (String, Value) {
    let setup = waf.ask(&["init", "--web"]);
    enroll_as(waf, &setup, "Ana", "ana@shop.test")
}

/// Creates the account of an invitation.
pub fn enroll_as(waf: &Waf, setup: &Value, name: &str, email: &str) -> (String, Value) {
    let choice = json!({
        "token": setup["token"], "name": name, "email": email, "password": PASSWORD,
    });
    let (head, shown) = post(waf, "/auth/enroll", "", &choice);
    assert!(head.starts_with("HTTP/1.1 200"), "{head} {shown}");
    let secret = totp_rs::Secret::try_from_base32(shown["secret"].as_str().unwrap()).unwrap();
    let totp = totp_rs::Builder::new().with_secret(secret).build().unwrap();
    let code = totp.generate_current().to_string();
    let confirmation = json!({ "token": setup["token"], "code": code });
    let (head, done) = post(waf, "/auth/confirm", "", &confirmation);
    assert!(head.starts_with("HTTP/1.1 200"), "{head} {done}");
    (head, done)
}

/// The session in the head of an answer.
pub fn cookie_of(head: &str) -> String {
    let lower = head.to_lowercase();
    let cookie = lower.split("set-cookie: ").nth(1).unwrap();
    cookie.split(';').next().unwrap().to_owned()
}

#[test]
fn the_panel_needs_an_account_that_the_server_allowed() {
    let mut waf = Waf::start("block");
    for path in [
        "apps",
        "events/RKT-0000-0000",
        "exceptions",
        "doctor",
        "users",
    ] {
        let response = waf.panel_get("127.0.0.1", &format!("/api/v1/{path}"));
        assert!(response.starts_with("HTTP/1.1 401"), "{path}: {response}");
    }
    // Storage opens after the socket.
    let ready = eventually(|| waf.cli(&["user", "list"]).status.success());
    assert!(ready, "{}", waf.logs());
    assert_eq!(waf.ask(&["user", "list"]), json!([]));
    // Without a terminal nobody can be asked.
    assert!(!waf.cli(&["init"]).status.success());

    let (head, _) = enroll(&waf);
    let cookie = &cookie_of(&head);

    assert!(me(&waf, cookie).contains(r#""role":"admin""#));
    assert!(!waf.cli(&["init", "--web"]).status.success());
    waf.restart();
    assert!(eventually(|| me(&waf, cookie).contains(r#""role":"admin""#)));

    let created = waf.ask(&[
        "token",
        "add",
        "ci",
        "--scope",
        "apps:read",
        "--app",
        "shop",
        "--expires",
        "30d",
    ]);
    let token = created["token"].as_str().unwrap();
    let apps = waf.panel_send(&format!(
        "GET /api/v1/apps HTTP/1.1\r\nHost: {}\r\nAuthorization: Bearer {token}\r\n\
         Connection: close\r\n\r\n",
        waf.panel
    ));
    assert!(apps.contains("shop") && !apps.contains("down"), "{apps}");

    // Nobody can lock everyone out by accident, but the way back in is on the server.
    assert!(
        !waf.cli(&["user", "disable", "ana@shop.test"])
            .status
            .success()
    );
    waf.ask(&["user", "reset", "ana@shop.test"]);
    assert!(me(&waf, cookie).starts_with("HTTP/1.1 401"));

    let log = waf.ask(&["audit"]);
    let actions: Vec<_> = log
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        [
            "user.reset",
            "user.disable",
            "token.create",
            "user.invite",
            "user.enroll",
            "user.invite"
        ],
        "{log}"
    );
    // The system reports who uses the socket.
    let uid = std::fs::metadata(waf.config()).unwrap();
    let uid = std::os::unix::fs::MetadataExt::uid(&uid);
    let actor = log[0]["actor"].as_str().unwrap();
    let expected = if uid == 0 {
        "root".into()
    } else {
        format!("uid {uid}")
    };
    assert!(actor.contains(&expected), "{actor}");
}
