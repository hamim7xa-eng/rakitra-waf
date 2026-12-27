// SPDX-License-Identifier: AGPL-3.0-only
//! What an application's API allows: GraphQL limits, gRPC methods, OpenAPI schemas and learning
//! them, and the frames of WebSocket messages (PX-08, PX-09, EZ-10 to EZ-12).
//!
//! The checks are detectors, so that modes, exceptions and replay work for them as for rules.

mod graphql;
mod grpc;
mod learn;
mod openapi;
mod websocket;

pub use graphql::{GraphQl, GraphQlLimits};
pub use grpc::{Frames, Grpc, TooLong};
pub use learn::Learner;
pub use openapi::OpenApi;
pub use websocket::{Message, WebSocket, WebSocketError};

use rakitra_engine::{Location, Match, Source};

/// A match that says where, without any value of the request.
fn found(source: Source, name: &str) -> Option<Match> {
    Some(Match {
        location: Location::new(source, name),
    })
}
