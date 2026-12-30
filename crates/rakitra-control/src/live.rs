// SPDX-License-Identifier: AGPL-3.0-only
//! Statistics while they happen, and as Server-Sent Events (OP-11).

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::Extension;
use axum::extract::{Query, State};
use axum::response::sse::{Event, Sse};
use futures_util::{Stream, stream};
use rakitra_client::{Audience, Failure, Pulse, Statistics, StatisticsQuery};
use tokio::sync::watch;
use tokio::time::{Instant, sleep, timeout_at};

use crate::Status;
use crate::access::Caller;
use crate::api::{Answer, Problem};
use crate::manager::Refusal;

/// Browsers connect again after that. Whoever may not see it anymore is refused then.
const LONGEST: Duration = Duration::from_secs(60);
const PAUSE: Duration = Duration::from_secs(1);
/// Streams at the same time.
pub(crate) const STREAMS: usize = 32;

#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct LiveQuery {
    #[param(required = false)]
    app: Option<String>,
}

/// Requests, blocked requests and latency over time, and what is attacked most.
#[utoipa::path(get, path = "/api/v1/statistics", params(StatisticsQuery), responses((status = 200, body = Statistics), (status = "4XX", body = Failure)))]
pub(crate) async fn statistics(
    State(status): State<Arc<Status>>,
    Extension(caller): Extension<Caller>,
    Query(query): Query<StatisticsQuery>,
) -> Answer<Statistics> {
    let apps = caller.chosen_apps(query.app.as_ref()).map_err(Problem)?;
    let statistics = status.manager.statistics(&query, &apps).await;
    statistics.map(axum::Json).map_err(Problem)
}

/// Who visits, from where, and what they open.
#[utoipa::path(get, path = "/api/v1/statistics/audience", params(StatisticsQuery), responses((status = 200, body = Audience), (status = "4XX", body = Failure)))]
pub(crate) async fn audience(
    State(status): State<Arc<Status>>,
    Extension(caller): Extension<Caller>,
    Query(query): Query<StatisticsQuery>,
) -> Answer<Audience> {
    let apps = caller.chosen_apps(query.app.as_ref()).map_err(Problem)?;
    let audience = status.manager.audience(&query, &apps).await;
    audience.map(axum::Json).map_err(Problem)
}

/// One message per second with a list of `Pulse`. The first one has the last minute.
#[utoipa::path(get, path = "/api/v1/statistics/live", params(LiveQuery), responses((status = 200, body = Vec<Pulse>, content_type = "text/event-stream"), (status = "4XX", body = Failure)))]
pub(crate) async fn live(
    State(status): State<Arc<Status>>,
    Extension(caller): Extension<Caller>,
    Extension(shutdown): Extension<watch::Receiver<bool>>,
    Query(query): Query<LiveQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, Problem> {
    let apps = caller.chosen_apps(query.app.as_ref()).map_err(Problem)?;
    let place = status
        .streams
        .clone()
        .try_acquire_owned()
        .map_err(|_| Problem(Refusal::Throttled("too many live views are open".into())))?;
    let end = Instant::now() + LONGEST;
    let start = (None, shutdown, place);
    Ok(Sse::new(stream::unfold(
        start,
        move |(last, mut shutdown, place)| {
            let (status, apps) = (status.clone(), apps.clone());
            async move {
                loop {
                    let see = |app: &str| apps.is_empty() || apps.iter().any(|seen| seen == app);
                    let pulses = status.manager.pulses(last, see);
                    if let Some(newest) = pulses.last() {
                        let next = Some(newest.time);
                        let event = Event::default().json_data(&pulses).ok()?;
                        return Some((Ok(event), (next, shutdown, place)));
                    }
                    tokio::select! {
                        () = sleep(PAUSE / 4) => {}
                        // Also when the process is stopped, which must not wait for this.
                        _ = timeout_at(end, shutdown.wait_for(|stop| *stop)) => return None,
                    }
                }
            }
        },
    )))
}
