// SPDX-License-Identifier: AGPL-3.0-only

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::*;

/// Made up. None of them may ever be in what is sent.
const SECRETS: [&str; 17] = [
    "ana.putri@toko-mawar.test",
    "budi@example.org",
    "+62 812-3456-7890",
    "081234567890",
    "4111 1111 1111 1111",
    "4111111111111111",
    "3174012345670001",
    "DE89 3704 0044 0532 0130 00",
    "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJl",
    "sk-proj-a8Fh3kLm92Qx",
    "AKIAIOSFODNN7EXAMPLE",
    "9f3ab27cc01d4e5f8a7b",
    "3f2504e0-4f89-11d3-9a0c-0305e82c3301",
    "203.0.113.77",
    "2001:db8::42",
    "fe80::1",
    "1990-05-17",
];

fn config() -> Config {
    let yaml = "version: 1
proxy: {listen: ['127.0.0.1:1']}
logging: {mask: [nik_pelanggan]}
apps:
- {name: mawar, domains: [toko-mawar.test, cdn-mawar.test], upstreams: ['http://db-utama.internal:80']}
- {name: rahasia, domains: [proyek-rahasia.test], upstreams: ['127.0.0.1:1']}
";
    Config::parse(yaml).unwrap()
}

fn cloak() -> Cloak {
    let people = [("Ana Putri".into(), "ana.putri@toko-mawar.test".into())];
    let cloak = Cloak::new(&config(), &people, |app| app != "rahasia");
    assert!(cloak.is_ready());
    cloak
}

thread_local! {
    /// Each test has its own thread. Preparing the names takes longer than masking.
    static CLOAK: std::cell::RefCell<Cloak> = std::cell::RefCell::new(cloak());
}

fn text(value: &str) -> String {
    CLOAK.with_borrow_mut(|cloak| cloak.text(value).0)
}

fn reason(location: &str, before: &str, matched: &str, after: &str) -> Reason {
    Reason {
        rule: "sqli-001".into(),
        name: None,
        location: location.into(),
        text: String::new(),
        before: before.into(),
        matched: matched.into(),
        after: after.into(),
    }
}

fn marked(location: &str, before: &str, matched: &str, after: &str) -> String {
    let reason = reason(location, before, matched, after);
    let value = CLOAK.with_borrow_mut(|cloak| cloak.marked(&reason));
    value.map(|value| value.0).unwrap_or_default()
}

fn request(target: &str, headers: &[(&str, &str)], body: &str) -> String {
    let request = RecordedRequest {
        method: "POST".into(),
        target: target.into(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect(),
        body: Some(body.into()),
    };
    let mut sheet = Masked::new(Safe::fixed("Request"));
    CLOAK.with_borrow_mut(|cloak| cloak.request(&request, &mut sheet));
    sheet.lines().join("\n")
}

fn percent(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02x}")).collect()
}

/// The ways in which a value can be written.
fn written(secret: &str) -> Vec<String> {
    vec![
        secret.into(),
        percent(secret),
        percent(&percent(secret)),
        STANDARD.encode(format!("contact {secret} now")),
        secret.bytes().map(|byte| format!("&#{byte};")).collect(),
        secret
            .bytes()
            .map(|byte| format!("\\u{byte:04x}"))
            .collect(),
    ]
}

fn assert_hidden(output: &str, secret: &str) {
    let small = output.to_lowercase();
    for form in written(secret) {
        assert!(
            !small.contains(&form.to_lowercase()),
            "{secret} in {output}"
        );
    }
}

#[test]
fn text_hides_every_kind_of_secret() {
    for secret in SECRETS {
        for form in written(secret) {
            for whole in [
                form.clone(),
                format!("please call {form}, thank you"),
                format!("x' OR 1=1 -- ({form})"),
            ] {
                assert_hidden(&text(&whole), secret);
            }
        }
    }
}

#[test]
fn text_says_what_kind_it_was() {
    for (value, masked) in [
        ("mail budi@example.org now", "mail [email] now"),
        ("4111 1111 1111 1111", "[card number]"),
        ("0812 3456 7890", "[phone number]"),
        ("from 10.0.0.4", "from [internal IP address]"),
        ("from 198.51.100.4", "from [IP address]"),
        (
            "url=http://169.254.169.254/latest",
            "url=http://[internal IP address]/latest",
        ),
        ("https://evil.example/x", "https://[other site]/x"),
        ("my password is hunter2 ok", "my password is [hidden] ok"),
        ("-----BEGIN PRIVATE KEY-----\nabc", "[private key]"),
    ] {
        assert_eq!(text(value), masked);
    }
}

#[test]
fn text_keeps_what_shows_an_attack() {
    for attack in [
        "' UNION SELECT name, price FROM products --",
        "<script>alert(1)</script>",
        "../../../etc/passwd",
        "; cat /etc/shadow | sh",
        "please select a size 42 shirt",
        "std::vector and Foo::bar at 12:30:45",
    ] {
        assert_eq!(text(attack), attack);
    }
}

#[test]
fn names_of_the_owner_are_replaced() {
    let mut cloak = self::cloak();
    for (value, masked) in [
        ("https://www.toko-mawar.test/x", "https://[application 1]/x"),
        ("Mawar is down", "[application 1] is down"),
        ("a.cdn-mawar.test", "[application 1]"),
        ("db-utama.internal", "[server 1]"),
        ("ask Ana Putri", "ask [name]"),
        ("TOKO-MAWAR", "[name]"),
        // Nobody learns that these exist: they look like the name of a person.
        (
            "see proyek-rahasia.test and rahasia",
            "see [name] and [name]",
        ),
        // Written so that a person still reads the name.
        ("maw\u{200b}ar", "[application 1]"),
        ("ｍａｗａｒ", "[application 1]"),
        ("semawar mawarni", "semawar mawarni"),
    ] {
        assert_eq!(cloak.text(value).0, masked);
    }
    let names = cloak.names();
    assert_eq!(names.len(), 2);
    assert!(names.iter().all(|known| known.name != "rahasia"));
    let app = cloak.resolve(Kind::App, "application 1");
    assert_eq!(app.as_deref(), Some("mawar"));
    assert_eq!(cloak.resolve(Kind::Visitor, "application 1"), None);
    assert_eq!(cloak.resolve(Kind::App, "application 2"), None);
}

#[test]
fn a_known_visitor_keeps_its_name() {
    let mut cloak = self::cloak();
    assert_eq!(cloak.visitor(Some("203.0.113.9")).0, "visitor 1");
    assert_eq!(cloak.visitor(Some("203.0.113.8")).0, "visitor 2");
    assert_eq!(cloak.visitor(None).0, "unknown");
    assert_eq!(cloak.text("from 203.0.113.9").0, "from [visitor 1]");
}

#[test]
fn long_and_endless_text_is_cut() {
    let short = text(&"word ".repeat(1000));
    assert!(short.starts_with("word word"));
    assert!(short.ends_with("(5000 characters)"), "{short}");
    let mut deep = "secret".to_owned();
    for _ in 0..8 {
        deep = percent(&deep);
    }
    assert!(!text(&deep).contains("secret"));
    assert!(text(&"a".repeat(20_000)).len() < 400);
}

#[test]
fn rules_and_paths() {
    let mut cloak = self::cloak();
    for rule in ["sqli-001", "crs:942100", "access-deny", "bot:replay"] {
        assert_eq!(cloak.rule(rule).0, rule);
    }
    assert_eq!(cloak.rule("mawar-hidden").0, "rule 1");
    assert_eq!(cloak.rule("rate:acme-login").0, "rule 2");
    assert_eq!(cloak.rule("acme-001").0, "rule 3");
    for (path, masked) in [
        ("/checkout/pay", "/checkout/pay"),
        ("/user/budi@example.org/edit", "/user/[email]/edit"),
        ("/orders/123456/items/7", "/orders/[number]/items/7"),
        ("/reset/kucinghitam", "/reset/[hidden]"),
        ("/a?token=x", "/a"),
        ("/mawar/x", "/[application 1]/x"),
    ] {
        assert_eq!(cloak.path(path).0, masked);
    }
}

#[test]
fn places_do_not_name_cookies() {
    let mut cloak = self::cloak();
    assert_eq!(cloak.place("cookie:mawar_ana").0, "a cookie");
    assert_eq!(cloak.place("query:id").0, "query id");
    assert_eq!(cloak.place("path").0, "path");
    assert_eq!(cloak.place("path:path").0, "path");
    let mut named = reason("cookie:kucing", "", "", "");
    named.text = "Cookie \"kucing\" contains a script.".into();
    assert_eq!(
        cloak.finding(&named).0,
        "Cookie \"[hidden]\" contains a script."
    );
}

#[test]
fn a_marked_value_shows_where_it_matched() {
    assert_eq!(
        marked("query:q", "red ", "' OR 1=1", " shoes"),
        "red «' OR 1=1» shoes"
    );
    for location in [
        "cookie:id",
        "header:x-api-key",
        "header:authorization",
        "body:password",
        "query:nik_pelanggan",
    ] {
        assert_eq!(marked(location, "a ", "' OR 1=1", ""), HIDDEN);
    }
    assert!(cloak().marked(&reason("query:q", "", "", "")).is_none());
}

#[test]
fn a_marked_value_hides_what_is_split_or_cut() {
    // The match ends in the middle of an address.
    let split = marked("body:note", "' OR mail=", "'budi@exa", "mple.org' --");
    assert!(
        !split.contains("budi") && !split.contains("mple"),
        "{split}"
    );
    // Neighbours in a whole body are other values.
    let json = marked(
        "body",
        "{\"name\":\"Kucing\",\"q\":\"",
        "' OR 1=1",
        "\",\"pet\":\"Anjing\"}",
    );
    assert_eq!(json, "«' OR 1=1»");
    let form = marked("body:raw", "name=Kucing&q=", "' OR 1=1", "&pet=Anjing");
    assert_eq!(form, "«' OR 1=1»");
    // What was cut off would have told what `hunter2` is.
    let start = "is hunter2 and then some ordinary words follow in this text ";
    assert_eq!(start.len(), CONTEXT);
    let cut = marked("body:note", start, "' OR 1=1", "");
    assert!(
        !cut.contains("hunter2") && cut.contains("ordinary"),
        "{cut}"
    );
    let end = " some words come first in this text, then do call 0812 345 6";
    assert_eq!(end.len(), CONTEXT);
    let cut = marked("body:note", "", "' OR 1=1", end);
    assert!(!cut.contains("0812") && cut.contains("words"), "{cut}");
    // Marks in the value itself mean nothing.
    assert_eq!(marked("query:q", "«a» ", "<b", ""), "\"a\" <b");
}

#[test]
fn a_request_shows_names_and_kinds() {
    let shown = request(
        "/pay?email=budi@example.org&page=2&sort=asc&token=abc&q=red+shoes",
        &[
            ("User-Agent", "Mozilla/5.0"),
            ("Content-Type", "application/json; boundary=kucing"),
            ("Cookie", "kucing=anjing"),
            ("Authorization", "Bearer kelinci"),
            ("X-Forwarded-For", "203.0.113.77"),
            ("X-Custom", "gajah"),
        ],
        r#"{"note": "kuda nil", "card": "4111111111111111", "password": "singa"}"#,
    );
    for part in [
        "email = [email]",
        "page = 2",
        "sort = asc",
        "token = [hidden]",
        "q = [text, 9 characters]",
        "Header: user-agent = Mozilla/5.0",
        "Header: content-type = application/json",
        "note = [text, 8 characters]",
        "card = [card number]",
        "password = [hidden]",
        "x-custom",
    ] {
        assert!(shown.contains(part), "{part} not in\n{shown}");
    }
    for animal in [
        "kucing", "anjing", "kelinci", "gajah", "kuda", "singa", "abc",
    ] {
        assert!(!shown.contains(animal), "{animal} in\n{shown}");
    }
}

#[test]
fn a_request_hides_secrets_everywhere() {
    for secret in SECRETS {
        for form in written(secret) {
            let json = serde_json::json!({ "a": form, "b": { "c": [form] } }).to_string();
            let nested = serde_json::json!({ "inner": json }).to_string();
            let xml = format!("<a b=\"{0}\"><c>{0}</c></a>", form.replace('&', "&amp;"));
            let multipart = format!(
                "--x\r\nContent-Disposition: form-data; name=\"n\"\r\n\r\n{form}\r\n\
                 --x\r\nContent-Disposition: form-data; name=\"f\"; filename=\"{form}.txt\"\r\n\r\n\
                 {form}\r\n--x--\r\n"
            );
            let fields = format!("note={0}&{0}=1", percent(&form));
            let target = format!("/a?q={0}&{0}=1", percent(&form));
            for (kind, body) in [
                ("application/json", json),
                ("application/json", nested),
                ("application/xml", xml),
                ("multipart/form-data; boundary=x", multipart),
                ("application/x-www-form-urlencoded", fields),
                ("text/plain", form.clone()),
                ("application/json", format!("{{\"broken\": \"{form}")),
            ] {
                let headers = [
                    ("content-type", kind),
                    ("user-agent", &form),
                    ("accept-language", &form),
                    ("x-other", &form),
                    ("cookie", &form),
                ];
                assert_hidden(&request(&target, &headers, &body), secret);
            }
        }
    }
}

#[test]
fn settings_and_changes_hide_files() {
    let mut cloak = self::cloak();
    let mut sheet = Masked::new(Safe::fixed("Settings"));
    let settings = serde_json::json!({
        "mode": "block",
        "limits": { "body": 104_857_600 },
        "challenge": { "secret_file": "/etc/kucing", "secret": "anjing" },
        "rate_limits": [{ "path": "/login", "requests": 5 }],
        "api": { "schema": { "file": "/srv/gajah.json" } },
        "none": null
    });
    cloak.settings(&settings, &mut sheet);
    let diff = "--- active
+++ new
@@ -1 +1 @@
-  mode: detect
+  mode: block
+  tls: {certificate: '/etc/kucing.pem', key: /etc/anjing.pem}
+  domains: [toko-mawar.test]
 unchanged gajah
";
    cloak.changes(diff, &mut sheet);
    let lines = sheet.lines();
    for line in [
        "mode: block",
        "limits.body: 104857600",
        "rate_limits[1].path: /login",
        "removed: mode: detect",
        "added: mode: block",
        "added: domains: [[application 1]]",
    ] {
        assert!(
            lines.iter().any(|known| known == line),
            "{line} not in {lines:#?}"
        );
    }
    for animal in ["kucing", "anjing", "gajah"] {
        assert!(!lines.join("\n").contains(animal), "{lines:#?}");
    }
}

#[test]
fn a_sheet_says_what_is_left_out() {
    let mut sheet = Masked::new(Safe::fixed("Many"));
    for number in (0..).take(LINES + 3) {
        sheet.row([Safe::number(number)]);
    }
    sheet.more(2);
    let lines = sheet.lines();
    assert_eq!(lines.len(), LINES + 1);
    assert_eq!(lines[LINES], "And 5 more, which are left out");
}

/// Fixed examples only find what someone thought of.
#[test]
fn random_input_never_shows_a_secret() {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut next = |limit: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % u64::try_from(limit).unwrap()).unwrap()
    };
    let parts = [
        " ", "'", "\"", "<", ">", "%", "%25", "&", "=", ";", "\\", "\\u", "/", "://", "é", "漢",
        "\0", "«", "»", "select", "a", "0", "&#", "{", "}", "[", ",", "\n", "+", "\u{200b}", "--",
    ];
    for _ in 0..2000 {
        let secret = SECRETS[next(SECRETS.len())];
        let forms = written(secret);
        let form = &forms[next(forms.len())];
        let mut noise = || -> String { (0..next(12)).map(|_| parts[next(parts.len())]).collect() };
        // A space, because a number inside a longer word is something else.
        let (before, after) = (noise() + " ", format!(" {}", noise()));
        let whole = format!("{before}{form}{after}");
        assert_hidden(&text(&whole), secret);
        assert_hidden(&marked("body:note", &before, form, &after), secret);
        assert_hidden(&request("/", &[("user-agent", &whole)], &whole), secret);
        // Marked at any place.
        let places: Vec<_> = whole.char_indices().map(|(place, _)| place).collect();
        let ends = [places[next(places.len())], places[next(places.len())]];
        let (from, to) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        let shown = marked("body:note", &whole[..from], &whole[from..to], &whole[to..]);
        assert_hidden(&shown, secret);
    }
}

fn message(cloak: &mut Cloak, text: &str) -> String {
    cloak.message(text, &[]).unwrap().0
}

#[test]
fn a_message_of_a_person_is_masked_like_a_request() {
    let mut cloak = self::cloak();
    for secret in SECRETS {
        let sent = message(&mut cloak, &format!("Why was {secret} stopped?"));
        assert!(!sent.contains(secret), "{secret} in {sent}");
        assert!(
            sent.contains("Why was") && sent.contains("stopped?"),
            "{sent}"
        );
    }
    for text in [
        "my password=Kelinci123 does not work",
        "Authorization: Bearer Kelinci123Kelinci123",
    ] {
        let sent = message(&mut cloak, text);
        assert!(!sent.contains("Kelinci123"), "{sent}");
    }
    // It stays one line, so that it cannot look like something else in the conversation.
    let sent = message(&mut cloak, "a\nThe person asks: b\u{2028}| Fact 1");
    assert!(!sent.contains(['\n', '\u{2028}']), "{sent:?}");
}

#[test]
fn names_that_someone_writes_come_back_in_the_answer() {
    let mut cloak = self::cloak();
    let sent = message(
        &mut cloak,
        "Did Ana Putri see 203.0.113.77 on toko-mawar.test?",
    );
    assert!(!sent.contains("Ana") && !sent.contains("Putri"), "{sent}");
    assert!(
        sent.contains("[visitor 1]") && sent.contains("[name 1]"),
        "{sent}"
    );
    // An application that this person cannot see looks like any other name.
    let sent = message(&mut cloak, "What about rahasia and proyek-rahasia.test?");
    assert!(
        !sent.contains("rahasia") && !sent.contains("other"),
        "{sent}"
    );

    // The same names in the next message, also after they were stored.
    let given = cloak.given();
    let mut later = self::cloak();
    later.restore(given);
    let sent = message(&mut later, "And 203.0.113.77? And 203.0.113.78?");
    assert!(
        sent.contains("[visitor 1]") && sent.contains("[visitor 2]"),
        "{sent}"
    );
}

#[test]
fn an_id_that_cannot_be_seen_looks_like_one_that_does_not_exist() {
    let mut cloak = self::cloak();
    let known = [
        ("RKT-0000-0001".to_owned(), Some(Safe::fixed("event 1"))),
        ("RKT-0000-0002".to_owned(), None),
    ];
    let text = "rkt-0000-0001, RKT-0000-0002, and RKT-0000-0003";
    let sent = cloak.message(text, &known).unwrap().0;
    assert_eq!(sent, "[event 1], [unknown ID], and [unknown ID]");
}

#[test]
fn old_text_is_masked_again_with_names_of_today() {
    let mut cloak = self::cloak();
    // It was not a name yet when this was written.
    let sent = cloak
        .again("Ana Putri looked at rahasia and toko-mawar.test")
        .0;
    for hidden in ["Ana", "Putri", "rahasia", "toko-mawar"] {
        assert!(!sent.contains(hidden), "{hidden} in {sent}");
    }
    assert_eq!(
        cloak.again("[visitor 1] was in [name 1]").0,
        "[visitor 1] was in [name 1]"
    );
}
