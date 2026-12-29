// SPDX-License-Identifier: AGPL-3.0-only
//! An attack in several stages through the real binary, and the reports of it (EZ-14).

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;

use serde_json::{Value, json};

use crate::accounts::{cookie_of, enroll, enroll_as};
use crate::harness::{Waf, eventually};
use crate::tui::Tty;

/// `shop` blocks, and `blog` only records.
fn attacked() -> (Waf, Value) {
    let waf = Waf::launch(|setup| {
        format!(
            "apps:
- {{name: shop, domains: [shop.test], upstreams: ['{0}'], mode: block}}
- {{name: blog, domains: [blog.test], upstreams: ['{0}'], mode: detect}}
rules:
- {{id: traversal, name: x, detector: path_traversal, mode: block, score: 5}}
- {{id: sqli, name: y, detector: sql_injection, mode: block, score: 5}}
",
            setup.upstream
        )
    });
    for target in ["/a?file=../../etc/passwd", "/b?file=../../etc/passwd"] {
        assert!(waf.get("shop.test", target, "").contains(" 403 "));
    }
    let sql = "/products?id=1%27%20UNION%20SELECT%20password%20FROM%20users--";
    assert!(waf.get("blog.test", sql, "").contains(" 200 "));
    let mut found = Value::Null;
    let grouped = eventually(|| {
        let output = waf.cli(&["incident", "list", "--json"]);
        found = serde_json::from_slice(&output.stdout).unwrap_or_default();
        found[0]["events"] == 3
    });
    assert!(grouped, "{found} {}", waf.logs());
    let first = found[0].clone();
    (waf, first)
}

/// Sends a request to the socket, and returns the head and the body.
fn fetch(waf: &Waf, path: &str) -> (String, Vec<u8>) {
    let mut stream = UnixStream::connect(waf.socket()).unwrap();
    let request =
        format!("GET /api/v1{path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    let end = answer.windows(4).position(|part| part == b"\r\n\r\n");
    let body = answer.split_off(end.unwrap() + 4);
    (String::from_utf8(answer).unwrap().to_lowercase(), body)
}

#[test]
fn an_attack_becomes_a_chain_with_reports() {
    let (waf, incident) = attacked();
    assert_eq!(incident["level"], "high");
    assert_eq!(incident["not_blocked"], 1);
    assert_eq!(incident["apps"], json!(["blog", "shop"]));
    assert_eq!(incident["stages"][0]["stage"], "exploit");
    let id = incident["id"].as_str().unwrap();

    let detail = waf.ask(&["incident", "show", id]);
    let titles = detail["steps"].as_array().unwrap().iter();
    let titles = titles.map(|step| (step["title"].as_str().unwrap(), step["events"].as_u64()));
    assert_eq!(
        titles.collect::<Vec<_>>(),
        [("Path traversal", Some(2)), ("SQL injection", Some(1))]
    );
    let shown = waf.cli(&["incident", "show", id]);
    assert!(String::from_utf8_lossy(&shown.stdout).contains("3 events, 1 not blocked"));

    let events = waf.ask(&["events", "list", "--incident", id]);
    assert_eq!(events.as_array().unwrap().len(), 3);
    assert_eq!(events[0]["incident"], id);
    let other = waf.ask(&["events", "list", "--incident", "INC-0000-0000-0000"]);
    assert_eq!(other, json!([]));

    for (name, start) in [
        ("a.pdf", "%PDF-"),
        ("a.html", "<!doctype html>"),
        ("a.md", "# "),
    ] {
        let path = waf.path(name);
        let output = path.to_str().unwrap();
        waf.ask(&[
            "incident",
            "report",
            id,
            "--output",
            output,
            "--time-zone",
            "Asia/Jakarta",
        ]);
        let report = std::fs::read(&path).unwrap();
        let begin = String::from_utf8_lossy(&report[..start.len()]).to_lowercase();
        assert_eq!(begin, start.to_lowercase(), "{name}");
        // It holds addresses of visitors, and an existing file is never replaced.
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "{name}");
        let again = waf.cli(&["incident", "report", id, "--output", output]);
        assert!(!again.status.success(), "{name}");
        if name != "a.pdf" {
            let text = String::from_utf8(report).unwrap();
            assert!(
                text.contains("Rakitra WAF") && text.contains("UTC+07:00"),
                "{text}"
            );
            assert!(
                text.contains(id) && text.contains("SQL injection"),
                "{text}"
            );
        }
    }

    let (head, body) = fetch(&waf, &format!("/incidents/{id}/report?format=pdf"));
    assert!(head.contains("content-type: application/pdf"), "{head}");
    assert!(
        head.contains("attachment") && body.starts_with(b"%PDF-"),
        "{head}"
    );
    let (head, _) = fetch(&waf, &format!("/incidents/{id}/report?format=exe"));
    assert!(head.starts_with("http/1.1 4"), "{head}");
    let (head, _) = fetch(&waf, "/incidents/INC-0000-0000-0000/report?format=pdf");
    assert!(head.starts_with("http/1.1 404"), "{head}");

    let log = waf.ask(&["audit", "--action", "incident.report"]);
    assert_eq!(log[0]["object"], id, "{log}");
}

#[test]
fn people_only_see_incidents_of_their_applications() {
    let (waf, incident) = attacked();
    let id = incident["id"].as_str().unwrap();
    enroll(&waf);
    let invited = waf.ask(&[
        "user",
        "invite",
        "bo@shop.test",
        "--role",
        "viewer",
        "--app",
        "shop",
    ]);
    let (head, _) = enroll_as(&waf, &invited, "Bo", "bo@shop.test");
    let cookie = cookie_of(&head);
    let get = |path: &str| {
        waf.panel_send(&format!(
            "GET /api/v1{path} HTTP/1.1\r\nHost: {}\r\nCookie: {cookie}\r\n\
             Connection: close\r\n\r\n",
            waf.panel
        ))
    };
    let shown = get(&format!("/incidents/{id}"));
    assert!(shown.starts_with("HTTP/1.1 200"), "{shown}");
    let (_, body) = shown.split_once("\r\n\r\n").unwrap();
    let detail: Value = serde_json::from_str(body).unwrap();
    assert_eq!(detail["incident"]["events"], 2);
    // Everything that this person may see was blocked.
    assert_eq!(detail["incident"]["not_blocked"], 0);
    assert_eq!(detail["left_out"], 0);
    assert!(!body.contains("blog") && !body.contains("SQL"), "{body}");
    let report = get(&format!("/incidents/{id}/report?format=md"));
    assert!(report.starts_with("HTTP/1.1 200"), "{report}");
    assert!(
        !report.contains("blog") && !report.contains("SQL"),
        "{report}"
    );

    waf.ask(&["user", "role", "bo@shop.test", "viewer", "--app", "blog"]);
    assert!(!get(&format!("/incidents/{id}")).contains("traversal"));
}

#[test]
fn opens_an_incident_and_makes_a_report_in_the_tui() {
    let (waf, incident) = attacked();
    let id = incident["id"].as_str().unwrap();
    let mut tty = Tty::open(&waf, 80, "");
    tty.sees("● Online");
    tty.press("3\t", "[Incidents]").sees("▲ High");
    tty.press("\r", id).sees("3 events, 1 not blocked");
    tty.press("r", "Format");
    tty.press("\t", "A new file on this computer");
    let path = waf.path("from-tui");
    let name = path.to_str().unwrap();
    tty.press(&format!("\u{15}{name}"), "from-tui");
    tty.press("\r", "The report is written");
    tty.press("\r", "✓ Written to");
    let report = std::fs::read(path.with_extension("pdf")).unwrap();
    assert!(report.starts_with(b"%PDF-"));
    tty.press("\r", "Path traversal");
}
