// SPDX-License-Identifier: AGPL-3.0-only
//! Every question, asked by everyone who can ask.

use std::collections::HashMap;

use axum::http::StatusCode;
use rakitra_engine::Recorded;
use serde_json::{Value, json};

use super::look::{Desk, Look};
use super::*;
use crate::access::Scope;
use crate::accounts::tests::{Panel, Person};
use crate::store::{NewEntry, NewEvent, Used, now};

const SHOP_VISITOR: &str = "203.0.113.10";
const BLOG_VISITOR: &str = "203.0.113.20";
/// Only in the event of the shop, and none of them may be shown.
pub(super) const SECRETS: [&str; 5] = [
    "budi@example.org",
    "4111111111111111",
    "kelinci",
    "shop.test",
    SHOP_VISITOR,
];

pub(super) fn entry(app: &str, client: &str, code: Option<&str>) -> NewEntry {
    let path = format!("/{app}page/checkout");
    let target = format!("{path}?note=%27+OR+1%3D1+--&email=budi@example.org");
    let headers = [
        ("host", format!("{app}.test")),
        ("content-type", "application/json".into()),
        ("cookie", "id=kelinci".into()),
    ];
    NewEntry {
        time: now(),
        app: app.into(),
        client: Some(client.into()),
        country: Some("ID".into()),
        asn: Some(64_496),
        method: "POST".into(),
        path,
        event: code.map(|code| NewEvent {
            code: code.into(),
            blocked: true,
            status: Some(403),
            score: 5,
            threshold: 5,
            hits: vec![("sqli-001".into(), "query:note".into())],
            error: None,
        }),
        request: Some(Recorded {
            target: target.into_bytes(),
            headers: headers
                .into_iter()
                .map(|(name, value)| (name.into(), value.into_bytes()))
                .collect(),
            body: Some(br#"{"card": "4111111111111111"}"#.to_vec()),
        }),
    }
}

async fn start() -> (Panel, crate::Api) {
    start_with("").await
}

/// `more` is added to the configuration.
pub(super) async fn start_with(more: &str) -> (Panel, crate::Api) {
    let panel = Panel::start_in("block", more).await;
    let entries = vec![
        entry("shop", SHOP_VISITOR, Some("RKT-0000-0001")),
        entry("shop", SHOP_VISITOR, None),
        entry("blog", BLOG_VISITOR, Some("RKT-0000-0002")),
        // The same visitor in both, with another rule there.
        entry("blog", SHOP_VISITOR, Some("RKT-0000-0003")),
    ];
    let store = panel.manager.store().unwrap();
    let nothing = HashMap::new;
    store
        .add(
            entries,
            nothing(),
            HashMap::new(),
            HashMap::new(),
            Used::default(),
        )
        .await
        .unwrap();
    while store.group_events(|_| 3).await.unwrap() {}
    let api = crate::Api::new("0", panel.manager.clone());
    (panel, api)
}

pub(super) fn nobody() -> Caller {
    Caller::nobody("web", "127.0.0.1".into())
}

pub(super) async fn caller(api: &crate::Api, person: &Person) -> Caller {
    let (_, session) = person.cookie.split_once('=').unwrap();
    let found = api.status.accounts.by_session(session, nobody()).await;
    found.unwrap()
}

pub(super) async fn token(
    panel: &Panel,
    admin: &Person,
    scopes: &[&str],
    apps: &[&str],
) -> (String, Value) {
    let new = json!({ "name": "ci", "scopes": scopes, "apps": apps, "expires_days": 30 });
    let created = panel.post("/tokens", &admin.cookie, new).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let secret = created.body["token"].as_str().unwrap().to_owned();
    (secret, created.body["details"]["id"].clone())
}

/// All questions. The match reminds of this list when a question is added.
fn all_looks() -> Vec<Look> {
    let known = |look: &Look| match look {
        Look::Applications { .. }
        | Look::Events { .. }
        | Look::Event { .. }
        | Look::Incidents { .. }
        | Look::Incident { .. }
        | Look::Similar { .. }
        | Look::Visitor { .. }
        | Look::Statistics { .. }
        | Look::Mistakes {}
        | Look::Rules {}
        | Look::Readiness {}
        | Look::Exceptions {}
        | Look::Access {}
        | Look::Settings { .. }
        | Look::Changes { .. }
        | Look::SecurityCheck {}
        | Look::AuditLog { .. }
        | Look::People {} => true,
    };
    let looks = json!([
        { "look": "applications" },
        { "look": "applications", "app": "application 1" },
        { "look": "events" },
        { "look": "events", "app": "application 1", "visitor": "visitor 1", "rule": "sqli-001",
          "action": "blocked", "hours": 24 },
        { "look": "event", "event": "event 1" },
        { "look": "incidents" },
        { "look": "incidents", "app": "application 1", "visitor": "visitor 1", "hours": 24 },
        { "look": "incident", "incident": "incident 1" },
        { "look": "similar", "event": "event 1" },
        { "look": "visitor", "visitor": "visitor 1" },
        { "look": "statistics" },
        { "look": "statistics", "app": "application 1", "hours": 24 },
        { "look": "mistakes" },
        { "look": "rules" },
        { "look": "readiness" },
        { "look": "exceptions" },
        { "look": "access" },
        { "look": "settings", "app": "application 1" },
        { "look": "changes" },
        { "look": "security_check" },
        { "look": "audit_log" },
        { "look": "people" }
    ]);
    let looks: Vec<Look> = serde_json::from_value(looks).unwrap();
    assert!(looks.iter().all(known));
    looks
}

fn everything(desk: &Desk, sheets: &[Masked]) -> (String, String) {
    let lines = sheets.iter().flat_map(|sheet| {
        let about = sheet.about().to_owned();
        std::iter::once(about).chain(sheet.lines())
    });
    let names = desk.names().into_iter().map(|known| known.name);
    (
        lines.collect::<Vec<_>>().join("\n"),
        names.collect::<Vec<_>>().join("\n"),
    )
}

/// Asks everything. Returns what was sent, the names, and how many questions were answered.
async fn ask_all(api: &crate::Api, caller: Caller) -> (String, String, usize) {
    let scopes = caller.scopes.clone();
    let mut desk = Desk::open(&api.status, caller).await.unwrap();
    let known = desk.introduce("RKT-0000-0001").await;
    assert_eq!(known.is_ok(), scopes.contains(&Scope::EventsRead));
    let mut sheets = Vec::new();
    for look in all_looks() {
        let may = look.scopes().iter().all(|scope| scopes.contains(scope));
        match desk.look(&look).await {
            Ok(sheet) => {
                assert!(may, "{look:?}");
                sheets.push(sheet);
            }
            Err(Refusal::Forbidden(_)) => assert!(!may, "{look:?}"),
            Err(other) => panic!("{look:?}: {other}"),
        }
    }
    let (sent, names) = everything(&desk, &sheets);
    for secret in SECRETS {
        assert!(!sent.contains(secret), "{secret} in {sent}");
    }
    (sent, names, sheets.len())
}

#[tokio::test]
async fn people_only_see_what_they_may() {
    let (panel, api) = start().await;
    let admin = panel.first_admin().await;
    let one = panel.invite_for(&admin, "one@example.com", "operator", &["shop"]);
    let one = one.await;
    let both = panel.invite_for(&admin, "both@example.com", "operator", &["shop", "blog"]);
    let both = both.await;
    let all = panel.invite(&admin, "all@example.com", "operator").await;
    let viewer = panel.invite(&admin, "viewer@example.com", "viewer").await;

    let questions = all_looks().len();
    let (sent, names, answered) = ask_all(&api, caller(&api, &admin).await).await;
    assert_eq!(answered, questions);
    assert!(sent.contains("blogpage") && names.contains("blog"));
    assert!(!sent.contains("one@example.com") && names.contains("one@example.com"));

    let (sent, names, answered) = ask_all(&api, caller(&api, &all).await).await;
    assert!(sent.contains("blogpage"));
    // Not the audit log and the people.
    assert_eq!(answered, questions - 2);
    assert!(!names.contains("@example.com"), "{names}");

    let (sent, _, _) = ask_all(&api, caller(&api, &both).await).await;
    assert!(sent.contains("blogpage"));

    let (sent, names, answered) = ask_all(&api, caller(&api, &one).await).await;
    assert!(answered < questions - 2);
    assert!(sent.contains("page/checkout"));
    for hidden in ["blog", BLOG_VISITOR, "RKT-0000-0002", "RKT-0000-0003"] {
        assert!(!sent.contains(hidden), "{hidden} in {sent}");
        assert!(!names.contains(hidden), "{hidden} in {names}");
    }
    // The other events of the same visitor are in an application that this person cannot see.
    assert!(sent.contains("Events in 7 days: 1\n"), "{sent}");

    // Viewers may see events, but not ask.
    let mut desk = Desk::open(&api.status, caller(&api, &viewer).await)
        .await
        .unwrap();
    let refused = desk.introduce("RKT-0000-0001").await.err();
    assert!(matches!(refused, Some(Refusal::Forbidden(_))));
    for look in all_looks() {
        let refused = desk.look(&look).await;
        assert!(matches!(refused, Err(Refusal::Forbidden(_))), "{look:?}");
    }
}

#[tokio::test]
async fn tokens_only_see_what_they_may() {
    let (panel, api) = start().await;
    let admin = panel.first_admin().await;
    let ask = async |scopes: &[&str], apps: &[&str]| {
        let (secret, _) = token(&panel, &admin, scopes, apps).await;
        let caller = api.status.accounts.by_token(&secret, nobody()).await;
        ask_all(&api, caller.unwrap()).await
    };
    let (sent, names, answered) = ask(&["advisor:ask", "events:read"], &["shop"]).await;
    assert_eq!(answered, 11);
    assert!(!sent.contains("blog") && !names.contains("blog"));
    let (sent, _, _) = ask(&["advisor:ask", "events:read"], &[]).await;
    assert!(sent.contains("blogpage"));

    // The right to ask alone shows nothing, and the others alone cannot ask.
    let mut looks = 0;
    for scopes in [&["advisor:ask"][..], &["events:read"], &["apps:read"]] {
        let (secret, _) = token(&panel, &admin, scopes, &[]).await;
        let caller = api.status.accounts.by_token(&secret, nobody()).await;
        let mut desk = Desk::open(&api.status, caller.unwrap()).await.unwrap();
        for look in all_looks() {
            assert!(desk.look(&look).await.is_err(), "{scopes:?} {look:?}");
            looks += 1;
        }
    }
    assert_eq!(looks, 3 * all_looks().len());
}

#[tokio::test]
async fn access_can_end_while_a_question_is_answered() {
    let (panel, api) = start().await;
    let admin = panel.first_admin().await;
    let person = panel.invite_for(&admin, "one@example.com", "operator", &["shop"]);
    let person = person.await;
    let users = panel.get("/users", &admin.cookie).await.body;
    let users = users.as_array().unwrap();
    let user = users.iter().find(|user| user["email"] == "one@example.com");
    let id = user.unwrap()["id"].clone();
    let set = async |role: &str, apps: &[&str]| {
        let change = json!({ "role": role, "apps": apps });
        let path = format!("/users/{id}/role");
        let done = panel.post(&path, &admin.cookie, change).await;
        assert_eq!(done.status, StatusCode::OK, "{}", done.body);
    };
    let event = Look::Event {
        event: "event 1".into(),
    };
    let unknown = Look::Event {
        event: "event 9".into(),
    };

    let mut desk = Desk::open(&api.status, caller(&api, &person).await)
        .await
        .unwrap();
    desk.introduce("RKT-0000-0001").await.unwrap();
    assert!(desk.look(&event).await.is_ok());

    // It looks the same as something that does not exist.
    set("operator", &["blog"]).await;
    let refused = desk.look(&event).await.unwrap_err();
    assert_eq!(refused, desk.look(&unknown).await.unwrap_err());
    assert_eq!(
        desk.introduce("RKT-0000-0001")
            .await
            .err()
            .map(|error| error.to_string()),
        Some("there is no event RKT-0000-0001".into())
    );
    let settings = Look::Applications {
        app: Some("application 1".into()),
    };
    assert!(matches!(
        desk.look(&settings).await,
        Err(Refusal::NotFound(_))
    ));

    set("viewer", &["shop"]).await;
    assert!(matches!(
        desk.look(&event).await,
        Err(Refusal::Forbidden(_))
    ));
    set("operator", &["shop"]).await;
    assert!(desk.look(&event).await.is_ok());

    let path = format!("/users/{id}/disable");
    panel.post(&path, &admin.cookie, json!(null)).await;
    let refused = desk.look(&event).await;
    assert!(matches!(refused, Err(Refusal::Unauthenticated(_))));

    // The same for a token.
    let (secret, id) = token(&panel, &admin, &["advisor:ask", "events:read"], &[]).await;
    let caller = api.status.accounts.by_token(&secret, nobody()).await;
    let mut desk = Desk::open(&api.status, caller.unwrap()).await.unwrap();
    desk.introduce("RKT-0000-0001").await.unwrap();
    assert!(desk.look(&event).await.is_ok());
    let path = format!("/tokens/{id}/revoke");
    panel.post(&path, &admin.cookie, json!(null)).await;
    let refused = desk.look(&event).await;
    assert!(matches!(refused, Err(Refusal::Unauthenticated(_))));
}

#[test]
fn unknown_questions_are_refused() {
    for look in [
        json!({ "look": "run", "command": "ls" }),
        json!({ "look": "event", "event": "event 1", "url": "https://example.com" }),
        json!({ "look": "people", "password": true }),
        json!({ "look": "event" }),
        json!("people"),
    ] {
        assert!(
            serde_json::from_value::<Look>(look.clone()).is_err(),
            "{look}"
        );
    }
}

#[tokio::test]
async fn facts_are_shown_to_the_person_who_asks() {
    let (panel, _) = start().await;
    let admin = panel.first_admin().await;
    let one = panel.invite_for(&admin, "one@example.com", "operator", &["shop"]);
    let one = one.await;
    let viewer = panel.invite(&admin, "viewer@example.com", "viewer").await;
    let ask = async |person: &Person, body: Value| {
        panel.post("/advisor/facts", &person.cookie, body).await
    };

    let about = json!({ "question": "event", "event": "rkt-0000-0001" });
    let shown = ask(&one, about.clone()).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.body);
    let facts = shown.body["facts"].to_string();
    for part in [
        "note = [text, 11 characters]",
        "card = [card number]",
        "email = [email]",
        "visitor 1",
        "Different visitors: 1",
        "Normal requests of these visitors that were recorded: 1 ",
        "application 1",
    ] {
        assert!(facts.contains(part), "{part} not in {facts}");
    }
    for secret in SECRETS {
        assert!(!facts.contains(secret), "{secret} in {facts}");
    }
    let names = &shown.body["names"];
    assert!(names.as_array().unwrap().contains(&json!({
        "alias": "visitor 1", "name": SHOP_VISITOR
    })));
    assert_eq!(shown.body["facts"][0]["number"], 1);

    // Someone else's event looks like one that does not exist, also outside the Advisor.
    let other = json!({ "question": "event", "event": "RKT-0000-0002" });
    let hidden = ask(&one, other.clone()).await;
    let missing = ask(
        &one,
        json!({ "question": "event", "event": "RKT-9999-9999" }),
    )
    .await;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(hidden.body["error"], "there is no event RKT-0000-0002");
    assert_eq!(missing.body["error"], "there is no event RKT-9999-9999");
    let hidden = panel.get("/events/rkt-0000-0002", &one.cookie).await;
    assert_eq!(hidden.body["error"], "there is no event RKT-0000-0002");
    let missing = panel.get("/events/rkt-9999-9999", &one.cookie).await;
    assert_eq!(missing.body["error"], "there is no event RKT-9999-9999");

    // What this person may not see is left out.
    let next = json!({ "question": "next" });
    let shown = ask(&one, next.clone()).await.body.to_string();
    assert!(shown.contains("Applications") && !shown.contains("Security check"));
    assert!(!shown.contains("blog"), "{shown}");
    let shown = ask(&admin, next.clone()).await.body.to_string();
    assert!(shown.contains("Security check"));

    assert_eq!(ask(&viewer, about).await.status, StatusCode::FORBIDDEN);
    for wrong in [json!({ "question": "event" }), json!({ "question": "x" })] {
        let refused = ask(&admin, wrong).await;
        assert_eq!(refused.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
}
