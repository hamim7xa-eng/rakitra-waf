// SPDX-License-Identifier: AGPL-3.0-only
//! Changes single applications while the proxy runs.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;

use crate::certificates::{Authority, Client};
use crate::harness::{TRAVERSAL_RULE, Upstream, Waf, eventually, exchange, free_addresses};

const ATTACK: &str = "/search?q=../../../etc/passwd";

fn status(waf: &Waf, host: &str, target: &str) -> String {
    waf.get(host, target, "")[9..12].to_owned()
}

#[test]
fn applications_are_changed_while_running_and_comments_stay() {
    let mut upstream = String::new();
    let waf = Waf::launch(|setup| {
        upstream = setup.upstream.to_string();
        format!(
            "apps:
  # Owned by the web team.
  - name: shop
    domains: [shop.test]
    upstreams: ['{upstream}'] # old server
    mode: block
{TRAVERSAL_RULE}"
        )
    });
    let original = std::fs::read_to_string(waf.config()).unwrap();
    assert_eq!(status(&waf, "shop.test", ATTACK), "403");

    let add = ["app", "add", "blog", "--domain", "blog.test", "--upstream"];
    let added = waf.ask(&[&add[..], &[&upstream, "threshold=3", "--yes"]].concat());
    assert_eq!(added["version"], 2, "{added}");
    // New applications only record.
    assert_eq!(status(&waf, "blog.test", ATTACK), "200");
    waf.ask(&["app", "mode", "blog", "block", "--yes"]);
    assert_eq!(status(&waf, "blog.test", ATTACK), "403");

    let domains = "domains=[\"shop.test\",\"www.shop.test\"]";
    waf.ask(&["app", "set", "shop", domains, "limits.depth=16", "--yes"]);
    assert_eq!(status(&waf, "www.shop.test", "/"), "200");
    let text = std::fs::read_to_string(waf.config()).unwrap();
    assert!(text.contains("# Owned by the web team.") && text.contains("# old server"));

    let off = ["app", "mode", "shop", "off", "--yes"];
    assert!(!waf.cli(&off).status.success());
    let off = [&off[..], &["--reason", "test", "--for", "1h"]].concat();
    assert!(!waf.cli(&off).status.success(), "nobody agreed");
    waf.ask(&[&off[..], &["--accept-loosening"]].concat());
    assert_eq!(status(&waf, "shop.test", ATTACK), "200");
    let apps = waf.ask(&["app", "list"]);
    assert!(apps[0]["paused_until"].is_i64(), "{apps}");

    waf.ask(&["app", "remove", "blog", "--yes"]);
    assert_ne!(status(&waf, "blog.test", "/"), "200");
    waf.ask(&["app", "mode", "shop", "block", "--yes"]);
    assert_eq!(status(&waf, "shop.test", ATTACK), "403");
    waf.ask(&[
        "app",
        "set",
        "shop",
        "domains=[\"shop.test\"]",
        "limits.depth=32",
        "--yes",
        "--accept-loosening",
    ]);
    let audit = waf.ask(&["audit", "--action", "app."]);
    assert!(audit.as_array().unwrap().len() >= 7, "{audit}");

    let end = std::fs::read_to_string(waf.config()).unwrap();
    // What was changed and put back is written out, everything else is as it was.
    let kept = |text: &str| -> Vec<String> {
        let lines = text.lines().map(|line| line.replace([' ', '\''], ""));
        lines.filter(|line| !line.is_empty()).collect()
    };
    let missing: Vec<_> = kept(&original)
        .into_iter()
        .filter(|line| !kept(&end).contains(line))
        .collect();
    assert_eq!(missing, Vec::<String>::new(), "{end}");
}

/// What the wizard does, from a test of the upstream to a protected application.
#[test]
fn an_application_is_tested_added_and_checked() {
    let waf = Waf::launch(|_| {
        "apps: []
rules:
  - {id: xss-001, name: XSS, detector: xss, mode: block}
"
        .into()
    });
    let upstream = Upstream::start("one");
    let address = upstream.address.to_string();
    let answer = waf.ask(&["app", "probe", &address]);
    assert_eq!(answer["status"], 200, "{answer}");
    let [closed] = free_addresses();
    let failed = waf.cli(&["app", "probe", &closed.to_string()]);
    let text = String::from_utf8_lossy(&failed.stdout).into_owned();
    assert!(
        !failed.status.success() && text.contains("refused the connection"),
        "{text}"
    );
    let own = waf.cli(&["app", "probe", &waf.proxy.to_string()]);
    let text = String::from_utf8_lossy(&own.stdout).into_owned();
    assert!(text.contains("own address"), "{text}");

    let authority = Authority::new();
    let (certificate, key) = authority.issue(&waf.path(""), "upload", &["shop.localhost"]);
    let (certificate, key) = (certificate.to_str().unwrap(), key.to_str().unwrap());
    let add = |name: &str| {
        let domain = format!("{name}.localhost");
        let arguments = [
            "app",
            "add",
            name,
            "--domain",
            &domain,
            "--upstream",
            &address,
            "--profile",
            "wordpress",
            "--certificate",
            certificate,
            "--key",
            key,
            "mode=block",
            "--yes",
        ];
        waf.ask(&arguments)
    };
    let added = add("shop");
    assert_eq!(added["applied"], true, "{added}");

    let text = std::fs::read_to_string(waf.config()).unwrap();
    assert!(text.contains("shop-wp-xmlrpc"), "{text}");
    assert!(!text.contains("PRIVATE KEY"), "{text}");
    let stored = std::fs::read_dir(waf.path("data/tls")).unwrap();
    let stored: Vec<_> = stored.map(|file| file.unwrap()).collect();
    assert_eq!(stored.len(), 2);
    for file in &stored {
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let stream = authority
        .connect(waf.tls, "shop.localhost", Client::default())
        .unwrap();
    let request = "GET /xmlrpc.php HTTP/1.1\r\nHost: shop.localhost\r\nConnection: close\r\n\r\n";
    // Rules of a profile only record.
    let response = exchange(stream, request.as_bytes());
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    let recorded = || {
        let events = waf.ask(&["events", "list", "--rule", "shop-wp-xmlrpc"]);
        !events.as_array().unwrap().is_empty()
    };
    assert!(eventually(recorded));

    let check = waf.ask(&["app", "check", "shop"]);
    assert_eq!(check["visit"]["passed"], true, "{check}");
    assert_eq!(check["attack"]["status"], 403, "{check}");
    assert!(check["attack"]["event"].is_string(), "{check}");
    waf.ask(&[
        "app",
        "mode",
        "shop",
        "detect",
        "--yes",
        "--accept-loosening",
    ]);
    let check = waf.ask(&["app", "check", "shop"]);
    assert_eq!(check["attack"]["status"], 200, "{check}");
    assert_eq!(check["attack"]["passed"], true, "{check}");

    // The rules of the profile go away with the application.
    waf.ask(&["app", "remove", "shop", "--yes"]);
    let text = std::fs::read_to_string(waf.config()).unwrap();
    assert!(
        !text.contains("shop-wp") && text.contains("xss-001"),
        "{text}"
    );
    let logs = waf.logs();
    assert!(!logs.contains("PRIVATE KEY"), "{logs}");
}

/// Sends a form to the management API, as someone on the server.
fn send_form(waf: &Waf, path: &str, form: &str) -> String {
    let mut stream = UnixStream::connect(waf.path("admin.sock")).unwrap();
    let length = form.len();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {length}\r\n\r\n{form}"
    );
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

#[test]
fn blocked_visitors_see_the_page_of_the_application() {
    let waf = Waf::start("block");
    let usual = waf.get("shop.test", ATTACK, "");
    assert!(usual.contains("403 Forbidden") && usual.contains("Access denied"));

    let logo = waf.path("logo.svg");
    std::fs::write(&logo, "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    let logo = logo.to_str().unwrap();
    let title = "block_page.title=Sorry <b>";
    let contact = "block_page.contact=support@shop.test";
    let status = "block_page.status=404";
    let set = ["app", "set", "shop", "--yes"];
    waf.ask(&[&set[..], &["--logo", logo, title, contact, status]].concat());
    let page = waf.get("shop.test", ATTACK, "");
    assert!(page.starts_with("HTTP/1.1 404"), "{page}");
    for part in [
        "<h1>Sorry &lt;b&gt;</h1>",
        "mailto:support@shop.test",
        "data:image/svg+xml;base64,",
        "RKT-",
    ] {
        assert!(page.contains(part), "{part}: {page}");
    }
    assert!(!page.contains("traversal"), "{page}");
    // It still knows that the example attack was blocked.
    let events = waf.ask(&["events", "list"]);
    assert!(
        events[0]["blocked"] == true || events[0]["action"] == "blocked",
        "{events}"
    );

    let html = waf.path("block.html");
    std::fs::write(&html, "<!doctype html>\n<h1>Shop</h1>\n").unwrap();
    let html = html.to_str().unwrap();
    let own = [&set[..], &["--block-html", html]].concat();
    assert!(!waf.cli(&own).status.success(), "the id is missing");
    std::fs::write(html, "<!doctype html>\n<h1>Shop</h1>\n<p>{{id}}</p>\n").unwrap();
    waf.ask(&own);
    let json = waf.path("block.json");
    std::fs::write(&json, "{\"code\": \"{{id}}\"}").unwrap();
    waf.ask(&[&set[..], &["--block-json", json.to_str().unwrap()]].concat());
    let page = waf.get("shop.test", ATTACK, "");
    assert!(page.contains("<h1>Shop</h1>\n<p>RKT-"), "{page}");
    let answer = waf.get("shop.test", ATTACK, "Accept: application/json\r\n");
    assert!(answer.contains("{\"code\": \"RKT-"), "{answer}");

    // The previous page comes back, also when the file of the logo is still needed.
    waf.ask(&["config", "rollback", "2", "--yes"]);
    assert!(waf.get("shop.test", ATTACK, "").contains("Sorry"));

    // %7B%22settings%22... is {"settings":{"title":"Demo"}}
    let form = "preview=%7B%22settings%22%3A%7B%22title%22%3A%22Demo%22%7D%7D";
    let preview = send_form(&waf, "/api/v1/block-page-preview", form);
    assert!(preview.contains("<h1>Demo</h1>"), "{preview}");
    let policy = "content-security-policy: sandbox; default-src 'none'";
    assert!(preview.to_lowercase().contains(policy), "{preview}");
    let form = "preview=%7B%22settings%22%3A%7B%22html%22%3A%22x%22%7D%7D";
    let refused = send_form(&waf, "/api/v1/block-page-preview", form);
    assert!(refused.starts_with("HTTP/1.1 422") && refused.contains("{{id}}"));
}
