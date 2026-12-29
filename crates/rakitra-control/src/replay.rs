// SPDX-License-Identifier: AGPL-3.0-only
//! Runs recorded requests through two configurations (EZ-03). It only calls the engine, so no
//! application receives anything.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use rakitra_client::{Hit, Replay, ReplayProgress, ReplaySample, RuleDifference};
use rakitra_engine::{Action, Client, Policy, Request, Verdict};
use rakitra_rules::Snapshot;
use tokio::time::Instant;

use crate::store::{GroupKey, Recording, Store, StoreError, place};

/// Kept below the time limit of the client.
const TIME: Duration = Duration::from_secs(60);
const PAGE: u32 = 200;
const SAMPLES: usize = 20;
/// Replay competes with live traffic for the processor, so slowness must not look like a result.
const INSPECTION: Duration = Duration::from_secs(5);

pub(crate) struct Comparison {
    pub before: Snapshot,
    pub after: Snapshot,
    /// All applications when empty.
    pub apps: Vec<String>,
    pub since: i64,
    pub limit: u64,
}

pub(crate) async fn run(
    store: &Store,
    comparison: Comparison,
    progress: impl Fn(ReplayProgress),
) -> Result<Replay, StoreError> {
    let Comparison {
        mut before,
        mut after,
        apps,
        since,
        limit,
    } = comparison;
    for snapshot in [&mut before, &mut after] {
        for app in &mut snapshot.apps {
            app.policy.limits.time = INSPECTION;
        }
    }
    let attacks: HashSet<GroupKey> = store.attacks().await?.into_iter().collect();
    let shared = Arc::new((before, after, attacks));
    let mut tally = Tally::default();
    tally.report.available = store.count_recordings(&apps, since).await?;
    let started = Instant::now();
    let mut next = i64::MAX;
    while tally.report.examined < limit && started.elapsed() < TIME {
        progress(ReplayProgress {
            examined: tally.report.examined,
            total: tally.report.available.min(limit),
        });
        let page = store.recordings(&apps, since, next, PAGE).await?;
        let Some(last) = page.last() else {
            tally.report.complete = true;
            break;
        };
        next = last.id;
        let shared = shared.clone();
        let room = limit - tally.report.examined;
        tally = tokio::task::spawn_blocking(move || {
            for recording in page
                .iter()
                .take(usize::try_from(room).unwrap_or(usize::MAX))
            {
                tally.compare(recording, &shared.0, &shared.1, &shared.2);
            }
            tally
        })
        .await
        .map_err(|error| StoreError::Query(sqlx::Error::Io(std::io::Error::other(error))))?;
    }
    Ok(tally.finish())
}

#[derive(Default)]
struct Tally {
    report: Replay,
    /// Matches before and after, by rule.
    rules: BTreeMap<String, (u64, u64)>,
}

impl Tally {
    fn compare(
        &mut self,
        recording: &Recording,
        before: &Snapshot,
        after: &Snapshot,
        attacks: &HashSet<GroupKey>,
    ) {
        self.report.examined += 1;
        self.report.without_body += u64::from(recording.request.body.is_none());
        let old = evaluate(before, recording);
        let new = evaluate(after, recording);
        let (Some(old), Some(new)) = (old, new) else {
            self.report.errors += 1;
            return;
        };
        for hit in &old.hits {
            self.rules.entry(hit.rule_id.clone()).or_default().0 += 1;
        }
        for hit in &new.hits {
            self.rules.entry(hit.rule_id.clone()).or_default().1 += 1;
        }
        let report = &mut self.report;
        let (change, verdict) = match (old.action, new.action) {
            (before, after) if before == after => {
                report.same += 1;
                return;
            }
            (_, Action::Block) => {
                report.newly_blocked += 1;
                ("blocked", &new)
            }
            (Action::Block, _) => {
                report.newly_allowed += 1;
                ("allowed", &old)
            }
            (_, Action::Flag) => {
                report.newly_flagged += 1;
                return;
            }
            (_, Action::Allow) => {
                report.cleared += 1;
                return;
            }
        };
        let path = recording.request.target.split(|byte| *byte == b'?').next();
        let path = path.unwrap_or_default().escape_ascii().to_string();
        if change == "allowed" {
            let known = old.hits.iter().any(|hit| {
                attacks.contains(&GroupKey {
                    app: recording.app.clone(),
                    method: recording.method.clone(),
                    place: place(&path),
                    rule: hit.rule_id.clone(),
                    location: hit.location.to_string(),
                })
            });
            report.allowed_attacks += u64::from(known);
        }
        let shown = report.samples.iter().filter(|item| item.change == change);
        if shown.count() < SAMPLES {
            report.samples.push(ReplaySample {
                change: change.into(),
                time: recording.time,
                event: recording.code.clone(),
                app: recording.app.clone(),
                method: recording.method.clone(),
                path,
                rules: hits(verdict),
            });
        }
    }

    fn finish(self) -> Replay {
        let mut report = self.report;
        report.complete |= report.examined == report.available;
        report.rules = self
            .rules
            .into_iter()
            .filter(|(_, (before, after))| before != after)
            .map(|(rule, (before, after))| RuleDifference {
                rule,
                before,
                after,
            })
            .collect();
        report
    }
}

fn hits(verdict: &Verdict) -> Vec<Hit> {
    verdict
        .hits
        .iter()
        .map(|hit| Hit {
            rule: hit.rule_id.clone(),
            location: hit.location.to_string(),
        })
        .collect()
}

/// `None` when the application is gone, or the evaluation fails.
fn evaluate(snapshot: &Snapshot, recording: &Recording) -> Option<Verdict> {
    let app = snapshot
        .apps
        .iter()
        .find(|app| app.config.name == recording.app)?;
    with_request(recording, |request| app.policy.evaluate(request).ok())
}

/// Calls `run` with the request as the engine receives it.
pub(crate) fn with_request<T>(recording: &Recording, run: impl FnOnce(&Request<'_>) -> T) -> T {
    let headers: Vec<_> = recording
        .request
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_slice()))
        .collect();
    let target = &recording.request.target;
    let (path, query) = match target.iter().position(|byte| *byte == b'?') {
        Some(index) => (&target[..index], Some(&target[index + 1..])),
        None => (&target[..], None),
    };
    run(&Request {
        method: &recording.method,
        path,
        query,
        headers: &headers,
        body: recording.request.body.as_deref().unwrap_or_default(),
        body_too_large: false,
        client: Client {
            ip: recording.client.as_ref().and_then(|ip| ip.parse().ok()),
            country: recording.country.as_deref(),
            asn: recording.asn,
        },
    })
}

/// Finds the part of a value that a rule matched.
pub(crate) fn evidence(
    policy: &Policy,
    recording: &Recording,
    rule: &str,
    location: &str,
) -> Option<rakitra_engine::Evidence> {
    let location = rakitra_engine::Location::parse(location)?;
    with_request(recording, |request| {
        policy.evidence(request, rule, &location)
    })
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;
    use std::pin::pin;
    use std::task::Poll;

    use rakitra_client::ReplayRequest;

    use crate::accounts::tests::Panel;

    #[tokio::test]
    async fn a_cancelled_replay_makes_room_for_the_next() {
        let panel = Panel::start().await;
        let request = ReplayRequest {
            id: Some("a".into()),
            ..ReplayRequest::default()
        };
        {
            let mut replay = pin!(panel.manager.replay(&request, &[]));
            let started =
                poll_fn(|context| Poll::Ready(replay.as_mut().poll(context).is_pending()));
            assert!(started.await);
        }
        assert_eq!(panel.manager.replay_progress("a").total, 0);
        assert_eq!(
            panel.manager.replay(&request, &[]).await.unwrap().examined,
            0
        );
    }
}
