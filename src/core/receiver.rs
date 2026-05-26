use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Router;
use std::thread::JoinHandle;

use crate::core::app_state::AppHandle;
use crate::core::sync_payload::parse_sync_body;

pub fn router(app: AppHandle) -> Router {
    Router::new()
        .route("/sync", post(sync_handler))
        .with_state(app)
}

pub fn spawn_receiver(app: AppHandle, bind_addr: String) -> std::io::Result<JoinHandle<()>> {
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

            if let Err(error) = axum::serve(listener, router(app)).await {
                eprintln!("sync receiver stopped: {error}");
            }
        });
    });

    Ok(handle)
}

async fn sync_handler(
    State(app): State<AppHandle>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let batch = match parse_sync_body(&body) {
        Ok(batch) => batch,
        Err(_) => return (StatusCode::BAD_REQUEST, "bad request\n"),
    };

    match app.apply_batch(&batch, prime_sync_header(&headers)) {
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
