use std::sync::Arc;

use axum::{routing::get, Json, Router};
use edge_core::AlertEvent;
use tokio::sync::RwLock;
use tracing::info;

pub fn spawn(listen: String, recent: Arc<RwLock<Vec<AlertEvent>>>) {
    tokio::spawn(async move {
        let app = Router::new()
            .route(
                "/health",
                get(|| async { Json(serde_json::json!({ "status": "ok" })) }),
            )
            .route(
                "/events",
                get({
                    let recent = recent.clone();
                    move || {
                        let recent = recent.clone();
                        async move {
                            let events = recent.read().await.clone();
                            Json(events)
                        }
                    }
                }),
            );
        let listener = match tokio::net::TcpListener::bind(&listen).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!(addr = %listen, error = %e, "alert API bind failed");
                return;
            }
        };
        info!(addr = %listen, "local alert API listening");
        if let Err(e) = axum::serve(listener, app).await {
            tracing::error!(error = %e, "alert API stopped");
        }
    });
}
