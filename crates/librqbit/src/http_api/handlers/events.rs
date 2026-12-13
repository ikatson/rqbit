use std::convert::Infallible;

use axum::{
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
};
use futures::Stream;
use tokio::sync::broadcast::error::RecvError;
use tracing::warn;

use super::ApiState;

pub async fn h_events(
    State(state): State<ApiState>,
) -> Sse<impl Stream<Item = std::result::Result<Event, Infallible>>> {
    let mut rx = state.api.api_events_subscribe();
    let cancel = state.api.session().cancellation_token().clone();

    let stream = async_stream::stream! {
        loop {
            let item = tokio::select! {
                biased;
                _ = cancel.cancelled() => break,
                res = rx.recv() => res,
            };

            match item {
                Ok(ev) => match Event::default().event(ev.kind.as_str()).json_data(&ev) {
                    Ok(sse_ev) => yield Ok(sse_ev),
                    Err(e) => {
                        warn!(error = %e, "failed to serialize torrent event");
                    }
                },
                Err(RecvError::Lagged(skipped)) => {
                    warn!(skipped, "SSE client lagged behind torrent event stream");
                    match Event::default()
                        .event("lagged")
                        .json_data(serde_json::json!({ "skipped": skipped }))
                    {
                        Ok(sse_ev) => yield Ok(sse_ev),
                        Err(e) => {
                            warn!(error = %e, "failed to serialize lagged event");
                        }
                    }
                }
                Err(RecvError::Closed) => break,
            }
        }
    };

    Sse::new(stream).keep_alive(KeepAlive::default())
}
