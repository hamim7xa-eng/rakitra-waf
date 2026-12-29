// SPDX-License-Identifier: AGPL-3.0-only

use rakitra_client::{Incident, IncidentDetail, IncidentStage, IncidentStep};

use super::*;

const START: i64 = 1_798_337_649_000;
const MINUTE: i64 = 60_000;

fn stage(id: &str, minute: i64, events: u64, not_blocked: u64) -> IncidentStage {
    IncidentStage {
        stage: id.into(),
        first: START + minute * MINUTE,
        last: START + (minute + 2) * MINUTE,
        events,
        not_blocked,
    }
}

fn step(id: &str, minute: i64, title: &str, path: &str, action: &str, events: u64) -> IncidentStep {
    IncidentStep {
        stage: id.into(),
        first: START + minute * MINUTE,
        last: START + minute * MINUTE,
        app: "shop".into(),
        title: title.into(),
        rule: None,
        action: action.into(),
        events,
        method: "GET".into(),
        path: path.into(),
        pages: events,
        event: "RKT-7F3A-91C2".into(),
    }
}

/// Someone who looked around, attacked, and planted a program.
fn subject() -> Subject {
    let stages = vec![
        stage("probe", 0, 9, 0),
        stage("exploit", 3, 4, 1),
        stage("plant", 7, 1, 1),
    ];
    Subject {
        detail: IncidentDetail {
            incident: Incident {
                id: "INC-7F3A-91C2-04BD".into(),
                client: "203.0.113.9".into(),
                country: Some("ID".into()),
                asn: Some(64500),
                first: START,
                last: START + 9 * MINUTE,
                level: "critical".into(),
                events: 14,
                not_blocked: 2,
                stages,
                apps: vec!["shop".into()],
            },
            steps: vec![
                step("probe", 0, "Scanning", "/wp-admin", "blocked", 9),
                step("exploit", 3, "SQL injection", "/products", "blocked", 3),
                step("exploit", 5, "SQL injection", "/products", "flagged", 1),
                step("plant", 7, "Webshell", "/upload", "flagged", 1),
            ],
            left_out: 0,
        },
        recording: Vec::new(),
        author: "Ana".into(),
        made: START + 60 * MINUTE,
        zone: TimeZone::get("Asia/Jakarta").unwrap(),
        language: Language::English,
        kept_days: 30,
    }
}

fn text(subject: &Subject, format: Format) -> String {
    String::from_utf8(write(subject, format)).unwrap()
}

#[test]
fn says_what_happened_in_plain_words() {
    let report = text(&subject(), Format::Markdown);
    for part in [
        "# Incident report INC-7F3A-91C2-04BD",
        "**Severity: Critical**",
        "On 27 December 2026, a visitor from Indonesia sent 14 suspicious requests to shop between \
         09:14 and 09:23. Rakitra WAF blocked 12 of them. It recorded the other 2 but let them \
         through.",
        "| Looking around | 9 | All blocked |",
        "| Trying to sign in | 0 | Not seen |",
        "| Planting a program | 1 | 1 not blocked |",
        "1. Look for new or changed files on the server of shop",
        "There were 4 requests between 09:17 and 09:19. 1 of them got through.",
        "| **SQL injection** | Tries to read or change your database through a form or link. | 4 | 1 |",
        "| 09:14:09 | Scanning (9 requests to 9 pages) | `GET /wp-admin` | Blocked |",
        "Made with [Rakitra WAF](https://waf.rakitra.app)",
    ] {
        assert!(report.contains(part), "{part}\n\n{report}");
    }
}

#[test]
fn every_format_has_the_credit() {
    for format in [Format::Markdown, Format::Html] {
        let report = text(&subject(), format);
        assert!(report.contains("Made with") && report.contains(ADDRESS));
    }
    let pdf = write(&subject(), Format::Pdf);
    let has = |part: &str| {
        pdf.windows(part.len())
            .any(|bytes| bytes == part.as_bytes())
    };
    assert!(pdf.starts_with(b"%PDF-") && pdf.ends_with(b"%%EOF"));
    assert!(has("Made with Rakitra WAF") && has(ADDRESS) && has("page 1 of "));
}

#[test]
fn speaks_every_language() {
    for (language, parts) in [
        (
            Language::Indonesian,
            [
                "# Laporan insiden INC-",
                "27 Desember 2026",
                "| **Injeksi SQL** |",
            ],
        ),
        (
            Language::Chinese,
            ["# 事件报告 INC-", "2026年12月27日", "| **SQL 注入** |"],
        ),
        (
            Language::Russian,
            [
                "# Отчёт об инциденте INC-",
                "27 декабря 2026",
                "| **SQL-инъекция** |",
            ],
        ),
        (
            Language::Hindi,
            ["# घटना रिपोर्ट INC-", "27 दिसंबर 2026", "| **SQL इंजेक्शन** |"],
        ),
    ] {
        let mut subject = subject();
        subject.language = language;
        let report = text(&subject, Format::Markdown);
        for part in parts {
            assert!(report.contains(part), "{part}\n\n{report}");
        }
        assert!(
            report.contains(ADDRESS) && !report.contains("The visitor"),
            "{report}"
        );
        let html = text(&subject, Format::Html);
        assert!(html.contains(&format!("<html lang=\"{}\">", language.code())));
        let pdf = write(&subject, Format::Pdf);
        assert!(
            pdf.starts_with(b"%PDF-") && pdf.len() < 400_000,
            "{}",
            pdf.len()
        );
        if let Some(folder) = std::env::var_os("RAKITRA_WAF_REPORTS") {
            let name = format!("report.{}.pdf", language.code());
            std::fs::write(std::path::PathBuf::from(folder).join(name), pdf).unwrap();
        }
    }
}

/// Visitors choose paths, and people choose names.
#[test]
fn what_visitors_send_stays_text() {
    let mut subject = subject();
    let evil = "/a`|b</code><script>alert(1)</script>](https://evil.test)\u{202e}\nx) Tj";
    subject.detail.steps[0].path = evil.into();
    subject.detail.steps[1].title = "<img src=x> [a](b) | **c**".into();
    subject.author = "<b>Ana</b>".into();
    let html = text(&subject, Format::Html);
    assert!(!html.contains("<script") && !html.contains("<img") && !html.contains("<b>Ana"));
    assert!(html.contains("default-src 'none'"));
    assert!(!html.contains('\u{202e}'));
    let markdown = text(&subject, Format::Markdown);
    let row = markdown.lines().find(|line| line.contains("alert(1)"));
    // Two backticks around it, because it has one of its own.
    assert!(row.unwrap().contains("| `` GET /a`\\|b"), "{row:?}");
    assert!(markdown.contains("&lt;img src=x&gt; \\[a\\](b) \\| \\*\\*c\\*\\*"));
    let pdf = write(&subject, Format::Pdf);
    assert!(!pdf.windows(5).any(|bytes| bytes == b"x) Tj"));
}

#[test]
fn one_blocked_request_needs_no_work() {
    let mut subject = subject();
    let incident = &mut subject.detail.incident;
    incident.stages = vec![stage("probe", 0, 1, 0)];
    (incident.events, incident.not_blocked) = (1, 0);
    (incident.last, incident.level) = (START, "low".into());
    incident.country = None;
    subject.detail.steps.truncate(1);
    subject.detail.steps[0].events = 1;
    let report = text(&subject, Format::Markdown);
    for part in [
        "On 27 December 2026, a visitor sent one suspicious request to shop at 09:14. Rakitra WAF \
         blocked it.",
        "1. You do not have to do anything. Everything was blocked.",
    ] {
        assert!(report.contains(part), "{part}\n\n{report}");
    }
    assert!(!report.contains("not_"));
}

#[test]
fn long_timelines_get_more_pages() {
    let mut subject = subject();
    let one = subject.detail.steps[1].clone();
    subject.detail.steps = vec![one; 200];
    subject.detail.left_out = 1;
    let pdf = write(&subject, Format::Pdf);
    let has = |part: &str| {
        pdf.windows(part.len())
            .any(|bytes| bytes == part.as_bytes())
    };
    assert!(has("page 5 of "));
    assert!(text(&subject, Format::Markdown).contains("1 event is missing from the tables"));
    // For looking at them: RAKITRA_WAF_REPORTS=folder.
    if let Some(folder) = std::env::var_os("RAKITRA_WAF_REPORTS") {
        let folder = std::path::PathBuf::from(folder);
        std::fs::write(folder.join("long.pdf"), pdf).unwrap();
        for format in [Format::Pdf, Format::Html, Format::Markdown] {
            let name = format!("report.{}", format.extension());
            std::fs::write(folder.join(name), write(&self::subject(), format)).unwrap();
        }
    }
}
