use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use std::thread::JoinHandle;
use thiserror::Error;

use crate::core::app_state::AppHandle;
use crate::core::sync_payload::parse_sync_body;

const SYNC_TOKEN_HEADER: &str = "stfc-sync-token";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncToken(String);

#[derive(Debug, Error)]
pub enum SyncTokenError {
    #[error("sync token must not be empty")]
    Empty,
}

#[derive(Clone)]
struct ReceiverState {
    app: AppHandle,
    sync_token: SyncToken,
}

impl SyncToken {
    pub fn new(token: impl Into<String>) -> Result<Self, SyncTokenError> {
        let token = token.into().trim().to_string();
        if token.is_empty() {
            Err(SyncTokenError::Empty)
        } else {
            Ok(Self(token))
        }
    }

    fn matches_headers(&self, headers: &HeaderMap) -> bool {
        headers
            .get(SYNC_TOKEN_HEADER)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value == self.0)
    }
}

pub fn router(app: AppHandle, sync_token: SyncToken) -> Router {
    Router::new()
        .route("/sync", post(sync_handler))
        .with_state(ReceiverState { app, sync_token })
}

pub fn spawn_receiver(
    app: AppHandle,
    bind_addr: String,
    sync_token: SyncToken,
) -> std::io::Result<JoinHandle<()>> {
    let listener = std::net::TcpListener::bind(bind_addr)?;
    listener.set_nonblocking(true)?;

    let handle = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("build sync receiver runtime");

        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener)
                .expect("convert sync receiver listener");

            if let Err(error) = axum::serve(listener, router(app, sync_token)).await {
                eprintln!("sync receiver stopped: {error}");
            }
        });
    });

    Ok(handle)
}

async fn sync_handler(
    State(state): State<ReceiverState>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    if !state.sync_token.matches_headers(&headers) {
        return (StatusCode::UNAUTHORIZED, "unauthorized\n");
    }

    let batch = match parse_sync_body(&body) {
        Ok(batch) => batch,
        Err(_) => return (StatusCode::BAD_REQUEST, "bad request\n"),
    };

    match state
        .app
        .apply_batch_async(batch, prime_sync_header(&headers))
        .await
    {
        Ok(()) => (StatusCode::OK, "ok\n"),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "snapshot persistence failed\n",
        ),
    }
}

fn prime_sync_header(headers: &HeaderMap) -> Option<bool> {
    headers
        .get("X-PRIME-SYNC")
        .map(|value| value.to_str().is_ok_and(|text| text == "2"))
}
